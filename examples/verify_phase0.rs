//! Guided disposable Windows verification. This is not the relay application.
#[path = "support/verification.rs"]
mod verification;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    {
        use process_wrap::std::{CommandWrap, JobObject, KillOnDrop};
        use std::{
            process::Command,
            time::{Duration, Instant},
        };
        if std::env::args().nth(1).as_deref() == Some("--worker") {
            return verification::run();
        }
        // Assign the worker before resuming it. All its spawned processes join
        // the kill-on-close Job Object, including cmd.exe's MCP descendants.
        let mut command = Command::new(std::env::current_exe()?);
        command.arg("--worker");
        let mut child = CommandWrap::from(command)
            .wrap(JobObject)
            .wrap(KillOnDrop)
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(20 * 60);
        loop {
            let status = child
                .try_inner_child_mut()
                .ok_or("Missing native child")?
                .try_wait()?;
            if let Some(status) = status {
                // Do not wait indefinitely for descendants after the worker exits.
                let _ = child.kill();
                if status.success() {
                    return Ok(());
                }
                return Err("Verification ended with an error. See verification-errors.txt".into());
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
