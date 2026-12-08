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
#
# Before printing a hole, it checks that the report measured the
# change. It exits with status 1 and prints no hole when the report
# lists a file the change adds lines to without any line of it run, or
# lists none of those files at all. Either way the measurement failed
# or no target in the run executes those files, so every line of them
# would read as a hole.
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
    # The test is on the file name, since `FNR == NR` stays true into
    # the diff when the report is empty.
    FILENAME == ARGV[1] {
      if (substr($0, 1, 3) == "SF:") {
        file = substr($0, 4)
        if (index(file, toplevel) == 1) {
          file = substr(file, length(toplevel) + 1)
        }
        reported[file] = 1
      } else if (substr($0, 1, 3) == "DA:") {
        split(substr($0, 4), fields, ",")
        key = file SUBSEP fields[1]
        listed[key] = 1
        if (fields[2] + 0 > 0) {
          ran[key] = 1
          file_ran[file] = 1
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
      if (count > 0 && path != "" && !(path in touched)) {
        touched[path] = 1
        touched_order[++touched_count] = path
      }
      for (line = first; line < first + count; line++) {
        key = path SUBSEP line
        if ((key in listed) && !(key in ran)) {
          hole(line)
        }
      }
    }

    # Consecutive holes make one range. They are held until the end,
    # since a report that fails the check prints none.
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
      holes = holes path ":" ((start == last) ? start : start "-" last) "\n"
      open = 0
    }

    # Tests and fixtures: integration tests under a `tests` directory,
    # unit tests in a `tests.rs`, and the fixtures under `ui/` and
    # `ui-toml/`, which the dylint driver compiles without coverage. The
    # report lists none of them, so the check leaves them out.
    function holds_tests(file) {
      return file ~ /^(ui|ui-toml)\// || file ~ /(^|\/)tests\// || file ~ /(^|\/)tests\.rs$/
    }

    END {
      flush()
      for (i = 1; i <= touched_count; i++) {
        file = touched_order[i]
        if (holds_tests(file)) {
          continue
        }
        checked++
        if (!(file in reported)) {
          unlisted = unlisted "  " file "\n"
        } else if (file in file_ran) {
          measured++
        } else {
          idle = idle "  " file ": the report lists no line of it as run\n"
        }
      }
      if (idle != "" || (checked > 0 && measured == 0)) {
        printf "uncovered-added-lines: the report did not measure the change, so no hole is printed.\n" > "/dev/stderr"
        if (idle != "") {
          printf "%s", idle > "/dev/stderr"
          printf "Either the measurement failed or no target in the run executes these files.\n" > "/dev/stderr"
        } else {
          printf "None of these files the change adds lines to is in the report:\n%s", unlisted > "/dev/stderr"
          printf "Either the measurement failed, no target in the run compiles these files, or\n" > "/dev/stderr"
          printf "none of them holds a function, which leaves the change nothing to measure.\n" > "/dev/stderr"
        }
        printf "Run the coverage again with a target that does, before reading any hole.\n" > "/dev/stderr"
        exit 1
      }
      if (unlisted != "") {
        printf "uncovered-added-lines: the report does not list these files, so no hole is printed for them:\n%s", unlisted > "/dev/stderr"
        printf "The report leaves out a file with no function and one its filter drops by name,\n" > "/dev/stderr"
        printf "such as one ending in _tests.rs. Any other file here was not compiled by the run.\n" > "/dev/stderr"
      }
      printf "%s", holes
    }
  ' "$lcov_file" -
