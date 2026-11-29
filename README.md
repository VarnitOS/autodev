# autodev

**Autonomous coding system for Claude Code.** Point it at any repo, give it a plain-English description, and it plans, codes, tests, and commits — in small verified iterations — using Claude Code as its engine.

## Install

**Homebrew (macOS/Linux):**
```bash
brew install varnitOS/tap/autodev
```

**Cargo:**
```bash
cargo install autodev
```

**Pre-built binaries:** Download from [GitHub Releases](../../releases).

**v1 bash CLI** (legacy): see `legacy/` for reference; `legacy/install.sh` installs the original shell scripts.

## Quick Start

```bash
# 1. Initialize autodev in your repo
autodev init ./my-project

# 2. Generate the plan (phase 1: asks clarifying questions)
cd my-project
autodev plan "a REST API in TypeScript that manages a todo list"

# 3. Answer the questions
#    Edit .autodev/QUESTIONS.md — fill in answers on lines starting with >

# 4. Generate the full plan (phase 2)
autodev plan

# 5. Run the loop
autodev run --max-iterations 20

# Check progress anytime
autodev status
```

## Commands

| Command | Description |
|---------|-------------|
| `autodev init <path>` | Scaffold autodev files into a repo |
| `autodev plan "<desc>"` | Phase 1: generate clarifying questions |
| `autodev plan` | Phase 2: generate SPEC, TASKS, CLAUDE.md |
| `autodev run` | Start the headless coding loop |
| `autodev run --max-iterations N` | Cap iterations |
| `autodev run --until-milestone` | Stop after first milestone completes |
| `autodev status` | Current milestone, recent progress, blocked tasks |
| `autodev pause` | Pause (state lives in files; just stop running) |
| `autodev resume` | Resume (alias for `run`) |

## How It Works

```
autodev plan  →  .autodev/SPEC.md        (project goals, tech stack, done criteria)
              →  .autodev/TASKS.md       (ordered backlog, milestones, acceptance criteria)
              →  .autodev/DECISIONS.md   (architecture decisions + rationale)
              →  CLAUDE.md               (rules, CHECK_COMMAND, never-do list)

autodev run   →  loop: claude --print "/next-task"
                 each iteration:
                   1. read context (SPEC, TASKS, last 20 PROGRESS entries)
                   2. pick top unchecked unblocked task
                   3. implement on branch autodev/<milestone>
                   4. run CHECK_COMMAND (up to 3 fix attempts)
                   5. write tests for acceptance criteria
                   6. commit + update TASKS.md + append PROGRESS.md
                   7. if milestone done → write REVIEW file, stop for human
```

## Files Created in Your Repo

```
your-repo/
├── CLAUDE.md                           ← project rules, build command, conventions
├── .autodev/
│   ├── SPEC.md                         ← one-page project spec
│   ├── TASKS.md                        ← ordered task backlog with milestones
│   ├── PROGRESS.md                     ← append-only iteration log
│   ├── DECISIONS.md                    ← architecture decisions
│   ├── QUESTIONS.md                    ← clarifying Q&A (planning phase)
│   ├── REVIEW-<milestone>.md           ← milestone summary (auto-generated)
│   └── logs/                           ← per-iteration Claude output
├── .claude/
│   ├── commands/next-task.md           ← the iteration slash command
│   └── settings.json                   ← tool permissions allowlist/denylist
└── .git/hooks/pre-commit               ← blocks commits if CHECK_COMMAND fails
```

## Steering the Agent

**Add or reorder tasks:** Edit `.autodev/TASKS.md` directly. The agent always picks the first unchecked unblocked task.

**Change conventions:** Edit `CLAUDE.md`. The agent reads it at the start of every iteration.

**Unblock a task:** Edit the BLOCKED marker in `TASKS.md` with guidance, then remove the `~~strikethrough~~`.

**Add context mid-flight:** Append a note to `CLAUDE.md` or `.autodev/SPEC.md`. It'll be read next iteration.

**Run one iteration manually (interactive):**
```bash
cd your-repo
# In Claude Code terminal:
/next-task
```

**Use the loop skill (interactive):**
```
/loop /next-task
```

## Stop Conditions (headless)

The runner stops when:
- All tasks are done
- 2 consecutive tasks are BLOCKED
- A milestone completes (if `--until-milestone`)
- Max iterations reached
- Rate limit / usage cap hit (state is saved; re-run to continue)
- Human input needed (secrets, accounts, large deletions)

## Human Checkpoints

At each milestone end, autodev writes `.autodev/REVIEW-<milestone>.md` and stops. Review it, optionally open a PR, then `autodev run` to continue.

Whenever the agent needs credentials, payment info, external accounts, or needs to delete large amounts of existing code, it writes to `.autodev/QUESTIONS.md` and stops.

## Alternative Runner (Node.js)

For more robust error handling across platforms:

```bash
node /path/to/autodev/headless/runner.js --repo ./my-project --max-iterations 20
```

## Troubleshooting

**"No .autodev/ directory found"** — Run `autodev init <repo-path>` first.

**Tasks stuck / always BLOCKED** — Check `.autodev/TASKS.md` for BLOCKED entries. The agent records the reason. Fix the underlying issue or rewrite the task.

**CHECK_COMMAND not running** — Make sure `CLAUDE.md` has a line `CHECK_COMMAND: <command>` with no `<` or `>` placeholders.

**Agent is drifting / doing extra work** — Add a "Never Do" rule to `CLAUDE.md` or narrow the task description in `TASKS.md`.

**Want to restart planning** — Delete `.autodev/SPEC.md` and `.autodev/QUESTIONS.md`, then run `autodev plan "<description>"` again.

## Requirements

- [Claude Code CLI](https://claude.ai/code) (`claude` in PATH)
- bash 3.2+ (macOS or Linux)
- git
- Your project's toolchain (Rust/cargo, Node/npm, Python, Go, etc.)
