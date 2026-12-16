use std::{env, io, path::PathBuf};
use studio_tool_relay::ui::runtime;

fn main() {
    if let Err(error) = entry() {
        // No path, config contents, credentials, upstream output or OS error prose.
        eprintln!(
            "Studio Tool Relay: {}",
            match error.kind() {
                io::ErrorKind::InvalidInput => "Invalid arguments. Use --help.",
                io::ErrorKind::Unsupported =>
                    "Runtime is mock-only. Start with --mock; Studio and tunnel integration are not implemented.",
                _ =>
                    "Terminal or configuration worker unavailable. Check terminal access and restart; use --help for options.",
            }
        );
        std::process::exit(1);
    }
}
fn entry() -> io::Result<()> {
    let mut mock = false;
    let mut ascii = false;
    let mut color = env::var_os("NO_COLOR").is_none();
    let mut path = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--mock") => mock = true,
            Some("--ascii") => ascii = true,
            Some("--no-color") => color = false,
            Some("--config") => {
                path =
                    Some(PathBuf::from(args.next().ok_or_else(|| {
                        io::Error::from(io::ErrorKind::InvalidInput)
                    })?))
            }
            Some("--help" | "-h") => {
                println!(
                    "Studio Tool Relay | Phase 2 mock interface\nUsage: studio-tool-relay --mock [--config PATH] [--ascii] [--no-color]\n\nNo Studio, HTTP listener or tunnel is started. Windows is the product target;\nmock development checks also run on Linux. YAML is loaded before requests are\nenabled. Missing config uses Balanced defaults. Invalid config blocks startup\nworkflow; edit the file and press L, or e for an in-app YAML draft.\n\nKeys: n scenarios, Enter inspect, Tab focus, a approve once, r reject,\nR note, p permissions, e YAML draft, L reload, / commands, ? help, q quit.\nNO_COLOR disables color. No public release is implied by this build."
                );
                return Ok(());
            }
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
    }
    if !mock {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let path = match path {
        Some(path) => path,
        None => default_path()?,
    };
    runtime::run(path, ascii, color)
}
fn default_path() -> io::Result<PathBuf> {
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = env::var_os("HOME").map(|p| PathBuf::from(p).join(".config"));
    Ok(base
        .ok_or_else(|| io::Error::other("Configuration directory unavailable"))?
        .join("StudioToolRelay")
        .join("config.yaml"))
}
