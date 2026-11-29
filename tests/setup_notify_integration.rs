use std::io::Write;

#[test]
fn setup_writes_notify_config() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();

    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("setup-notifications")
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn().unwrap();
    child.stdin.as_mut().unwrap().write_all(b"ntfy\nmy-test-topic\n").unwrap();
    let status = child.wait().unwrap();
    assert!(status.success());

    let config_text = std::fs::read_to_string(
        dir.path().join(".autodev/config.toml")).unwrap();
    assert!(config_text.contains("provider = \"ntfy\""));
    assert!(config_text.contains("target = \"my-test-topic\""));
}
