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
fn milestone_complete_plain_text_does_not_panic() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "2"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT",
            "AUTODEV_STATUS: MILESTONE_COMPLETE\nSTATUS: MILESTONE_COMPLETE: setup")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success(),
        "panicked or non-zero exit\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Milestone complete"), "output: {}", stdout);
}

#[test]
fn blocked_twice_stops_run() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "5"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "AUTODEV_STATUS: BLOCKED")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Blocked twice"), "stderr: {}", stderr);
}

#[test]
fn until_milestone_stops_after_first_milestone() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--until-milestone", "--max-iterations", "5"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT",
            "AUTODEV_STATUS: MILESTONE_COMPLETE\nSTATUS: MILESTONE_COMPLETE: setup")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Stopping after milestone"), "output: {}", stdout);
}

#[test]
fn summary_records_done_count_after_milestone_complete() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "1"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT",
            "AUTODEV_STATUS: MILESTONE_COMPLETE\nSTATUS: MILESTONE_COMPLETE: setup")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    let summary = std::fs::read_to_string(dir.path().join("autodev-summary.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&summary).unwrap();
    assert_eq!(v["tasks_complete"], 1, "summary: {}", summary);
}

#[test]
fn three_consecutive_errors_stop_run() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "10"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "something went wrong")
        .env("MOCK_CLAUDE_EXIT", "1")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("3 consecutive errors"), "stderr: {}", stderr);
}

#[test]
fn needs_human_stops_run() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "5"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "AUTODEV_STATUS: NEEDS_HUMAN")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Human input required"), "stderr: {}", stderr);
}

#[test]
fn rate_limit_stops_run() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "5"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "rate limit exceeded")
        .env("MOCK_CLAUDE_EXIT", "1")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Rate limit"), "stderr: {}", stderr);
}

#[test]
fn max_iterations_reached_stops_run() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "2"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "AUTODEV_STATUS: ITERATION_COMPLETE")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Max iterations"), "output: {}", stdout);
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
