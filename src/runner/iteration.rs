use std::path::Path;

#[derive(Debug)]
pub enum IterationStatus {
    Complete,
    Done,
    Blocked,
    MilestoneComplete { name: String },
    NeedsHuman,
    RateLimit,
    Error { code: i32 },
}

#[derive(Debug)]
pub struct IterationOutput {
    pub status: IterationStatus,
    pub task: Option<String>,
    pub result: Option<String>,
    pub commit: Option<String>,
    pub next: Option<String>,
    pub files: Vec<String>,
    pub tests: Option<String>,
    pub raw_output: String,
    pub duration_secs: u64,
}

pub(crate) fn parse_output(raw: &str, exit_code: i32, duration_secs: u64) -> IterationOutput {
    let mut status_str: Option<&str> = None;
    let mut milestone_name: Option<String> = None;
    let mut task: Option<String> = None;
    let mut result: Option<String> = None;
    let mut commit: Option<String> = None;
    let mut next: Option<String> = None;
    let mut files: Vec<String> = Vec::new();
    let mut tests: Option<String> = None;

    for line in raw.lines() {
        if let Some(v) = line.strip_prefix("AUTODEV_STATUS: ") {
            status_str = Some(v);
        } else if let Some(v) = line.strip_prefix("AUTODEV_TASK: ") {
            task = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("AUTODEV_RESULT: ") {
            result = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("AUTODEV_COMMIT: ") {
            commit = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("AUTODEV_FILES: ") {
            files = v.split(',').map(|s| s.to_string()).collect();
        } else if let Some(v) = line.strip_prefix("AUTODEV_TESTS: ") {
            tests = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("AUTODEV_NEXT: ") {
            next = Some(v.to_string());
        } else if let Some(v) = line.strip_prefix("STATUS: MILESTONE_COMPLETE: ") {
            milestone_name = Some(v.to_string());
        }
    }

    let status = if exit_code != 0 && status_str.is_none() {
        let lower = raw.to_ascii_lowercase();
        if lower.contains("rate") && lower.contains("limit")
            || lower.contains("quota")
            || lower.contains("429")
        {
            IterationStatus::RateLimit
        } else {
            IterationStatus::Error { code: exit_code }
        }
    } else {
        match status_str {
            Some("DONE") => IterationStatus::Done,
            Some("BLOCKED") => IterationStatus::Blocked,
            Some("ITERATION_COMPLETE") => IterationStatus::Complete,
            Some("MILESTONE_COMPLETE") => IterationStatus::MilestoneComplete {
                name: milestone_name.unwrap_or_default(),
            },
            Some("NEEDS_HUMAN") => IterationStatus::NeedsHuman,
            _ => IterationStatus::Error { code: exit_code },
        }
    };

    IterationOutput {
        status,
        task,
        result,
        commit,
        next,
        files,
        tests,
        raw_output: raw.to_string(),
        duration_secs,
    }
}

pub fn run_iteration(repo_path: &Path) -> anyhow::Result<IterationOutput> {
    use std::io::ErrorKind;
    use std::time::Instant;

    let start = Instant::now();
    let output = std::process::Command::new("claude")
        .arg("--print")
        .arg("/next-task")
        .current_dir(repo_path)
        .output()
        .map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                anyhow::anyhow!(
                    "autodev: 'claude' not found on PATH. Install Claude Code first."
                )
            } else {
                anyhow::anyhow!("Failed to spawn claude: {}", e)
            }
        })?;

    let duration = start.elapsed().as_secs();
    let exit_code = output.status.code().unwrap_or(-1);
    let mut raw = String::from_utf8_lossy(&output.stdout).into_owned();
    raw.push_str(&String::from_utf8_lossy(&output.stderr));

    Ok(parse_output(&raw, exit_code, duration))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> IterationOutput { parse_output(raw, 0, 3) }

    #[test]
    fn parses_iteration_complete() {
        let raw = "AUTODEV_STATUS: ITERATION_COMPLETE\nAUTODEV_TASK: Wire up todo add\n\
                   AUTODEV_COMMIT: d9a7776\nAUTODEV_FILES: src/main.rs,src/lib.rs\n\
                   AUTODEV_TESTS: 12 passed\n";
        let out = parse(raw);
        assert!(matches!(out.status, IterationStatus::Complete));
        assert_eq!(out.task.as_deref(), Some("Wire up todo add"));
        assert_eq!(out.commit.as_deref(), Some("d9a7776"));
        assert_eq!(out.files, vec!["src/main.rs", "src/lib.rs"]);
        assert_eq!(out.tests.as_deref(), Some("12 passed"));
        assert_eq!(out.duration_secs, 3);
    }

    #[test]
    fn parses_done() {
        assert!(matches!(parse("AUTODEV_STATUS: DONE\n").status, IterationStatus::Done));
    }

    #[test]
    fn parses_blocked() {
        assert!(matches!(parse("AUTODEV_STATUS: BLOCKED\n").status, IterationStatus::Blocked));
    }

    #[test]
    fn parses_milestone_complete_with_name() {
        let raw = "AUTODEV_STATUS: MILESTONE_COMPLETE\nSTATUS: MILESTONE_COMPLETE: persistence\n";
        match parse(raw).status {
            IterationStatus::MilestoneComplete { name } => assert_eq!(name, "persistence"),
            other => panic!("expected MilestoneComplete, got {:?}", other),
        }
    }

    #[test]
    fn parses_needs_human() {
        assert!(matches!(parse("AUTODEV_STATUS: NEEDS_HUMAN\n").status,
            IterationStatus::NeedsHuman));
    }

    #[test]
    fn nonzero_exit_rate_limit() {
        let out = parse_output("rate limit exceeded\n", 1, 0);
        assert!(matches!(out.status, IterationStatus::RateLimit));
    }

    #[test]
    fn nonzero_exit_generic_error() {
        let out = parse_output("some error", 1, 0);
        assert!(matches!(out.status, IterationStatus::Error { code: 1 }));
    }

    #[test]
    fn parses_next_and_result_fields() {
        let raw = "AUTODEV_STATUS: ITERATION_COMPLETE\n\
                   AUTODEV_NEXT: implement save_todos\n\
                   AUTODEV_RESULT: added 3 functions\n";
        let out = parse(raw);
        assert_eq!(out.next.as_deref(), Some("implement save_todos"));
        assert_eq!(out.result.as_deref(), Some("added 3 functions"));
    }

    #[test]
    fn milestone_complete_without_name_line_uses_empty_string() {
        let raw = "AUTODEV_STATUS: MILESTONE_COMPLETE\n";
        match parse(raw).status {
            IterationStatus::MilestoneComplete { name } => assert_eq!(name, ""),
            other => panic!("expected MilestoneComplete, got {:?}", other),
        }
    }

    #[test]
    fn nonzero_exit_rate_limit_via_quota() {
        assert!(matches!(
            parse_output("quota exceeded", 1, 0).status,
            IterationStatus::RateLimit
        ));
    }

    #[test]
    fn nonzero_exit_rate_limit_via_429() {
        assert!(matches!(
            parse_output("HTTP 429 Too Many Requests", 1, 0).status,
            IterationStatus::RateLimit
        ));
    }

    #[test]
    fn zero_exit_unknown_status_is_error_code_zero() {
        let out = parse_output("some unrecognised output", 0, 0);
        assert!(matches!(out.status, IterationStatus::Error { code: 0 }));
    }

    #[test]
    fn usage_alone_does_not_trigger_rate_limit() {
        // "usage" appears in ordinary token-count lines; only rate+limit combos should trigger
        let out = parse_output("Token usage: 1000 input tokens\n", 1, 0);
        assert!(
            matches!(out.status, IterationStatus::Error { .. }),
            "\"usage\" alone must not trigger RateLimit; got {:?}", out.status
        );
    }

    #[test]
    fn missing_claude_binary_returns_clear_error() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(dir.path().join(".autodev")).unwrap();
        let result = {
            let saved = std::env::var("PATH").unwrap_or_default();
            std::env::set_var("PATH", "");
            let r = run_iteration(dir.path());
            std::env::set_var("PATH", &saved);
            r
        };
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("'claude'") && msg.contains("not found"),
            "unexpected error: {}", msg);
    }
}
