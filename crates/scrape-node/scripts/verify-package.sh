#!/usr/bin/env bash
#
# Pack the main and one platform package, install both into an empty directory and load them.
# Needs the platform's scrape-rs.<platform>.node in npm/<platform>/ or in the package root.
#
# Usage: verify-package.sh <platform> [tarball-dir]
# With tarball-dir, the verified tarballs stay there so that a release can publish exactly those.

set -euo pipefail

platform="${1:?usage: verify-package.sh <platform> [tarball-dir]}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

out="${2:-$work/tarballs}"
mkdir -p "$out" "$work/platform" "$work/consumer"
out="$(cd "$out" && pwd)"

fail() {
    echo "error: $1" >&2
    exit 1
}

binary="scrape-rs.$platform.node"
source_binary="$root/npm/$platform/$binary"
[[ -f "$source_binary" ]] || source_binary="$root/$binary"
cp "$root/npm/$platform/package.json" "$source_binary" "$work/platform/"

main_tgz="$out/$(cd "$root" && npm pack --silent --ignore-scripts --pack-destination "$out")"
platform_tgz="$out/$(cd "$work/platform" && npm pack --silent --ignore-scripts --pack-destination "$out")"

listing="$(tar -tzf "$main_tgz")"
for file in index.js index.d.ts package.json; do
    grep -qxF "package/$file" <<<"$listing" || fail "$main_tgz has no $file"
done
listing="$(tar -tzf "$platform_tgz")"
grep -qxF "package/$binary" <<<"$listing" || fail "$platform_tgz has no $binary"

cd "$work/consumer"
echo '{ "private": true }' >package.json
# The unreachable registry proves that nothing but the two tarballs can be installed.
npm_config_registry=http://127.0.0.1:9 npm install --offline --no-audit --no-fund --omit=optional \
    "$main_tgz" "$platform_tgz"

unset NAPI_RS_NATIVE_LIBRARY_PATH
node - "$platform" <<'JS'
const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");

const [platform] = process.argv.slice(2);
const manifest = require.resolve(`@fast-scrape/node-${platform}/package.json`);
const consumer = fs.realpathSync(process.cwd()) + path.sep;
assert.ok(fs.realpathSync(manifest).startsWith(consumer), `${manifest} is outside ${consumer}`);
const main = JSON.parse(fs.readFileSync("node_modules/@fast-scrape/node/package.json", "utf8"));
assert.strictEqual(require(manifest).version, main.version);

const { Soup } = require("@fast-scrape/node");
assert.strictEqual(new Soup("<p>x</p>").find("p").text, "x");
JS
node --input-type=module -e "import { Soup } from '@fast-scrape/node'; new Soup('<p>x</p>');"

echo "verified: $main_tgz $platform_tgz"
