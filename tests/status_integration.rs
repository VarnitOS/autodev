#[test]
fn status_shows_milestone_and_progress() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 2: persistence\n- [x] Task A\n- [ ] Task B\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("status").current_dir(dir.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("persistence"), "output: {}", stdout);
    assert!(stdout.contains("1"), "output: {}", stdout);
    assert!(stdout.contains("2"), "output: {}", stdout);
}
