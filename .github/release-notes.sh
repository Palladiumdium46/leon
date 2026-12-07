#!/bin/sh
# Prints CHANGELOG.md's section for version tag $1 ("## v0.7.0" up to the
# next "## "), and fails when it is missing or empty: every release says
# what changed, for its users. With $2, the last tag released: every
# section from $1 down to it, each under its version, so a version whose
# release a newer tag cancelled still has its notes on a release page.
set -eu
tag="$1"
since="${2:-}"
notes=$(awk -v head="## $tag" -v stop="${since:+## $since}" '
  $0 == head { on = 1 }
  !on { next }
  /^## / {
    if (n > 0 && (stop == "" || $0 == stop)) exit
    n++; title[n] = substr($0, 4); next
  }
  { body[n] = body[n] $0 "\n" }
  END {
    for (i = 1; i <= n; i++) {
      if (n > 1) printf "### %s\n", title[i]
      printf "%s", body[i]
    }
  }
' CHANGELOG.md)
if [ -z "$(printf '%s' "$notes" | tr -d '[:space:]')" ]; then
  echo "CHANGELOG.md has no \"## $tag\" section: write what changed, for users, before tagging." >&2
  exit 1
fi
printf '%s\n' "$notes"
