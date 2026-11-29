# autodev v2: Rust CLI Rewrite

**Date:** 2026-11-29  
**Status:** Draft  
**Branch:** rust-rewrite

---

## Intent and Why

autodev v1 is a bash prototype that proves the concept: an autonomous coding loop that plans, codes, tests, and commits in small iterations using Claude Code as its engine. It works, but bash is fragile (platform-specific grep/sed bugs already bit us), not distributable as a binary, and limited to Unix. 

The goal of v2 is to ship autodev as a first-class OSS developer tool — something that gets posted to HN and starred, installed in one command, runs on Windows, and looks impressive in a 30-second demo. Same core loop, rebuilt on a foundation worth sharing.

---

## Goals

- Single binary: `brew install autodev` / `cargo install autodev` / Windows installer
- Real-time TUI: live iteration progress visible at a glance, not scrolling text
- Parallel milestone execution: independent milestones run concurrently
- Cost tracking: cumulative token + dollar estimate displayed per run
- `--dry-run`: show the full task plan and estimated cost before touching anything
- GitHub Actions integration: `autodev run` works as a CI step with structured output
- Cross-platform: macOS + Linux primary; Windows experimental (nice-to-have, not a release blocker)

## Non-Goals

- Replacing Claude Code as the AI engine (we still shell out to `claude --print`)
- Supporting other LLM providers in v2 (designed for it, not built for it)
- A web UI or hosted SaaS (OSS only)
- Streaming Claude's output character-by-character to the terminal

## Anti-Goals

- A tool that requires a PhD to configure
- Anything that breaks the existing bash v1 `.autodev/` directory structure (v2 reads and writes the same files)

---

## Approaches Considered

**A — Direct Anthropic API (reqwest + anthropic-rs)**  
Call the API directly, full token-level visibility, real streaming. Requires reimplementing the entire slash-command / template injection system that Claude Code provides today. Loses the battle-tested `/next-task` prompt pipeline. Significant scope increase.  
*Rejected* — the value is in the loop, not in owning the HTTP layer.

**B — Shell out to `claude --print`, Rust wraps everything else (chosen)**  
The Rust binary owns the TUI, state management, parallelism, cost estimation, and distribution. `claude --print "/next-task"` remains the AI call, exactly as today. Cost tracking is approximate (token estimates from output length + Claude's published pricing). Clean separation of concerns: Rust does orchestration, Claude Code does AI.  
*Chosen* — ships faster, keeps the prompt pipeline that already works, still delivers all the user-visible improvements.

**C — Go rewrite**  
Similar tradeoffs to Rust. Faster compile times, simpler code. Rust chosen over Go for: memory safety (fewer bugs in the loop logic), ratatui ecosystem (the best TUI library in any language right now), and stronger OSS story for a dev tool.

---

## Architecture

```
bin/
  autodev.rs          — main, arg parsing (clap)
src/
  commands/
    init.rs           — autodev init
    plan.rs           — autodev plan
    run.rs            — autodev run (the loop)
    status.rs         — autodev status
    setup_notify.rs   — autodev setup-notifications
  tui/
    app.rs            — ratatui App state
    ui.rs             — layout and rendering
    events.rs         — keyboard / tick events
  notify/
    mod.rs            — provider dispatcher
    ntfy.rs           — ntfy.sh provider
    pr.rs             — GitHub PR creation
  runner/
    iteration.rs      — single claude invocation + output parsing
    milestone.rs      — milestone detection + notify dispatch
    parallel.rs       — parallel milestone scheduler
  cost/
    mod.rs            — token estimation + pricing table
  config/
    mod.rs            — .autodev/config.toml reader
Cargo.toml
```

**Key dependencies:**
- `clap` (v4, derive) — argument parsing
- `ratatui` + `crossterm` — TUI
- `tokio` — async runtime for parallel milestone execution
- `reqwest` — ntfy.sh curl calls, GitHub API
- `serde` / `serde_json` — config and output parsing
- `octocrab` — GitHub PR creation and all GitHub API calls (builder's call: drop `git2` and raw `reqwest` GitHub calls; use `std::process::Command` for git operations to keep cross-compilation simple)

---

## Features

### TUI

Activated by default on interactive terminals; plain text when stdout is not a TTY (CI, pipe).

Layout:
```
┌─ autodev — todo-rust ──────────────────────────────────────────┐
│ Milestone 2: persistence          ████████░░  3/4 tasks        │
│ Milestone 3: cli-commands         ░░░░░░░░░░  0/4 tasks        │
├────────────────────────────────────────────────────────────────┤
│ [01:42:37] iter 4/50  ✓ Implement save_todos()   3s   d9a7776  │
│ [01:42:40] iter 5/50  ⟳ Wire up todo add <title>  …           │
│                                                                 │
│ files:  src/storage.rs                                         │
│ tests:  12 passed                                              │
├────────────────────────────────────────────────────────────────┤
│ cost: ~$0.14  tokens: ~42k    q to quit                        │
└────────────────────────────────────────────────────────────────┘
```

Non-interactive (CI / pipe) output: same structured lines as today, machine-parseable.

### Parallel Milestone Execution

When `--parallel` is passed (or set in config), autodev detects milestones with no incomplete predecessors and runs them concurrently — each in its own `git worktree`, each with its own `claude --print` subprocess. TUI shows each milestone in its own panel.

On completion, the tool auto-merges each worktree branch back to the base branch. On merge conflict, the run aborts, leaves the conflicting worktrees in place, and prints which branches need manual resolution.

Default: sequential (safest, matches v1 behavior).

### Cost Tracking

Approximate: estimate token count from both input (prompt template length, measured once at startup) and output (response length), divided by 4 for chars-to-tokens. Apply Claude's published pricing. Display cumulative cost and tokens in the TUI footer and in the final summary. Labeled "~$X.XX" to set expectations.

A `--cost-model` flag accepts any string; looked up against an internal pricing table with a sensible fallback (sonnet-4.6 rates). Builder's call: no hardcoded model version names in flags.

### Dry Run

`autodev run --dry-run` reads TASKS.md, prints the full task list with estimated iteration count and cost, and exits without calling Claude.

```
autodev dry run — todo-rust
  Milestone 2: persistence       2 tasks remaining  ~$0.04
  Milestone 3: cli-commands      4 tasks remaining  ~$0.08
  Milestone 4: error-handling    1 task  remaining  ~$0.02
  ─────────────────────────────────────────────────────────
  Total: 7 tasks  ~8 iterations  ~$0.14
  Run without --dry-run to execute.
```

### GitHub Actions Integration

When `CI=true` is set (GitHub Actions default), autodev:
- Disables TUI, emits structured plain-text output
- Writes a `autodev-summary.json` artifact with iteration count, tasks completed, cost estimate
- Emits GitHub Actions step summary markdown via `$GITHUB_STEP_SUMMARY`
- Exits non-zero on blocked/failed runs

Starter workflow written to `.github/workflows/autodev.yml` by `autodev init --ci`.

### Distribution

- `Cargo.toml` with `[[bin]] name = "autodev"`
- `cargo install autodev` from crates.io
- Homebrew tap: `brew install varnitOS/tap/autodev` (Formula in a separate `homebrew-tap` repo)
- GitHub Releases: pre-built binaries for macOS arm64/x86_64, Linux x86_64, Windows x86_64 via `cargo-dist`
- v1 bash scripts remain in `legacy/` for reference

### Config File

`.autodev/config.toml` (optional, all keys have defaults):

```toml
[run]
max_iterations = 50
parallel = false
cost_model = "sonnet-4.6"

[notify]
provider = "ntfy"
target = "autodev-varriza-abc123"

[github]
base_branch = "main"
```

Env vars override config. Existing `notify.env` is read as a fallback for backwards compatibility.

---

## Backwards Compatibility

v2 reads the same `.autodev/` directory structure as v1:
- `TASKS.md`, `SPEC.md`, `PROGRESS.md`, `REVIEW-*.md` — unchanged
- `notify.env` — read as fallback if `config.toml` has no `[notify]` section
- `.claude/commands/next-task.md` — unchanged (same template system)

A repo initialized with v1 runs with v2 without any migration.

---

## What's Left to the Builder

- Exact ratatui layout and color scheme
- Token estimation formula (chars/4 is a starting point; tune against real runs)
- Exact GitHub Actions summary format
- Parallel worktree cleanup strategy on ctrl-C
- Windows: `claude --print` path detection (assume `claude` is on PATH)
- crates.io publish workflow
- cargo-dist configuration for release binaries
