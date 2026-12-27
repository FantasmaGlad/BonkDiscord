#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

VERSION=${1:?usage: bonk-pull-request.sh <version>}
BRANCH=build/bonk-$VERSION
REPO=$GITHUB_REPOSITORY
TITLE="build(bonk): simulate bonk $VERSION"
FILE=.github/bonk.json

if [ "$(gh pr list --repo "$REPO" --head "$BRANCH" --state all --json number --jq length)" != 0 ]; then
  echo "$BRANCH has its pull request"
  exit 0
fi
if ! gh api "repos/$REPO/branches/$BRANCH" > /dev/null 2>&1; then
  base=$(gh api "repos/$REPO/git/ref/heads/main" --jq .object.sha)
  gh api "repos/$REPO/git/refs" -f ref="refs/heads/$BRANCH" -f sha="$base" > /dev/null
fi
current=$(gh api "repos/$REPO/contents/$FILE?ref=$BRANCH")
if [ "$(jq -r .content <<< "$current" | base64 -d)" != "$(cat "$FILE")" ]; then
  gh api -X PUT "repos/$REPO/contents/$FILE" -f branch="$BRANCH" -f sha="$(jq -r .sha <<< "$current")" \
    -f message="$TITLE" -f content="$(base64 -w 0 "$FILE")" > /dev/null
fi
gh pr create --repo "$REPO" --base main --head "$BRANCH" --title "$TITLE" \
  --body "Bonk $VERSION replaces the simulated version. Its hashes come from the signed SHA256SUMS of its release."
for workflow in ci workflow-security code-security; do
  gh workflow run "$workflow.yml" --repo "$REPO" --ref "$BRANCH"
done
