#!/bin/bash
# SessionStart hook for Claude Code and Codex.
# Prints the brain index so the agent knows what knowledge is available.

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BRAIN_INDEX="$ROOT/brain/index.md"

if [ -f "$BRAIN_INDEX" ]; then
  echo "Brain vault index — read the relevant files before acting:"
  echo ""
  cat "$BRAIN_INDEX"
fi
