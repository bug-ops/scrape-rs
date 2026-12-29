#!/usr/bin/env bash
#
# Publish a packed npm package, unless its version is already on the registry, so that a failed
# release can be re-run.
#
# Usage: VERSION=<version> NPM_TAG=<tag> npm-publish-once.sh <name> <tarball>

set -euo pipefail

name="${1:?usage: npm-publish-once.sh <name> <tarball>}"
package="${2:?usage: npm-publish-once.sh <name> <tarball>}"
: "${VERSION:?}" "${NPM_TAG:?}"

if [[ "$(npm view "$name@$VERSION" version)" == "$VERSION" ]]; then
    echo "$name@$VERSION is already published"
    exit 0
fi
npm publish "$package" --access public --tag "$NPM_TAG" --provenance --ignore-scripts
