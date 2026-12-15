#!/usr/bin/env bash
# Move the patch stack to a newer upstream commit.
#
# Usage: bump-upstream.sh <upstream-commit> <tree-dir> <body-file>
# Run it from a checkout of this branch whose repository already has the
# upstream commit fetched (git fetch https://github.com/nesszer/Win-CodexBar main).
#
# It builds the fork tree on <upstream-commit> in a new worktree at <tree-dir>
# and then:
#   exit 0  every patch applied: patches/ refreshed, patches upstream already
#           has deleted, fork/upstream-base moved. Commit the result.
#   exit 2  a patch conflicts: nothing here changed; <tree-dir> is left with
#           `git am` stopped at the conflict for someone to resolve.
#   exit 3  fork/upstream-base already is <upstream-commit>.
# Either way <body-file> gets a Markdown summary for the pull request.
set -euo pipefail

fork_dir=$(cd "$(dirname "$0")/.." && pwd)
target=$(git -C "$fork_dir" rev-parse --verify "$1^{commit}")
tree=$2
body=$3
old=$(cat "$fork_dir/fork/upstream-base")
upstream_url=https://github.com/nesszer/Win-CodexBar

if [ "$old" = "$target" ]; then
  echo "fork/upstream-base is already $target" > "$body"
  exit 3
fi

git -C "$fork_dir" worktree add --quiet --detach "$tree" "$target"
set +e
"$fork_dir/scripts/apply-fork.sh" "$tree" > "$tree.log" 2>&1
status=$?
set -e
cat "$tree.log"

git_dir=$(git -C "$tree" rev-parse --git-dir)
count=$(git -C "$fork_dir" rev-list --count "$old..$target" 2>/dev/null || echo "?")
{
  echo "Upstream: [\`${old:0:7}\`..\`${target:0:7}\`]($upstream_url/compare/$old...$target) ($count commits)"
  echo
} > "$body"

if [ "$status" -eq 0 ]; then
  "$fork_dir/scripts/export-patches.sh" "$tree" > "$tree.export"
  echo "$target" > "$fork_dir/fork/upstream-base"
  {
    echo "Every patch applied. Merging this publishes a fork build on upstream \`${target:0:7}\`."
    echo
    echo "### Patches"
    echo
    if [ -s "$tree.export" ]; then
      sed 's/^/- /' "$tree.export"
    else
      echo "- No patch changed."
    fi
    if [ -s "$git_dir/fork-dropped" ]; then
      echo
      echo "Upstream now has these, so their patches are deleted (delete the PR branch too):"
      sed 's/^/- /' "$git_dir/fork-dropped"
    fi
  } >> "$body"
elif [ "$status" -eq 2 ]; then
  failing=$(cat "$git_dir/fork-current")
  {
    echo "**\`$failing\` does not apply.** Nothing on this branch changed yet."
    echo
    echo "Conflicting files:"
    echo
    git -C "$tree" diff --name-only --diff-filter=U | sed 's/^/- `/; s/$/`/'
    echo
    echo "To resolve, see \"Resolve a conflict\" in docs/branches-and-releases.md:"
    echo
    echo '```bash'
    echo "scripts/bump-upstream.sh ${target:0:12} /tmp/fork-tree /tmp/body.md   # stops at the conflict"
    echo "# fix the files in /tmp/fork-tree, git add them, then:"
    echo "scripts/apply-fork.sh /tmp/fork-tree --continue"
    echo "scripts/export-patches.sh /tmp/fork-tree && echo ${target} > fork/upstream-base"
    echo '```'
  } >> "$body"
else
  echo "apply-fork.sh failed with status $status; see the workflow log." >> "$body"
  exit "$status"
fi

{
  echo
  echo "### New upstream changelog entries"
  echo
  # Drain the pipe even after entry 60 so pipefail preserves the patch result.
  entries=$(git -C "$fork_dir" diff "$old" "$target" -- CHANGELOG.md | sed -n 's/^+- /- /p' | sed -n '1,60p')
  if [ -n "$entries" ]; then
    echo "$entries"
  else
    echo "None."
  fi
} >> "$body"
exit "$status"
