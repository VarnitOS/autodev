pub struct Config {
    pub run: RunConfig,
    pub notify: Option<NotifyConfig>,
    pub github: GithubConfig,
}
pub struct RunConfig { pub max_iterations: u32, pub parallel: bool, pub cost_model: String }
pub struct NotifyConfig { pub provider: String, pub target: String }
pub struct GithubConfig { pub base_branch: String }

pub fn load_config(_repo_path: &std::path::Path) -> anyhow::Result<Config> {
    todo!("Task 2")
}
