#!/usr/bin/env bash
#
# Run verify-package.sh in a Node.js Alpine container of the host architecture, for the musl addons.
#
# Usage: verify-package-alpine.sh <platform>

set -euo pipefail

platform="${1:?usage: verify-package-alpine.sh <platform>}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image="node:24-alpine@sha256:deb5d6677935319519001805859a80efb24b45a7e9e291f574809f3b938eba6f"

# The image has no bash, which verify-package.sh needs.
docker run --rm -v "$root:/package:ro" "$image" \
    sh -c 'apk add --no-cache bash >/dev/null && /package/scripts/verify-package.sh "$1"' sh "$platform"
