use autodev::commands::init::cmd_init;
use tempfile::TempDir;

#[test]
fn init_creates_expected_files() {
    let dir = TempDir::new().unwrap();
    cmd_init(dir.path(), false).unwrap();
    for path in [".autodev/TASKS.md", ".autodev/SPEC.md", ".autodev/PROGRESS.md",
                 ".autodev/DECISIONS.md", "CLAUDE.md",
                 ".claude/commands/next-task.md", ".claude/settings.json"] {
        assert!(dir.path().join(path).exists(), "missing: {}", path);
    }
}

#[test]
fn init_idempotent_does_not_overwrite() {
    let dir = TempDir::new().unwrap();
    cmd_init(dir.path(), false).unwrap();
    std::fs::write(dir.path().join("CLAUDE.md"), "custom content").unwrap();
    cmd_init(dir.path(), false).unwrap();
    assert_eq!(std::fs::read_to_string(dir.path().join("CLAUDE.md")).unwrap(),
               "custom content");
}

#[test]
fn init_ci_creates_github_workflow() {
    let dir = TempDir::new().unwrap();
    cmd_init(dir.path(), true).unwrap();
    assert!(dir.path().join(".github/workflows/autodev.yml").exists());
}
