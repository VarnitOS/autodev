use std::io::IsTerminal;
use std::path::Path;
use anyhow::Context;
use chrono::Local;

use crate::config::load_config;
use crate::cost::{CostAccumulator, estimate_tokens, format_cost, get_pricing};
use crate::runner::iteration::{run_iteration, IterationStatus};
use crate::runner::milestone::parse_tasks;
use crate::tui::app::{App, IterationEntry, IterationEntryStatus, MilestoneSummary};

pub struct RunArgs {
    pub max_iterations: Option<u32>,
    pub until_milestone: bool,
    pub parallel: bool,
    pub dry_run: bool,
    pub cost_model: Option<String>,
}

fn milestone_notification_slug(name: &str) -> String {
    crate::runner::milestone::make_slug(name)
}

fn reset_consecutive_counts(blocked: &mut u32, errors: &mut u32) {
    *blocked = 0;
    *errors = 0;
}

pub async fn cmd_run(args: RunArgs, repo_path: &Path) -> anyhow::Result<()> {
    let config = load_config(repo_path).context("loading config")?;

    if args.parallel || config.run.parallel {
        return crate::runner::parallel::run_parallel(repo_path, &args, &config).await;
    }

    let tasks_path = repo_path.join(".autodev/TASKS.md");
    let milestones = parse_tasks(&tasks_path).context("parsing TASKS.md")?;
    let model_name = args.cost_model.as_deref()
        .unwrap_or(&config.run.cost_model)
        .to_string();
    let pricing = get_pricing(&model_name);
    let project_name = repo_path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("project")
        .to_string();

    if args.dry_run {
        println!("autodev dry run — {}", project_name);
        let mut total_tasks = 0usize;
        let mut total_cost = 0f64;
        for m in &milestones {
            let remaining = m.total_count() - m.done_count();
            let est_cost = (remaining as f64) * 500.0 * pricing.input_per_mtok / 1_000_000.0;
            println!("  Milestone {}: {}    {} tasks remaining  {}",
                m.number, m.name, remaining, format_cost(est_cost));
            total_tasks += remaining;
            total_cost += est_cost;
        }
        println!("  {}", "─".repeat(50));
        println!("  Total: {} tasks  ~{} iterations  {}",
            total_tasks, total_tasks, format_cost(total_cost));
        println!("  Run without --dry-run to execute.");
        return Ok(());
    }

    let max_iterations = args.max_iterations.unwrap_or(config.run.max_iterations);
    let is_tui = std::io::stdout().is_terminal()
        && std::env::var("CI").as_deref() != Ok("true");

    let mut app = App::new(project_name, CostAccumulator::new(get_pricing(&model_name)));
    let ms_summaries: Vec<MilestoneSummary> = milestones.iter().map(|m| MilestoneSummary {
        name: m.name.clone(),
        done: m.done_count(),
        total: m.total_count(),
    }).collect();
    app.set_milestones(ms_summaries);

    let mut iter: u32 = 0;
    let mut consecutive_blocked: u32 = 0;
    let mut consecutive_errors: u32 = 0;
    let mut done_count: u32 = 0;

    if is_tui {
        let repo_path_buf = repo_path.to_path_buf();
        let until_milestone = args.until_milestone;
        let base_branch = config.github.base_branch.clone();
        crate::tui::run_tui(&mut app, move |app| {
            if iter >= max_iterations {
                return Ok(false);
            }
            iter += 1;
            let ts = Local::now().format("%H:%M:%S").to_string();
            let out = run_iteration(&repo_path_buf)?;
            app.cost.add(estimate_tokens(&out.raw_output), 0);

            let (entry_status, should_break) = match &out.status {
                IterationStatus::Done => (IterationEntryStatus::Done, true),
                IterationStatus::Complete => {
                    consecutive_blocked = 0;
                    consecutive_errors = 0;
                    (IterationEntryStatus::Done, false)
                }
                IterationStatus::Blocked => {
                    consecutive_blocked += 1;
                    (IterationEntryStatus::Blocked, consecutive_blocked >= 2)
                }
                IterationStatus::MilestoneComplete { ref name } => {
                    reset_consecutive_counts(&mut consecutive_blocked, &mut consecutive_errors);
                    let slug = milestone_notification_slug(name);
                    app.pending_notifications.push((slug, name.clone()));
                    (IterationEntryStatus::Done, until_milestone)
                }
                IterationStatus::NeedsHuman => (IterationEntryStatus::Blocked, true),
                IterationStatus::RateLimit => (IterationEntryStatus::Blocked, true),
                IterationStatus::Error { .. } => {
                    consecutive_errors += 1;
                    (IterationEntryStatus::Blocked, consecutive_errors >= 3)
                }
            };
            let _ = (ts, base_branch.as_str());
            app.push_iteration(IterationEntry {
                timestamp: Local::now().format("%H:%M:%S").to_string(),
                iter_num: iter,
                max_iter: max_iterations,
                task: out.task.clone().unwrap_or_default(),
                status: entry_status,
                duration_secs: Some(out.duration_secs),
                commit_hash: out.commit.clone(),
            });
            app.last_files = out.files.clone();
            Ok(!should_break)
        })?;

        done_count = app.iterations.iter()
            .filter(|e| matches!(e.status, IterationEntryStatus::Done))
            .count() as u32;
        for (slug, display) in std::mem::take(&mut app.pending_notifications) {
            let ctx = crate::notify::MilestoneContext {
                repo_path: repo_path.to_path_buf(),
                milestone_slug: slug,
                milestone_display: display,
                base_branch: config.github.base_branch.clone(),
            };
            let _ = crate::notify::notify_milestone(&ctx, &config).await;
        }
        let final_cost = app.cost.total_cost();
        crate::runner::ci::write_summary(repo_path, &crate::runner::ci::RunSummary {
            iterations: iter,
            tasks_complete: done_count,
            cost_estimate: format_cost(final_cost),
        })?;
    } else {
        // Plain text mode
        let mut cost = CostAccumulator::new(get_pricing(&model_name));
        loop {
            if iter >= max_iterations {
                println!("Max iterations ({}) reached.", max_iterations);
                break;
            }
            iter += 1;

            let ts = Local::now().format("%H:%M:%S").to_string();
            println!("[{}] iter {}/{} ──────────────────────────────", ts, iter, max_iterations);

            let out = run_iteration(repo_path)?;
            cost.add(estimate_tokens(&out.raw_output), 0);

            if let Some(task) = &out.task {
                println!("  task:   {}", task);
            }
            if let Some(c) = &out.commit {
                println!("  commit: {}", c);
            }
            if !out.files.is_empty() {
                println!("  files:  {}", out.files.join(", "));
            }
            if let Some(t) = &out.tests {
                println!("  tests:  {}", t);
            }

            match out.status {
                IterationStatus::Done => {
                    done_count += 1;
                    println!("\nAll tasks complete! {} iterations, {} tasks, {}",
                        iter, done_count, format_cost(cost.total_cost()));
                    break;
                }
                IterationStatus::Complete => {
                    consecutive_blocked = 0;
                    consecutive_errors = 0;
                    done_count += 1;
                }
                IterationStatus::Blocked => {
                    consecutive_blocked += 1;
                    if consecutive_blocked >= 2 {
                        eprintln!("Blocked twice in a row. Check .autodev/QUESTIONS.md");
                        break;
                    }
                }
                IterationStatus::MilestoneComplete { name } => {
                    println!("\n✓ Milestone complete: {}", name);
                    reset_consecutive_counts(&mut consecutive_blocked, &mut consecutive_errors);
                    done_count += 1;

                    let ctx = crate::notify::MilestoneContext {
                        repo_path: repo_path.to_path_buf(),
                        milestone_slug: milestone_notification_slug(&name),
                        milestone_display: name.clone(),
                        base_branch: config.github.base_branch.clone(),
                    };
                    let _ = crate::notify::notify_milestone(&ctx, &config).await;

                    if args.until_milestone {
                        println!("Stopping after milestone. {} iterations, {}",
                            iter, format_cost(cost.total_cost()));
                        break;
                    }
                }
                IterationStatus::NeedsHuman => {
                    eprintln!("Human input required. Check .autodev/QUESTIONS.md");
                    break;
                }
                IterationStatus::RateLimit => {
                    eprintln!("Rate limit hit. Resume with: autodev run");
                    break;
                }
                IterationStatus::Error { code } => {
                    consecutive_errors += 1;
                    eprintln!("Claude exited with code {}.", code);
                    if consecutive_errors >= 3 {
                        eprintln!("3 consecutive errors. Stopping.");
                        break;
                    }
                }
            }
        }

        crate::runner::ci::write_summary(repo_path, &crate::runner::ci::RunSummary {
            iterations: iter,
            tasks_complete: done_count,
            cost_estimate: format_cost(cost.total_cost()),
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestone_notification_slug_strips_non_alphanumeric() {
        // milestone_notification_slug must use make_slug so "setup: auth" -> "setup-auth",
        // not "setup:-auth" which git would reject as a branch name
        assert_eq!(milestone_notification_slug("setup: auth"), "setup-auth");
    }

    #[test]
    fn milestone_notification_slug_handles_specials() {
        assert_eq!(milestone_notification_slug("Phase 1: Init & Setup!"), "phase-1-init--setup");
    }

    #[test]
    fn reset_consecutive_counts_clears_both_on_milestone_complete() {
        // Both counters must be cleared so stale error state from one milestone doesn't
        // trigger a premature abort in the next milestone
        let mut blocked = 2u32;
        let mut errors = 2u32;
        reset_consecutive_counts(&mut blocked, &mut errors);
        assert_eq!(blocked, 0);
        assert_eq!(errors, 0);
    }
}
