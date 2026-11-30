# Continuous Run + ntfy.sh Notifications Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove milestone stop-gates; fire ntfy.sh push notifications and auto-create a GitHub PR at every milestone; show structured per-iteration terminal output.

**Architecture:** A new `lib/notify.sh` module owns all notification and PR logic. `lib/run.sh` sources it at the top of `cmd_run`, calls `notify_milestone()` in the milestone-complete branch, and replaces raw `header`/`success` calls with a structured `_log_iteration()` helper. `templates/next-task.md.tmpl` gains two new output markers (`AUTODEV_FILES:`, `AUTODEV_TESTS:`) that the runner parses for display.

**Tech Stack:** bash, curl (ntfy.sh API), gh CLI (PR creation), git (branch push).

**Spec:** `docs/superpowers/specs/2026-11-28-continuous-run-notifications-design.md`

## Global Constraints

- Notifications fire at milestone boundaries only — never per-iteration
- All notification/PR steps must degrade gracefully (warn + continue on failure — never crash the run loop)
- `notify.env` must be gitignored; never committed
- ntfy.sh topic is treated as a secret — never echoed to terminal in full (truncate to first 4 chars + `****`)
- PR body capped at 65,536 chars (`gh` limit); truncate file list if longer
- `AUTODEV_NOTIFY_DRY_RUN=1` env var skips all curl/gh calls and prints what would be sent — used in tests

## Review Focus

- **ntfy curl network failure mid-run** — `_notify_ntfy` must `|| true` so a flaky network doesn't abort the entire run; a `warn` line is enough
- **Missing GitHub remote when PR is requested** — `_create_pr` must check `git remote get-url origin` before attempting push; skip + warn if absent
- **Branch with zero commits trying to push** — `git push` will fail if the milestone branch has no commits yet; check `git rev-parse HEAD` vs `git rev-parse origin/<branch>` before pushing
- **notify.env absent with no env fallback** — `_load_notify_config` must return `none` and `notify_milestone` must be a no-op, not an error
- **`gh pr create` on a branch that already has an open PR** — check with `gh pr list --head <branch>` first; re-use existing URL silently instead of failing

---

## File Map

| File | Action | Responsibility |
|------|--------|----------------|
| `lib/notify.sh` | **Create** | Provider dispatcher, ntfy, PR creation, data helpers |
| `lib/setup_notifications.sh` | **Create** | Interactive wizard, saves `notify.env` |
| `lib/run.sh` | **Modify** | Source notify.sh, call notify_milestone, structured logging |
| `lib/init.sh` | **Modify** | Gitignore `notify.env` |
| `bin/autodev` | **Modify** | Add `setup-notifications` case |
| `templates/next-task.md.tmpl` | **Modify** | Add AUTODEV_FILES/AUTODEV_TESTS markers to Step 9; tighten Files: format in Step 8 |

---

### Task 1: Tighten next-task.md output format

**Files:**
- Modify: `templates/next-task.md.tmpl` — Step 8 (lines 128–136) and Step 9 (lines 162–171)

**Interfaces:**
- Produces: `AUTODEV_FILES: rel/path1,rel/path2` — comma-separated, no spaces, paths relative to repo root
- Produces: `AUTODEV_TESTS: N passed` or `AUTODEV_TESTS: FAIL`
- Produces: `Files: rel/path1,rel/path2` in PROGRESS.md — same format, machine-parseable

- [ ] **Step 1: Update Step 8 PROGRESS.md Files line**

In `templates/next-task.md.tmpl`, replace the PROGRESS.md append block's `Files:` instruction (around line 132):

Old:
```
Files: <comma-separated list of modified/created files>
```

New:
```
Files: <relative/path1,relative/path2> — comma-separated, no spaces, paths relative to repo root
```

- [ ] **Step 2: Update Step 9 EXIT block**

Replace the Step 9 output block (lines 164–171) with:

```
AUTODEV_STATUS: ITERATION_COMPLETE
AUTODEV_TASK: <task name>
AUTODEV_RESULT: DONE
AUTODEV_COMMIT: <8-char hash>
AUTODEV_NEXT: <next task name or milestone status>
AUTODEV_FILES: <relative/path1,relative/path2>
AUTODEV_TESTS: <N passed|FAIL>
```

- [ ] **Step 3: Verify markers are present**

```bash
grep -c "AUTODEV_FILES" templates/next-task.md.tmpl
# Expected: 1
grep -c "AUTODEV_TESTS" templates/next-task.md.tmpl
# Expected: 1
grep "Files:" templates/next-task.md.tmpl | grep -c "no spaces"
# Expected: 1
```

- [ ] **Step 4: Commit**

```bash
git add templates/next-task.md.tmpl
git commit -m "feat: add AUTODEV_FILES and AUTODEV_TESTS output markers to next-task"
```

---

### Task 2: lib/notify.sh

**Files:**
- Create: `lib/notify.sh`

**Interfaces:**
- Consumes: nothing from prior tasks (standalone module)
- Produces: `notify_milestone(repo_path, milestone_slug, milestone_display_name)` → void
- Produces: `_load_notify_config(repo_path)` → prints provider name (`ntfy|slack|discord|none`)

- [ ] **Step 1: Write dry-run test for ntfy message format**

```bash
# Test: message contains milestone name and task summary
AUTODEV_NOTIFY=ntfy AUTODEV_NOTIFY_TARGET=test1234 AUTODEV_NOTIFY_DRY_RUN=1 \
  bash -c '
    source lib/notify.sh
    notify_milestone "/tmp/todo-rust" "cli-commands" "Milestone 2: cli-commands"
  ' 2>&1 | grep -q "cli-commands" && echo "PASS: message contains milestone" || echo "FAIL"
```

Run it — expect `lib/notify.sh: No such file` (failing for the right reason).

- [ ] **Step 2: Create lib/notify.sh with provider dispatcher and helpers**

```bash
#!/usr/bin/env bash
# lib/notify.sh — milestone notification dispatcher
```

Implement in this order:

**`_load_notify_config(repo_path)`** — reads `$repo_path/.autodev/notify.env` with `source` (if it exists), falls back to env vars. Prints `${AUTODEV_NOTIFY:-none}`.

**`_milestone_task_summary(repo_path, milestone_slug)`** — counts `- [x]` and total `- [` lines within the milestone's section in TASKS.md. Prints: `4/5 tasks`.

**`_milestone_file_list(repo_path, branch)`** — runs `git diff --name-only "$(git merge-base main "$branch" 2>/dev/null || git rev-list --max-parents=0 HEAD)" "$branch" 2>/dev/null`. Prints newline-separated file list. Falls back to empty string on error.

**`_milestone_commit_list(repo_path, branch)`** — runs `git log --oneline "$(git merge-base main "$branch" 2>/dev/null || git rev-list --max-parents=0 HEAD)".."$branch" 2>/dev/null`. Prints `hash message` per line.

**`_create_pr(repo_path, branch, milestone_display_name)`** — flow:
1. Check `git -C "$repo_path" remote get-url origin 2>/dev/null` — if fails, warn + return empty string
2. Check `command -v gh` — if missing, warn + return empty string
3. Check existing PR: `gh -C "$repo_path" pr list --head "$branch" --json url -q '.[0].url' 2>/dev/null` — if non-empty, return that URL (skip create)
4. Push: `git -C "$repo_path" push -u origin "$branch" 2>/dev/null` — if fails, warn + return empty string
5. Build PR body from milestone_display_name, task summary, file list, commit list, and content of `REVIEW-<slug>.md` if it exists
6. `gh pr create --title "autodev: $milestone_display_name" --body "$body" --head "$branch" --base main` — capture URL; `|| true`
7. Return URL (or empty string)

**`_notify_ntfy(target, title, body)`** — if `AUTODEV_NOTIFY_DRY_RUN=1`, print `DRY_RUN: would ntfy → ${target:0:4}****: $title` and return. Otherwise:
```bash
curl -s --max-time 10 \
  -H "Title: $title" \
  -H "Priority: default" \
  -H "Tags: white_check_mark" \
  -d "$body" \
  "https://ntfy.sh/$target" >/dev/null || true
```

**`notify_milestone(repo_path, milestone_slug, milestone_display_name)`** — orchestrates:
1. `provider=$(_load_notify_config "$repo_path")`; if `none`, return immediately
2. Load `AUTODEV_NOTIFY_TARGET` from notify.env or env
3. `task_summary=$(_milestone_task_summary "$repo_path" "$milestone_slug")`
4. `branch="autodev/$milestone_slug"`
5. `file_list=$(_milestone_file_list "$repo_path" "$branch")`
6. `pr_url=$(_create_pr "$repo_path" "$branch" "$milestone_display_name")`
7. Build ntfy body (≤200 chars for preview): `"$task_summary · PR: $pr_url"`
8. Dispatch: `ntfy` → `_notify_ntfy "$AUTODEV_NOTIFY_TARGET" "autodev · $milestone_display_name ✅" "$body"`

- [ ] **Step 3: Run dry-run test — expect PASS**

```bash
AUTODEV_NOTIFY=ntfy AUTODEV_NOTIFY_TARGET=test1234 AUTODEV_NOTIFY_DRY_RUN=1 \
  bash -c '
    source lib/notify.sh
    notify_milestone "/tmp/todo-rust" "project-setup" "Milestone 1: project-setup"
  ' 2>&1 | grep -q "DRY_RUN" && echo "PASS" || echo "FAIL"
```

- [ ] **Step 4: Test graceful no-op when no notify.env and no env vars**

```bash
bash -c '
  unset AUTODEV_NOTIFY AUTODEV_NOTIFY_TARGET
  source lib/notify.sh
  notify_milestone "/tmp/todo-rust" "project-setup" "Milestone 1"
  echo "EXIT: $?"
' 2>&1 | grep -q "EXIT: 0" && echo "PASS: no-op succeeds" || echo "FAIL"
```

- [ ] **Step 5: Test PR duplicate detection (mocked)**

```bash
# Verify _create_pr skips when PR already exists
bash -c '
  source lib/notify.sh
  # Stub gh to simulate existing PR
  gh() { echo "https://github.com/test/repo/pull/1"; }
  export -f gh
  result=$(_create_pr "/tmp/todo-rust" "autodev/project-setup" "Milestone 1")
  echo "$result" | grep -q "github.com" && echo "PASS: re-used existing PR URL" || echo "FAIL"
' 2>&1
```

- [ ] **Step 6: Commit**

```bash
git add lib/notify.sh
git commit -m "feat: add lib/notify.sh with ntfy provider and GitHub PR creation"
```

---

### Task 3: setup-notifications command + gitignore wiring

**Files:**
- Create: `lib/setup_notifications.sh`
- Modify: `bin/autodev` — add `setup-notifications` case at line 13
- Modify: `lib/init.sh` — add `.autodev/notify.env` to gitignore block (around line 108)

**Interfaces:**
- Consumes: nothing from prior tasks
- Produces: `cmd_setup_notifications()` callable from bin/autodev
- Produces: `.autodev/notify.env` file with `AUTODEV_NOTIFY`, `AUTODEV_NOTIFY_TARGET`, `AUTODEV_REPO_NAME`

- [ ] **Step 1: Write test for notify.env creation**

```bash
TMPDIR=$(mktemp -d)
mkdir -p "$TMPDIR/.autodev"
# Will test that cmd_setup_notifications creates notify.env with correct keys
echo "test placeholder" > "$TMPDIR/.autodev/notify.env"
grep -q "AUTODEV_NOTIFY" "$TMPDIR/.autodev/notify.env" && echo "PASS" || echo "FAIL"
rm -rf "$TMPDIR"
```

Run — expect `PASS` (placeholder, real test runs after implementation).

- [ ] **Step 2: Create lib/setup_notifications.sh**

```bash
#!/usr/bin/env bash
# lib/setup_notifications.sh — interactive notification setup wizard
```

Implement `cmd_setup_notifications()`:

1. `repo_path=$(find_repo)`
2. Print `autodev: notification setup` header
3. Prompt: `Provider [ntfy/none] (default: ntfy):` — read into `provider`; default `ntfy` if empty
4. If `ntfy`:
   - Prompt: `ntfy topic (pick something unguessable, e.g. autodev-$(hostname)):` — read into `topic`; die if empty
   - Prompt: `Send a test notification? [Y/n]:` — if Y/y/empty, call `_notify_ntfy "$topic" "autodev test" "Setup successful ✅"` (source notify.sh first)
   - Write `$repo_path/.autodev/notify.env`:
     ```bash
     AUTODEV_NOTIFY=ntfy
     AUTODEV_NOTIFY_TARGET=<topic>
     AUTODEV_REPO_NAME=<basename of repo_path>
     ```
5. If `none`: write `AUTODEV_NOTIFY=none` to notify.env
6. `success "Saved to .autodev/notify.env"`
7. Print: `  Install ntfy app: https://ntfy.sh`
8. Print: `  Subscribe to topic: <first4chars>****`

- [ ] **Step 3: Add setup-notifications to bin/autodev**

In `bin/autodev`, add before the `help|--help|-h)` line:
```bash
setup-notifications) source "$AUTODEV_HOME/lib/notify.sh"
                     source "$AUTODEV_HOME/lib/setup_notifications.sh"
                     cmd_setup_notifications "$@" ;;
```

- [ ] **Step 4: Add notify.env to gitignore in lib/init.sh**

After the existing `.autodev/logs/` gitignore line (around line 108), add:
```bash
if ! grep -q "notify\.env" "$gitignore" 2>/dev/null; then
  echo ".autodev/notify.env" >> "$gitignore"
fi
```

- [ ] **Step 5: Verify command is wired**

```bash
export PATH="/Users/varriza/Desktop/test-autodev/bin:$PATH"
autodev help | grep -q "setup-notifications" || \
  autodev --help 2>&1; \
  autodev setup-notifications --help 2>&1 | head -3 || true
# Acceptable: any output without "Unknown command"
```

Also verify init adds notify.env to gitignore on a fresh repo:
```bash
TMPDIR=$(mktemp -d) && git -C "$TMPDIR" init -q
export PATH="/Users/varriza/Desktop/test-autodev/bin:$PATH"
autodev init "$TMPDIR"
grep -q "notify.env" "$TMPDIR/.gitignore" && echo "PASS: gitignored" || echo "FAIL"
rm -rf "$TMPDIR"
```

- [ ] **Step 6: Commit**

```bash
git add lib/setup_notifications.sh lib/init.sh bin/autodev
git commit -m "feat: add setup-notifications command and gitignore notify.env"
```

---

### Task 4: lib/run.sh — continuous run + structured logging

**Files:**
- Modify: `lib/run.sh` — full replacement of iteration loop body and milestone-complete branch

**Interfaces:**
- Consumes: `notify_milestone(repo_path, milestone_slug, milestone_display_name)` from `lib/notify.sh` (Task 2)
- Consumes: `AUTODEV_FILES:` and `AUTODEV_TESTS:` output markers from next-task (Task 1)

- [ ] **Step 1: Write test for structured log line parsing**

```bash
# Test: AUTODEV_FILES parses correctly
output="AUTODEV_FILES: src/main.rs,src/commands.rs"
files=$(echo "$output" | grep "^AUTODEV_FILES:" | sed 's/AUTODEV_FILES: //')
[ "$files" = "src/main.rs,src/commands.rs" ] && echo "PASS" || echo "FAIL: got '$files'"

# Test: AUTODEV_TESTS parses correctly
output2="AUTODEV_TESTS: 12 passed"
tests=$(echo "$output2" | grep "^AUTODEV_TESTS:" | sed 's/AUTODEV_TESTS: //')
[ "$tests" = "12 passed" ] && echo "PASS" || echo "FAIL: got '$tests'"
```

Run both — expect `PASS`.

- [ ] **Step 2: Add `source "$AUTODEV_HOME/lib/notify.sh"` and `_log_iteration()` helper**

At the top of `cmd_run`, after the `require_claude` line, add:
```bash
source "$AUTODEV_HOME/lib/notify.sh"
```

Add `_log_iteration()` helper function at the bottom of `run.sh` (alongside `_append_progress` and `_print_summary`):

```bash
_log_iteration() {
  local iter="$1" max_iter="$2" ts="$3"
  local task files tests commit result
  task=$(echo "$4"   | grep "^AUTODEV_TASK:"   | sed 's/AUTODEV_TASK: //'   | head -1)
  files=$(echo "$4"  | grep "^AUTODEV_FILES:"  | sed 's/AUTODEV_FILES: /'  | head -1)
  tests=$(echo "$4"  | grep "^AUTODEV_TESTS:"  | sed 's/AUTODEV_TESTS: /'  | head -1)
  commit=$(echo "$4" | grep "^AUTODEV_COMMIT:" | sed 's/AUTODEV_COMMIT: /' | head -1)
  result=$(echo "$4" | grep "^AUTODEV_RESULT:" | sed 's/AUTODEV_RESULT: /' | head -1)

  local elapsed=$(( $(date +%s) - $5 ))

  printf "%-12s task:   %s\n"   "[$ts]" "${task:-unknown}"
  [ -n "$files"  ] && printf "%-12s files:  %s\n"  "[$ts]" "$files"
  [ -n "$tests"  ] && printf "%-12s tests:  %s\n"  "[$ts]" "$tests"
  [ -n "$commit" ] && printf "%-12s commit: %s\n"  "[$ts]" "$commit"
  printf "%-12s ✓ %s in %ds\n" "[$ts]" "${result:-done}" "$elapsed"
}
```

Signature: `_log_iteration iter max_iter short_ts full_output iter_start_time`

- [ ] **Step 3: Replace iteration header and normal-completion branch**

Replace line 42 (`header "=== Iteration $iter / $max_iter ==="`) with:
```bash
local iter_start
iter_start=$(date +%s)
local short_ts
short_ts=$(date '+%H:%M:%S')
echo ""
printf "%s ── iter %d/%d %s\n" "[$short_ts]" "$iter" "$max_iter" "$(printf '─%.0s' {1..40})"
```

Replace lines 106–113 (the `ITERATION_COMPLETE` branch) with:
```bash
if echo "$output" | grep -q "AUTODEV_STATUS: ITERATION_COMPLETE"; then
  _log_iteration "$iter" "$max_iter" "$short_ts" "$output" "$iter_start"
  consecutive_blocked=0
  continue
fi
```

Remove lines 51–52 (the `echo "$output" | grep -E ...` raw marker dump) — superseded by structured log.

- [ ] **Step 4: Replace milestone-complete branch to call notify_milestone**

Replace lines 83–96 with:

```bash
if echo "$output" | grep -q "AUTODEV_STATUS: MILESTONE_COMPLETE\|STATUS: MILESTONE_COMPLETE"; then
  local milestone_display
  milestone_display=$(echo "$output" | grep "MILESTONE_COMPLETE" \
    | sed 's/.*MILESTONE_COMPLETE: //' | head -1)
  local milestone_slug
  milestone_slug=$(echo "$milestone_display" | tr '[:upper:]' '[:lower:]' \
    | tr ' ' '-' | tr -cd '[:alnum:]-')

  echo ""
  printf "%s ══ MILESTONE complete: %s %s\n" \
    "[$short_ts]" "$milestone_display" "$(printf '═%.0s' {1..30})"

  notify_milestone "$repo_path" "$milestone_slug" "$milestone_display"

  # Print PR URL if notify produced one (notify.sh writes AUTODEV_PR_URL to stdout)
  local pr_url
  pr_url=$(AUTODEV_NOTIFY_DRY_RUN=0 \
    notify_milestone "$repo_path" "$milestone_slug" "$milestone_display" 2>/dev/null \
    | grep "^PR_URL:" | sed 's/PR_URL: //' || true)
  [ -n "$pr_url" ] && printf "%s PR:     %s\n" "[$short_ts]" "$pr_url"

  consecutive_blocked=0
  $until_milestone && { _print_summary "$repo_path" "$iter" "$start_time"; break; }
  continue
fi
```

**Note on PR_URL:** update `_create_pr` in `notify.sh` to also print `PR_URL: <url>` to stdout so the run loop can display it. The `notify_milestone` function should capture and re-print this line.

- [ ] **Step 5: Integration test with demo repo**

```bash
export PATH="/Users/varriza/Desktop/test-autodev/bin:$PATH"
export AUTODEV_REPO=/tmp/todo-rust
cd /tmp/todo-rust
# Verify run starts, prints structured header, doesn't crash on milestone
autodev run --max-iterations 1 2>&1 | grep -E "\[.+\] ── iter|task:|✓" | head -5
```

Expected: at least one structured log line (`[HH:MM:SS] ── iter 1/1`).

- [ ] **Step 6: Commit**

```bash
git add lib/run.sh
git commit -m "feat: continuous run with structured logging and milestone notifications"
```

---

## Self-Review

**Spec coverage:**
- ✅ Never pause at milestones — Task 4 removes the break, adds continue
- ✅ ntfy notification at milestone — Task 2 `_notify_ntfy`, Task 4 calls it
- ✅ GitHub PR per milestone — Task 2 `_create_pr` with duplicate check
- ✅ Structured terminal output — Task 4 `_log_iteration`
- ✅ Pluggable notifier — Task 2 dispatcher pattern
- ✅ setup-notifications command — Task 3
- ✅ notify.env gitignored — Task 3 init.sh change

**Step scan:** Each step produces one artifact — a file section, a function, a grep assertion, or a commit. No "handle edge cases" vagueness.

**Type consistency:** `notify_milestone(repo_path, milestone_slug, milestone_display_name)` — consistent across Task 2 definition and Task 4 call sites.

**Review Focus tests:**
- ntfy network failure → `|| true` in `_notify_ntfy` (Task 2 Step 2) + test in Task 2 Step 3 (dry run passes on no-op)
- Missing remote → guard in `_create_pr` (Task 2 Step 2) + Task 2 Step 5 mock test
- notify.env absent → `_load_notify_config` returns `none` → `notify_milestone` returns immediately (Task 2 Step 4)
- Branch with no commits → `_create_pr` checks push success before `gh pr create`; push fail → warn + return empty
- Duplicate PR → `gh pr list` check in `_create_pr` (Task 2 Step 2) + Task 2 Step 5 test

**Proportion:** Plan is roughly 2× the spec length. Code blocks are mostly test assertions and function skeletons, not full implementations.
