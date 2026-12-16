#[path = "../examples/support/verification.rs"]
mod verification;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use std::time::Duration;

#[test]
fn synthetic_endpoint_requires_exact_single_auth_before_routing() {
    let _entry_point = verification::run;
    let token = "a".repeat(64);
    let request = |head: &str, auth: &str| format!("{head}\r\nHost: localhost\r\n{auth}\r\n");
    assert_eq!(
        verification::classify(request("GET /probe HTTP/1.1", "").as_bytes(), &token),
        401
    );
    let valid = format!("Authorization: Bearer {token}\r\n");
    assert_eq!(
        verification::classify(request("GET /probe HTTP/1.1", &valid).as_bytes(), &token),
        200
    );
    assert_eq!(
        verification::classify(request("GET /files HTTP/1.1", &valid).as_bytes(), &token),
        404
    );
    assert_eq!(
        verification::classify(request("POST /probe HTTP/1.1", &valid).as_bytes(), &token),
        404
    );
    assert_eq!(
        verification::classify(
            request("GET /probe HTTP/1.1", &(valid.clone() + &valid)).as_bytes(),
            &token
        ),
        401
    );
    let wrong = format!("Authorization: Bearer {}\r\n", "b".repeat(64));
    assert_eq!(
        verification::classify(request("GET /probe HTTP/1.1", &wrong).as_bytes(), &token),
        401
    );
    assert_eq!(verification::classify(&[0xff, 0xfe], &token), 400);
    assert_eq!(
        verification::classify(b"GET /probe HTTP/1.1\r\n", &token),
        400
    );
    assert_eq!(
        verification::classify(
            request(
                "GET /probe HTTP/1.1",
                &format!("X-Long: {}\r\n{valid}", "x".repeat(8192))
            )
            .as_bytes(),
            &token
        ),
        400
    );
}

#[test]
fn actual_loopback_http_auth_and_cleanup() -> Result<(), Box<dyn std::error::Error>> {
    let token = verification::random_hex()?;
    assert_eq!(token.len(), 64);
    assert_ne!(token, verification::random_hex()?);
    let server = verification::ProbeServer::start(
        token.clone(),
        "fixture-marker".into(),
        Duration::from_secs(10),
    )?;
    let address = server.address;
    assert!(address.ip().is_loopback());
    assert_eq!(verification::local_check(address, None)?, 401);
    assert_eq!(verification::local_check(address, Some("wrong"))?, 401);
    assert_eq!(verification::local_check(address, Some(&token))?, 200);
    assert_eq!(server.counts(), (1, 2));
    drop(server);
    assert!(std::net::TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_err());
    Ok(())
}

#[test]
fn synthetic_origin_expires_without_waiting_for_user_input()
-> Result<(), Box<dyn std::error::Error>> {
    let server = verification::ProbeServer::start(
        verification::random_hex()?,
        "fixture".into(),
        Duration::from_millis(30),
    )?;
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        std::net::TcpStream::connect_timeout(&server.address, Duration::from_millis(200)).is_err()
    );
    Ok(())
}

#[test]
fn only_exact_quick_tunnel_hostnames_are_accepted() {
    assert_eq!(
        verification::tunnel_url("| https://one-two-123.trycloudflare.com |"),
        Some("https://one-two-123.trycloudflare.com".into())
    );
    for line in [
        "http://one.trycloudflare.com",
        "https://evil.example",
        "https://one.trycloudflare.com.evil.example",
        "https://evil.example/a.trycloudflare.com",
        "https://-bad.trycloudflare.com",
        "https://user@one.trycloudflare.com",
    ] {
        assert_eq!(verification::tunnel_url(line), None, "{line}");
    }
}

#[test]
fn text_image_shapes_and_image_file_signatures_are_not_assumed()
-> Result<(), Box<dyn std::error::Error>> {
    assert!(
        verification::content_summary(
            "fixture",
            &json!({"content":[{"type":"text","text":"fixture"}]})
        )
        .is_ok()
    );
    for value in [
        json!({"isError":true,"content":[]}),
        json!({"content":[]}),
        json!({"content":[{"type":"text","text":42}]}),
        json!({"content":[{"type":"unknown"}]}),
        json!({"content":[{"type":"image"}]}),
    ] {
        assert!(verification::content_summary("fixture", &value).is_err());
    }
    // Signature validation only, deliberately not proof of complete image decoding.
    let signature = b"\x89PNG\r\n\x1a\n";
    let valid = json!({"type":"image","mimeType":"image/png","data":STANDARD.encode(signature)});
    let (bytes, extension) = verification::decode_image(&valid)?;
    assert_eq!(bytes, signature);
    assert_eq!(extension, "png");
    for value in [
        json!({"mimeType":"image/png","data":"bad-base64"}),
        json!({"mimeType":"image/png","data":STANDARD.encode(b"not png")}),
        json!({"mimeType":"image/gif","data":STANDARD.encode(signature)}),
    ] {
        assert!(verification::decode_image(&value).is_err());
    }
    Ok(())
}

#[cfg(windows)]
#[test]
fn windows_verification_job_kills_its_child_tree() -> Result<(), Box<dyn std::error::Error>> {
    use process_wrap::std::{CommandWrap, JobObject, KillOnDrop};
    use std::process::{Command, Stdio};
    let mut command = Command::new("cmd.exe");
    command
        .args(["/d", "/c", "ping -n 30 127.0.0.1 >nul"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = CommandWrap::from(command)
        .wrap(JobObject)
        .wrap(KillOnDrop)
        .spawn()?;
    assert!(child.try_wait()?.is_none());
    child.kill()?;
    assert!(child.wait()?.code().is_some());
    Ok(())
}
