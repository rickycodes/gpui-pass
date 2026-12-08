#!/usr/bin/env bash
set -euo pipefail

release_tag=${1:?Usage: prepare-release.sh vMAJOR.MINOR.PATCH}
if [[ ! "$release_tag" =~ ^v([0-9]+\.[0-9]+\.[0-9]+)$ ]]; then
    echo "Release version must match vMAJOR.MINOR.PATCH: $release_tag" >&2
    exit 1
fi
version=${BASH_REMATCH[1]}

if [[ -n "$(git status --porcelain --untracked-files=no)" ]]; then
    echo "Commit or stash tracked changes before preparing a release." >&2
    exit 1
fi
if git rev-parse --verify --quiet "refs/tags/$release_tag" >/dev/null; then
    echo "Local tag $release_tag already exists." >&2
    exit 1
fi

python3 scripts/update-release-versions.py "$version"
bash scripts/check-release-version.sh "$release_tag"

git add -- Cargo.toml Cargo.lock desktop/Cargo.toml desktop/Cargo.lock
git diff --cached --check
git commit -m "chore(release): prepare $release_tag"
