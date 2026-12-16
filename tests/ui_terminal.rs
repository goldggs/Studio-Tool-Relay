//! Real terminal lifecycle checks in isolated Linux PTY subprocesses.
#[cfg(all(unix, feature = "test-fixtures"))]
#[test]
fn pty_restores_on_normal_error_panic_and_complete_workflow()
-> Result<(), Box<dyn std::error::Error>> {
    let output = std::process::Command::new("python3")
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/check_terminal.py"))
        .arg(env!("CARGO_BIN_EXE_terminal-probe"))
        .arg(env!("CARGO_BIN_EXE_studio-tool-relay"))
        .output()?;
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
