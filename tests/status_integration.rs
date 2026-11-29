fn autodev_dir(dir: &tempfile::TempDir) {
    std::fs::create_dir_all(dir.path().join(".autodev")).unwrap();
}

#[test]
fn status_shows_milestone_and_progress() {
    let dir = tempfile::TempDir::new().unwrap();
    autodev_dir(&dir);
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 2: persistence\n- [x] Task A\n- [ ] Task B\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("status").current_dir(dir.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("persistence"), "output: {}", stdout);
    assert!(stdout.contains("1"), "output: {}", stdout);
    assert!(stdout.contains("2"), "output: {}", stdout);
}

#[test]
fn status_no_tasks_file_prints_init_hint() {
    let dir = tempfile::TempDir::new().unwrap();
    autodev_dir(&dir);
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("status").current_dir(dir.path()).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("autodev init"), "output: {}", stdout);
}

#[test]
fn status_all_complete_prints_celebration() {
    let dir = tempfile::TempDir::new().unwrap();
    autodev_dir(&dir);
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 1: setup\n- [x] Task A\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("status").current_dir(dir.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("All milestones complete"), "output: {}", stdout);
}

#[test]
fn status_shows_blocked_tasks() {
    let dir = tempfile::TempDir::new().unwrap();
    autodev_dir(&dir);
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 1: setup\n- [x] ~~Fix it~~ BLOCKED: needs review\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("status").current_dir(dir.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Blocked"), "output: {}", stdout);
}

#[test]
fn status_mentions_questions_file_when_present() {
    let dir = tempfile::TempDir::new().unwrap();
    autodev_dir(&dir);
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 1: setup\n- [ ] Task A\n").unwrap();
    std::fs::write(dir.path().join(".autodev/QUESTIONS.md"), "# Questions\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("status").current_dir(dir.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("QUESTIONS.md"), "output: {}", stdout);
}
