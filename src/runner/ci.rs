use std::path::Path;

#[derive(serde::Serialize)]
pub struct RunSummary {
    pub iterations: u32,
    pub tasks_complete: u32,
    pub cost_estimate: String,
}

pub fn is_ci() -> bool {
    std::env::var("CI").as_deref() == Ok("true")
}

pub fn write_summary(repo_path: &Path, summary: &RunSummary) -> anyhow::Result<()> {
    let json = serde_json::to_string_pretty(summary)?;
    std::fs::write(repo_path.join("autodev-summary.json"), &json)?;

    if let Ok(step_summary_path) = std::env::var("GITHUB_STEP_SUMMARY") {
        let table = format!(
            "\n| Iterations | Tasks Complete | Estimated Cost |\n\
             |---|---|---|\n\
             | {} | {} | {} |\n",
            summary.iterations, summary.tasks_complete, summary.cost_estimate
        );
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(step_summary_path)?;
        f.write_all(table.as_bytes())?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn summary_json_has_required_fields() {
        let dir = TempDir::new().unwrap();
        let summary = RunSummary { iterations: 5, tasks_complete: 3,
            cost_estimate: "~$0.14".into() };
        write_summary(dir.path(), &summary).unwrap();
        let text = std::fs::read_to_string(
            dir.path().join("autodev-summary.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["iterations"], 5);
        assert_eq!(v["tasks_complete"], 3);
        assert_eq!(v["cost_estimate"], "~$0.14");
    }

    #[test]
    fn write_summary_appends_markdown_table_to_github_step_summary() {
        let dir = TempDir::new().unwrap();
        let step_summary = dir.path().join("step_summary.md");
        let summary = RunSummary { iterations: 7, tasks_complete: 4,
            cost_estimate: "~$0.22".into() };
        std::env::set_var("GITHUB_STEP_SUMMARY", step_summary.to_str().unwrap());
        write_summary(dir.path(), &summary).unwrap();
        std::env::remove_var("GITHUB_STEP_SUMMARY");
        let text = std::fs::read_to_string(&step_summary).unwrap();
        assert!(text.contains("| 7 |"), "table: {}", text);
        assert!(text.contains("| 4 |"), "table: {}", text);
        assert!(text.contains("~$0.22"), "table: {}", text);
    }

    #[test]
    fn is_ci_reads_env_var() {
        std::env::set_var("CI", "true");
        assert!(is_ci());
        std::env::set_var("CI", "false");
        assert!(!is_ci());
        std::env::remove_var("CI");
        assert!(!is_ci());
    }
}
