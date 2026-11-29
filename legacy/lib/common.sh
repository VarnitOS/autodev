#!/usr/bin/env bash
# Shared utilities for autodev

RED='\033[0;31m'; GREEN='\033[0;32m'; YELLOW='\033[1;33m'; BLUE='\033[0;34m'; BOLD='\033[1m'; NC='\033[0m'

die()     { echo -e "${RED}ERROR:${NC} $1" >&2; exit 1; }
info()    { echo -e "${BLUE}autodev:${NC} $1"; }
success() { echo -e "${GREEN}✓${NC} $1"; }
warn()    { echo -e "${YELLOW}WARNING:${NC} $1"; }
header()  { echo -e "\n${BOLD}$1${NC}"; }

usage() {
  cat <<'EOF'
autodev — autonomous coding system for Claude Code

COMMANDS:
  init <repo-path>                  Install autodev into a repository
  plan "<description>"              Generate plan (phase 1: questions)
  plan                              Generate plan (phase 2: from answers)
  run [--max-iterations N]          Run the coding loop (headless)
       [--until-milestone]
  status                            Show milestone, progress, blocked tasks
  pause                             Pause (just stop; state lives in files)
  resume                            Resume (alias for 'run')

ENVIRONMENT:
  AUTODEV_REPO      Target repo path (default: current directory)

GETTING STARTED:
  autodev init ./my-project
  cd my-project
  autodev plan "a REST API in TypeScript"
  # Edit .autodev/QUESTIONS.md, then:
  autodev plan
  autodev run --max-iterations 20

EOF
}

require_claude() {
  command -v claude >/dev/null 2>&1 || die "Claude Code CLI not found.\nInstall from: https://claude.ai/code"
}

find_repo() {
  local start="${AUTODEV_REPO:-$(pwd)}"
  if   [ -d "$start/.autodev" ]; then echo "$start"
  elif [ -d "$(pwd)/.autodev" ]; then echo "$(pwd)"
  else die "No .autodev/ directory found. Run 'autodev init <repo-path>' first."
  fi
}

timestamp() { date -u '+%Y-%m-%dT%H:%M:%SZ'; }
datestamp()  { date -u '+%Y-%m-%d'; }
