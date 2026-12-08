#!/usr/bin/env bash
# Prints the lines a change adds to Rust files that an LCOV report
# records as never run, as `<path>:<line>` or `<path>:<first>-<last>`.
#
#   uncovered-added-lines.bash <lcov file> [<base revision>]
#
# The base defaults to where the branch left `origin/master`. The diff
# runs from the base to the working tree, the tree the coverage run
# built. A line the report does not list, such as a blank line, a
# comment or a closing brace, holds no code and is never printed.
set -euo pipefail

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
  echo "usage: $0 <lcov file> [<base revision>]" >&2
  exit 1
fi

lcov_file=$1
base=${2:-$(git merge-base origin/master HEAD)}
toplevel=$(git rev-parse --show-toplevel)

git diff --no-color --no-ext-diff --src-prefix=a/ --dst-prefix=b/ -U0 \
  "$base" -- '*.rs' |
  awk -v toplevel="$toplevel/" '
    # The LCOV report comes first. `SF:` names a source file by its
    # absolute path, and `DA:<line>,<count>` gives how often a line ran.
    FNR == NR {
      if (substr($0, 1, 3) == "SF:") {
        file = substr($0, 4)
        if (index(file, toplevel) == 1) {
          file = substr(file, length(toplevel) + 1)
        }
      } else if (substr($0, 1, 3) == "DA:") {
        split(substr($0, 4), fields, ",")
        key = file SUBSEP fields[1]
        listed[key] = 1
        if (fields[2] + 0 > 0) {
          ran[key] = 1
        }
      }
      next
    }

    # The diff comes second. `+++ b/<path>` opens a file, and a hunk
    # header `@@ -<old> +<start>[,<count>] @@` names the lines it adds.
    /^\+\+\+ / {
      flush()
      path = (substr($0, 5, 2) == "b/") ? substr($0, 7) : ""
      next
    }
    /^@@ / {
      split(substr($3, 2), range, ",")
      first = range[1] + 0
      count = (2 in range) ? range[2] + 0 : 1
      for (line = first; line < first + count; line++) {
        key = path SUBSEP line
        if ((key in listed) && !(key in ran)) {
          hole(line)
        }
      }
    }

    # Consecutive holes print as one range.
    function hole(line) {
      if (open && line == last + 1) {
        last = line
        return
      }
      flush()
      open = 1
      start = line
      last = line
    }
    function flush() {
      if (!open) {
        return
      }
      print path ":" ((start == last) ? start : start "-" last)
      open = 0
    }
    END {
      flush()
    }
  ' "$lcov_file" -
