#!/usr/bin/env bash
# Runs on an EAS builder before dependencies are installed (the
# `eas-build-pre-install` script in package.json). The native build compiles
# crates/fissa-mobile itself, and a builder comes without Rust.
set -euo pipefail

if ! command -v rustup >/dev/null && [ ! -x "$HOME/.cargo/bin/rustup" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
    sh -s -- -y --profile minimal --default-toolchain none
fi
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

# From the repository root, so rustup installs the version that
# rust-toolchain.toml pins and adds the targets to that one.
cd "$(dirname "$0")/../../.."
case "${EAS_BUILD_PLATFORM:-}" in
  ios) rustup target add aarch64-apple-ios ;;
  android) rustup target add aarch64-linux-android ;;
  *) echo "eas-rust: unknown platform '${EAS_BUILD_PLATFORM:-}', no Rust target added" >&2 ;;
esac
rustc --version
