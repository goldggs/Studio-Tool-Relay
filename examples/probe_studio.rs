//! Discovery-only local Windows evidence collector. No tools/call requests.
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use serde::Serialize;
    use std::{process::Command, time::Duration};
    use studio_tool_relay::{
        catalog::{Catalog, Tool},
        mcp::{Client, PROTOCOL_VERSION},
    };
    #[derive(Serialize)]
    struct Report {
        protocol: &'static str,
        tool_calls_sent: usize,
        profile_compatible: bool,
        tools: Vec<Tool>,
    }
    let mut command = Command::new("cmd.exe");
    command.args(["/d", "/c", "%LOCALAPPDATA%\\Roblox\\mcp.bat"]);
    let mut client = Client::spawn(&mut command, Duration::from_secs(30))
        .map_err(|e| format!("MCP initialization failed: {e:?}"))?;
    let tools = client
        .discover()
        .map_err(|e| format!("MCP discovery failed: {e:?}"))?;
    let compatible = Catalog::new(tools.clone()).is_ok();
    let report = Report {
        protocol: PROTOCOL_VERSION,
        tool_calls_sent: 0,
        profile_compatible: compatible,
        tools,
    };
    print!("{}", serde_saphyr::to_string(&report)?);
    if !compatible {
        return Err("Discovered schemas exceed the supported validation profile".into());
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Studio discovery probe requires Windows with Roblox Studio running.");
    std::process::exit(2);
}
