#!/usr/bin/env bash
#
# Fail if an ELF file needs a newer glibc than the given version.
#
# Usage: check-glibc-floor.sh <max-version> <file>

set -euo pipefail

max="${1:?usage: check-glibc-floor.sh <max-version> <file>}"
file="${2:?usage: check-glibc-floor.sh <max-version> <file>}"

needed="$(readelf --wide --dyn-syms "$file" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n1)"
highest="$(printf '%s\n' "$needed" "GLIBC_$max" | sort -V | tail -n1)"

if [[ "$highest" != "GLIBC_$max" ]]; then
    echo "error: $file needs $needed, the floor is GLIBC_$max" >&2
    exit 1
fi
echo "$file needs ${needed}"
