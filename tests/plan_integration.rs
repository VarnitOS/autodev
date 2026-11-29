use autodev::commands::plan::cmd_plan;

#[test]
fn plan_errors_without_autodev_dir() {
    let dir = tempfile::TempDir::new().unwrap();
    let err = cmd_plan(Some("test project".into()), dir.path()).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("autodev init") || msg.contains(".autodev"),
        "error was: {}", msg);
}

#[test]
fn plan_errors_without_description_and_no_questions() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();
    let err = cmd_plan(None, dir.path()).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("autodev plan"), "error was: {}", msg);
}
