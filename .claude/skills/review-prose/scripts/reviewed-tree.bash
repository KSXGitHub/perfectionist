#!/usr/bin/env bash
# Records the staged tree the `review-prose` skill has reviewed, and
# refuses a commit of any other tree.
#
#   reviewed-tree.bash record   run by the skill once its fixes are staged
#   reviewed-tree.bash check    run by the PreToolUse hook in
#                               `.claude/settings.json` before `git commit`
#
# `check` reads the hook's JSON from stdin. It refuses by exiting with
# status 2, which Claude Code reads as blocking the tool call. Claude
# Code then shows this script's stderr to the model as the reason.
set -euo pipefail

# Where the record lives, relative to the git directory. `--git-path`
# resolves it per worktree, as the index it describes is.
record_name=perfectionist-reviewed-tree

# This script's path inside the repository, used to tell this
# repository's checkouts from any other repository.
own_path=.claude/skills/review-prose/scripts/reviewed-tree.bash

refuse() {
  echo "$1" >&2
  exit 2
}

record() {
  local tree
  tree=$(git write-tree)
  printf '%s\n' "$tree" > "$(git rev-parse --git-path "$record_name")"
  echo "Recorded the staged tree $tree as reviewed." >&2
}

check() {
  # The hook's `if` filter is best-effort: Claude Code runs the hook for
  # any command it cannot split into subcommands. Only a command that
  # holds a commit is this hook's business.
  grep -qF 'git commit' || return 0

  local toplevel
  toplevel=$(git rev-parse --show-toplevel 2>/dev/null) || return 0
  [ -f "$toplevel/$own_path" ] || return 0

  local tree record_file
  tree=$(git write-tree)
  record_file=$(git rev-parse --git-path "$record_name")
  if [ -f "$record_file" ] && [ "$(< "$record_file")" = "$tree" ]; then
    return 0
  fi

  refuse "The staged tree $tree has not been through the review-prose skill.
Run the review-prose skill over the staged diff, stage its fixes, record the
review with \`$own_path record\`, then commit again.
\`git commit -a\` and \`git commit <path>\` commit a tree other than the staged
one, so stage the changes and commit without them."
}

case "${1:-}" in
  record) record ;;
  check) check ;;
  *)
    echo "usage: $0 record|check" >&2
    exit 1
    ;;
esac
