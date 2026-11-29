use std::path::Path;
use crate::runner::milestone::parse_tasks;

pub fn cmd_status(repo_path: &Path) -> anyhow::Result<()> {
    println!("autodev status — {}", repo_path.display());

    let tasks_path = repo_path.join(".autodev/TASKS.md");
    if !tasks_path.exists() {
        println!("No TASKS.md found. Run 'autodev init' first.");
        return Ok(());
    }

    let milestones = parse_tasks(&tasks_path)?;

    // Find current milestone (first with remaining tasks)
    let current = milestones.iter().find(|m| m.done_count() < m.total_count());

    if let Some(m) = current {
        println!("\nCurrent milestone: {} (Milestone {})", m.name, m.number);
        println!("{} / {} tasks complete", m.done_count(), m.total_count());
        for task in &m.tasks {
            let icon = if task.blocked { "✗" } else if task.done { "✓" } else { "○" };
            let desc = task.description
                .trim_start_matches("- [x] ")
                .trim_start_matches("- [ ] ")
                .split(" — ")
                .next()
                .unwrap_or(&task.description);
            println!("  {} {}", icon, desc);
        }
    } else {
        println!("\nAll milestones complete!");
    }

    // Print other milestones
    if milestones.len() > 1 {
        println!("\nAll milestones:");
        for m in &milestones {
            println!("  Milestone {}: {}  ({}/{} tasks)",
                m.number, m.name, m.done_count(), m.total_count());
        }
    }

    // Current git branch
    if let Ok(out) = std::process::Command::new("git")
        .args(["-C", &repo_path.to_string_lossy(), "branch", "--show-current"])
        .output()
    {
        let branch = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !branch.is_empty() {
            println!("\nBranch: {}", branch);
        }
    }

    // Last 5 progress entries
    let progress_path = repo_path.join(".autodev/PROGRESS.md");
    if progress_path.exists() {
        if let Ok(text) = std::fs::read_to_string(&progress_path) {
            let entries: Vec<&str> = text.lines()
                .filter(|l| l.starts_with("## ") && !l.contains("History"))
                .collect();
            let recent: Vec<&&str> = entries.iter().rev().take(5).collect();
            if !recent.is_empty() {
                println!("\nRecent progress:");
                for e in recent.iter().rev() {
                    println!("  {}", e);
                }
            }
        }
    }

    // Blocked tasks
    let blocked: Vec<_> = milestones.iter()
        .flat_map(|m| m.tasks.iter())
        .filter(|t| t.blocked)
        .collect();
    if !blocked.is_empty() {
        println!("\nBlocked:");
        for t in blocked {
            println!("  ✗ {}", t.description);
        }
    }

    // Questions pending
    if repo_path.join(".autodev/QUESTIONS.md").exists() {
        println!("\nQuestions pending: .autodev/QUESTIONS.md");
    }

    Ok(())
}
