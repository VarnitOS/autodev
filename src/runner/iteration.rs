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
    todo!("Task 4: parse_output")
}

pub fn run_iteration(_repo_path: &std::path::Path) -> anyhow::Result<IterationOutput> {
    todo!("Task 4: run_iteration")
}
