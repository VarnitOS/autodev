#!/usr/bin/env bash
# lib/setup_notifications.sh — interactive notification setup wizard

cmd_setup_notifications() {
  local repo_path
  repo_path=$(find_repo)

  header "autodev: notification setup"

  # Prompt for provider
  local provider
  read -rp "Provider [ntfy/none] (default: ntfy): " provider </dev/tty
  provider="${provider:-ntfy}"

  if [ "$provider" = "ntfy" ]; then
    # Prompt for topic
    local topic
    read -rp "ntfy topic (pick something unguessable, e.g. autodev-$(hostname)): " topic </dev/tty
    [ -z "$topic" ] && die "ntfy topic cannot be empty"

    # Source notify.sh so _notify_ntfy is available
    source "$AUTODEV_HOME/lib/notify.sh"

    # Prompt for test notification
    local send_test
    read -rp "Send a test notification? [Y/n]: " send_test </dev/tty
    send_test="${send_test:-Y}"
    if [[ "$send_test" =~ ^[Yy]$ ]]; then
      _notify_ntfy "$topic" "autodev test" "Setup successful ✅"
    fi

    # Write notify.env
    local repo_name
    repo_name="$(basename "$repo_path")"
    cat > "$repo_path/.autodev/notify.env" <<EOF
AUTODEV_NOTIFY=ntfy
AUTODEV_NOTIFY_TARGET=$topic
AUTODEV_REPO_NAME=$repo_name
EOF

  elif [ "$provider" = "none" ]; then
    cat > "$repo_path/.autodev/notify.env" <<EOF
AUTODEV_NOTIFY=none
EOF
  else
    die "Unknown provider: $provider. Use 'ntfy' or 'none'."
  fi

  success "Saved to .autodev/notify.env"

  if [ "$provider" = "ntfy" ]; then
    local topic_val
    topic_val=$(grep "AUTODEV_NOTIFY_TARGET=" "$repo_path/.autodev/notify.env" | cut -d= -f2-)
    local topic_preview="${topic_val:0:4}****"
    echo "  Install ntfy app: https://ntfy.sh"
    echo "  Subscribe to topic: $topic_preview"
  fi
}
