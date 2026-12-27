#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
set -euo pipefail

VERSION=${1:?usage: bonk-pull-request.sh <version>}
BRANCH=build/bonk-$VERSION
REPO=$GITHUB_REPOSITORY
TITLE="build(bonk): simulate bonk $VERSION"

if gh api "repos/$REPO/branches/$BRANCH" > /dev/null 2>&1; then
  echo "$BRANCH exists"
  exit 0
fi
base=$(gh api "repos/$REPO/git/ref/heads/main" --jq .object.sha)
gh api "repos/$REPO/git/refs" -f ref="refs/heads/$BRANCH" -f sha="$base" > /dev/null
current=$(gh api "repos/$REPO/contents/.github/bonk.json?ref=$BRANCH" --jq .sha)
gh api -X PUT "repos/$REPO/contents/.github/bonk.json" -f branch="$BRANCH" -f sha="$current" \
  -f message="$TITLE" -f content="$(base64 -w 0 .github/bonk.json)" > /dev/null
gh pr create --repo "$REPO" --base main --head "$BRANCH" --title "$TITLE" \
  --body "Bonk $VERSION replaces the simulated version. Its hash comes from the signed SHA256SUMS of its release."
for workflow in ci workflow-security; do
  gh workflow run "$workflow.yml" --repo "$REPO" --ref "$BRANCH"
done
