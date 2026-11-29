pub mod ntfy;
pub mod pr;

use crate::config::Config;

pub struct MilestoneContext {
    pub repo_path: std::path::PathBuf,
    pub milestone_slug: String,
    pub milestone_display: String,
    pub base_branch: String,
}

pub async fn notify_milestone(_ctx: &MilestoneContext, _config: &Config) -> anyhow::Result<Option<String>> {
    Ok(None) // stub until Task 12
}
