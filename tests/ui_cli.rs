use std::process::Command;
fn app() -> Command {
    Command::new(env!("CARGO_BIN_EXE_studio-tool-relay"))
}
#[test]
fn help_is_noninteractive_and_has_no_terminal_controls() -> Result<(), Box<dyn std::error::Error>> {
    let output = app().arg("--help").output()?;
    assert!(output.status.success());
    assert!(output.stdout.windows(6).any(|w| w == b"--mock"));
    assert!(!output.stdout.contains(&0x1b));
    Ok(())
}
#[test]
fn no_implicit_production_startup_or_unknown_argument_guessing()
-> Result<(), Box<dyn std::error::Error>> {
    for args in [vec![], vec!["--mok"], vec!["--config"]] {
        let output = app().args(args).output()?;
        assert!(!output.status.success());
        assert!(!output.stderr.contains(&0x1b));
    }
    Ok(())
}
#[test]
fn noninteractive_mock_refuses_without_creating_config_or_echoing_path()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("PRIVATE-CONFIG-NAME.yaml");
    let output = app().args(["--mock", "--config"]).arg(&path).output()?;
    assert!(!output.status.success());
    assert!(!path.exists());
    assert!(!String::from_utf8_lossy(&output.stderr).contains("PRIVATE-CONFIG-NAME"));
    Ok(())
}
