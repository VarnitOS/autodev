use std::io::{self, BufRead, Write};
use std::path::Path;

pub fn cmd_setup_notifications(repo_path: &Path) -> anyhow::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    write!(out, "Notification provider (ntfy/none) [ntfy]: ")?;
    out.flush()?;
    let mut provider = String::new();
    stdin.lock().read_line(&mut provider)?;
    let provider = provider.trim().to_string();
    let provider = if provider.is_empty() { "ntfy".to_string() } else { provider };

    write!(out, "ntfy.sh topic (e.g. autodev-abc123): ")?;
    out.flush()?;
    let mut target = String::new();
    stdin.lock().read_line(&mut target)?;
    let target = target.trim().to_string();

    // Merge into existing config.toml or create new
    let config_path = repo_path.join(".autodev/config.toml");
    let existing = std::fs::read_to_string(&config_path).unwrap_or_default();

    let notify_toml = format!(
        "\n[notify]\nprovider = \"{}\"\ntarget = \"{}\"\n",
        provider, target
    );

    let new_content = if existing.contains("[notify]") {
        // Replace existing [notify] section
        let lines: Vec<&str> = existing.lines().collect();
        let mut result = String::new();
        let mut in_notify = false;
        for line in &lines {
            if line.trim() == "[notify]" {
                in_notify = true;
                continue;
            }
            if in_notify && line.starts_with('[') {
                in_notify = false;
            }
            if !in_notify {
                result.push_str(line);
                result.push('\n');
            }
        }
        result.push_str(&notify_toml);
        result
    } else {
        format!("{}{}", existing, notify_toml)
    };

    std::fs::write(&config_path, new_content)?;
    writeln!(out, "Notifications configured: {} → {}", provider, target)?;
    Ok(())
}
