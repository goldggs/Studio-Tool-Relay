//! Bounded configuration I/O. UI work is sent to one bounded worker.
use crate::config::Config;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Io(std::io::ErrorKind),
    Invalid(crate::config::Error),
    Conflict,
    NotLoaded,
    NotRegular,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(e) => write!(f, "{e}. Correct the YAML and reload."),
            Self::Conflict => {
                f.write_str("Configuration changed or is locked. Reload before saving.")
            }
            Self::NotLoaded => f.write_str("Load configuration before saving."),
            Self::NotRegular => f.write_str("Configuration must be a regular file, not a symlink."),
            Self::Io(kind) => write!(
                f,
                "Configuration I/O: {kind:?}. Check the path and permissions; reload to reconcile."
            ),
        }
    }
}
impl std::error::Error for Error {}
fn io(e: std::io::Error) -> Error {
    Error::Io(e.kind())
}

pub struct Loaded {
    pub raw: Option<String>,
    pub config: Result<Config, Error>,
}
pub struct Store {
    path: PathBuf,
    baseline: Option<Option<Vec<u8>>>,
}
impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            baseline: None,
        }
    }
    fn read(&self) -> Result<Option<Vec<u8>>, Error> {
        retry_sharing(|| self.read_once())
    }
    fn read_once(&self) -> Result<Option<Vec<u8>>, Error> {
        if self.path.file_name().is_none() {
            return Err(Error::NotRegular);
        }
        match fs::symlink_metadata(&self.path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // Windows may report PATH_NOT_FOUND when an ancestor is a file.
                // Only a genuinely absent file beneath directory ancestors defaults.
                for parent in self
                    .path
                    .ancestors()
                    .skip(1)
                    .filter(|p| !p.as_os_str().is_empty())
                {
                    match fs::metadata(parent) {
                        Ok(m) if m.is_dir() => return Ok(None),
                        Ok(_) => return Err(Error::NotRegular),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(e) => return Err(io(e)),
                    }
                }
                return Ok(None);
            }
            Err(e) => return Err(io(e)),
            Ok(m) if !m.file_type().is_file() || m.file_type().is_symlink() => {
                return Err(Error::NotRegular);
            }
            _ => {}
        }
        let mut bytes = Vec::new();
        File::open(&self.path)
            .map_err(io)?
            .take(65537)
            .read_to_end(&mut bytes)
            .map_err(io)?;
        if bytes.len() > 65536 {
            return Err(Error::Invalid(crate::config::Error::TooLarge));
        }
        Ok(Some(bytes))
    }
    pub fn load(&mut self) -> Loaded {
        match self.read() {
            Err(e) => {
                self.baseline = None;
                Loaded {
                    raw: None,
                    config: Err(e),
                }
            }
            Ok(bytes) => {
                self.baseline = Some(bytes.clone());
                match bytes {
                    None => Loaded {
                        raw: None,
                        config: Ok(Config::default()),
                    },
                    Some(bytes) => match String::from_utf8(bytes) {
                        Ok(raw) => {
                            let config = Config::parse(&raw).map_err(Error::Invalid);
                            Loaded {
                                raw: Some(raw),
                                config,
                            }
                        }
                        Err(_) => Loaded {
                            raw: None,
                            config: Err(Error::Invalid(crate::config::Error::Syntax)),
                        },
                    },
                }
            }
        }
    }
    pub fn save(&mut self, config: &Config) -> Result<(), Error> {
        let raw = config.to_yaml().map_err(Error::Invalid)?;
        Config::parse(&raw).map_err(Error::Invalid)?;
        let expected = self.baseline.as_ref().ok_or(Error::NotLoaded)?;
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(io)?;
        let name = self.path.file_name().ok_or(Error::NotRegular)?;
        let lock = parent.join(format!("{}.lock", name.to_string_lossy()));
        let handle = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    Error::Conflict
                } else {
                    io(e)
                }
            })?;
        struct Lock {
            path: PathBuf,
            handle: Option<File>,
        }
        impl Drop for Lock {
            fn drop(&mut self) {
                drop(self.handle.take());
                let _ = fs::remove_file(&self.path);
            }
        }
        let guard = Lock {
            path: lock,
            handle: Some(handle),
        };
        if &self.read()? != expected {
            return Err(Error::Conflict);
        }
        let mut staged = tempfile::Builder::new()
            .prefix(".relay-config-")
            .tempfile_in(parent)
            .map_err(io)?;
        staged.write_all(raw.as_bytes()).map_err(io)?;
        staged.as_file().sync_all().map_err(io)?;
        // Failed Windows sharing/access errors leave the staged file available.
        // Recheck the baseline before every bounded retry; never delete the target.
        let mut pending = Some(staged.into_temp_path());
        retry_sharing(|| {
            if &self.read_once()? != expected {
                return Err(Error::Conflict);
            }
            let next = pending.take().ok_or(Error::NotLoaded)?;
            match next.persist(&self.path) {
                Ok(()) => Ok(()),
                Err(error) => {
                    pending = Some(error.path);
                    Err(io(error.error))
                }
            }
        })?;
        self.baseline = Some(Some(raw.into_bytes()));
        drop(guard);
        Ok(())
    }
}

pub enum Job {
    Load,
    Save(Config),
}
pub enum Reply {
    Loaded(Loaded),
    Saved(Result<Config, Error>),
}
pub struct Worker {
    tx: mpsc::SyncSender<Job>,
    rx: mpsc::Receiver<Reply>,
}
impl Worker {
    pub fn start(path: PathBuf) -> std::io::Result<Self> {
        let (tx, jobs) = mpsc::sync_channel(1);
        let (replies, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("configuration-io".into())
            .spawn(move || {
                let mut store = Store::new(path);
                while let Ok(job) = jobs.recv() {
                    let reply = match job {
                        Job::Load => Reply::Loaded(store.load()),
                        Job::Save(config) => Reply::Saved(store.save(&config).map(|()| config)),
                    };
                    if replies.send(reply).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { tx, rx })
    }
    pub fn submit(&self, job: Job) -> Result<(), mpsc::TrySendError<Job>> {
        self.tx.try_send(job)
    }
    pub fn poll(&self) -> Option<Reply> {
        self.rx.try_recv().ok()
    }
}

/// Only the dedicated file worker waits here, never the event/render thread.
/// AccessDenied/PermissionDenied on Windows also covers transient sharing races.
fn retry_sharing<T>(mut operation: impl FnMut() -> Result<T, Error>) -> Result<T, Error> {
    for attempt in 0..=20 {
        match operation() {
            Err(Error::Io(kind))
                if cfg!(windows)
                    && attempt < 20
                    && matches!(
                        kind,
                        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
                    ) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            result => return result,
        }
    }
    unreachable!("bounded retry returns on its final attempt")
}
