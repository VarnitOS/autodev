pub struct RunSummary { pub iterations: u32, pub tasks_complete: u32, pub cost_estimate: String }

pub fn is_ci() -> bool {
    std::env::var("CI").as_deref() == Ok("true")
}

pub fn write_summary(_repo_path: &std::path::Path, _summary: &RunSummary) -> anyhow::Result<()> {
    Ok(()) // stub until Task 14
}
