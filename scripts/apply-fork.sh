#!/usr/bin/env bash
# Build the fork tree: apply patches/*.patch onto an upstream checkout, then
# remove fork/delete-paths.txt and copy overlay/ in, as one last commit.
#
# Usage: apply-fork.sh <upstream-worktree> [--continue]
# The worktree must be clean and checked out at the upstream commit to build.
#
# On a patch conflict the script stops with `git am` still in progress and
# exits 2. Resolve the conflict there, `git add` the files, then rerun with
# --continue. scripts/export-patches.sh writes the fixed patches back.
#
# A patch that upstream already contains applies as an empty change. It is
# skipped and listed in <git-dir>/fork-dropped, so the caller can delete it.
# <git-dir>/fork-applied lists the applied patches in commit order.
set -euo pipefail

fork_dir=$(cd "$(dirname "$0")/.." && pwd)
target=$1
mode=${2:-}

# A fixed committer keeps the build commit SHA the same for the same inputs.
export GIT_COMMITTER_NAME="Win-CodexBar fork build"
export GIT_COMMITTER_EMAIL="fork-build@users.noreply.github.com"

cd "$target"
state() { git rev-parse --git-path "fork-$1"; }
if [ "$mode" = --continue ]; then
  base=$(cat "$(state base)")
  if [ -n "$(git diff --cached --name-only)" ]; then
    git am --keep-cr --continue
    cat "$(state current)" >> "$(state applied)"
    rm -f "$(state unmerged)"
  elif [ -f "$(state unmerged)" ]; then
    # git am stopped before it could merge (no conflict was ever written), so
    # an empty index means the patch is not applied yet, not that upstream
    # has it.
    echo "error: $(cat "$(state current)") was never merged; apply it by hand" \
      "(git am --show-current-patch=diff) and git add the result first" >&2
    exit 2
  else
    # The resolution left nothing to apply: upstream already has the change.
    git am --skip
    cat "$(state current)" >> "$(state dropped)"
  fi
else
  base=$(git rev-parse HEAD)
  echo "$base" > "$(state base)"
  : > "$(state applied)"
  : > "$(state dropped)"
  rm -f "$(state unmerged)"
fi

for patch in "$fork_dir"/patches/*.patch; do
  name=$(basename "$patch" .patch)
  if grep -qx "$name" "$(state applied)" "$(state dropped)" 2>/dev/null; then
    continue
  fi
  echo "$name" > "$(state current)"
  export GIT_COMMITTER_DATE
  GIT_COMMITTER_DATE=$(sed -n 's/^Date: //p' "$patch" | head -1)
  if git am --quiet --3way --keep-cr "$patch" >"$(state am-log)" 2>&1; then
    echo "$name" >> "$(state applied)"
    echo "applied $name"
    continue
  fi
  # Only "No changes" means upstream has the patch. A 3-way merge that cannot
  # start (the patch's base blobs are missing: "could not build fake
  # ancestor") also leaves no conflict and nothing staged, but is a failure.
  if [ -z "$(git diff --name-only --diff-filter=U)" ] && git diff --cached --quiet \
    && grep -q '^No changes' "$(state am-log)"; then
    git am --skip
    echo "$name" >> "$(state dropped)"
    echo "dropped $name (upstream already has it)"
    continue
  fi
  if [ -z "$(git diff --name-only --diff-filter=U)" ] && git diff --cached --quiet; then
    : > "$(state unmerged)"
  else
    rm -f "$(state unmerged)"
  fi
  cat "$(state am-log)" >&2
  echo "::error::$name does not apply to $(git rev-parse --short HEAD)" >&2
  git diff --name-only --diff-filter=U | sed 's/^/  conflict: /' >&2
  exit 2
done

grep -v -e '^#' -e '^$' "$fork_dir/fork/delete-paths.txt" | while IFS= read -r spec; do
  git rm -r -q --ignore-unmatch -- "$spec"
done
cp -R "$fork_dir/overlay/." .
# The fork's LICENSE adds this fork's copyright line to upstream's notice.
cp "$fork_dir/LICENSE" LICENSE
git add -A
# Some overlay paths sit under upstream .gitignore rules (docs/*).
(cd "$fork_dir/overlay" && find . -type f -print0) | xargs -0 git add -f --
export GIT_COMMITTER_DATE="$(git log -1 --format=%cI)"
git -c user.name="$GIT_COMMITTER_NAME" -c user.email="$GIT_COMMITTER_EMAIL" \
  commit --quiet --allow-empty --date="$GIT_COMMITTER_DATE" \
  -m "Apply fork deletions and fork-only files"
echo "fork tree: $(git rev-parse HEAD)"
