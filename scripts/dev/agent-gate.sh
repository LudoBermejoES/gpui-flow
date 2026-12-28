#!/usr/bin/env bash
# SubagentStop quality gate for implementer worktrees.
# Exit 0 = allow stop; exit 2 = block (stderr goes back to the agent).
set -euo pipefail

BASE_BRANCH="${AGENT_GATE_BASE:-main}"
MAX_BLOCKS="${AGENT_GATE_MAX_BLOCKS:-3}"
input="$(cat 2>/dev/null || true)"
field() { printf '%s' "$input" | sed -n "s/.*\"$1\" *: *\"\([^\"]*\)\".*/\1/p" | head -1; }  # shortcut: flat string fields only, no escapes

cwd="$(field cwd)"; [ -n "$cwd" ] || cwd="$PWD"
cd "$cwd" 2>/dev/null || exit 0
case "$PWD/" in */.claude/worktrees/*) ;; *) exit 0 ;; esac
cd "$(git rev-parse --show-toplevel)"

base="$(git merge-base HEAD "$BASE_BRANCH" 2>/dev/null || echo HEAD)"
files="$( { git diff --name-only "$base"; git ls-files -o --exclude-standard; } | sort -u)"
[ -n "$files" ] || exit 0

agent="$(field agent_id)"; [ -n "$agent" ] || agent="$(field session_id)"; [ -n "$agent" ] || agent="$(basename "$PWD")"
cdir="${TMPDIR:-/tmp}/agent-gate"; mkdir -p "$cdir"; counter="$cdir/$(printf '%s' "$agent" | tr -c 'A-Za-z0-9_-' _)"
n="$(cat "$counter" 2>/dev/null || echo 0)"
if [ "$n" -ge "$MAX_BLOCKS" ]; then
  echo "agent-gate: blocked $n times already, allowing stop. Remaining failures are NOT fixed; tell the orchestrator." >&2
  exit 0
fi

log="$(mktemp)"; trap 'rm -f "$log"' EXIT
fails=""
fail() { fails="$fails
=== FAILED: $1 ===
$2"; }
run() {
  echo "agent-gate: $*" >&2
  "$@" >"$log" 2>&1 || fail "$*" "$(tail -40 "$log")"
}
touched() { printf '%s\n' "$files" | grep -qE "$1"; }

if touched '\.rs$|(^|/)Cargo\.(toml|lock)$|^crates/.*\.json$'; then
  run cargo fmt --all --check
  run cargo clippy --workspace --all-targets -- -D warnings
  run cargo test --workspace --no-fail-fast
fi
for f in $(printf '%s\n' "$files" | grep -E '\.(sh|mjs)$' || true); do
  [ -f "$f" ] || continue
  case "$f" in *.sh) run bash -n "$f" ;; *) run node --check "$f" ;; esac
done
if touched '^openspec/'; then run openspec validate --all; fi

if [ -n "$fails" ]; then
  echo $((n + 1)) > "$counter"
  printf 'agent-gate: checks on files you touched failed (block %d/%d). Fix them, then finish.\n%s\n' "$((n + 1))" "$MAX_BLOCKS" "$fails" >&2
  exit 2
fi
rm -f "$counter"
echo "agent-gate: ok" >&2
