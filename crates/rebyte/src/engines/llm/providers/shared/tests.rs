//! Unit tests for the shared call code: fake caller lines, subprocess timeouts and pipes, and
//! curl header configs.

use std::io::Cursor;
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

use super::fake_caller::{decode_fake_line, fake_reply};
use super::https_post::{create_curl_header_config_in, format_curl_header_config};
#[cfg(unix)]
use super::run_child::run_with_timeout_for;
use super::run_child::spawn_lossy_drain_capped;

#[test]
fn fake_lines_decode_json_or_bare_text() {
    assert_eq!(decode_fake_line("\"a\\nb\""), "a\nb");
    assert_eq!(decode_fake_line("plain"), "plain");
    assert_eq!(decode_fake_line("ERROR: boom"), "ERROR: boom");
    let failed = fake_reply("ERROR: boom", None);
    assert!(failed.is_error);
    assert_eq!(failed.result, "boom");
}

#[cfg(unix)]
#[test]
fn subprocess_timeout_kills_the_child() {
    let dir = tempfile::tempdir().unwrap();
    let outcome = run_with_timeout_for(
        "sleep",
        &["30".to_string()],
        None,
        dir.path(),
        Duration::from_millis(200),
        None,
    );
    assert_eq!(outcome.unwrap_err(), "call timed out");
    let echoed = run_with_timeout_for(
        "cat",
        &[],
        Some("hello"),
        dir.path(),
        Duration::from_secs(10),
        None,
    )
    .unwrap();
    assert_eq!(echoed.stdout, "hello");
    let missing = run_with_timeout_for(
        "a3-no-such-command",
        &[],
        None,
        dir.path(),
        Duration::from_secs(10),
        None,
    );
    assert!(
        missing
            .unwrap_err()
            .starts_with("the model command did not start:")
    );
}

#[cfg(unix)]
#[test]
fn subprocess_large_stdin_does_not_deadlock_and_kills_process_group_on_timeout() {
    let dir = tempfile::tempdir().unwrap();
    // 256 KiB payload exceeds the default 64 KiB Linux pipe buffer; non-blocking
    // writer + concurrent stdout drain must round-trip cleanly without deadlocking.
    let big = "A".repeat(256 * 1024);
    let out = run_with_timeout_for(
        "cat",
        &[],
        Some(&big),
        dir.path(),
        Duration::from_secs(10),
        None,
    )
    .expect("cat 256 KiB");
    assert_eq!(out.stdout.len(), big.len());

    // Process group kill on timeout: spawning a shell with a sleeping grandchild
    // must terminate promptly without leaking the grandchild or blocking stdout EOF.
    let marker = dir.path().join("child.pid");
    let script = format!("sleep 30 & echo $! > {}; wait", marker.display());
    let started = Instant::now();
    let err = run_with_timeout_for(
        "sh",
        &["-c".to_string(), script],
        None,
        dir.path(),
        Duration::from_millis(250),
        None,
    )
    .unwrap_err();
    assert_eq!(err, "call timed out");
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "timeout teardown took {:?}",
        started.elapsed()
    );
}
#[test]
fn curl_header_config_escapes_quotes_backslashes_and_rejects_crlf() {
    let formatted = format_curl_header_config(&[
        ("content-type", "application/json"),
        ("x-custom", r#"a\b"c"#),
    ])
    .expect("valid headers format cleanly");
    assert_eq!(
        formatted,
        "header = \"content-type: application/json\"\nheader = \"x-custom: a\\\\b\\\"c\"\n"
    );

    assert!(format_curl_header_config(&[("x-key", "val\ninjected")]).is_err());
    assert!(format_curl_header_config(&[("x-key", "val\rinjected")]).is_err());
    assert!(format_curl_header_config(&[("bad\nname", "val")]).is_err());
    assert!(format_curl_header_config(&[("x-key", "val\0nul")]).is_err());
}

#[test]
fn curl_header_config_file_is_0600_and_removed_on_drop() {
    let dir = tempfile::tempdir().unwrap();
    let tmp_dir = dir.path().join("tmp");
    let created_path = {
        let cfg = create_curl_header_config_in(
            &tmp_dir,
            &[
                ("content-type", "application/json"),
                ("x-goog-api-key", "secret-token-123"),
            ],
        )
        .expect("creates ephemeral curl config");
        let path = cfg.path().to_path_buf();
        assert!(path.starts_with(&tmp_dir));
        assert!(path.is_file());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("header = \"x-goog-api-key: secret-token-123\"\n"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "expected 0600 permissions, got {mode:o}");
        }
        path
    };
    assert!(
        !created_path.exists(),
        "ephemeral curl config must be deleted on Drop"
    );
}

#[test]
fn capped_pipe_drain_stops_at_the_cap_and_drains_to_eof() {
    let big = vec![b'X'; 4096];
    let rx = spawn_lossy_drain_capped(Some(Cursor::new(big)), 128);
    let captured = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(captured.len(), 128);
    assert!(captured.bytes().all(|b| b == b'X'));
}

#[test]
fn secrets_in_headers_env_and_url_keys_are_redacted() {
    let mut request = serde_json::json!({
        "request": {
            "url": "https://example.test/v1/models/m:generate?alt=sse&key=SECRET-1",
            "headers": {"x-goog-api-key": "SECRET-2", "Content-Type": "application/json"},
            "env": {"ANTHROPIC_API_KEY": "SECRET-3", "CLAUDE_CODE_MAX_OUTPUT_TOKENS": "64000"},
            "body": {"contents": [{"text": "keep this"}]},
        }
    });
    super::redact_secrets(&mut request);
    let text = request.to_string();
    assert!(!text.contains("SECRET"), "{text}");
    assert_eq!(
        request["request"]["headers"]["Content-Type"],
        "application/json"
    );
    assert_eq!(
        request["request"]["env"]["CLAUDE_CODE_MAX_OUTPUT_TOKENS"],
        "64000"
    );
    assert_eq!(
        request["request"]["url"],
        format!(
            "https://example.test/v1/models/m:generate?alt=sse&key={}",
            super::REDACTED
        )
    );
    assert_eq!(
        request["request"]["body"]["contents"][0]["text"],
        "keep this"
    );
}
