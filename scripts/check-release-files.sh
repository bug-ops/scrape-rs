#!/usr/bin/env bash
#
# Usage: check-release-files.sh <version> <artifacts-dir> <out-dir>
#
# <artifacts-dir> holds one directory per build artifact. Each must hold exactly the files its build
# job is expected to make; only then are they moved into <out-dir>/cli and <out-dir>/python.
# Checking before merging keeps one build job from adding or overwriting another job's files.

set -euo pipefail
shopt -s nullglob dotglob

if (($# != 3)); then
    echo "usage: $0 <version> <artifacts-dir> <out-dir>" >&2
    exit 2
fi
version="$1" artifacts="$2" out="$3"

# Python file names carry the PEP 440 form of a pre-release (1.2.0-rc.1 is 1.2.0rc1).
if [[ "$version" == *-* ]]; then
    py_version="${version%%-*}[abr]*"
else
    py_version="$version"
fi

# Prints "<artifact> <out group> <file name pattern>" for every file of a release.
expected() {
    local target platform tag abi
    for target in linux-x86_64 linux-aarch64 darwin-x86_64 darwin-aarch64; do
        echo "cli-$target cli scrape-$target.tar.gz"
    done
    echo "cli-windows-x86_64 cli scrape-windows-x86_64.zip"
    while read -r platform tag; do
        for abi in cp311-abi3 cp315-abi3.abi3t; do
            echo "wheels-$platform python fast_scrape-$py_version-$abi-$tag.whl"
        done
    done <<'EOF'
linux-x86_64 *manylinux*_x86_64
linux-aarch64 *manylinux*_aarch64
macos-x86_64 macosx_*_x86_64
macos-aarch64 macosx_*_arm64
windows-x86_64 win_amd64
musllinux-x86_64 musllinux_1_2_x86_64
musllinux-aarch64 musllinux_1_2_aarch64
windows-aarch64 win_arm64
EOF
    echo "wheels-sdist python fast_scrape-$py_version.tar.gz"
}

fail() {
    echo "::error::$1" >&2
    exit 1
}

while read -r artifact group pattern; do
    matches=()
    for file in "$artifacts/$artifact"/*; do
        # shellcheck disable=SC2053 # the right side is a pattern
        if [[ -f "$file" && "${file##*/}" == $pattern ]]; then
            matches+=("$file")
        fi
    done
    ((${#matches[@]} == 1)) || fail "$artifact: expected one $pattern, found ${#matches[@]}"
    mkdir -p "$out/$group"
    mv "${matches[0]}" "$out/$group/"
done < <(expected)

leftovers=("$artifacts"/*/*)
((${#leftovers[@]} == 0)) || fail "unexpected files: ${leftovers[*]}"
