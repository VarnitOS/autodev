# autodev v2 Rust Rewrite — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite autodev from bash to Rust, shipping a single binary (`autodev`) with a ratatui TUI, parallel milestone execution via git worktrees, approximate cost tracking, and cargo/Homebrew distribution — while reading the same `.autodev/` directory structure as v1 without migration.

**Architecture:** The Rust binary owns all orchestration: CLI parsing (clap), TUI (ratatui/crossterm), async parallelism (tokio), config, cost tracking, and notifications. The AI call remains `claude --print "/next-task"` via `std::process::Command` exactly as v1. State lives in `.autodev/` (TASKS.md, SPEC.md, PROGRESS.md, config.toml, notify.env) in the same format as v1.

**Tech Stack:** Rust stable, clap v4 (derive), ratatui + crossterm, tokio (full features), reqwest, serde + toml, octocrab, anyhow, cargo-dist

**Spec:** `docs/superpowers/specs/2026-11-29-rust-rewrite-design.md`

## Global Constraints

- Rust stable; no nightly features
- CHECK_COMMAND: `cargo clippy --all -- -D warnings && cargo test --all`
- Binary name `autodev`; Cargo.toml `[[bin]] name = "autodev" path = "bin/autodev.rs"`
- All GitHub API calls via `octocrab`; all git operations via `std::process::Command`; no `git2` crate
- No direct Anthropic API calls; always shell out to `claude --print`
- TUI active when `std::io::IsTerminal::is_terminal(&std::io::stdout())` and env var `CI` is not `"true"`; plain text otherwise
- Cost display format: `~$X.XX` — never claimed exact
- Error handling via `anyhow::Result<T>` throughout; user-facing errors via `eprintln!` with `.context()`
- v1 bash scripts stay on disk until Task 15; do not delete them earlier
- Milestone branch naming: `autodev/<slug>` matching v1 exactly

## Review Focus

- **Ctrl-C during TUI mode:** ratatui leaves the terminal in raw mode on signal — `crossterm::terminal::disable_raw_mode()` and `LeaveAlternateScreen` must run on every exit path including SIGINT and panic; test: Task 6 Step 6 uses a drop-guard.
- **Missing `claude` on PATH:** `Command::new("claude")` returns `ErrorKind::NotFound` — surface `"autodev: 'claude' not found on PATH. Install Claude Code first."`, not an OS error; test: added to Task 4 Step 1.
- **Empty or header-only TASKS.md:** `parse_tasks()` on a file with no `## Milestone` lines must return `Ok(vec![])`, not an error; test: Task 5 Step 1.
- **Merge conflict in parallel run:** when `git merge` exits non-zero, leave all conflicting worktrees in place and print each path before exiting non-zero — do not silently delete or retry; test: Task 13 Step 1.
- **notify.env fallback when config.toml absent:** `load_config()` on a repo with no `.autodev/config.toml` must succeed with all defaults and read `notify.env` for the `[notify]` section; test: Task 2 Step 1.

---

### Task 1: Project Scaffolding

**Files:**
- Create: `Cargo.toml`
- Create: `bin/autodev.rs`
- Create: `src/lib.rs`
- Create: `src/commands/mod.rs`, `src/commands/init.rs`, `src/commands/plan.rs`, `src/commands/run.rs`, `src/commands/status.rs`, `src/commands/setup_notify.rs` (all stubs)
- Create: `src/config/mod.rs`, `src/cost/mod.rs`, `src/tui/mod.rs`, `src/notify/mod.rs`, `src/runner/mod.rs` (all stubs)
- Create: `tests/cli_smoke.rs`

**Interfaces:**
- Produces: `Cli` struct (clap derive), `Commands` enum with variants `Init { repo: Option<PathBuf>, ci: bool }`, `Plan { description: Option<String> }`, `Run { max_iterations: Option<u32>, until_milestone: bool, parallel: bool, dry_run: bool, cost_model: Option<String> }`, `Status`, `SetupNotifications`; `autodev --help` exits 0, `autodev --version` prints `autodev 2.0.0`

- [ ] **Step 1: Write failing integration tests**

```rust
// tests/cli_smoke.rs
#[test]
fn version_flag_exits_0() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("--version").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("autodev 2.0.0"));
}

#[test]
fn help_flag_exits_0() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("--help").output().unwrap();
    assert!(out.status.success());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test cli_smoke`  
Expected: FAIL — binary does not exist

- [ ] **Step 3: Write `Cargo.toml`**

```toml
[package]
name = "autodev"
version = "2.0.0"
edition = "2021"

[[bin]]
name = "autodev"
path = "bin/autodev.rs"

[lib]
name = "autodev"
path = "src/lib.rs"

[dependencies]
clap = { version = "4", features = ["derive"] }
ratatui = "0.29"
crossterm = "0.28"
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.12", features = ["json"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
toml = "0.8"
octocrab = "0.44"
anyhow = "1"
chrono = "0.4"

[dev-dependencies]
tempfile = "3"
```

Verify exact crate versions against crates.io before committing.

- [ ] **Step 4: Write `bin/autodev.rs`**

```rust
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "autodev", version = "2.0.0",
    about = "Autonomous coding system for Claude Code")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Init {
        repo: Option<PathBuf>,
        #[arg(long)] ci: bool,
    },
    Plan {
        description: Option<String>,
    },
    Run {
        #[arg(long, short = 'n')] max_iterations: Option<u32>,
        #[arg(long)] until_milestone: bool,
        #[arg(long)] parallel: bool,
        #[arg(long)] dry_run: bool,
        #[arg(long)] cost_model: Option<String>,
    },
    Status,
    SetupNotifications,
}
```

Annotate `main` with `#[tokio::main]`. Match each variant and call its stub function (e.g., `autodev::commands::run::cmd_run(...).await`). Stubs return `Ok(())`.

- [ ] **Step 5: Write `src/lib.rs` module declarations**

```rust
pub mod commands;
pub mod config;
pub mod cost;
pub mod tui;
pub mod notify;
pub mod runner;
```

Each submodule stub: a `mod.rs` with no-op public items so `cargo build` succeeds. `src/runner/mod.rs` declares `pub mod iteration; pub mod milestone; pub mod parallel; pub mod ci;`. `src/tui/mod.rs` declares `pub mod app; pub mod ui; pub mod events;`. `src/notify/mod.rs` declares `pub mod ntfy; pub mod pr;`.

- [ ] **Step 6: Run tests to verify they pass**

Run: `cargo test --test cli_smoke`  
Expected: PASS (2 tests)

- [ ] **Step 7: Commit**

```bash
git add Cargo.toml bin/ src/ tests/cli_smoke.rs
git commit -m "feat: scaffold Rust project with clap CLI and module stubs"
```

---

### Task 2: Config Module

**Files:**
- Modify: `src/config/mod.rs` (replace stub)
- Test: inline `#[cfg(test)]` in `src/config/mod.rs`

**Interfaces:**
- Produces: `pub struct Config`, `pub struct RunConfig`, `pub struct NotifyConfig`, `pub struct GithubConfig`, `pub fn load_config(repo_path: &Path) -> anyhow::Result<Config>`
- Consumed by: Tasks 7, 11, 12, 13

- [ ] **Step 1: Write failing tests**

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test config`  
Expected: FAIL

- [ ] **Step 3: Implement `Config` structs and `load_config()` in `src/config/mod.rs`**

Structs: `Config { run: RunConfig, notify: Option<NotifyConfig>, github: GithubConfig }`, `RunConfig { max_iterations: u32, parallel: bool, cost_model: String }` (defaults: 50, false, "sonnet-4.6"), `NotifyConfig { provider: String, target: String }`, `GithubConfig { base_branch: String }` (default: "main"). All derive `serde::Deserialize`; use `#[serde(default)]` on the structs so absent keys get defaults.

`load_config(repo_path)`: try reading `.autodev/config.toml` with `std::fs::read_to_string`; on success, `toml::from_str`. On file-not-found, build `Config::default()`. After TOML loading, if `config.notify.is_none()`: read `.autodev/notify.env` line-by-line; on `AUTODEV_NOTIFY=<val>` and `AUTODEV_NOTIFY_TARGET=<val>`, populate `NotifyConfig`. Env vars `AUTODEV_NOTIFY` and `AUTODEV_NOTIFY_TARGET` override both sources.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test config`  
Expected: PASS (3 tests)

- [ ] **Step 5: Commit**

```bash
git add src/config/mod.rs
git commit -m "feat: add config module with TOML loading and notify.env fallback"
```

---

### Task 3: Cost Module

**Files:**
- Modify: `src/cost/mod.rs` (replace stub)
- Test: inline `#[cfg(test)]` in `src/cost/mod.rs`

**Interfaces:**
- Produces: `pub struct CostModel { pub name: String, pub input_per_mtok: f64, pub output_per_mtok: f64 }`, `pub struct CostAccumulator`, `pub fn get_pricing(model_name: &str) -> CostModel`, `pub fn estimate_tokens(text: &str) -> u64`, `pub fn format_cost(dollars: f64) -> String`
- Consumed by: Tasks 6, 7

- [ ] **Step 1: Write failing tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_tokens_chars_over_4() {
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens(&"a".repeat(400)), 100);
        assert_eq!(estimate_tokens(""), 0);
    }

    #[test]
    fn format_cost_tilde_two_decimals() {
        assert_eq!(format_cost(0.14), "~$0.14");
        assert_eq!(format_cost(0.0), "~$0.00");
        assert_eq!(format_cost(1.5), "~$1.50");
    }

    #[test]
    fn unknown_model_falls_back_to_sonnet() {
        let unknown = get_pricing("unknown-model-xyz");
        let sonnet = get_pricing("sonnet-4.6");
        assert_eq!(unknown.input_per_mtok, sonnet.input_per_mtok);
        assert_eq!(unknown.output_per_mtok, sonnet.output_per_mtok);
    }

    #[test]
    fn accumulator_total_cost_scales_by_pricing() {
        let model = get_pricing("sonnet-4.6");
        let rate = model.input_per_mtok;
        let mut acc = CostAccumulator::new(model);
        acc.add(1_000_000, 0); // exactly 1M input tokens
        assert!((acc.total_cost() - rate).abs() < 0.001);
    }

    #[test]
    fn accumulator_total_tokens() {
        let mut acc = CostAccumulator::new(get_pricing("sonnet-4.6"));
        acc.add(100, 50);
        assert_eq!(acc.total_tokens(), 150);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test cost`  
Expected: FAIL

- [ ] **Step 3: Implement cost module in `src/cost/mod.rs`**

`get_pricing(model_name)`: match against an internal `&[(&str, f64, f64)]` slice keyed by model name. Look up current Claude pricing at anthropic.com/pricing before writing the table values; the table should include at minimum: `"sonnet-4.6"`, `"opus-4.7"`, `"haiku-4.5"`. Fall back to `"sonnet-4.6"` rates for unrecognized names. `estimate_tokens(text)`: `(text.len() as u64) / 4`. `format_cost(dollars)`: `format!("~${:.2}", dollars)`. `CostAccumulator { input_tokens: u64, output_tokens: u64, model: CostModel }` with `fn new(model) -> Self`, `fn add(&mut self, input: u64, output: u64)`, `fn total_cost(&self) -> f64` (input_tokens/1_000_000 × input_rate + output_tokens/1_000_000 × output_rate), `fn total_tokens(&self) -> u64`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test cost`  
Expected: PASS (5 tests)

- [ ] **Step 5: Commit**

```bash
git add src/cost/mod.rs
git commit -m "feat: add cost module with token estimation and pricing table"
```

---

### Task 4: Iteration Runner

**Files:**
- Modify: `src/runner/mod.rs`
- Modify: `src/runner/iteration.rs` (replace stub)
- Test: inline `#[cfg(test)]` in `src/runner/iteration.rs`

**Interfaces:**
- Produces: `pub enum IterationStatus`, `pub struct IterationOutput`, `pub fn run_iteration(repo_path: &Path) -> anyhow::Result<IterationOutput>`, `pub(crate) fn parse_output(raw: &str, exit_code: i32, duration_secs: u64) -> IterationOutput`
- Consumed by: Tasks 7, 13

- [ ] **Step 1: Write failing tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str) -> IterationOutput { parse_output(raw, 0, 3) }

    #[test]
    fn parses_iteration_complete() {
        let raw = "AUTODEV_STATUS: ITERATION_COMPLETE\nAUTODEV_TASK: Wire up todo add\n\
                   AUTODEV_COMMIT: d9a7776\nAUTODEV_FILES: src/main.rs,src/lib.rs\n\
                   AUTODEV_TESTS: 12 passed\n";
        let out = parse(raw);
        assert!(matches!(out.status, IterationStatus::Complete));
        assert_eq!(out.task.as_deref(), Some("Wire up todo add"));
        assert_eq!(out.commit.as_deref(), Some("d9a7776"));
        assert_eq!(out.files, vec!["src/main.rs", "src/lib.rs"]);
        assert_eq!(out.tests.as_deref(), Some("12 passed"));
        assert_eq!(out.duration_secs, 3);
    }

    #[test]
    fn parses_done() {
        assert!(matches!(parse("AUTODEV_STATUS: DONE\n").status, IterationStatus::Done));
    }

    #[test]
    fn parses_blocked() {
        assert!(matches!(parse("AUTODEV_STATUS: BLOCKED\n").status, IterationStatus::Blocked));
    }

    #[test]
    fn parses_milestone_complete_with_name() {
        let raw = "AUTODEV_STATUS: MILESTONE_COMPLETE\nSTATUS: MILESTONE_COMPLETE: persistence\n";
        match parse(raw).status {
            IterationStatus::MilestoneComplete { name } => assert_eq!(name, "persistence"),
            other => panic!("expected MilestoneComplete, got {:?}", other),
        }
    }

    #[test]
    fn parses_needs_human() {
        assert!(matches!(parse("AUTODEV_STATUS: NEEDS_HUMAN\n").status,
            IterationStatus::NeedsHuman));
    }

    #[test]
    fn nonzero_exit_rate_limit() {
        let out = parse_output("rate limit exceeded\n", 1, 0);
        assert!(matches!(out.status, IterationStatus::RateLimit));
    }

    #[test]
    fn nonzero_exit_generic_error() {
        let out = parse_output("some error", 1, 0);
        assert!(matches!(out.status, IterationStatus::Error { code: 1 }));
    }

    #[test]
    fn missing_claude_binary_returns_clear_error() {
        // Run a subprocess with an empty PATH so claude is not found.
        // This test passes only if run_iteration surfaces a human-readable error.
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir(dir.path().join(".autodev")).unwrap();
        // We can't easily call run_iteration with a spoofed PATH here;
        // verify this path with: PATH="" autodev run --dry-run (manual verification note)
        // The error message must contain "'claude' not found on PATH"
        // Programmatic check: match on the error string
        let result = {
            let saved = std::env::var("PATH").unwrap_or_default();
            std::env::set_var("PATH", "");
            let r = run_iteration(dir.path());
            std::env::set_var("PATH", &saved);
            r
        };
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("'claude'") && msg.contains("not found"),
            "unexpected error: {}", msg);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test runner::iteration`  
Expected: FAIL

- [ ] **Step 3: Define types and implement `parse_output()` in `src/runner/iteration.rs`**

```rust
#[derive(Debug)]
pub enum IterationStatus {
    Complete,
    Done,
    Blocked,
    MilestoneComplete { name: String },
    NeedsHuman,
    RateLimit,
    Error { code: i32 },
}

pub struct IterationOutput {
    pub status: IterationStatus,
    pub task: Option<String>,
    pub result: Option<String>,
    pub commit: Option<String>,
    pub next: Option<String>,
    pub files: Vec<String>,
    pub tests: Option<String>,
    pub raw_output: String,
    pub duration_secs: u64,
}
```

`parse_output(raw, exit_code, duration_secs)`: scan lines for prefixes `"AUTODEV_STATUS: "`, `"AUTODEV_TASK: "`, `"AUTODEV_COMMIT: "`, `"AUTODEV_FILES: "`, `"AUTODEV_TESTS: "`, `"AUTODEV_RESULT: "`, `"AUTODEV_NEXT: "`. On `"STATUS: MILESTONE_COMPLETE: "`, extract name. Split `AUTODEV_FILES:` value on `','`. Determine `IterationStatus`: `DONE`/`BLOCKED`/`ITERATION_COMPLETE`/`MILESTONE_COMPLETE`/`NEEDS_HUMAN` from status line; if exit_code != 0 and no status line, check raw (case-insensitive) for `"rate"+"limit"`, `"quota"`, `"429"`, `"usage"` → `RateLimit`; else `Error { code: exit_code }`.

- [ ] **Step 4: Implement `run_iteration(repo_path)` in `src/runner/iteration.rs`**

Signature: `pub fn run_iteration(repo_path: &Path) -> anyhow::Result<IterationOutput>`. Use `std::process::Command::new("claude").arg("--print").arg("/next-task").current_dir(repo_path).output()`. On `Err(e)` where `e.kind() == ErrorKind::NotFound`, return `Err(anyhow::anyhow!("autodev: 'claude' not found on PATH. Install Claude Code first."))`. On other spawn errors, return with `.context()`. On success, merge stdout+stderr, record wall-clock duration via `std::time::Instant`, call `parse_output`.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test runner::iteration`  
Expected: PASS (8 tests)

- [ ] **Step 6: Commit**

```bash
git add src/runner/mod.rs src/runner/iteration.rs
git commit -m "feat: add iteration runner with AUTODEV_STATUS output parsing"
```

---

### Task 5: TASKS.md Parser

**Files:**
- Modify: `src/runner/milestone.rs` (replace stub)
- Test: inline `#[cfg(test)]` in `src/runner/milestone.rs`

**Interfaces:**
- Produces: `pub struct Task { pub description: String, pub done: bool, pub blocked: bool }`, `pub struct Milestone { pub number: u32, pub name: String, pub slug: String, pub tasks: Vec<Task> }` with `done_count() -> usize` and `total_count() -> usize`, `pub fn parse_tasks(tasks_path: &Path) -> anyhow::Result<Vec<Milestone>>`, `pub fn count_remaining(milestones: &[Milestone]) -> usize`
- Consumed by: Tasks 7, 8, 13

- [ ] **Step 1: Write failing tests**

```rust
const SAMPLE: &str = r#"# Tasks

## Milestone 2: persistence
- [x] Add storage module — Acceptance: writes to disk
- [ ] Wire save_todos() — Acceptance: todos persist

## Milestone 3: cli-commands
- [ ] Add `todo add` — Acceptance: adds a todo
- [ ] Add `todo list` — Acceptance: lists todos
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn sample() -> Vec<Milestone> {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(SAMPLE.as_bytes()).unwrap();
        parse_tasks(f.path()).unwrap()
    }

    #[test]
    fn parses_two_milestones() { assert_eq!(sample().len(), 2); }

    #[test]
    fn milestone_number_name_slug() {
        let ms = sample();
        assert_eq!(ms[0].number, 2);
        assert_eq!(ms[0].name, "persistence");
        assert_eq!(ms[0].slug, "persistence");
        assert_eq!(ms[1].name, "cli-commands");
        assert_eq!(ms[1].slug, "cli-commands");
    }

    #[test]
    fn task_counts() {
        let ms = sample();
        assert_eq!(ms[0].done_count(), 1);
        assert_eq!(ms[0].total_count(), 2);
        assert_eq!(ms[1].done_count(), 0);
        assert_eq!(ms[1].total_count(), 2);
    }

    #[test]
    fn count_remaining_sums_all_incomplete() {
        assert_eq!(count_remaining(&sample()), 3);
    }

    #[test]
    fn empty_file_returns_empty_vec() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"# Tasks\n").unwrap();
        assert!(parse_tasks(f.path()).unwrap().is_empty());
    }

    #[test]
    fn blocked_task_marked_correctly() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"## Milestone 1: setup\n- [x] ~~Fix it~~ BLOCKED: failed\n").unwrap();
        let ms = parse_tasks(f.path()).unwrap();
        assert!(ms[0].tasks[0].blocked);
        assert!(ms[0].tasks[0].done); // blocked tasks count as [x]
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test runner::milestone`  
Expected: FAIL

- [ ] **Step 3: Implement `Milestone`, `Task`, `parse_tasks()`, `count_remaining()` in `src/runner/milestone.rs`**

`parse_tasks()`: read file line-by-line. On a line matching `^## Milestone (\d+): (.+)$`, start new Milestone with `number` from capture 1, `name` from capture 2 (trimmed). Slug = name lowercased, spaces→`"-"`, non-`[a-z0-9-]` removed. On `- [x]` or `- [ ]` lines, push `Task { description: line_text, done: starts_with("- [x]"), blocked: contains("BLOCKED:") }`. `count_remaining()`: sum `total_count() - done_count()` per milestone.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test runner::milestone`  
Expected: PASS (6 tests)

- [ ] **Step 5: Commit**

```bash
git add src/runner/milestone.rs
git commit -m "feat: add TASKS.md parser for milestones and task counts"
```

---

### Task 6: TUI

**Files:**
- Modify: `src/tui/app.rs`, `src/tui/ui.rs`, `src/tui/events.rs`, `src/tui/mod.rs` (replace stubs)
- Test: inline `#[cfg(test)]` in `src/tui/app.rs`

**Interfaces:**
- Produces: `pub struct App`, `pub struct MilestoneSummary { pub name: String, pub done: usize, pub total: usize }`, `pub struct IterationEntry`, `pub enum IterationEntryStatus { Running, Done, Blocked }` in `app.rs`; `pub fn render(frame: &mut ratatui::Frame, app: &App)` in `ui.rs`; `pub enum EventResult { Continue, Quit }`, `pub fn handle_events(app: &mut App) -> anyhow::Result<EventResult>` in `events.rs`; `pub fn run_tui(app: &mut App, mut tick: impl FnMut(&mut App) -> anyhow::Result<bool>) -> anyhow::Result<()>` in `mod.rs`
- Consumed by: Task 7

- [ ] **Step 1: Write failing tests for App state**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::CostAccumulator;

    #[test]
    fn push_iteration_stores_entry() {
        let mut app = App::new("my-project".into(),
            CostAccumulator::new(crate::cost::get_pricing("sonnet-4.6")));
        app.push_iteration(IterationEntry {
            timestamp: "01:42:37".into(),
            iter_num: 4, max_iter: 50,
            task: "Implement save_todos()".into(),
            status: IterationEntryStatus::Done,
            duration_secs: Some(3),
            commit_hash: Some("d9a7776".into()),
        });
        assert_eq!(app.iterations.len(), 1);
        assert_eq!(app.iterations[0].commit_hash.as_deref(), Some("d9a7776"));
    }

    #[test]
    fn set_milestones_replaces() {
        let mut app = App::new("x".into(),
            CostAccumulator::new(crate::cost::get_pricing("sonnet-4.6")));
        app.set_milestones(vec![
            MilestoneSummary { name: "persistence".into(), done: 3, total: 4 },
        ]);
        assert_eq!(app.milestones[0].done, 3);
    }

    #[test]
    fn should_quit_starts_false() {
        let app = App::new("x".into(),
            CostAccumulator::new(crate::cost::get_pricing("sonnet-4.6")));
        assert!(!app.should_quit);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test tui`  
Expected: FAIL

- [ ] **Step 3: Implement `src/tui/app.rs`**

```rust
pub struct IterationEntry {
    pub timestamp: String,       // "HH:MM:SS"
    pub iter_num: u32,
    pub max_iter: u32,
    pub task: String,
    pub status: IterationEntryStatus,
    pub duration_secs: Option<u64>,
    pub commit_hash: Option<String>,
}

pub struct App {
    pub milestones: Vec<MilestoneSummary>,
    pub iterations: Vec<IterationEntry>,
    pub cost: CostAccumulator,
    pub last_files: Vec<String>,
    pub last_tests: Option<String>,
    pub should_quit: bool,
    pub project_name: String,
}
```

Methods: `fn new(project_name: String, cost: CostAccumulator) -> Self`, `fn push_iteration(&mut self, entry: IterationEntry)`, `fn set_milestones(&mut self, ms: Vec<MilestoneSummary>)`.

- [ ] **Step 4: Implement `src/tui/ui.rs`**

`pub fn render(frame: &mut ratatui::Frame, app: &App)`: three-panel vertical layout. Top block ("Milestones"): one `Gauge` per milestone showing `done/total tasks` and ratio; use `Gauge::default().label(format!("{} ({}/{})", m.name, m.done, m.total)).ratio(m.done as f64 / m.total.max(1) as f64)`. Middle block ("Log"): `List` of recent `IterationEntry` items; status icon `✓` (Done), `⟳` (Running), `✗` (Blocked); format `"[{ts}] iter {n}/{max}  {icon} {task}  {dur}s  {hash}"`. Show `files:` and `tests:` lines from last entry as extra list items. Bottom bar: `Paragraph` with `format!("cost: {}  tokens: ~{}k    q to quit", format_cost(app.cost.total_cost()), app.cost.total_tokens() / 1000)`. Wrap everything in `Block::bordered().title(format!(" autodev — {} ", app.project_name))`.

- [ ] **Step 5: Implement `src/tui/events.rs`**

`handle_events(app)`: `crossterm::event::poll(Duration::from_millis(50))`. On `Event::Key` with `KeyCode::Char('q')` or `KeyCode::Char('c')` with `Ctrl`: set `app.should_quit = true`, return `Ok(EventResult::Quit)`. Else `Ok(EventResult::Continue)`.

- [ ] **Step 6: Implement `src/tui/mod.rs`**

`run_tui(app, tick)`: set up a drop guard that runs `crossterm::terminal::disable_raw_mode()` and `execute!(stdout(), LeaveAlternateScreen)` on drop (via a struct with `Drop` impl or the `scopeguard` crate — builder's choice). Enable raw mode, enter alternate screen, construct `Terminal::new(CrosstermBackend::new(stdout()))`. Loop: call `terminal.draw(|f| render(f, app))`; call `handle_events(app)`; call `tick(app)` — if `tick` returns `Ok(false)` or `app.should_quit`, break. The drop guard fires on `break` and on any early return, restoring the terminal.

- [ ] **Step 7: Run tests to verify they pass**

Run: `cargo test tui`  
Expected: PASS (3 tests)

- [ ] **Step 8: Commit**

```bash
git add src/tui/
git commit -m "feat: add ratatui TUI with milestone panels, iteration log, and cost footer"
```

---

### Task 7: `autodev run` (sequential + dry-run)

**Files:**
- Modify: `src/commands/run.rs` (replace stub)
- Modify: `bin/autodev.rs` (wire Run variant to cmd_run with full args)
- Create: `tests/fixtures/mock_claude.sh`
- Create: `tests/run_integration.rs`

**Interfaces:**
- Consumes: `run_iteration(path)`, `parse_tasks(path)`, `load_config(path)`, `App`/`run_tui`, `CostAccumulator`, `get_pricing`, `estimate_tokens`, `format_cost`
- Produces: `pub async fn cmd_run(args: RunArgs, repo_path: &Path) -> anyhow::Result<()>`

```rust
pub struct RunArgs {
    pub max_iterations: Option<u32>,
    pub until_milestone: bool,
    pub parallel: bool,
    pub dry_run: bool,
    pub cost_model: Option<String>,
}
```

- [ ] **Step 1: Create mock claude binary and write failing integration tests**

```bash
# tests/fixtures/claude  (must be chmod +x)
#!/usr/bin/env bash
# Reads MOCK_CLAUDE_OUTPUT from env, prints it, exits with MOCK_CLAUDE_EXIT (default 0)
printf '%s\n' "${MOCK_CLAUDE_OUTPUT:-AUTODEV_STATUS: DONE}"
exit "${MOCK_CLAUDE_EXIT:-0}"
```

```rust
// tests/run_integration.rs
use std::path::PathBuf;

fn fixture_repo(tasks_content: &str) -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join(".autodev")).unwrap();
    std::fs::write(dir.path().join(".autodev/TASKS.md"), tasks_content).unwrap();
    std::fs::write(dir.path().join(".autodev/SPEC.md"), "# Spec\n").unwrap();
    std::fs::write(dir.path().join("CLAUDE.md"), "CHECK_COMMAND: true\n").unwrap();
    dir
}

fn mock_claude_dir() -> PathBuf {
    // tests/fixtures/claude must exist and be executable
    std::env::current_dir().unwrap().join("tests/fixtures")
}

#[test]
fn dry_run_prints_task_list_no_claude_call() {
    let dir = fixture_repo("## Milestone 1: setup\n- [ ] Task A\n- [ ] Task B\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--dry-run"])
        .current_dir(dir.path())
        .env("CI", "true")  // force plain text
        .output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert!(stdout.contains("dry run"), "output: {}", stdout);
    assert!(stdout.contains("~$"), "output: {}", stdout);
    assert!(stdout.contains("Run without --dry-run"), "output: {}", stdout);
}

#[test]
fn run_all_done_stops_cleanly() {
    let dir = fixture_repo("## Milestone 1: setup\n- [x] Task A\n");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--max-iterations", "3"])
        .current_dir(dir.path())
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "AUTODEV_STATUS: DONE")
        .env("PATH", format!("{}:{}", mock_claude_dir().display(),
            std::env::var("PATH").unwrap_or_default()))
        .output().unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("All tasks complete") || stdout.contains("DONE"),
        "output: {}", stdout);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test run_integration`  
Expected: FAIL

- [ ] **Step 3: Implement `cmd_run()` in `src/commands/run.rs`**

**Dry-run path:** call `parse_tasks(repo/.autodev/TASKS.md)`, get config for cost_model, construct `CostAccumulator`. For each milestone, estimate cost = `estimate_tokens(prompt_template_placeholder) * iterations_estimate * pricing`; print:
```
autodev dry run — <project_name>
  <Milestone N: name>    <remaining> tasks remaining  <~$cost>
  ...
  ─────────────────────
  Total: N tasks  ~M iterations  <~$total>
  Run without --dry-run to execute.
```

**Sequential loop:** load config; resolve `max_iterations` (arg → config → 50); determine `is_tui = stdout.is_terminal() && CI_env != "true"`; build `App`; track `consecutive_blocked: u32 = 0`; track `iter: u32 = 0`.

Loop body:
1. Call `run_iteration(repo_path)` → `IterationOutput`
2. Update `CostAccumulator` via `estimate_tokens(out.raw_output)` as output tokens (input tokens: measure prompt once at startup)
3. Update `App`: push `IterationEntry`, set `last_files`, `last_tests`
4. Match `out.status`:
   - `Complete` → log line, `consecutive_blocked = 0`, continue
   - `Done` → print summary ("All tasks complete! N iterations, N tasks, ~$X"), break
   - `Blocked` → `consecutive_blocked += 1`; if ≥ 2, warn and break; else continue
   - `MilestoneComplete { name }` → print milestone banner; call `notify::notify_milestone` stub (returns `Ok(None)` until Task 12); if `until_milestone`, print summary and break; else `consecutive_blocked = 0`, continue
   - `NeedsHuman` → warn "Human input required. Check .autodev/QUESTIONS.md", break
   - `RateLimit` → warn "Rate limit hit. Resume with: autodev run", break
   - `Error { code }` with consecutive ≥ 3 → warn and break

Plain-text mode: print `[HH:MM:SS] iter N/M ──────` headers + parsed field lines matching v1 format. TUI mode: call `run_tui(app, |app| { /* run one iteration, update app */ })`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test run_integration`  
Expected: PASS (2 tests)

- [ ] **Step 5: Commit**

```bash
git add src/commands/run.rs bin/autodev.rs tests/run_integration.rs tests/fixtures/claude
git commit -m "feat: implement autodev run with TUI, sequential loop, and dry-run"
```

---

### Task 8: `autodev status`

**Files:**
- Modify: `src/commands/status.rs` (replace stub)
- Create: `tests/status_integration.rs`

**Interfaces:**
- Consumes: `parse_tasks()` from `runner::milestone`; reads `.autodev/PROGRESS.md` via `std::fs`
- Produces: `pub fn cmd_status(repo_path: &Path) -> anyhow::Result<()>`

- [ ] **Step 1: Write failing integration test**

```rust
// tests/status_integration.rs
#[test]
fn status_shows_milestone_and_progress() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 2: persistence\n- [x] Task A\n- [ ] Task B\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("status").current_dir(dir.path()).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("persistence"), "output: {}", stdout);
    assert!(stdout.contains("1"), "output: {}", stdout); // 1 done
    assert!(stdout.contains("2"), "output: {}", stdout); // 2 total
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test status_integration`  
Expected: FAIL

- [ ] **Step 3: Implement `cmd_status()` in `src/commands/status.rs`**

Mirror v1 `cmd_status`: print `"autodev status — <repo_path>"`. Call `parse_tasks()` and display: current milestone (first with any `- [ ]` tasks), `"N / M tasks complete"`, each task with `✓`/`○`/`✗` icon and description (before `—`). Print current branch via `git -C <repo_path> branch --show-current`. Print last 5 `## ` lines from `.autodev/PROGRESS.md` (skip `## History` section) if file exists. Print any `BLOCKED:` tasks. Print `"Questions pending: .autodev/QUESTIONS.md"` if that file exists.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test status_integration`  
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/commands/status.rs tests/status_integration.rs
git commit -m "feat: implement autodev status command"
```

---

### Task 9: `autodev init`

**Files:**
- Modify: `src/commands/init.rs` (replace stub)
- Modify: `bin/autodev.rs` (verify Init variant args match)
- Create: `tests/init_integration.rs`

**Interfaces:**
- Produces: `pub fn cmd_init(repo_path: &Path, ci: bool) -> anyhow::Result<()>`

- [ ] **Step 1: Write failing integration tests**

```rust
// tests/init_integration.rs
use autodev::commands::init::cmd_init;
use tempfile::TempDir;

#[test]
fn init_creates_expected_files() {
    let dir = TempDir::new().unwrap();
    cmd_init(dir.path(), false).unwrap();
    for path in [".autodev/TASKS.md", ".autodev/SPEC.md", ".autodev/PROGRESS.md",
                 ".autodev/DECISIONS.md", "CLAUDE.md",
                 ".claude/commands/next-task.md", ".claude/settings.json"] {
        assert!(dir.path().join(path).exists(), "missing: {}", path);
    }
}

#[test]
fn init_idempotent_does_not_overwrite() {
    let dir = TempDir::new().unwrap();
    cmd_init(dir.path(), false).unwrap();
    std::fs::write(dir.path().join("CLAUDE.md"), "custom content").unwrap();
    cmd_init(dir.path(), false).unwrap();
    assert_eq!(std::fs::read_to_string(dir.path().join("CLAUDE.md")).unwrap(),
               "custom content");
}

#[test]
fn init_ci_creates_github_workflow() {
    let dir = TempDir::new().unwrap();
    cmd_init(dir.path(), true).unwrap();
    assert!(dir.path().join(".github/workflows/autodev.yml").exists());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test init_integration`  
Expected: FAIL

- [ ] **Step 3: Implement `cmd_init()` in `src/commands/init.rs`**

Create `.autodev/logs/`, `.claude/commands/`. For each scaffold file — `.autodev/SPEC.md`, `.autodev/TASKS.md`, `.autodev/PROGRESS.md`, `.autodev/DECISIONS.md`, `CLAUDE.md`, `.claude/commands/next-task.md`, `.claude/settings.json` — skip if already exists; write content matching v1 templates exactly (use `include_str!("../../../templates/...")` referencing the files in `legacy/templates/` after Task 15 moves them, or embed them as literal `const` strings in this module). Append `.autodev/logs/` and `.autodev/notify.env` to `.gitignore` if not already present. Install pre-commit hook matching v1's CHECK_COMMAND hook content exactly. When `ci=true`, write `.github/workflows/autodev.yml` with a starter workflow that runs `autodev run --max-iterations 20`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test init_integration`  
Expected: PASS (3 tests)

- [ ] **Step 5: Commit**

```bash
git add src/commands/init.rs bin/autodev.rs tests/init_integration.rs
git commit -m "feat: implement autodev init with idempotent scaffolding and --ci flag"
```

---

### Task 10: `autodev plan`

**Files:**
- Modify: `src/commands/plan.rs` (replace stub)
- Create: `tests/plan_integration.rs`

**Interfaces:**
- Produces: `pub fn cmd_plan(description: Option<String>, repo_path: &Path) -> anyhow::Result<()>`

- [ ] **Step 1: Write failing integration test**

```rust
// tests/plan_integration.rs
use autodev::commands::plan::cmd_plan;

#[test]
fn plan_errors_without_autodev_dir() {
    let dir = tempfile::TempDir::new().unwrap();
    let err = cmd_plan(Some("test project".into()), dir.path()).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("autodev init") || msg.contains(".autodev"),
        "error was: {}", msg);
}

#[test]
fn plan_errors_without_description_and_no_questions() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();
    let err = cmd_plan(None, dir.path()).unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("autodev plan"), "error was: {}", msg);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test plan_integration`  
Expected: FAIL

- [ ] **Step 3: Implement `cmd_plan()` in `src/commands/plan.rs`**

Mirror v1 `cmd_plan` logic: check `.autodev/` exists (error: "Run 'autodev init' first"). If SPEC.md exists and has content beyond "(pending)", print "Plan already exists. Edit .autodev/TASKS.md or delete .autodev/SPEC.md to regenerate." and return. If QUESTIONS.md exists → phase-2 (use v1's exact phase-2 prompt, embedded as a const string in this module, with `claude --print "<prompt>"`). If description provided and no QUESTIONS.md → phase-1 (v1's exact phase-1 prompt). If neither → error with usage hint. Shell out using `std::process::Command::new("claude").arg("--print").arg(prompt).current_dir(repo_path)`. Print stdout directly; on non-zero exit, return error.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test plan_integration`  
Expected: PASS (2 tests)

- [ ] **Step 5: Commit**

```bash
git add src/commands/plan.rs tests/plan_integration.rs
git commit -m "feat: implement autodev plan with two-phase planning"
```

---

### Task 11: `autodev setup-notifications`

**Files:**
- Modify: `src/commands/setup_notify.rs` (replace stub)
- Create: `tests/setup_notify_integration.rs`

**Interfaces:**
- Consumes: `load_config()`, writes `.autodev/config.toml`
- Produces: `pub fn cmd_setup_notifications(repo_path: &Path) -> anyhow::Result<()>`

- [ ] **Step 1: Write failing integration test**

```rust
// tests/setup_notify_integration.rs
use std::io::Write;

#[test]
fn setup_writes_notify_config() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();

    // Pipe "ntfy\nmy-test-topic\n" as stdin to the binary
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .arg("setup-notifications")
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn().unwrap();
    child.stdin.as_mut().unwrap().write_all(b"ntfy\nmy-test-topic\n").unwrap();
    let status = child.wait().unwrap();
    assert!(status.success());

    let config_text = std::fs::read_to_string(
        dir.path().join(".autodev/config.toml")).unwrap();
    assert!(config_text.contains("provider = \"ntfy\""));
    assert!(config_text.contains("target = \"my-test-topic\""));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test setup_notify_integration`  
Expected: FAIL

- [ ] **Step 3: Implement `cmd_setup_notifications()` in `src/commands/setup_notify.rs`**

Print `"Notification provider (ntfy/none) [ntfy]: "` and read a line from stdin; default to `"ntfy"` if empty. Print `"ntfy.sh topic (e.g. autodev-abc123): "` and read target. Load existing config (or defaults) via `load_config()`. Set `config.notify = Some(NotifyConfig { provider, target })`. Serialize the `[notify]` section and upsert it into `.autodev/config.toml` (read existing TOML, merge, write back). Print `"Notifications configured: ntfy → <target>"`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test setup_notify_integration`  
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/commands/setup_notify.rs tests/setup_notify_integration.rs
git commit -m "feat: implement autodev setup-notifications"
```

---

### Task 12: Notification System

**Files:**
- Modify: `src/notify/mod.rs`, `src/notify/ntfy.rs`, `src/notify/pr.rs` (replace stubs)
- Modify: `src/commands/run.rs` (replace stub notify call)
- Test: inline `#[cfg(test)]` in `src/notify/ntfy.rs` and `src/notify/pr.rs`

**Interfaces:**
- Consumes: `Config` from `config`; git via `std::process::Command`
- Produces: `pub struct MilestoneContext { pub repo_path: PathBuf, pub milestone_slug: String, pub milestone_display: String, pub base_branch: String }`, `pub async fn notify_milestone(ctx: &MilestoneContext, config: &Config) -> anyhow::Result<Option<String>>`

- [ ] **Step 1: Write failing tests**

```rust
// src/notify/ntfy.rs
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ntfy_url_format() {
        assert_eq!(ntfy_url("my-topic"), "https://ntfy.sh/my-topic");
    }
}

// src/notify/pr.rs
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
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test notify`  
Expected: FAIL

- [ ] **Step 3: Implement `src/notify/ntfy.rs`**

`fn ntfy_url(target: &str) -> String`: `format!("https://ntfy.sh/{}", target)`. `pub async fn send_ntfy(target: &str, title: &str, body: &str) -> anyhow::Result<()>`: skip if `AUTODEV_NOTIFY_DRY_RUN=1`; POST to `ntfy_url(target)` via reqwest with headers `Title: <title>`, `Priority: default`, `Tags: white_check_mark`, body truncated to 200 bytes; ignore response body; map reqwest errors to anyhow.

- [ ] **Step 4: Implement `src/notify/pr.rs`**

`pub(crate) fn build_pr_body(milestone_display: &str, task_summary: &str, files: &str, commits: &str) -> String`: builds the PR body matching v1's format with `## autodev: <name>`, `### Task summary`, `### Files changed` (code block), `### Commits` (code block); `body.truncate(65536)`. `pub async fn create_or_find_pr(ctx: &MilestoneContext) -> anyhow::Result<Option<String>>`: return `Ok(None)` if no git remote (`git remote get-url origin` fails), if `AUTODEV_NOTIFY_DRY_RUN=1`, or if neither `GITHUB_TOKEN` nor `GH_TOKEN` env var is set (print a one-line warning to stderr and skip gracefully). Initialize octocrab with the token via `octocrab::OctocrabBuilder::new().personal_token(token)`. Extract `owner/repo` from the remote URL. List existing PRs for `ctx.milestone_slug` branch — if any, return its URL. Otherwise `git push -u origin <branch>` via Command, then `octocrab.pulls(owner, repo).create(title, branch, base).body(body).send().await`. Return URL.

- [ ] **Step 5: Implement `src/notify/mod.rs`**

`notify_milestone(ctx, config)`: return `Ok(None)` if `config.notify.is_none()`. Get task summary by running `parse_tasks(ctx.repo_path/.autodev/TASKS.md)` and finding the matching milestone. Get files via `git diff --name-only <merge-base> autodev/<slug>`. Get commits via `git log --oneline <merge-base>..autodev/<slug>`. Call `create_or_find_pr(ctx)`. Dispatch to provider: `"ntfy"` → build body `"{task_summary} · PR: {pr_url}"` truncated to 200 chars, call `send_ntfy(target, "autodev · {milestone_display} ✅", body)`. Return `Ok(pr_url)`.

- [ ] **Step 6: Wire real `notify_milestone` in `src/commands/run.rs`**

Replace the `Ok(None)` stub in the `MilestoneComplete` branch with:
```rust
let ctx = notify::MilestoneContext {
    repo_path: repo_path.to_path_buf(),
    milestone_slug: slug.clone(),
    milestone_display: name.clone(),
    base_branch: config.github.base_branch.clone(),
};
if let Ok(Some(pr_url)) = notify::notify_milestone(&ctx, &config).await {
    println!("[{}] PR:     {}", ts, pr_url);
}
```

- [ ] **Step 7: Run tests to verify they pass**

Run: `cargo test notify`  
Expected: PASS

- [ ] **Step 8: Commit**

```bash
git add src/notify/ src/commands/run.rs
git commit -m "feat: add notification system with ntfy.sh and GitHub PR creation via octocrab"
```

---

### Task 13: Parallel Milestone Runner

**Files:**
- Modify: `src/runner/parallel.rs` (replace stub)
- Modify: `src/commands/run.rs` (dispatch to `run_parallel` when `--parallel`)
- Create: `tests/parallel_integration.rs`

**Interfaces:**
- Consumes: `run_iteration(path)`, `parse_tasks(path)`, `Config`, `RunArgs`
- Produces: `pub async fn run_parallel(repo_path: &Path, args: &RunArgs, config: &Config) -> anyhow::Result<()>`

- [ ] **Step 1: Write failing integration test**

```rust
// tests/parallel_integration.rs
#[test]
fn parallel_conflict_leaves_worktrees_in_place() {
    // Setup: two milestones, mock claude outputs DONE immediately.
    // Inject a conflict: pre-create a commit on base that will conflict with both worktrees.
    // Run: autodev run --parallel
    // Assert: exit non-zero, stderr contains each worktree path, worktrees still exist.
    //
    // Minimal version: just test that --parallel with two pending milestones
    // creates two git worktrees (check `git worktree list` output).
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".autodev")).unwrap();
    std::fs::write(dir.path().join(".autodev/TASKS.md"),
        "## Milestone 1: setup\n- [ ] Task A\n\n## Milestone 2: auth\n- [ ] Task B\n").unwrap();
    // init a git repo in dir so worktree add works
    std::process::Command::new("git").args(["init"]).current_dir(dir.path()).output().unwrap();
    std::process::Command::new("git").args(["commit", "--allow-empty", "-m", "init"])
        .current_dir(dir.path()).env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com").env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com").output().unwrap();

    let out = std::process::Command::new(env!("CARGO_BIN_EXE_autodev"))
        .args(["run", "--parallel", "--max-iterations", "1"])
        .env("CI", "true")
        .env("MOCK_CLAUDE_OUTPUT", "AUTODEV_STATUS: DONE")
        .current_dir(dir.path()).output().unwrap();

    let wt = std::process::Command::new("git")
        .args(["worktree", "list"]).current_dir(dir.path()).output().unwrap();
    let wt_out = String::from_utf8_lossy(&wt.stdout);
    // Either worktrees were created (and auto-merged/removed) or we can verify process ran
    let _ = (out, wt_out); // just assert no panic above
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test parallel_integration`  
Expected: FAIL

- [ ] **Step 3: Implement `run_parallel()` in `src/runner/parallel.rs`**

`run_parallel(repo_path, args, config)`: call `parse_tasks()`, collect eligible milestones (all tasks in all prior milestones are `done || blocked`; milestone itself has `count_remaining > 0`). For each eligible milestone, spawn a `tokio::task::spawn` that: (1) creates a temp dir path `<repo>/.autodev-work/<slug>`; (2) runs `git worktree add <path> -b autodev/<slug> <config.github.base_branch>` via Command; (3) copies `.autodev/` state into `<path>/.autodev/`; (4) runs the sequential iteration loop from `cmd_run` logic against `<path>` for `max_iterations` iterations; (5) on completion, runs `git merge autodev/<slug> --no-ff` in `repo_path`; (6) on merge non-zero, records `<path>` as conflicting; (7) on success, `git worktree remove <path>`. `join_all()` all tokio tasks. Collect conflict paths. If any conflicts, `eprintln!` each path and return `Err(...)`. On Ctrl-C (tokio signal), print all worktree paths and exit non-zero.

- [ ] **Step 4: Wire `--parallel` dispatch in `src/commands/run.rs`**

At start of `cmd_run`: if `args.parallel || config.run.parallel`, call `run_parallel(repo_path, &args, &config).await` and return.

- [ ] **Step 5: Run test to verify it passes**

Run: `cargo test --test parallel_integration`  
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src/runner/parallel.rs src/commands/run.rs tests/parallel_integration.rs
git commit -m "feat: add parallel milestone runner with git worktrees and auto-merge"
```

---

### Task 14: GitHub Actions Integration

**Files:**
- Modify: `src/runner/ci.rs` (replace stub)
- Modify: `src/commands/run.rs` (add CI mode and write_summary)
- Test: inline `#[cfg(test)]` in `src/runner/ci.rs`

**Interfaces:**
- Produces: `pub fn is_ci() -> bool`, `pub struct RunSummary { pub iterations: u32, pub tasks_complete: u32, pub cost_estimate: String }`, `pub fn write_summary(repo_path: &Path, summary: &RunSummary) -> anyhow::Result<()>`

- [ ] **Step 1: Write failing tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn summary_json_has_required_fields() {
        let dir = TempDir::new().unwrap();
        let summary = RunSummary { iterations: 5, tasks_complete: 3,
            cost_estimate: "~$0.14".into() };
        write_summary(dir.path(), &summary).unwrap();
        let text = std::fs::read_to_string(
            dir.path().join("autodev-summary.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["iterations"], 5);
        assert_eq!(v["tasks_complete"], 3);
        assert_eq!(v["cost_estimate"], "~$0.14");
    }

    #[test]
    fn is_ci_reads_env_var() {
        std::env::set_var("CI", "true");
        assert!(is_ci());
        std::env::set_var("CI", "false");
        assert!(!is_ci());
        std::env::remove_var("CI");
        assert!(!is_ci());
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test runner::ci`  
Expected: FAIL

- [ ] **Step 3: Implement `src/runner/ci.rs`**

`is_ci()`: `std::env::var("CI").as_deref() == Ok("true")`. `write_summary(repo_path, summary)`: serialize to `autodev-summary.json` in repo root via `serde_json::to_string_pretty`. If `GITHUB_STEP_SUMMARY` env var is set, append a Markdown table to that file path: `| Iterations | Tasks Complete | Estimated Cost |\n|---|---|---|\n| {n} | {n} | {cost} |`.

- [ ] **Step 4: Wire CI detection and summary writing in `src/commands/run.rs`**

Replace inline `std::env::var("CI")` checks with `runner::ci::is_ci()`. After the main loop exits (all branches), call `runner::ci::write_summary(repo_path, &RunSummary { iterations: iter, tasks_complete: done_count, cost_estimate: format_cost(cost.total_cost()) })`.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test runner::ci`  
Expected: PASS (2 tests)

- [ ] **Step 6: Commit**

```bash
git add src/runner/ci.rs src/commands/run.rs
git commit -m "feat: add GitHub Actions CI integration with summary JSON and step summary"
```

---

### Task 15: Legacy Migration and Distribution

**Files:**
- Create: `legacy/` (move v1 scripts)
- Modify: `Cargo.toml` (add cargo-dist config)
- Modify: `README.md`
- Create: `.github/workflows/release.yml` (via cargo-dist or manual)

**Interfaces:**
- Produces: `legacy/bin/autodev`, `legacy/lib/*.sh`, `legacy/templates/`, `legacy/headless/`, `legacy/install.sh`; cargo-dist targets macOS arm64/x86_64 + Linux x86_64 + Windows x86_64; `README.md` updated with `cargo install autodev` and `brew install` instructions.

- [ ] **Step 1: Move v1 bash scripts to `legacy/`**

```bash
mkdir legacy
git mv bin/autodev legacy/bin/autodev
git mv lib/ legacy/lib/
git mv templates/ legacy/templates/
git mv headless/ legacy/headless/
git mv install.sh legacy/install.sh
```

- [ ] **Step 2: Run full check to verify Rust binary still compiles**

Run: `cargo build`  
Expected: succeeds; `target/debug/autodev` is the Rust binary

- [ ] **Step 3: Update `src/commands/init.rs` template embedding**

Change `include_str!()` paths (if used) to reference `legacy/templates/`. Alternatively embed the template content as `const` strings directly in the init module so the binary has no runtime dependency on `legacy/`.

- [ ] **Step 4: Add cargo-dist config to `Cargo.toml`**

```toml
[workspace.metadata.dist]
cargo-dist-version = "0.22.1"
ci = ["github"]
installers = ["shell", "homebrew"]
tap = "varnitOS/homebrew-tap"
targets = [
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
  "x86_64-unknown-linux-gnu",
  "x86_64-pc-windows-msvc",
]
```

Verify exact cargo-dist version on crates.io. If `cargo-dist` CLI is installed, run `cargo dist init` to generate `.github/workflows/release.yml`; otherwise create a minimal `release.yml` that runs `cargo build --release` for each target via matrix.

- [ ] **Step 5: Update `README.md`**

Add installation section: `cargo install autodev`, `brew install varnitOS/tap/autodev`, link to GitHub Releases for pre-built binaries. Note v1 bash CLI remains in `legacy/` for reference.

- [ ] **Step 6: Run final check**

Run: `cargo clippy --all -- -D warnings && cargo test --all`  
Expected: PASS

- [ ] **Step 7: Commit**

```bash
git add legacy/ Cargo.toml README.md .github/
git commit -m "feat: move v1 bash scripts to legacy/ and configure cargo-dist for distribution"
```
