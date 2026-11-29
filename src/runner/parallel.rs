use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::task::JoinSet;
use crate::commands::run::RunArgs;
use crate::config::Config;
use crate::runner::iteration::{run_iteration, IterationStatus};
use crate::runner::milestone::parse_tasks;
use crate::cost::{estimate_tokens, format_cost, get_pricing, CostAccumulator};

pub async fn run_parallel(repo_path: &Path, args: &RunArgs, config: &Config) -> anyhow::Result<()> {
    let tasks_path = repo_path.join(".autodev/TASKS.md");
    let milestones = parse_tasks(&tasks_path)?;
    let model_name = args.cost_model.as_deref()
        .unwrap_or(&config.run.cost_model)
        .to_string();
    let max_iterations = args.max_iterations.unwrap_or(config.run.max_iterations);
    let base_branch = config.github.base_branch.clone();

    // Find eligible milestones: all prior milestones done/blocked, this one has remaining tasks
    let mut eligible: Vec<usize> = Vec::new();
    let mut prior_all_done = true;
    for (i, m) in milestones.iter().enumerate() {
        if prior_all_done && m.total_count() - m.done_count() > 0 {
            eligible.push(i);
        }
        if m.done_count() < m.total_count() {
            prior_all_done = false;
        }
    }

    if eligible.is_empty() {
        println!("No eligible milestones for parallel run.");
        return Ok(());
    }

    let work_base = repo_path.join(".autodev-work");
    std::fs::create_dir_all(&work_base)?;

    let merge_lock: Arc<Mutex<()>> = Arc::new(Mutex::new(()));
    let mut set: JoinSet<anyhow::Result<(String, bool)>> = JoinSet::new();

    for idx in &eligible {
        let m = &milestones[*idx];
        let slug = m.slug.clone();
        let branch = format!("autodev/{}", slug);
        let worktree_path = work_base.join(&slug);
        let repo_path_buf = repo_path.to_path_buf();
        let branch_clone = branch.clone();
        let base_branch_clone = base_branch.clone();
        let model_clone = model_name.clone();
        let until_milestone = args.until_milestone;

        // Create git worktree
        let wt_out = std::process::Command::new("git")
            .args(["worktree", "add", &worktree_path.to_string_lossy(),
                "-b", &branch_clone, &base_branch_clone])
            .current_dir(&repo_path_buf)
            .output();

        if let Err(e) = wt_out {
            eprintln!("Failed to create worktree for {}: {}", slug, e);
            continue;
        }

        // Copy .autodev/ state
        let src_autodev = repo_path_buf.join(".autodev");
        let dst_autodev = worktree_path.join(".autodev");
        if src_autodev.exists() && !dst_autodev.exists() {
            if let Err(e) = copy_dir_recursive(&src_autodev, &dst_autodev) {
                eprintln!("Failed to copy .autodev/ for {}: {}", slug, e);
                continue;
            }
        }

        let merge_lock_clone = merge_lock.clone();
        set.spawn(async move {
            let mut cost = CostAccumulator::new(get_pricing(&model_clone));
            let mut iter = 0u32;
            let mut conflict = false;

            loop {
                if iter >= max_iterations { break; }
                iter += 1;

                let out = run_iteration(&worktree_path)?;
                cost.add(estimate_tokens(&out.raw_output), 0);

                match out.status {
                    IterationStatus::Done | IterationStatus::MilestoneComplete { .. } => {
                        if until_milestone || matches!(out.status, IterationStatus::Done) {
                            break;
                        }
                    }
                    IterationStatus::Blocked | IterationStatus::NeedsHuman
                    | IterationStatus::RateLimit => break,
                    IterationStatus::Error { .. } => break,
                    IterationStatus::Complete => {}
                }
            }

            println!("Milestone {} complete: {} iterations, {}",
                slug, iter, format_cost(cost.total_cost()));

            // Merge back — serialize across all parallel workers to avoid index.lock conflicts
            let _merge_guard = merge_lock_clone.lock().await;
            let merge = std::process::Command::new("git")
                .args(["merge", &branch_clone, "--no-ff",
                    "-m", &format!("autodev: merge {}", slug)])
                .current_dir(&repo_path_buf)
                .output()?;

            if !merge.status.success() {
                eprintln!("Merge conflict for {}. Worktree left at: {}",
                    slug, worktree_path.display());
                conflict = true;
            } else {
                // Clean up worktree on success
                let _ = std::process::Command::new("git")
                    .args(["worktree", "remove", &worktree_path.to_string_lossy()])
                    .current_dir(&repo_path_buf)
                    .output();
            }

            Ok((worktree_path.to_string_lossy().to_string(), conflict))
        });
    }

    let mut conflict_paths: Vec<String> = Vec::new();
    while let Some(result) = set.join_next().await {
        match result {
            Ok(Ok((path, true))) => conflict_paths.push(path),
            Ok(Ok((_, false))) => {}
            Ok(Err(e)) => eprintln!("Worker error: {}", e),
            Err(e) => eprintln!("Task join error: {}", e),
        }
    }

    if !conflict_paths.is_empty() {
        for path in &conflict_paths {
            eprintln!("Conflict worktree: {}", path);
        }
        return Err(anyhow::anyhow!("Merge conflicts in {} worktrees", conflict_paths.len()));
    }

    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let dst_path = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else {
            std::fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn copy_dir_recursive_copies_nested_files() {
        let src = TempDir::new().unwrap();
        std::fs::create_dir(src.path().join("sub")).unwrap();
        std::fs::write(src.path().join("root.txt"), b"root").unwrap();
        std::fs::write(src.path().join("sub/nested.txt"), b"nested").unwrap();

        let dst = TempDir::new().unwrap();
        copy_dir_recursive(src.path(), dst.path()).unwrap();

        assert_eq!(std::fs::read(dst.path().join("root.txt")).unwrap(), b"root");
        assert_eq!(std::fs::read(dst.path().join("sub/nested.txt")).unwrap(), b"nested");
    }

    #[test]
    fn copy_dir_recursive_nonexistent_src_errors() {
        let dst = TempDir::new().unwrap();
        let err = copy_dir_recursive(std::path::Path::new("/nonexistent/src"), dst.path())
            .unwrap_err();
        assert!(!err.to_string().is_empty());
    }
}
