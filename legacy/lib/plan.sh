#!/usr/bin/env bash
# autodev plan — generate project plan via Claude

cmd_plan() {
  local description="${1:-}"
  local repo_path="${AUTODEV_REPO:-$(pwd)}"

  require_claude
  [ -d "$repo_path/.autodev" ] || die "Run 'autodev init $repo_path' first."

  local spec="$repo_path/.autodev/SPEC.md"
  local questions="$repo_path/.autodev/QUESTIONS.md"

  # Idempotence: if fully planned, bail (unless --force)
  if [ -f "$spec" ] && grep -q "^## Goals" "$spec" && ! grep -q "^(pending)" "$spec"; then
    info "Plan already exists. To regenerate, delete .autodev/SPEC.md and re-run."
    info "Or edit .autodev/TASKS.md directly to adjust scope."
    return 0
  fi

  # Phase 2: QUESTIONS.md exists → generate full plan
  if [ -f "$questions" ]; then
    info "QUESTIONS.md found — generating full plan..."
    _plan_phase2 "$repo_path" "$description"
    return
  fi

  # Phase 1: generate questions
  if [ -n "$description" ]; then
    info "Generating clarifying questions for: \"$description\""
    _plan_phase1 "$repo_path" "$description"
    return
  fi

  die "Usage: autodev plan \"<project description>\"\nAfter answering .autodev/QUESTIONS.md, run: autodev plan"
}

_plan_phase1() {
  local repo_path="$1"
  local description="$2"

  local prompt
  prompt=$(cat <<PROMPT
You are autodev's planning assistant. A developer wants to build:

  "$description"

Before generating a full plan, ask up to 5 targeted clarifying questions.

Write the file .autodev/QUESTIONS.md using the Write tool with EXACTLY this structure:

\`\`\`markdown
# autodev Planning Questions

Project: $description

## Questions

1. **Tech stack / language**: <specific question about language, framework, runtime>
   >

2. **Persistence**: <question about data storage — file, DB, in-memory, etc.>
   >

3. **Interface**: <question about CLI/API/web/TUI, key interactions>
   >

4. **Scale / scope**: <question bounding the MVP — what's explicitly out of scope>
   >

5. **Testing**: <question about test framework, coverage expectations>
   >

## Notes
(autodev will read the answers above > lines to generate the full plan)
\`\`\`

Write ONLY .autodev/QUESTIONS.md. Do not create any other files.
After writing, output exactly: QUESTIONS_WRITTEN
PROMPT
)

  local log="$repo_path/.autodev/logs/plan-phase1-$(date +%Y%m%d-%H%M%S).log"
  mkdir -p "$repo_path/.autodev/logs"

  local output
  output=$(cd "$repo_path" && claude --print "$prompt" 2>&1 | tee "$log")

  if grep -q "QUESTIONS_WRITTEN" <<< "$output"; then
    echo ""
    success "Questions written to .autodev/QUESTIONS.md"
    echo ""
    echo "  Fill in your answers on the lines starting with >"
    echo "  Then run: autodev plan"
    echo ""
  else
    warn "Unexpected output — check $log"
    echo "$output" | tail -5
  fi
}

_plan_phase2() {
  local repo_path="$1"
  local description="${2:-}"

  local prompt
  prompt=$(cat <<'PROMPT'
You are autodev's planning assistant. Read .autodev/QUESTIONS.md to understand the project and the developer's answers (lines starting with >).

Generate FOUR files using the Write tool. Be thorough and specific — the coding agent will follow these files exactly.

---

FILE 1: .autodev/SPEC.md

Structure:
```markdown
# autodev Specification

## Project Description
One paragraph — what this is and why it matters.

## Goals
Bullet list of 3–6 concrete outcomes.

## Non-Goals
Bullet list of what is explicitly out of scope.

## Tech Stack
Language, framework, key libraries — with one-line reasoning for each choice.

## Definition of Done
Bulleted acceptance criteria for the whole project to be considered complete.
```

---

FILE 2: .autodev/TASKS.md

Rules for tasks:
- Each task takes <1 hour to implement
- Each task has clear acceptance criteria and ONE test to prove it
- Tasks are ordered: each can be built given only previously-completed tasks
- Group into milestones of 3–8 tasks each
- Format exactly:

```markdown
# Tasks

## Milestone 1: <Name>
- [ ] <Task name> — Acceptance: <criterion>. Test: `<command or describe>`
- [ ] <Task name> — Acceptance: <criterion>. Test: `<command or describe>`
...

## Milestone 2: <Name>
...
```

Create enough tasks to fully implement the project (aim for 8–15 total).

---

FILE 3: .autodev/DECISIONS.md

```markdown
# Architecture Decisions

## ADR-001: <Title>
**Decision:** <What was chosen>
**Rationale:** <Why — tradeoffs considered>
**Consequences:** <What this means for implementation>

(one ADR per major tech choice)
```

---

FILE 4: CLAUDE.md

```markdown
# Project Rules

## Build & Test
CHECK_COMMAND: <single command that runs lint + tests + build, e.g. cargo test --all>

## Conventions
- <style/naming rule>
- <file organization rule>
- <error handling rule>

## Never Do
- Never commit directly to main
- Never use git push --force
- Never delete files outside the repository
- Never add dependencies not in the lockfile without asking
- <project-specific never-do items>

## Branch Strategy
- Feature branch: autodev/<milestone-slug>
- Merge to main only at milestone boundaries
```

Detect CHECK_COMMAND from the tech stack:
- Rust → `cargo test --all`
- Node.js/TypeScript → `npm test` (or `npm run lint && npm test`)
- Python → `pytest` (or `python -m pytest`)
- Go → `go test ./...`
- Other → infer from project type

---

After writing all four files, output:
PLAN_GENERATED: <N> tasks across <M> milestones
PROMPT
)

  local log="$repo_path/.autodev/logs/plan-phase2-$(date +%Y%m%d-%H%M%S).log"
  mkdir -p "$repo_path/.autodev/logs"

  local output
  output=$(cd "$repo_path" && claude --print "$prompt" 2>&1 | tee "$log")

  if grep -q "PLAN_GENERATED" <<< "$output"; then
    local summary
    summary=$(grep "PLAN_GENERATED" <<< "$output" | head -1)
    echo ""
    success "$summary"
    echo ""
    echo "  Files created:"
    [ -f "$repo_path/.autodev/SPEC.md" ]      && echo "    .autodev/SPEC.md"
    [ -f "$repo_path/.autodev/TASKS.md" ]     && echo "    .autodev/TASKS.md"
    [ -f "$repo_path/.autodev/DECISIONS.md" ] && echo "    .autodev/DECISIONS.md"
    [ -f "$repo_path/CLAUDE.md" ]             && echo "    CLAUDE.md"
    echo ""
    echo "  Run: autodev run --max-iterations 20"
    echo ""
  else
    warn "Plan generation may have been incomplete — check $log"
    echo "$output" | tail -10
  fi
}
