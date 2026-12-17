use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use studio_tool_relay::{
    config::Config,
    model::{Id, Permission},
    settings::{Error, Job, Reply, Store, Worker},
};
fn id(name: &str) -> Id {
    match Id::try_from(name.to_owned()) {
        Ok(id) => id,
        Err(e) => panic!("fixture: {e}"),
    }
}
fn temp() -> tempfile::TempDir {
    match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => panic!("fixture: {e}"),
    }
}
fn loaded(store: &mut Store) -> Config {
    match store.load().config {
        Ok(c) => c,
        Err(e) => panic!("fixture: {e}"),
    }
}
#[test]
fn atomic_create_replace_and_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let path = dir.path().join("sub").join("config.yaml");
    let mut store = Store::new(path.clone());
    let config = loaded(&mut store).with_permission(id("multi_edit"), Permission::Deny)?;
    store.save(&config)?;
    assert_eq!(
        Config::parse(&fs::read_to_string(&path)?)?
            .policy()
            .permission(&id("multi_edit")),
        Permission::Deny
    );
    store.save(&config.with_permission(id("multi_edit"), Permission::Ask)?)?;
    assert_eq!(
        loaded(&mut store).policy().permission(&id("multi_edit")),
        Permission::Ask
    );
    assert_eq!(fs::read_dir(path.parent().ok_or("parent")?)?.count(), 1);
    Ok(())
}
#[test]
fn save_requires_a_baseline_and_detects_external_edits() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let path = dir.path().join("config.yaml");
    let mut store = Store::new(path.clone());
    assert_eq!(store.save(&Config::default()), Err(Error::NotLoaded));
    let config = loaded(&mut store);
    fs::write(&path, "tools: {multi_edit: deny}\n")?;
    assert_eq!(store.save(&config), Err(Error::Conflict));
    assert!(!dir.path().join("config.yaml.lock").exists());
    assert_eq!(
        loaded(&mut store).policy().permission(&id("multi_edit")),
        Permission::Deny
    );
    store.save(&config)?;
    Ok(())
}
#[test]
fn external_delete_is_a_conflict_not_a_silent_recreate() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let path = dir.path().join("config.yaml");
    fs::write(&path, "{}")?;
    let mut store = Store::new(path.clone());
    let config = loaded(&mut store);
    fs::remove_file(path)?;
    assert_eq!(store.save(&config), Err(Error::Conflict));
    Ok(())
}
#[test]
fn invalid_file_can_be_repaired_explicitly_but_does_not_auto_default()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let path = dir.path().join("config.yaml");
    fs::write(&path, "tools: {multi_edit: invalid}")?;
    let mut store = Store::new(path.clone());
    let failed = store.load();
    assert!(failed.config.is_err());
    assert!(failed.raw.is_some());
    store.save(&Config::default())?;
    assert!(Config::parse(&fs::read_to_string(path)?).is_ok());
    Ok(())
}
#[test]
fn non_utf8_oversized_and_directory_inputs_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let path = dir.path().join("config.yaml");
    let mut store = Store::new(path.clone());
    fs::write(&path, [0xff])?;
    assert!(store.load().config.is_err());
    fs::write(&path, vec![b' '; 65537])?;
    assert_eq!(
        store.load().config.err(),
        Some(Error::Invalid(studio_tool_relay::config::Error::TooLarge))
    );
    assert_eq!(store.save(&Config::default()), Err(Error::NotLoaded));
    fs::remove_file(&path)?;
    fs::create_dir(&path)?;
    assert_eq!(store.load().config.err(), Some(Error::NotRegular));
    Ok(())
}
#[test]
fn lock_contention_leaves_disk_unchanged() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let path = dir.path().join("config.yaml");
    fs::write(&path, "{}")?;
    let mut store = Store::new(path.clone());
    let config = loaded(&mut store);
    fs::write(dir.path().join("config.yaml.lock"), b"")?;
    assert_eq!(store.save(&config), Err(Error::Conflict));
    assert_eq!(fs::read_to_string(path)?, "{}");
    Ok(())
}
#[cfg(unix)]
#[test]
fn symlink_is_not_followed() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let real = dir.path().join("real.yaml");
    fs::write(&real, "{}")?;
    let path = dir.path().join("link.yaml");
    std::os::unix::fs::symlink(&real, &path)?;
    let mut store = Store::new(path);
    assert_eq!(store.load().config.err(), Some(Error::NotRegular));
    assert_eq!(store.save(&Config::default()), Err(Error::NotLoaded));
    assert_eq!(fs::read_to_string(real)?, "{}");
    Ok(())
}
#[test]
fn parent_file_io_failure_is_typed_without_path_or_contents()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let parent = dir.path().join("SECRET");
    fs::write(&parent, "secret payload")?;
    let mut store = Store::new(parent.join("config.yaml"));
    let error = store.load().config.err().ok_or("expected failure")?;
    assert!(!error.to_string().contains("SECRET"));
    assert!(!error.to_string().contains("payload"));
    Ok(())
}
#[test]
fn bounded_worker_load_save_and_failed_reload() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let path = dir.path().join("config.yaml");
    let worker = Worker::start(path.clone())?;
    worker.submit(Job::Load).map_err(|_| "queue")?;
    fn wait(worker: &Worker) -> Reply {
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(r) = worker.poll() {
                return r;
            }
            assert!(Instant::now() < until, "worker timeout");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    assert!(matches!(wait(&worker),Reply::Loaded(l) if l.config.is_ok()));
    worker
        .submit(Job::Save(Config::default()))
        .map_err(|_| "queue")?;
    assert!(matches!(wait(&worker), Reply::Saved(Ok(_))));
    fs::write(path, "schema_version: 99")?;
    worker.submit(Job::Load).map_err(|_| "queue")?;
    assert!(matches!(wait(&worker),Reply::Loaded(l) if l.config.is_err()));
    Ok(())
}
#[test]
fn readers_observe_only_complete_yaml_during_replacements() -> Result<(), Box<dyn std::error::Error>>
{
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let dir = temp();
    let path = dir.path().join("config.yaml");
    let mut store = Store::new(path.clone());
    let config = loaded(&mut store);
    store.save(&config)?;
    let stop = Arc::new(AtomicBool::new(false));
    let done = stop.clone();
    let reader = std::thread::spawn(move || -> Result<(), String> {
        while !done.load(Ordering::Relaxed) {
            let raw = match fs::read_to_string(&path) {
                Ok(raw) => raw,
                Err(e)
                    if cfg!(windows)
                        && matches!(
                            e.kind(),
                            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
                        ) =>
                {
                    // Windows can temporarily refuse a name while replaced file
                    // handles drain. Atomic visibility never promises open succeeds.
                    std::thread::yield_now();
                    continue;
                }
                Err(e) => return Err(e.to_string()),
            };
            Config::parse(&raw).map_err(|e| e.to_string())?;
        }
        Ok(())
    });
    let mut result = Ok(());
    for n in 0..20 {
        if let Err(e) = store.save(&config.with_permission(
            id("multi_edit"),
            if n % 2 == 0 {
                Permission::Ask
            } else {
                Permission::Deny
            },
        )?) {
            result = Err(e);
            break;
        }
    }
    stop.store(true, Ordering::Relaxed);
    assert!(reader.join().map_err(|_| "reader panicked")?.is_ok());
    result?;
    Ok(())
}
#[test]
fn empty_relative_path_does_not_save() {
    let mut store = Store::new(PathBuf::new());
    assert!(store.load().config.is_err());
    assert!(store.save(&Config::default()).is_err());
}

#[test]
fn worker_backpressure_bounds_unconsumed_work() -> Result<(), Box<dyn std::error::Error>> {
    let dir = temp();
    let worker = Worker::start(dir.path().join("config.yaml"))?;
    let accepted = (0..100)
        .filter(|_| worker.submit(Job::Load).is_ok())
        .count();
    // At most one reply, one job being processed and one queued job.
    assert!((1..=3).contains(&accepted));
    Ok(())
}

#[cfg(windows)]
#[test]
fn windows_unshared_reader_fails_closed_and_recovery_succeeds()
-> Result<(), Box<dyn std::error::Error>> {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = temp();
    let path = dir.path().join("config.yaml");
    let mut store = Store::new(path.clone());
    let config = loaded(&mut store);
    store.save(&config)?;
    let before = fs::read(&path)?;
    // FILE_SHARE_READ only: intentionally prevent replacement while held.
    let reader = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)?;
    let draft = config.with_permission(id("multi_edit"), Permission::Deny)?;
    assert!(store.save(&draft).is_err());
    assert_eq!(fs::read(&path)?, before);
    assert!(!dir.path().join("config.yaml.lock").exists());
    drop(reader);
    store.save(&draft)?;
    assert_eq!(
        loaded(&mut store).policy().permission(&id("multi_edit")),
        Permission::Deny
    );
    Ok(())
}
