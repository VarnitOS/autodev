use std::path::Path;

pub fn cmd_init(repo_path: &Path, ci: bool) -> anyhow::Result<()> {
    std::fs::create_dir_all(repo_path.join(".autodev/logs"))?;
    std::fs::create_dir_all(repo_path.join(".claude/commands"))?;

    let scaffold: &[(&str, &str)] = &[
        (".autodev/SPEC.md", "# Project Specification\n\n(pending)\n"),
        (".autodev/TASKS.md", "# Tasks\n\n<!-- Add milestones here -->\n"),
        (".autodev/PROGRESS.md", "# Progress\n\n## History\n"),
        (".autodev/DECISIONS.md", "# Decisions\n"),
        ("CLAUDE.md", CLAUDE_MD_TEMPLATE),
        (".claude/commands/next-task.md", NEXT_TASK_MD),
        (".claude/settings.json", CLAUDE_SETTINGS_JSON),
    ];

    for (rel, content) in scaffold {
        let path = repo_path.join(rel);
        if !path.exists() {
            std::fs::write(&path, content)?;
        }
    }

    // Append to .gitignore
    let gitignore = repo_path.join(".gitignore");
    let existing = std::fs::read_to_string(&gitignore).unwrap_or_default();
    let mut additions = String::new();
    if !existing.contains(".autodev/logs/") {
        additions.push_str(".autodev/logs/\n");
    }
    if !existing.contains(".autodev/notify.env") {
        additions.push_str(".autodev/notify.env\n");
    }
    if !additions.is_empty() {
        let mut content = existing;
        if !content.ends_with('\n') && !content.is_empty() {
            content.push('\n');
        }
        content.push_str(&additions);
        std::fs::write(&gitignore, content)?;
    }

    // Pre-commit hook
    let hook_path = repo_path.join(".git/hooks/pre-commit");
    if !hook_path.exists() {
        if let Some(hooks_dir) = hook_path.parent() {
            if hooks_dir.exists() {
                std::fs::write(&hook_path, PRE_COMMIT_HOOK)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&hook_path,
                        std::fs::Permissions::from_mode(0o755))?;
                }
            }
        }
    }

    if ci {
        let wf_dir = repo_path.join(".github/workflows");
        std::fs::create_dir_all(&wf_dir)?;
        let wf_path = wf_dir.join("autodev.yml");
        if !wf_path.exists() {
            std::fs::write(wf_path, GITHUB_WORKFLOW_YML)?;
        }
    }

    println!("autodev initialized in {}", repo_path.display());
    Ok(())
}

const CLAUDE_MD_TEMPLATE: &str = r#"# Project

## autodev Configuration
CHECK_COMMAND: cargo test --all

## Context
<!-- Add project context here -->
"#;

const NEXT_TASK_MD: &str = r#"# Next Task

Read .autodev/SPEC.md and .autodev/TASKS.md, then:
1. Find the first incomplete task (- [ ]) in the current milestone
2. Implement it following the acceptance criteria
3. Run the CHECK_COMMAND from CLAUDE.md
4. Output: AUTODEV_STATUS: ITERATION_COMPLETE, AUTODEV_TASK: <description>, AUTODEV_COMMIT: <hash>
"#;

const CLAUDE_SETTINGS_JSON: &str = r#"{
  "permissions": {
    "allow": ["Bash(*)", "Read(*)", "Edit(*)", "Write(*)"]
  }
}
"#;

const PRE_COMMIT_HOOK: &str = r#"#!/bin/sh
# autodev pre-commit: run CHECK_COMMAND if defined in CLAUDE.md
if [ -f CLAUDE.md ]; then
  CHECK=$(grep '^CHECK_COMMAND:' CLAUDE.md | head -1 | sed 's/CHECK_COMMAND: //')
  if [ -n "$CHECK" ]; then
    echo "Running check: $CHECK"
    eval "$CHECK" || exit 1
  fi
fi
"#;

const GITHUB_WORKFLOW_YML: &str = r#"name: autodev
on:
  workflow_dispatch:
  schedule:
    - cron: '0 2 * * *'
jobs:
  autodev:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Run autodev
        run: autodev run --max-iterations 20
        env:
          ANTHROPIC_API_KEY: ${{ secrets.ANTHROPIC_API_KEY }}
"#;
