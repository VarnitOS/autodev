use std::path::Path;

#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub run: RunConfig,
    pub notify: Option<NotifyConfig>,
    pub github: GithubConfig,
}

#[derive(serde::Deserialize)]
#[serde(default)]
pub struct RunConfig {
    pub max_iterations: u32,
    pub parallel: bool,
    pub cost_model: String,
}

impl Default for RunConfig {
    fn default() -> Self {
        RunConfig { max_iterations: 50, parallel: false, cost_model: "sonnet-4.6".into() }
    }
}

#[derive(serde::Deserialize, Clone)]
pub struct NotifyConfig {
    pub provider: String,
    pub target: String,
}

#[derive(serde::Deserialize)]
#[serde(default)]
pub struct GithubConfig {
    pub base_branch: String,
}

impl Default for GithubConfig {
    fn default() -> Self {
        GithubConfig { base_branch: "main".into() }
    }
}

pub fn load_config(repo_path: &Path) -> anyhow::Result<Config> {
    let config_path = repo_path.join(".autodev/config.toml");
    let mut config: Config = match std::fs::read_to_string(&config_path) {
        Ok(text) => toml::from_str(&text)
            .map_err(|e| anyhow::anyhow!("Failed to parse config.toml: {}", e))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => return Err(e.into()),
    };

    if config.notify.is_none() {
        let env_path = repo_path.join(".autodev/notify.env");
        if let Ok(text) = std::fs::read_to_string(&env_path) {
            let mut provider: Option<String> = None;
            let mut target: Option<String> = None;
            for line in text.lines() {
                if let Some(v) = line.strip_prefix("AUTODEV_NOTIFY=") {
                    provider = Some(v.to_string());
                } else if let Some(v) = line.strip_prefix("AUTODEV_NOTIFY_TARGET=") {
                    target = Some(v.to_string());
                }
            }
            if let (Some(p), Some(t)) = (provider, target) {
                config.notify = Some(NotifyConfig { provider: p, target: t });
            }
        }
    }

    if let Ok(p) = std::env::var("AUTODEV_NOTIFY") {
        let t = std::env::var("AUTODEV_NOTIFY_TARGET").unwrap_or_default();
        if !t.is_empty() {
            config.notify = Some(NotifyConfig { provider: p, target: t });
        }
    }

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn defaults_when_no_config_file() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(".autodev")).unwrap();
        let config = load_config(dir.path()).unwrap();
        assert_eq!(config.run.max_iterations, 50);
        assert_eq!(config.run.parallel, false);
        assert_eq!(config.run.cost_model, "sonnet-4.6");
        assert_eq!(config.github.base_branch, "main");
        assert!(config.notify.is_none());
    }

    #[test]
    fn parses_config_toml() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(".autodev")).unwrap();
        fs::write(dir.path().join(".autodev/config.toml"), r#"
[run]
max_iterations = 20
parallel = true
cost_model = "opus-4"

[notify]
provider = "ntfy"
target = "my-topic"

[github]
base_branch = "develop"
"#).unwrap();
        let config = load_config(dir.path()).unwrap();
        assert_eq!(config.run.max_iterations, 20);
        assert_eq!(config.run.parallel, true);
        assert_eq!(config.run.cost_model, "opus-4");
        let notify = config.notify.unwrap();
        assert_eq!(notify.provider, "ntfy");
        assert_eq!(notify.target, "my-topic");
        assert_eq!(config.github.base_branch, "develop");
    }

    #[test]
    fn empty_notify_target_env_var_is_not_stored() {
        // AUTODEV_NOTIFY_TARGET="" should not create a NotifyConfig — ntfy would POST to bare https://ntfy.sh/
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(".autodev")).unwrap();
        // Serialize env-var mutation to avoid interference with parallel tests
        static ENV_MU: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_MU.lock().unwrap();
        std::env::set_var("AUTODEV_NOTIFY", "ntfy");
        std::env::set_var("AUTODEV_NOTIFY_TARGET", "");
        let config = load_config(dir.path()).unwrap();
        std::env::remove_var("AUTODEV_NOTIFY");
        std::env::remove_var("AUTODEV_NOTIFY_TARGET");
        assert!(config.notify.is_none(), "empty target must not produce a NotifyConfig");
    }

    #[test]
    fn notify_env_fallback() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join(".autodev")).unwrap();
        fs::write(dir.path().join(".autodev/notify.env"),
            "AUTODEV_NOTIFY=ntfy\nAUTODEV_NOTIFY_TARGET=test-topic\n").unwrap();
        let config = load_config(dir.path()).unwrap();
        let notify = config.notify.unwrap();
        assert_eq!(notify.provider, "ntfy");
        assert_eq!(notify.target, "test-topic");
    }
}
