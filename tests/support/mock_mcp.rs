//! Synthetic subprocess fixture. Never a Roblox tool implementation.
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let input = io::stdin();
    let mut output = io::stdout().lock();
    let mut calls = 0usize;
    for line in input.lock().lines() {
        let request: Value = serde_json::from_str(&line?)?;
        let Some(id) = request.get("id") else {
            continue;
        };
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if method == "tools/call" {
            calls += 1;
            match mode.as_str() {
                "disconnect" => return Ok(()),
                "slow" => std::thread::sleep(std::time::Duration::from_secs(5)),
                "malformed" => {
                    writeln!(output, "not json")?;
                    output.flush()?;
                    continue;
                }
                "oversized" => {
                    writeln!(output, "{}", "x".repeat(65537))?;
                    output.flush()?;
                    continue;
                }
                "wrong-id" => {
                    writeln!(
                        output,
                        "{}",
                        json!({"jsonrpc":"2.0", "id":9999, "result":{}})
                    )?;
                    output.flush()?;
                    continue;
                }
                "protocol-error" => {
                    writeln!(
                        output,
                        "{}",
                        json!({"jsonrpc":"2.0", "id":id, "error":{"code":-32602,"message":"Synthetic failure"}})
                    )?;
                    output.flush()?;
                    continue;
                }
                _ => {}
            }
        }
        if method == "tools/list" && mode == "discovery-over-limit" {
            writeln!(output, "{}", "x".repeat(2 * 1024 * 1024 + 1))?;
            output.flush()?;
            continue;
        }
        if method == "tools/call" && mode == "large-catalog" {
            // Valid JSON, but deliberately larger than the ordinary call cap.
            writeln!(
                output,
                "{}",
                json!({"jsonrpc":"2.0","id":id,"result":{
                    "content":[{"type":"text","text":"x".repeat(70 * 1024)}]
                }})
            )?;
            output.flush()?;
            continue;
        }
        if method == "tools/call" && mode == "invalid-result" {
            writeln!(
                output,
                "{}",
                json!({"jsonrpc":"2.0", "id":id, "result":{"content":"not-an-array"}})
            )?;
            output.flush()?;
            continue;
        }
        let result = match method {
            "initialize" => {
                json!({"protocolVersion":if mode == "wrong-version" {"invalid"} else {"2025-11-25"}, "capabilities":{"tools":{}}, "serverInfo":{"name":"fixture", "version":"0"}})
            }
            "tools/list" => {
                let tool = json!({"name":"fixture_edit", "description":"Synthetic edit fixture", "inputSchema":{
                    "type":"object", "properties":{"code":{"type":"string", "minLength":1}, "studio_id":{"type":"string"}},
                    "required":["code", "studio_id"], "additionalProperties":false
                }});
                if mode == "pagination" || mode == "cursor-loop" {
                    if request.pointer("/params/cursor").is_none() || mode == "cursor-loop" {
                        json!({"tools":[tool], "nextCursor":"page-two"})
                    } else {
                        json!({"tools":[]})
                    }
                } else if mode == "large-catalog" {
                    let tools: Vec<_> = (0..40)
                        .map(|i| {
                            let mut item = tool.clone();
                            item["name"] = json!(format!("fixture_edit_{i}"));
                            item["description"] = json!("x".repeat(2048));
                            item
                        })
                        .collect();
                    json!({"tools":tools})
                } else {
                    json!({"tools":[tool]})
                }
            }
            "tools/call" => json!({"isError":mode == "tool-error", "content":[
                {"type":"text", "text":"Synthetic result"},
                {"type":"image", "mimeType":"image/png", "data":"fixture-not-a-real-image"}
            ], "structuredContent":{"calls":calls,"arguments":request.pointer("/params/arguments")}}),
            _ => return Err("unexpected method".into()),
        };
        writeln!(
            output,
            "{}",
            json!({"jsonrpc":"2.0", "id":id, "result":result})
        )?;
        output.flush()?;
        if method == "tools/call" {
            match mode.as_str() {
                "idle-exit" => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    return Ok(());
                }
                "idle-change" => {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    writeln!(
                        output,
                        "{}",
                        json!({"jsonrpc":"2.0","method":"notifications/tools/list_changed"})
                    )?;
                    output.flush()?;
                }
                "notification-flood" => {
                    for _ in 0..64 {
                        writeln!(
                            output,
                            "{}",
                            json!({"jsonrpc":"2.0","method":"notifications/message","params":{}})
                        )?;
                    }
                    output.flush()?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}
