#[test]
fn version_flag_exits_0() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("autodev 2.0.0"),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn help_flag_exits_0() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(out.status.success());
}
