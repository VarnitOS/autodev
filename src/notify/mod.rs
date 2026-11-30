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

    if notify_config.provider == "ntfy" {
        let body = {
            let base = format!("{}{}", task_summary,
                pr_url.as_deref().map(|u| format!(" · PR: {}", u)).unwrap_or_default());
            truncate_body(&base)
        };
        ntfy::send_ntfy(
            &notify_config.target,
            &format!("autodev · {} ✅", ctx.milestone_display),
            &body,
        ).await?;
    }

    Ok(pr_url)
}

fn truncate_body(s: &str) -> String {
    if s.len() <= 200 {
        return s.to_string();
    }
    let end = s.char_indices()
        .take_while(|(i, c)| i + c.len_utf8() <= 200)
        .last()
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    s[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_body_does_not_panic_on_emoji_at_boundary() {
        // Each '🎉' is 4 bytes; 50 of them = 200 bytes exactly, 51 = 204 bytes.
        // Slicing at byte 200 on a 204-byte string would land mid-char and panic.
        let s: String = "🎉".repeat(51); // 204 bytes
        let result = truncate_body(&s);
        assert!(result.len() <= 200, "truncated body exceeds 200 bytes");
        // Must be valid UTF-8 (from_utf8 would panic if not)
        assert!(std::str::from_utf8(result.as_bytes()).is_ok());
    }

    #[test]
    fn truncate_body_leaves_short_strings_unchanged() {
        let s = "hello";
        assert_eq!(truncate_body(s), s);
    }

    #[test]
    fn truncate_body_does_not_exceed_200_bytes_when_multibyte_char_straddles_boundary() {
        // 197 ASCII bytes + 4-byte emoji starting at byte 197; total > 200.
        // The buggy condition `*i < 200` passes the emoji (start 197 < 200) and
        // sets end = 201, violating the ≤ 200 byte contract.
        let s = "a".repeat(197) + "🎉extra";
        let result = truncate_body(&s);
        assert!(
            result.len() <= 200,
            "result was {} bytes, expected ≤ 200",
            result.len()
        );
        assert!(std::str::from_utf8(result.as_bytes()).is_ok());
    }
}
