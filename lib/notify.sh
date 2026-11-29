#!/usr/bin/env bash
# lib/notify.sh — milestone notification dispatcher

# _load_notify_config(repo_path)
# Reads $repo_path/.autodev/notify.env (if it exists), falls back to env vars.
# Prints the provider name: ntfy|slack|discord|none
_load_notify_config() {
  local repo_path="$1"
  local notify_env="$repo_path/.autodev/notify.env"
  if [ -f "$notify_env" ]; then
    # shellcheck source=/dev/null
    source "$notify_env"
  fi
  printf '%s\n' "${AUTODEV_NOTIFY:-none}"
}

# _milestone_task_summary(repo_path, milestone_slug)
# Counts completed and total tasks in the milestone's section of TASKS.md.
# Prints: "4/5 tasks"
_milestone_task_summary() {
  local repo_path="$1"
  local milestone_slug="$2"
  local tasks_file="$repo_path/.autodev/TASKS.md"

  if [ ! -f "$tasks_file" ]; then
    printf '0/0 tasks\n'
    return
  fi

  # Extract the section for the milestone and count tasks within it
  local in_section=0
  local done_count=0
  local total_count=0

  while IFS= read -r line; do
    # Detect section header matching the milestone slug
    if echo "$line" | grep -qiE "^## .*${milestone_slug}"; then
      in_section=1
      continue
    fi
    # Stop at the next section header (## or # at start)
    if [ "$in_section" -eq 1 ] && echo "$line" | grep -qE "^#+ "; then
      in_section=0
    fi
    if [ "$in_section" -eq 1 ]; then
      if echo "$line" | grep -q "^- \["; then
        total_count=$((total_count + 1))
        if echo "$line" | grep -q "^- \[x\]"; then
          done_count=$((done_count + 1))
        fi
      fi
    fi
  done < "$tasks_file"

  printf '%d/%d tasks\n' "$done_count" "$total_count"
}

# _milestone_file_list(repo_path, branch)
# Prints newline-separated list of files changed on the branch vs main.
_milestone_file_list() {
  local repo_path="$1"
  local branch="$2"

  local merge_base
  merge_base=$(git -C "$repo_path" merge-base main "$branch" 2>/dev/null \
    || git -C "$repo_path" rev-list --max-parents=0 HEAD 2>/dev/null \
    || true)

  if [ -z "$merge_base" ]; then
    return
  fi

  git -C "$repo_path" diff --name-only "$merge_base" "$branch" 2>/dev/null || true
}

# _milestone_commit_list(repo_path, branch)
# Prints "hash message" per line for commits on the branch vs main.
_milestone_commit_list() {
  local repo_path="$1"
  local branch="$2"

  local merge_base
  merge_base=$(git -C "$repo_path" merge-base main "$branch" 2>/dev/null \
    || git -C "$repo_path" rev-list --max-parents=0 HEAD 2>/dev/null \
    || true)

  if [ -z "$merge_base" ]; then
    return
  fi

  git -C "$repo_path" log --oneline "${merge_base}".."${branch}" 2>/dev/null || true
}

# _create_pr(repo_path, branch, milestone_display_name)
# Creates a GitHub PR (or returns existing one). Prints the PR URL to stdout.
_create_pr() {
  local repo_path="$1"
  local branch="$2"
  local milestone_display_name="$3"

  # Dry-run: skip all git/gh steps, return empty
  if [ "${AUTODEV_NOTIFY_DRY_RUN:-}" = "1" ]; then
    return
  fi

  # 1. Check remote exists
  if ! git -C "$repo_path" remote get-url origin >/dev/null 2>&1; then
    echo "WARNING: no git remote 'origin' — skipping PR creation" >&2
    return
  fi

  # 2. Check gh is available
  if ! command -v gh >/dev/null 2>&1; then
    echo "WARNING: 'gh' CLI not found — skipping PR creation" >&2
    return
  fi

  # 3. Check for existing PR
  local existing_url
  existing_url=$( (cd "$repo_path" && gh pr list --head "$branch" --json url -q '.[0].url' 2>/dev/null) || true)
  if [ -n "$existing_url" ]; then
    printf '%s\n' "$existing_url"
    return
  fi

  # 4. Push branch
  if ! git -C "$repo_path" push -u origin "$branch" 2>/dev/null; then
    echo "WARNING: git push failed — skipping PR creation" >&2
    return
  fi

  # 5. Build PR body
  local task_summary
  local milestone_slug
  milestone_slug=$(basename "$branch")
  task_summary=$(_milestone_task_summary "$repo_path" "$milestone_slug")

  local file_list
  file_list=$(_milestone_file_list "$repo_path" "$branch")

  local commit_list
  commit_list=$(_milestone_commit_list "$repo_path" "$branch")

  local body
  body="## autodev: $milestone_display_name

### Task summary
$task_summary

### Files changed
\`\`\`
$file_list
\`\`\`

### Commits
\`\`\`
$commit_list
\`\`\`
"

  # Include review file if it exists
  local review_file="$repo_path/REVIEW-${milestone_slug}.md"
  if [ -f "$review_file" ]; then
    body="$body
### Review notes
$(cat "$review_file")
"
  fi

  # Cap body at 65536 chars
  if [ ${#body} -gt 65536 ]; then
    body="${body:0:65536}"
  fi

  # 6. Create PR
  local pr_url
  pr_url=$( (cd "$repo_path" && gh pr create --title "autodev: $milestone_display_name" --body "$body" --head "$branch" --base main) 2>/dev/null) || true

  # 7. Return URL
  if [ -n "$pr_url" ]; then
    printf '%s\n' "$pr_url"
  fi
}

# _notify_ntfy(target, title, body)
# Sends a notification via ntfy.sh
_notify_ntfy() {
  local target="$1"
  local title="$2"
  local body="$3"

  if [ "${AUTODEV_NOTIFY_DRY_RUN:-}" = "1" ]; then
    printf 'DRY_RUN: would ntfy → %s****: %s\n' "${target:0:4}" "$title" >&2
    return
  fi

  curl -s --max-time 10 \
    -H "Title: $title" \
    -H "Priority: default" \
    -H "Tags: white_check_mark" \
    -d "$body" \
    "https://ntfy.sh/$target" >/dev/null || true
}

# notify_milestone(repo_path, milestone_slug, milestone_display_name)
# Orchestrates milestone notification: creates PR and dispatches to provider.
notify_milestone() {
  local repo_path="$1"
  local milestone_slug="$2"
  local milestone_display_name="$3"

  # 1. Load provider config; if none, return immediately
  local provider
  provider=$(_load_notify_config "$repo_path")
  if [ "$provider" = "none" ]; then
    return 0
  fi

  # 2. Load AUTODEV_NOTIFY_TARGET from env (already sourced by _load_notify_config)
  local target="${AUTODEV_NOTIFY_TARGET:-}"

  # 3. Task summary
  local task_summary
  task_summary=$(_milestone_task_summary "$repo_path" "$milestone_slug")

  # 4. Branch name
  local branch="autodev/$milestone_slug"

  # 5. File list
  local file_list
  file_list=$(_milestone_file_list "$repo_path" "$branch")

  # 6. Create PR (or reuse existing)
  local pr_url
  pr_url=$(_create_pr "$repo_path" "$branch" "$milestone_display_name")

  # Emit PR_URL to stdout for caller to capture
  if [ -n "$pr_url" ]; then
    printf 'PR_URL: %s\n' "$pr_url"
  fi

  # 7. Build ntfy body (≤200 chars for preview)
  local body="${task_summary} · PR: ${pr_url}"
  body="${body:0:200}"

  # 8. Dispatch to provider
  case "$provider" in
    ntfy)
      _notify_ntfy "$target" "autodev · $milestone_display_name ✅" "$body"
      ;;
    slack|discord)
      echo "WARNING: provider '$provider' not yet implemented" >&2
      ;;
    *)
      echo "WARNING: unknown provider '$provider'" >&2
      ;;
  esac
}
