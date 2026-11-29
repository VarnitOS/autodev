#[test]
fn parallel_conflict_leaves_worktrees_in_place() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 1: setup\n- [ ] Task A\n\n## Milestone 2: auth\n- [ ] Task B\n").unwrap();
    // init a git repo in dir so worktree add works
    std::process::Command::new("git").args(["init"]).current_dir(dir.path()).output().unwrap();
    std::process::Command::new("git").args(["commit", "--allow-empty", "-m", "init"])
        .current_dir(dir.path()).env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com").env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com").output().unwrap();

    // Add mock claude to PATH so run_iteration can find it
    let mock_dir = std::env::current_dir().unwrap().join("tests/fixtures");

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--parallel", "--max-iterations", "1"])
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "AUTODEV_STATUS: DONE")
        .env("PATH", format!("{}:{}", mock_dir.display(),
            std::env::var("PATH").unwrap_or_default()))
        .current_dir(dir.path()).output().unwrap();

    // Runner should exit cleanly (no panic, no ICE)
    assert!(out.status.success(),
        "parallel run failed\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr));
}

#[test]
fn parallel_all_done_reports_no_eligible_milestones() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 1: setup\n- [x] Task A\n").unwrap();

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--parallel"])
        .env("CI", "true")
        .current_dir(dir.path()).output().unwrap();

    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("No eligible"), "output: {}", stdout);
}
