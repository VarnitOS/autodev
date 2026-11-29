#!/usr/bin/env bash
# install.sh — add autodev to your PATH
set -euo pipefail

AUTODEV_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="$AUTODEV_HOME/bin/autodev"

# Make binary executable
chmod +x "$BIN"

echo "autodev home: $AUTODEV_HOME"
echo ""

# Detect shell config file
detect_rc() {
  local shell_name
  shell_name=$(basename "${SHELL:-bash}")
  case "$shell_name" in
    zsh)  echo "$HOME/.zshrc" ;;
    bash) echo "$HOME/.bashrc" ;;
    fish) echo "$HOME/.config/fish/config.fish" ;;
    *)    echo "$HOME/.profile" ;;
  esac
}

RC=$(detect_rc)
EXPORT_LINE="export PATH=\"\$PATH:$AUTODEV_HOME/bin\""

if echo "$PATH" | grep -q "$AUTODEV_HOME/bin"; then
  echo "✓ $AUTODEV_HOME/bin is already in PATH"
else
  if ! grep -qF "$AUTODEV_HOME/bin" "$RC" 2>/dev/null; then
    echo "" >> "$RC"
    echo "# autodev" >> "$RC"
    echo "$EXPORT_LINE" >> "$RC"
    echo "✓ Added to $RC"
    echo ""
    echo "  Reload your shell:"
    echo "    source $RC"
  else
    echo "✓ Already in $RC"
  fi
fi

echo ""
echo "✓ Install complete. Run: autodev help"
echo ""
