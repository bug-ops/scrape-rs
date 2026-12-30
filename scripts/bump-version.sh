#!/usr/bin/env bash
#
# Bump version across all project manifests.
#
# Usage:
#   ./scripts/bump-version.sh <version|major|minor|patch> [--dry-run]
#
# Examples:
#   ./scripts/bump-version.sh 0.2.0
#   ./scripts/bump-version.sh patch
#   ./scripts/bump-version.sh minor --dry-run

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
SKILL_DIR="$PROJECT_ROOT/skills/scrape-cli"

DRY_RUN=false
VERSION_ARG=""

# Parse arguments
for arg in "$@"; do
    case $arg in
        --dry-run)
            DRY_RUN=true
            ;;
        *)
            VERSION_ARG="$arg"
            ;;
    esac
done

if [[ -z "$VERSION_ARG" ]]; then
    echo "Usage: $0 <version|major|minor|patch> [--dry-run]"
    echo ""
    echo "Arguments:"
    echo "  version    Explicit version (e.g., 0.2.0) or bump type (major, minor, patch)"
    echo "  --dry-run  Show what would change without modifying files"
    exit 1
fi

# Get current version from workspace Cargo.toml
get_current_version() {
    grep -m1 '^version = ' "$PROJECT_ROOT/Cargo.toml" | cut -d'"' -f2
}

# Calculate new version based on bump type
calculate_version() {
    local current="$1"
    local bump_type="$2"

    IFS='.' read -r major minor patch <<< "$current"

    case $bump_type in
        major)
            echo "$((major + 1)).0.0"
            ;;
        minor)
            echo "$major.$((minor + 1)).0"
            ;;
        patch)
            echo "$major.$minor.$((patch + 1))"
            ;;
        *)
            # Assume explicit version
            echo "$bump_type"
            ;;
    esac
}

# Validate semver format
validate_semver() {
    local version="$1"
    if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?(\+[a-zA-Z0-9.-]+)?$ ]]; then
        echo "Error: Invalid semver format: $version"
        exit 1
    fi
}

# Update version in Cargo.toml (workspace)
update_cargo_toml() {
    local file="$1"
    local version="$2"

    if $DRY_RUN; then
        echo "[dry-run] Would update $file"
        return
    fi

    if [[ "$(uname)" == "Darwin" ]]; then
        sed -i '' "s/^version = \"[^\"]*\"/version = \"$version\"/" "$file"
    else
        sed -i "s/^version = \"[^\"]*\"/version = \"$version\"/" "$file"
    fi
    echo "Updated: $file"
}

# Update version in package.json using jq or sed
update_package_json() {
    local file="$1"
    local version="$2"

    if [[ ! -f "$file" ]]; then
        echo "Warning: $file not found, skipping"
        return
    fi

    if $DRY_RUN; then
        echo "[dry-run] Would update $file"
        return
    fi

    if command -v jq &> /dev/null; then
        local tmp
        tmp=$(mktemp)
        jq --arg v "$version" '.version = $v' "$file" > "$tmp" && mv "$tmp" "$file"
    else
        if [[ "$(uname)" == "Darwin" ]]; then
            sed -i '' "s/\"version\": \"[^\"]*\"/\"version\": \"$version\"/" "$file"
        else
            sed -i "s/\"version\": \"[^\"]*\"/\"version\": \"$version\"/" "$file"
        fi
    fi
    echo "Updated: $file"
}

# Update optional dependencies version in package.json
update_package_json_optional_deps() {
    local file="$1"
    local version="$2"

    if [[ ! -f "$file" ]]; then
        return
    fi

    if $DRY_RUN; then
        echo "[dry-run] Would update optionalDependencies in $file"
        return
    fi

    if command -v jq &> /dev/null; then
        local tmp
        tmp=$(mktemp)
        jq --arg v "$version" '
            if .optionalDependencies then
                .optionalDependencies |= with_entries(.value = $v)
            else
                .
            end
        ' "$file" > "$tmp" && mv "$tmp" "$file"
        echo "Updated optionalDependencies in: $file"
    else
        echo "Warning: jq not found, cannot update optionalDependencies in $file"
    fi
}

# Update the version literals that napi writes into the committed Node.js loader
update_node_loader() {
    local file="$1"
    local current="$2"
    local version="$3"

    if $DRY_RUN; then
        echo "[dry-run] Would update $file"
        return
    fi

    local tmp
    tmp=$(mktemp)
    sed "/bindingPackageVersion/s/${current//./\\.}/$version/g" "$file" >"$tmp"
    if ! grep -qF "bindingPackageVersion) !== '$version'" "$tmp"; then
        echo "Error: no version literal for $current replaced in $file"
        rm -f "$tmp"
        exit 1
    fi
    cat "$tmp" >"$file"
    rm -f "$tmp"
    echo "Updated: $file"
}

# Update scrape-core and scrape-cli versions in workspace dependencies
update_workspace_deps() {
    local file="$1"
    local version="$2"

    if $DRY_RUN; then
        echo "[dry-run] Would update scrape-core and scrape-cli deps in $file"
        return
    fi

    if [[ "$(uname)" == "Darwin" ]]; then
        sed -i '' "s/\(scrape-core.*version = \"\)[^\"]*/\1$version/" "$file"
        sed -i '' "s/\(scrape-cli.*version = \"\)[^\"]*/\1$version/" "$file"
    else
        sed -i "s/\(scrape-core.*version = \"\)[^\"]*/\1$version/" "$file"
        sed -i "s/\(scrape-cli.*version = \"\)[^\"]*/\1$version/" "$file"
    fi
    echo "Updated scrape-core and scrape-cli dependencies in: $file"
}

# Print SKILL.md with metadata.version of its frontmatter replaced; fail when there is none
rewrite_skill_version() {
    awk -v version="$2" '
        NR == 1 && $0 == "---" { front = 1; print; next }
        front && $0 == "---" { front = 0 }
        front && /^[^[:space:]]/ { metadata = ($0 == "metadata:") }
        front && metadata && /^  version:/ { $0 = "  version: \"" version "\""; found = 1 }
        { print }
        END { exit !found }
    ' "$1"
}

# Run before any file is written, so that a failure leaves no half-bumped tree
check_skill_versions() {
    local manifest="$SKILL_DIR/.claude-plugin/plugin.json"
    if ! grep -qs '"version"[[:space:]]*:' "$manifest"; then
        echo "Error: no version field in $manifest"
        exit 1
    fi
    if ! rewrite_skill_version "$SKILL_DIR/SKILL.md" "$1" >/dev/null; then
        echo "Error: no metadata.version in $SKILL_DIR/SKILL.md"
        exit 1
    fi
}

# Update metadata.version of the agent skill
update_skill_version() {
    local file="$SKILL_DIR/SKILL.md"
    local version="$1"

    if $DRY_RUN; then
        echo "[dry-run] Would update $file"
        return
    fi

    local tmp
    tmp=$(mktemp)
    rewrite_skill_version "$file" "$version" >"$tmp"
    cat "$tmp" >"$file"
    rm -f "$tmp"
    echo "Updated: $file"
}

# Update all lock files across ecosystems
update_lockfiles() {
    if $DRY_RUN; then
        echo "[dry-run] Would update lock files:"
        echo "  - Cargo.lock (cargo update --workspace)"
        echo "  - fuzz/Cargo.lock (cargo update --workspace)"
        echo "  - crates/scrape-py/uv.lock (uv lock)"
        echo "  - crates/scrape-node/pnpm-lock.yaml (pnpm install --lockfile-only)"
        echo "  - crates/scrape-wasm/pnpm-lock.yaml (pnpm install --lockfile-only)"
        return
    fi

    echo ""
    echo "Updating lock files..."

    # Rust
    if command -v cargo &> /dev/null; then
        # --workspace: a plain update would also upgrade every third-party dependency.
        (cd "$PROJECT_ROOT" && cargo update --workspace --quiet)
        echo "Updated: Cargo.lock"
        # The fuzz package is a workspace of its own and depends on scrape-core by path.
        cargo update --workspace --quiet --manifest-path "$PROJECT_ROOT/fuzz/Cargo.toml"
        echo "Updated: fuzz/Cargo.lock"
    else
        echo "Warning: cargo not found, skipping Cargo.lock"
    fi

    # Python
    if command -v uv &> /dev/null && [[ -f "$PROJECT_ROOT/crates/scrape-py/pyproject.toml" ]]; then
        (cd "$PROJECT_ROOT/crates/scrape-py" && uv lock --quiet 2>/dev/null || true)
        echo "Updated: crates/scrape-py/uv.lock"
    fi

    # Node.js
    if command -v pnpm &> /dev/null; then
        if [[ -f "$PROJECT_ROOT/crates/scrape-node/package.json" ]]; then
            (cd "$PROJECT_ROOT/crates/scrape-node" && pnpm install --lockfile-only --silent 2>/dev/null || true)
            echo "Updated: crates/scrape-node/pnpm-lock.yaml"
        fi

        # WASM
        if [[ -f "$PROJECT_ROOT/crates/scrape-wasm/package.json" ]]; then
            (cd "$PROJECT_ROOT/crates/scrape-wasm" && pnpm install --lockfile-only --silent 2>/dev/null || true)
            echo "Updated: crates/scrape-wasm/pnpm-lock.yaml"
        fi
    else
        echo "Warning: pnpm not found, skipping Node.js/WASM lock files"
    fi
}

main() {
    local current_version
    current_version=$(get_current_version)
    echo "Current version: $current_version"

    local new_version
    new_version=$(calculate_version "$current_version" "$VERSION_ARG")
    validate_semver "$new_version"
    echo "New version: $new_version"
    echo ""

    check_skill_versions "$new_version"

    if $DRY_RUN; then
        echo "=== Dry Run Mode ==="
        echo ""
    fi

    # Update workspace Cargo.toml
    update_cargo_toml "$PROJECT_ROOT/Cargo.toml" "$new_version"
    update_workspace_deps "$PROJECT_ROOT/Cargo.toml" "$new_version"

    # Update Node.js package.json
    update_package_json "$PROJECT_ROOT/crates/scrape-node/package.json" "$new_version"
    update_package_json_optional_deps "$PROJECT_ROOT/crates/scrape-node/package.json" "$new_version"

    update_node_loader "$PROJECT_ROOT/crates/scrape-node/index.js" "$current_version" "$new_version"

    # Update WASM package.json
    update_package_json "$PROJECT_ROOT/crates/scrape-wasm/package.json" "$new_version"

    # Update npm platform packages
    local npm_dir="$PROJECT_ROOT/crates/scrape-node/npm"
    if [[ -d "$npm_dir" ]]; then
        for pkg_dir in "$npm_dir"/*/; do
            if [[ -f "$pkg_dir/package.json" ]]; then
                update_package_json "$pkg_dir/package.json" "$new_version"
            fi
        done
    fi

    # Update the agent skill and its plugin manifest
    update_skill_version "$new_version"
    update_package_json "$SKILL_DIR/.claude-plugin/plugin.json" "$new_version"

    # Update lock files
    update_lockfiles

    echo ""
    echo "=== Version bump complete ==="
    echo ""
    echo "Next steps:"
    echo "  1. Review changes: git diff"
    echo "  2. Update CHANGELOG.md"
    echo "  3. Commit on a release branch: git commit -am 'chore(release): $new_version'"
    echo "  4. Open a pull request and merge it"
    echo "  5. Tag that commit on main: git tag v$new_version <commit>"
    echo "  6. Push the tag: git push origin v$new_version"
}

main
