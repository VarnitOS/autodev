#!/usr/bin/env bash
# autodev run — headless iteration loop

cmd_run() {
  local max_iter=50
  local until_milestone=false
  local repo_path

  while [[ $# -gt 0 ]]; do
    case "$1" in
      --max-iterations|-n) max_iter="$2"; shift 2 ;;
      --until-milestone)   until_milestone=true; shift ;;
      --repo)              AUTODEV_REPO="$2"; shift 2 ;;
      *) die "Unknown option: $1" ;;
    esac
  done

  require_claude
  repo_path=$(find_repo)

  [ -f "$repo_path/.autodev/TASKS.md" ]  || die "No TASKS.md found. Run 'autodev plan' first."
  [ -f "$repo_path/.autodev/SPEC.md" ]   || die "No SPEC.md found. Run 'autodev plan' first."
  [ -f "$repo_path/CLAUDE.md" ]          || die "No CLAUDE.md found. Run 'autodev plan' first."

  mkdir -p "$repo_path/.autodev/logs"

  header "autodev run — $repo_path"
  info "Max iterations: $max_iter  |  Until milestone: $until_milestone"
  echo ""

  local iter=0
  local consecutive_blocked=0
  local start_time
  start_time=$(date +%s)

  while [ "$iter" -lt "$max_iter" ]; do
    iter=$((iter + 1))
    local ts
    ts=$(date '+%Y%m%d-%H%M%S')
    local log="$repo_path/.autodev/logs/iter-${ts}-${iter}.log"

    header "=== Iteration $iter / $max_iter ==="

    # Run one iteration via the /next-task slash command
    local output exit_code
    set +e
    output=$(cd "$repo_path" && claude --print "/next-task" 2>&1 | tee "$log")
    exit_code=$?
    set -e

    # Print the last few lines of Claude's output for visibility
    echo "$output" | grep -E "^(TASK|AUTODEV_|ITERATION|BLOCKED|STATUS):" | head -10 || true

    # --- Parse stop conditions ---

    # Rate limit / API error
    if [ "$exit_code" -ne 0 ] && echo "$output" | grep -qi "rate.limit\|quota\|429\|usage"; then
      warn "Rate limit or usage cap hit. Saving state and stopping."
      _append_progress "$repo_path" "PAUSED: Rate limit at iteration $iter. Resume with: autodev run"
      break
    fi

    # All done
    if echo "$output" | grep -q "AUTODEV_STATUS: DONE\|ALL_TASKS_COMPLETE\|STATUS: ALL_TASKS_COMPLETE"; then
      echo ""
      success "All tasks complete!"
      _print_summary "$repo_path" "$iter" "$start_time"
      break
    fi

    # All blocked
    if echo "$output" | grep -q "AUTODEV_STATUS: BLOCKED\|ALL_BLOCKED\|STATUS: ALL_BLOCKED"; then
      consecutive_blocked=$((consecutive_blocked + 1))
      warn "Task blocked (consecutive: $consecutive_blocked)"
      if [ "$consecutive_blocked" -ge 2 ]; then
        warn "2 consecutive blocked tasks — stopping. Check .autodev/TASKS.md for BLOCKED entries."
        break
      fi
      continue
    fi

    # Milestone complete
    if echo "$output" | grep -q "AUTODEV_STATUS: MILESTONE_COMPLETE\|STATUS: MILESTONE_COMPLETE"; then
      local milestone_name
      milestone_name=$(echo "$output" | grep "MILESTONE_COMPLETE" | sed 's/.*MILESTONE_COMPLETE: //' | head -1)
      echo ""
      success "Milestone complete: $milestone_name"
      consecutive_blocked=0
      if $until_milestone; then
        info "--until-milestone set. Stopping after milestone."
        _print_summary "$repo_path" "$iter" "$start_time"
        break
      fi
      info "Continuing to next milestone..."
      continue
    fi

    # Human input needed
    if echo "$output" | grep -q "AUTODEV_STATUS: NEEDS_HUMAN\|QUESTIONS_WRITTEN"; then
      warn "Human input required. Check .autodev/QUESTIONS.md"
      info "Answer the questions, then run: autodev run"
      break
    fi

    # Normal completion
    if echo "$output" | grep -q "AUTODEV_STATUS: ITERATION_COMPLETE"; then
      local task_name
      task_name=$(echo "$output" | grep "AUTODEV_TASK:" | sed 's/AUTODEV_TASK: //' | head -1)
      local result
      result=$(echo "$output" | grep "AUTODEV_RESULT:" | sed 's/AUTODEV_RESULT: //' | head -1)
      success "Iteration $iter done — $task_name ($result)"
      consecutive_blocked=0
      continue
    fi

    # Non-zero exit without recognized status
    if [ "$exit_code" -ne 0 ]; then
      warn "Claude exited with code $exit_code. Log: $log"
      consecutive_blocked=$((consecutive_blocked + 1))
      [ "$consecutive_blocked" -ge 3 ] && { warn "3 consecutive errors — stopping."; break; }
    else
      consecutive_blocked=0
    fi

  done

  if [ "$iter" -ge "$max_iter" ]; then
    info "Reached max iterations ($max_iter). Run 'autodev run' to continue."
  fi

  echo ""
  info "Logs at: $repo_path/.autodev/logs/"
  info "Status:  autodev status"
}

_append_progress() {
  local repo_path="$1"
  local message="$2"
  echo "" >> "$repo_path/.autodev/PROGRESS.md"
  echo "---" >> "$repo_path/.autodev/PROGRESS.md"
  echo "## $(date -u '+%Y-%m-%dT%H:%M:%SZ') $message" >> "$repo_path/.autodev/PROGRESS.md"
}

_print_summary() {
  local repo_path="$1"
  local iterations="$2"
  local start_time="$3"
  local elapsed=$(( $(date +%s) - start_time ))
  local done_count
  done_count=$(grep -c "^\- \[x\]" "$repo_path/.autodev/TASKS.md" 2>/dev/null || echo 0)
  local total_count
  total_count=$(grep -c "^\- \[" "$repo_path/.autodev/TASKS.md" 2>/dev/null || echo 0)
  echo ""
  header "Summary"
  echo "  Iterations run : $iterations"
  echo "  Tasks complete : $done_count / $total_count"
  echo "  Elapsed        : ${elapsed}s"
  echo ""
}
