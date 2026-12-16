//! Guided disposable Windows verification. This is not the relay application.
#[path = "support/verification.rs"]
mod verification;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    {
        use process_wrap::std::{CommandWrap, JobObject, KillOnDrop};
        use std::{
            fs,
            path::PathBuf,
            process::Command,
            time::{Duration, Instant},
        };
        const COMPLETION_ENV: &str = "STUDIO_TOOL_RELAY_PROBE_COMPLETION";
        if std::env::args().nth(1).as_deref() == Some("--worker") {
            let completion = std::env::var_os(COMPLETION_ENV)
                .ok_or("Start the launcher, not internal --worker mode")?;
            let result = verification::run();
            if let Err(ref error) = result {
                eprintln!("Verification error: {error}");
            }
            // A completion marker lets the supervisor end an otherwise lingering
            // descendant tree without unwrapping/mutating a native child unsafely.
            let completion = PathBuf::from(completion);
            let staging = completion.with_extension("tmp");
            fs::write(
                &staging,
                if result.is_ok() {
                    b"ok".as_slice()
                } else {
                    b"error".as_slice()
                },
            )?;
            fs::rename(staging, completion)?;
            return result;
        }
        struct Completion(PathBuf);
        impl Drop for Completion {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let folder = std::env::temp_dir().join(format!(
            "studio-relay-probe-{}",
            verification::random_hex()?
        ));
        fs::create_dir(&folder)?;
        let completion = Completion(folder);
        let marker = completion.0.join("completed");
        // Assign the worker before resuming it. All its spawned processes join
        // the kill-on-close Job Object, including cmd.exe's MCP descendants.
        let mut command = Command::new(std::env::current_exe()?);
        command.arg("--worker").env(COMPLETION_ENV, &marker);
        let mut child = CommandWrap::from(command)
            .wrap(JobObject)
            .wrap(KillOnDrop)
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(20 * 60);
        loop {
            if marker.exists() {
                let success = fs::metadata(&marker)?.len() == 2 && fs::read(&marker)? == b"ok";
                let _ = child.kill();
                if success {
                    return Ok(());
                }
                return Err("Verification ended with an error. See verification-errors.txt".into());
            }
            if let Some(status) = child.try_wait()? {
                if status.success() {
                    return Ok(());
                }
                return Err(
                    "Verification worker stopped unexpectedly. See verification-errors.txt".into(),
                );
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                return Err("20-minute test limit reached; owned processes stopped".into());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = verification::run;
        Err("This guided package requires Windows 10/11 x64".into())
    }
}
