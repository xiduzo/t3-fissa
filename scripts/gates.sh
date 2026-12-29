#!/usr/bin/env bash
# Every check a change has to pass. CI runs this same file.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"

echo "== fissa-core"
cd "$root/crates/fissa-core"
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo check --locked --target wasm32-unknown-unknown

echo "== fissa-node"
cd "$root/crates/fissa-node"
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked

echo "== fissa-mobile"
cd "$root/crates/fissa-mobile"
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked

echo "== native"
cd "$root"
bun install --frozen-lockfile
bun run check-types
bun --filter native doctor

echo "== site"
cd "$root"
bun --filter site check-types
bun --filter site test
bun --filter site build

echo "gates passed"
