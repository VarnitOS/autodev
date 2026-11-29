use crate::notify::MilestoneContext;

pub(crate) fn build_pr_body(
    milestone_display: &str,
    task_summary: &str,
    files: &str,
    commits: &str,
) -> String {
    let mut body = format!(
        "## autodev: {}\n\n\
        ### Task summary\n{}\n\n\
        ### Files changed\n```\n{}\n```\n\n\
        ### Commits\n```\n{}\n```\n",
        milestone_display, task_summary, files, commits
    );
    body.truncate(65536);
    body
}

pub async fn create_or_find_pr(ctx: &MilestoneContext) -> anyhow::Result<Option<String>> {
    // Check for git remote
    let remote = std::process::Command::new("git")
        .args(["remote", "get-url", "origin"])
        .current_dir(&ctx.repo_path)
        .output();

    let remote_url = match remote {
        Ok(out) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        _ => return Ok(None),
    };

    if std::env::var("AUTODEV_NOTIFY_DRY_RUN").as_deref() == Ok("1") {
        return Ok(None);
    }

    let token = std::env::var("GITHUB_TOKEN")
        .or_else(|_| std::env::var("GH_TOKEN"))
        .unwrap_or_default();

    if token.is_empty() {
        eprintln!("No GitHub token found (GITHUB_TOKEN or GH_TOKEN). Skipping PR creation.");
        return Ok(None);
    }

    // Extract owner/repo from remote URL
    let (owner, repo) = parse_github_remote(&remote_url)?;
    let branch = format!("autodev/{}", ctx.milestone_slug);

    let octocrab = octocrab::OctocrabBuilder::new()
        .personal_token(token)
        .build()?;

    // Check for existing PR
    let prs = octocrab.pulls(&owner, &repo)
        .list()
        .head(format!("{}:{}", owner, branch))
        .send()
        .await;

    if let Ok(page) = prs {
        if let Some(pr) = page.items.into_iter().next() {
            if let Some(url) = pr.html_url {
                return Ok(Some(url.to_string()));
            }
        }
    }

    // Push branch
    std::process::Command::new("git")
        .args(["push", "-u", "origin", &branch])
        .current_dir(&ctx.repo_path)
        .output()?;

    // Get PR body
    let files_out = std::process::Command::new("git")
        .args(["diff", "--name-only",
            &format!("{}...autodev/{}", ctx.base_branch, ctx.milestone_slug)])
        .current_dir(&ctx.repo_path)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let commits_out = std::process::Command::new("git")
        .args(["log", "--oneline",
            &format!("{}..autodev/{}", ctx.base_branch, ctx.milestone_slug)])
        .current_dir(&ctx.repo_path)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let body = build_pr_body(&ctx.milestone_display, "", &files_out, &commits_out);

    let pr = octocrab.pulls(&owner, &repo)
        .create(
            format!("autodev: {}", ctx.milestone_display),
            branch,
            ctx.base_branch.clone(),
        )
        .body(body)
        .send()
        .await?;

    Ok(pr.html_url.map(|u| u.to_string()))
}

fn parse_github_remote(url: &str) -> anyhow::Result<(String, String)> {
    // Handles: https://github.com/owner/repo.git and git@github.com:owner/repo.git
    let url = url.trim_end_matches(".git");
    if let Some(rest) = url.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = rest.splitn(2, '/').collect();
        if parts.len() == 2 {
            return Ok((parts[0].to_string(), parts[1].to_string()));
        }
    } else if let Some(rest) = url.strip_prefix("git@github.com:") {
        let parts: Vec<&str> = rest.splitn(2, '/').collect();
        if parts.len() == 2 {
            return Ok((parts[0].to_string(), parts[1].to_string()));
        }
    }
    Err(anyhow::anyhow!("Cannot parse GitHub remote URL: {}", url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pr_body_contains_expected_sections() {
        let body = build_pr_body("persistence", "3/4 tasks", "src/lib.rs", "d9a7776 fix thing");
        assert!(body.contains("persistence"));
        assert!(body.contains("3/4 tasks"));
        assert!(body.contains("src/lib.rs"));
        assert!(body.contains("d9a7776 fix thing"));
    }

    #[test]
    fn pr_body_capped_at_65536() {
        let big = "x".repeat(100_000);
        let body = build_pr_body(&big, "", "", "");
        assert!(body.len() <= 65536);
    }

    #[test]
    fn parse_github_remote_https_with_git_suffix() {
        let (owner, repo) = parse_github_remote("https://github.com/acme/myrepo.git").unwrap();
        assert_eq!(owner, "acme");
        assert_eq!(repo, "myrepo");
    }

    #[test]
    fn parse_github_remote_ssh_url() {
        let (owner, repo) = parse_github_remote("git@github.com:acme/myrepo.git").unwrap();
        assert_eq!(owner, "acme");
        assert_eq!(repo, "myrepo");
    }

    #[test]
    fn parse_github_remote_invalid_url_errors() {
        let err = parse_github_remote("https://gitlab.com/acme/myrepo").unwrap_err();
        assert!(err.to_string().contains("Cannot parse"), "{}", err);
    }
}
