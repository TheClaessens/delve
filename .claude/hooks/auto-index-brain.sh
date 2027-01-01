#!/bin/bash
# PostToolUse hook for Claude Code and Codex.
# Regenerates brain/index.md when brain/ files are added or removed.
# Emits bare wikilinks — no LLM-generated descriptions.
# Runs on macOS too: bash 3.2 and BSD tools, so no GNU-only sed or grep syntax.

# Consume hook input
cat > /dev/null

set -euo pipefail
export LC_ALL=C

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BRAIN_DIR="$ROOT/brain"
INDEX="$BRAIN_DIR/index.md"

[ -f "$INDEX" ] || exit 0

# All notes except the root index — relative paths without .md extension
disk=$(cd "$BRAIN_DIR" && find . -name '*.md' -type f ! -path ./index.md \
    | sed 's|^\./||; s|\.md$||' | sort)

# Wikilinks in current index
indexed=$(sed -n 's/.*\[\[\([^]]*\)\]\].*/\1/p' "$INDEX" | sort)

# Exit fast if nothing changed (no new/removed files)
[ "$disk" = "$indexed" ] && exit 0

# --- Drift detected, rebuild ---
# A note belongs to the section named by its first path part, so principles.md
# is listed with principles/. Root notes without a directory go under Other.

tmp=$(mktemp "${TMPDIR:-/tmp}/brain-index.XXXXXX")
trap 'rm -f "$tmp"' EXIT

printf '%s\n' "$disk" | awk -F/ '
    NF == 0 { next }
    { path[++n] = $0; top[n] = $1; if (NF > 1) isdir[$1] = 1 }
    END {
        print "# Brain"
        for (i = 1; i <= n; i++) {
            s = top[i]
            if (!(s in isdir)) { other = other "- [[" path[i] "]]\n"; continue }
            if (!(s in body)) order[++m] = s
            body[s] = body[s] "- [[" path[i] "]]\n"
        }
        for (i = 1; i <= m; i++) {
            s = order[i]
            printf "\n## %s%s\n%s", toupper(substr(s, 1, 1)), substr(s, 2), body[s]
        }
        if (other != "") printf "\n## Other\n%s", other
    }' > "$tmp"

cat "$tmp" > "$INDEX"
