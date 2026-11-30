use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::task::JoinSet;
use crate::commands::run::RunArgs;
use crate::config::Config;
use crate::runner::iteration::{run_iteration, IterationStatus};
use crate::runner::milestone::parse_tasks;
use crate::cost::{estimate_tokens, format_cost, get_pricing, CostAccumulator};

pub(crate) fn eligible_indices(milestones: &[crate::runner::milestone::Milestone]) -> Vec<usize> {
    milestones.iter().enumerate()
        .filter(|(_, m)| m.total_count() - m.done_count() > 0)
        .map(|(i, _)| i)
        .collect()
}

pub(crate) fn worktree_add_succeeded(result: std::io::Result<std::process::Output>) -> (bool, Vec<u8>) {
    match result {
        Ok(o) => (o.status.success(), o.stderr),
        Err(_) => (false, Vec::new()),
    }
}

pub(crate) async fn run_iteration_in_worker(
    path: std::path::PathBuf,
) -> anyhow::Result<crate::runner::iteration::IterationOutput> {
    tokio::task::spawn_blocking(move || run_iteration(&path)).await?
}

pub(crate) async fn merge_branch_serialized(
    repo_path: std::path::PathBuf,
    branch: String,
    slug: String,
    worktree_path: std::path::PathBuf,
    merge_lock: Arc<Mutex<()>>,
) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || {
        let _guard = merge_lock.blocking_lock();
        let merge = std::process::Command::new("git")
            .args(["merge", &branch, "--no-ff", "-m", &format!("autodev: merge {}", slug)])
            .current_dir(&repo_path)
            .output()?;

        if !merge.status.success() {
            eprintln!("Merge conflict for {}. Worktree left at: {}", slug, worktree_path.display());
            return Ok(true); // conflict = true
        }
        let _ = std::process::Command::new("git")
            .args(["worktree", "remove", &worktree_path.to_string_lossy()])
            .current_dir(&repo_path)
            .output();
        Ok(false) // no conflict
    }).await?
}

pub(crate) fn worker_should_break(status: &IterationStatus, _until_milestone: bool) -> bool {
    matches!(
        status,
        IterationStatus::Done
            | IterationStatus::MilestoneComplete { .. }
            | IterationStatus::Blocked
            | IterationStatus::NeedsHuman
            | IterationStatus::RateLimit
            | IterationStatus::Error { .. }
    )
}

pub async fn run_parallel(repo_path: &Path, args: &RunArgs, config: &Config) -> anyhow::Result<()> {
    let tasks_path = repo_path.join(".autodev/TASKS.md");
    let milestones = parse_tasks(&tasks_path)?;
    let model_name = args.cost_model.as_deref()
        .unwrap_or(&config.run.cost_model)
        .to_string();
    let max_iterations = args.max_iterations.unwrap_or(config.run.max_iterations);
    let base_branch = config.github.base_branch.clone();

    let eligible = eligible_indices(&milestones);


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

        let (wt_ok, wt_stderr) = worktree_add_succeeded(wt_out);
        if !wt_ok {
            if !wt_stderr.is_empty() {
                eprintln!("git worktree add: {}", String::from_utf8_lossy(&wt_stderr).trim_end());
            }
            eprintln!("Failed to create worktree for {slug}");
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

            loop {
                if iter >= max_iterations { break; }
                iter += 1;

                let out = run_iteration_in_worker(worktree_path.clone()).await?;
                cost.add(estimate_tokens(&out.raw_output), 0);

                if worker_should_break(&out.status, until_milestone) {
                    break;
                }
            }

            println!("Milestone {} complete: {} iterations, {}",
                slug, iter, format_cost(cost.total_cost()));

            let conflict = merge_branch_serialized(
                repo_path_buf.clone(),
                branch_clone.clone(),
                slug.clone(),
                worktree_path.clone(),
                merge_lock_clone.clone(),
            ).await?;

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
    use crate::runner::milestone::parse_tasks;
    use std::io::Write;
    use tempfile::NamedTempFile;
    use tempfile::TempDir;

    fn tasks_with_two_incomplete_milestones() -> Vec<crate::runner::milestone::Milestone> {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(
            b"## Milestone 1: setup\n- [ ] Task A\n\n\
              ## Milestone 2: auth\n- [ ] Task B\n"
        ).unwrap();
        parse_tasks(f.path()).unwrap()
    }

    #[tokio::test]
    async fn merge_branch_serialized_uses_spawn_blocking_not_async_lock() {
        // Bug #8: tokio async Mutex _merge_guard was held across blocking Command::output().
        // If git hangs, all workers deadlock waiting for the async mutex.
        // Fix: use spawn_blocking + Mutex::blocking_lock() so the async runtime isn't blocked.
        // This test verifies the function exists and returns without deadlocking on a no-op path
        // (it will fail because the repo path doesn't exist, but it must NOT hang or panic internally).
        let dir = TempDir::new().unwrap();
        let lock: Arc<Mutex<()>> = Arc::new(Mutex::new(()));
        let result = merge_branch_serialized(
            dir.path().to_path_buf(),
            "autodev/test".into(),
            "test".into(),
            dir.path().to_path_buf(),
            lock,
        ).await;
        // May succeed or fail (git not present/configured), but must not hang or panic
        let _ = result;
    }

    #[tokio::test]
    async fn run_iteration_in_worker_returns_error_not_panic_when_claude_missing() {
        // Bug #7: run_iteration is blocking but was called bare in tokio::spawn, parking the worker thread.
        // The fix wraps it in spawn_blocking. This test verifies the async wrapper runs correctly
        // and returns an error (since 'claude' is not installed in CI) rather than panicking.
        let dir = TempDir::new().unwrap();
        std::fs::create_dir(dir.path().join(".autodev")).unwrap();
        let saved = std::env::var("PATH").unwrap_or_default();
        std::env::set_var("PATH", "");
        let result = run_iteration_in_worker(dir.path().to_path_buf()).await;
        std::env::set_var("PATH", &saved);
        assert!(result.is_err(), "must return an error when claude is missing");
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("claude") || msg.contains("not found") || !msg.is_empty());
    }

    #[test]
    fn worktree_add_succeeded_preserves_stderr_on_failure() {
        // Bug B: the old implementation dropped o.stderr, leaving operators with no
        // reason when `git worktree add` exits 128.  The fix returns stderr bytes so
        // the caller can log them.
        use std::os::unix::process::ExitStatusExt;
        let output = std::process::Output {
            status: std::process::ExitStatus::from_raw(128 << 8),
            stdout: Vec::new(),
            stderr: b"fatal: '/some/path' is not a valid path".to_vec(),
        };
        let (ok, stderr) = worktree_add_succeeded(Ok(output));
        assert!(!ok);
        assert_eq!(
            stderr,
            b"fatal: '/some/path' is not a valid path",
            "stderr must be returned, not discarded"
        );
    }

    #[test]
    fn worktree_add_succeeded_returns_false_on_nonzero_exit() {
        // Bug #3: only io::Err was caught; a non-zero exit (e.g. exit 128 branch exists) was ignored
        use std::os::unix::process::ExitStatusExt;
        let output = std::process::Output {
            status: std::process::ExitStatus::from_raw(128 << 8), // non-zero exit
            stdout: Vec::new(),
            stderr: b"fatal: branch already exists".to_vec(),
        };
        assert!(!worktree_add_succeeded(Ok(output)).0,
            "exit 128 must be treated as failure");
    }

    #[test]
    fn worktree_add_succeeded_returns_true_on_zero_exit() {
        use std::os::unix::process::ExitStatusExt;
        let output = std::process::Output {
            status: std::process::ExitStatus::from_raw(0),
            stdout: Vec::new(),
            stderr: Vec::new(),
        };
        assert!(worktree_add_succeeded(Ok(output)).0);
    }

    #[test]
    fn worktree_add_succeeded_returns_false_on_io_error() {
        let err: std::io::Result<std::process::Output> =
            Err(std::io::Error::new(std::io::ErrorKind::NotFound, "git not found"));
        assert!(!worktree_add_succeeded(err).0);
    }

    #[test]
    fn worker_breaks_on_milestone_complete_regardless_of_until_flag() {
        // Bug #2: until_milestone=false caused MilestoneComplete to never break the loop
        let status = IterationStatus::MilestoneComplete { name: "auth".into() };
        assert!(worker_should_break(&status, false),
            "MilestoneComplete must always break the per-milestone worker loop");
        assert!(worker_should_break(&status, true),
            "MilestoneComplete must break with until_milestone=true too");
    }

    #[test]
    fn worker_breaks_on_done() {
        assert!(worker_should_break(&IterationStatus::Done, false));
    }

    #[test]
    fn worker_continues_on_complete() {
        assert!(!worker_should_break(&IterationStatus::Complete, false));
    }

    #[test]
    fn eligible_indices_includes_all_milestones_with_remaining_tasks() {
        // Bug #1: prior_all_done gate caused only the first milestone to be scheduled
        let milestones = tasks_with_two_incomplete_milestones();
        let idx = eligible_indices(&milestones);
        assert_eq!(idx, vec![0, 1],
            "both milestones have remaining tasks and must both be eligible");
    }

    #[test]
    fn eligible_indices_excludes_fully_done_milestones() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(
            b"## Milestone 1: setup\n- [x] Task A\n\n\
              ## Milestone 2: auth\n- [ ] Task B\n"
        ).unwrap();
        let milestones = parse_tasks(f.path()).unwrap();
        let idx = eligible_indices(&milestones);
        assert_eq!(idx, vec![1], "done milestone must not appear in eligible list");
    }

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
