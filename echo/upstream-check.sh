#!/usr/bin/env bash
# What Sable changed since echo last merged it, in the places echo depends on.
# Read-only: fetches the upstream remote and diffs; changes nothing.
#
# Usage: echo/upstream-check.sh [upstream ref, default upstream/main]
# Reads the `watch:` lines in echo/UPSTREAM.md and the Sable files in README.md's hook table.
set -euo pipefail

ROOT="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
REF="${1:-upstream/main}"
g() { git -C "$ROOT" "$@"; }

g fetch --quiet upstream
BASE="$(g merge-base HEAD "$REF")"
echo "Sable merged into echo: $(g log -1 --format='%h %cs' "$BASE")"
echo "Sable now ($REF):       $(g log -1 --format='%h %cs' "$REF")"
echo

changed() { ! g diff --quiet "$BASE" "$REF" -- "$@"; }
commits() { g log -n 8 --format='    %h %cs %s' "$BASE..$REF" -- "$@"; }

echo "== Deviations (echo/UPSTREAM.md)"
flagged=0
name=""
while IFS= read -r line; do
	case "$line" in
	'## '*) name="${line#'## '}" ;;
	'- watch:'*)
		paths=()
		rest="$line"
		while [[ "$rest" == *'`'*'`'* ]]; do
			rest="${rest#*\`}"
			paths+=("${rest%%\`*}")
			rest="${rest#*\`}"
		done
		if [[ ${#paths[@]} == 0 ]]; then
			echo "SKIP   $name (watch line names no paths)"
		elif changed "${paths[@]}"; then
			flagged=1
			echo "CHECK  $name"
			commits "${paths[@]}"
		else
			echo "ok     $name"
		fi
		;;
	esac
done <"$ROOT/echo/UPSTREAM.md"

echo
echo "== Hooked Sable files changed upstream (echo/README.md; expect merge conflicts)"
hooked=0
while IFS= read -r file; do
	g cat-file -e "$BASE:$file" 2>/dev/null || continue
	if changed "$file"; then
		hooked=1
		echo "  $file"
	fi
done < <(grep -E '^\| `' "$ROOT/echo/README.md" | cut -d'|' -f2 | grep -oE '`[^`]+`' | tr -d '`' | sort -u)
[[ $hooked == 1 ]] || echo "  none"

echo
echo "== matrix-sdk pin"
pin() { g show "$1:Cargo.toml" | grep -m1 -oE 'matrix-rust-sdk", rev = "[0-9a-f]+' | grep -oE '[0-9a-f]{40}'; }
ours="$(pin HEAD)"
theirs="$(pin "$REF")"
if [[ "$ours" == "$theirs" ]]; then
	echo "  same: ${ours:0:9}"
else
	echo "  echo ${ours:0:9} -> Sable ${theirs:0:9}: re-check SDK-side deviations (receipts: read_receipts.rs)"
fi

echo
[[ $flagged == 1 ]] && echo "Read Sable's changes for each CHECK entry before merging." || echo "No deviation's upstream code moved."
