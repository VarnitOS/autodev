use std::path::PathBuf;

fn fixture_repo(tasks_content: &str) -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join(".autodev")).unwrap();
    std::fs::write(dir.path().join(".autodev/TASKS.md"), tasks_content).unwrap();
    std::fs::write(dir.path().join(".autodev/SPEC.md"), "# Spec\n").unwrap();
    std::fs::write(dir.path().join("CLAUDE.md"), "CHECK_COMMAND: true\n").unwrap();
    dir
}

fn mock_claude_dir() -> PathBuf {
    std::env::current_dir().unwrap().join("tests/fixtures")
}

#[test]
fn dry_run_prints_task_list_no_claude_call() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n- [ ] Task B\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--dry-run"])
        .current_dir(dir.path())
        .env("CI", "true")
        .output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(stdout.contains("dry run"), "output: {}", stdout);
    assert!(stdout.contains("~$"), "output: {}", stdout);
    assert!(stdout.contains("Run without --dry-run"), "output: {}", stdout);
}

#[test]
fn run_all_done_stops_cleanly() {
    let dir = fixture_repo("## Milestone 1: setup\n- [x] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "3"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "AUTODEV_STATUS: DONE")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("All tasks complete") || stdout.contains("DONE"),
        "output: {}", stdout);
}
