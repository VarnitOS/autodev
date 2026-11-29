pub struct RunArgs {
    pub max_iterations: Option<u32>,
    pub until_milestone: bool,
    pub parallel: bool,
    pub dry_run: bool,
    pub cost_model: Option<String>,
}

pub async fn cmd_run(_args: RunArgs, _repo_path: &std::path::Path) -> anyhow::Result<()> {
    todo!("Task 7")
}
