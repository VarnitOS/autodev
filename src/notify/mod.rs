pub mod ntfy;
pub mod pr;

use std::path::PathBuf;
use crate::config::Config;
use crate::runner::milestone::parse_tasks;

pub struct MilestoneContext {
    pub repo_path: PathBuf,
    pub milestone_slug: String,
    pub milestone_display: String,
    pub base_branch: String,
}

pub async fn notify_milestone(ctx: &MilestoneContext, config: &Config) -> anyhow::Result<Option<String>> {
    let notify_config = match &config.notify {
        Some(n) => n.clone(),
        None => return Ok(None),
    };

    // Get task summary
    let tasks_path = ctx.repo_path.join(".autodev/TASKS.md");
    let task_summary = if tasks_path.exists() {
        if let Ok(milestones) = parse_tasks(&tasks_path) {
            if let Some(m) = milestones.iter().find(|m| m.slug == ctx.milestone_slug) {
                format!("{}/{} tasks", m.done_count(), m.total_count())
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    // Get files changed
    let branch = format!("autodev/{}", ctx.milestone_slug);
    let files_out = std::process::Command::new("git")
        .args(["diff", "--name-only",
            &format!("{}...{}", ctx.base_branch, branch)])
        .current_dir(&ctx.repo_path)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    // Get commits
    let commits_out = std::process::Command::new("git")
        .args(["log", "--oneline",
            &format!("{}..{}", ctx.base_branch, branch)])
        .current_dir(&ctx.repo_path)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let _ = (files_out.as_str(), commits_out.as_str());

    let pr_url = pr::create_or_find_pr(ctx).await.unwrap_or(None);

    match notify_config.provider.as_str() {
        "ntfy" => {
            let body = {
                let base = format!("{}{}", task_summary,
                    pr_url.as_deref().map(|u| format!(" · PR: {}", u)).unwrap_or_default());
                if base.len() > 200 { base[..200].to_string() } else { base }
            };
            ntfy::send_ntfy(
                &notify_config.target,
                &format!("autodev · {} ✅", ctx.milestone_display),
                &body,
            ).await?;
        }
        _ => {}
    }

    Ok(pr_url)
}
