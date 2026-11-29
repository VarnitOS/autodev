#!/usr/bin/env bash
# autodev status — show current progress

cmd_status() {
  local repo_path
  repo_path=$(find_repo)

  header "autodev status — $repo_path"
  echo ""

  # --- Current milestone ---
  if [ -f "$repo_path/.autodev/TASKS.md" ]; then
    _show_milestones "$repo_path/.autodev/TASKS.md"
  else
    warn "No TASKS.md — run 'autodev plan' first"
  fi

  # --- Current branch ---
  local branch
  branch=$(git -C "$repo_path" branch --show-current 2>/dev/null || echo "unknown")
  echo "  Branch : $branch"
  echo ""

  # --- Recent progress (last 5 entries) ---
  if [ -f "$repo_path/.autodev/PROGRESS.md" ]; then
    _show_recent_progress "$repo_path/.autodev/PROGRESS.md"
  fi

  # --- Blocked tasks ---
  if [ -f "$repo_path/.autodev/TASKS.md" ]; then
    _show_blocked "$repo_path/.autodev/TASKS.md"
  fi

  # --- Pending questions ---
  if [ -f "$repo_path/.autodev/QUESTIONS.md" ]; then
    echo "  Questions pending: .autodev/QUESTIONS.md"
    echo ""
  fi
}

_show_milestones() {
  local tasks_file="$1"

  local current_milestone=""
  local milestone_total=0
  local milestone_done=0
  local found_current=false

  while IFS= read -r line; do
    if [[ "$line" =~ ^"## Milestone" ]]; then
      if $found_current; then break; fi
      current_milestone="$line"
      milestone_total=0
      milestone_done=0
    elif [[ "$line" =~ ^"- ["  ]]; then
      milestone_total=$((milestone_total + 1))
      if [[ "$line" =~ ^"- [x]" ]]; then
        milestone_done=$((milestone_done + 1))
      else
        found_current=true
      fi
    fi
  done < "$tasks_file"

  local ms_name
  ms_name=$(echo "$current_milestone" | sed 's/## //')

  echo "  Milestone : $ms_name"
  echo "  Progress  : $milestone_done / $milestone_total tasks complete"
  echo ""

  # Show tasks in current milestone
  local in_ms=false
  local shown=0
  while IFS= read -r line; do
    if [[ "$line" =~ ^"## Milestone" ]]; then
      $in_ms && break
      [[ "$line" == "$current_milestone" ]] && in_ms=true
    elif $in_ms && [[ "$line" =~ ^"- [" ]]; then
      local icon="  "
      [[ "$line" =~ ^"- [x]" ]] && icon="✓" || icon="○"
      local task
      task=$(echo "$line" | sed 's/^- \[.\] //' | cut -d'—' -f1 | xargs)
      [[ "$line" =~ BLOCKED ]] && icon="✗"
      printf "  %s %s\n" "$icon" "$task"
      shown=$((shown + 1))
    fi
  done < "$tasks_file"
  echo ""
}

_show_recent_progress() {
  local progress_file="$1"

  echo "  Recent progress (last 5):"

  # Extract last 5 ## entries
  grep "^## " "$progress_file" | grep -v "^## History" | tail -5 | while IFS= read -r line; do
    local entry
    entry=$(echo "$line" | sed 's/^## //' | sed 's/T[0-9:]*Z//')
    echo "    • $entry"
  done
  echo ""
}

_show_blocked() {
  local tasks_file="$1"
  local blocked
  blocked=$(grep "BLOCKED:" "$tasks_file" 2>/dev/null || true)

  if [ -n "$blocked" ]; then
    echo "  Blocked tasks:"
    echo "$blocked" | while IFS= read -r line; do
      local task reason
      task=$(echo "$line" | sed 's/^- \[.\] ~~\(.*\)~~ BLOCKED:.*/\1/')
      reason=$(echo "$line" | sed 's/.*BLOCKED: //')
      echo "    ✗ $task"
      echo "      ↳ $reason"
    done
    echo ""
  fi
}
