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

fn studio_list(studios: serde_json::Value) -> serde_json::Value {
    json!({"content":[{"type":"text","text":json!({"studios":studios}).to_string()}],"isError":false})
}

#[test]
fn studio_readiness_waits_for_registration_and_selects_only_a_listed_target()
-> Result<(), Box<dyn std::error::Error>> {
    use verification::studio_readiness::{select_studio, wait_for_studios};
    let mut calls = 0;
    let found = wait_for_studios(
        |_| {
            calls += 1;
            Ok(if calls <= 3 {
                studio_list(json!([]))
            } else {
                studio_list(json!([{"id":"opaque-studio","name":"Test copy"}]))
            })
        },
        Duration::from_secs(1),
        Duration::from_millis(1),
    )?;
    assert_eq!(calls, 4);
    assert_eq!(found.attempts, 4);
    assert_eq!(
        select_studio(&found.studios, "1")?,
        Some("opaque-studio".into())
    );
    assert_eq!(select_studio(&found.studios, "")?, None);
    for selection in ["0", "2", "opaque-studio", "invented", "-1"] {
        assert!(select_studio(&found.studios, selection).is_err());
    }
    Ok(())
}

#[test]
fn permanent_empty_registration_is_explicit_and_cannot_select_any_target()
-> Result<(), Box<dyn std::error::Error>> {
    use verification::studio_readiness::{select_studio, wait_for_studios};
    let found = wait_for_studios(
        |_| Ok(studio_list(json!([]))),
        Duration::from_millis(25),
        Duration::from_millis(1),
    )?;
    assert!(found.studios.is_empty());
    assert!((1..=64).contains(&found.attempts));
    assert!(select_studio(&found.studios, "1").is_err());
    assert!(found.elapsed_ms < 1000);
    Ok(())
}

#[test]
fn registration_errors_and_malformed_or_conflicting_lists_do_not_retry() {
    use verification::studio_readiness::{parse_studios, wait_for_studios};
    for value in [
        json!({"isError":true,"content":[]}),
        studio_list(json!({})),
        studio_list(json!([{"id":42}])),
        studio_list(json!([{"id":"one","studio_id":"two"}])),
        studio_list(json!([{"id":"duplicate"},{"id":"duplicate"}])),
        json!({"content":[{"type":"text","text":"not a studio list"}]}),
    ] {
        let mut calls = 0;
        assert!(
            wait_for_studios(
                |_| {
                    calls += 1;
                    Ok(value.clone())
                },
                Duration::from_secs(1),
                Duration::from_millis(1)
            )
            .is_err()
        );
        assert_eq!(calls, 1);
    }
    let conflicting = json!({"structuredContent":{"studios":[{"id":"one"}]},"content":[{"type":"text","text":"{\"studios\":[]}"}]});
    assert!(parse_studios(&conflicting).is_err());
    let mut calls = 0;
    assert!(
        wait_for_studios(
            |_| {
                calls += 1;
                Err("synthetic disconnect".into())
            },
            Duration::from_secs(1),
            Duration::from_millis(1)
        )
        .is_err()
    );
    assert_eq!(calls, 1);
}
