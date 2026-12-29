#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)
: "${version:?missing wasm-bindgen version}"
if [[ "$(wasm-bindgen --version 2>/dev/null || true)" == "wasm-bindgen $version" ]]; then
    bindgen=wasm-bindgen
else
    bindgen=target/site-tools/bin/wasm-bindgen
    if [[ "$("$bindgen" --version 2>/dev/null || true)" != "wasm-bindgen $version" ]]; then
        cargo install wasm-bindgen-cli --version "$version" --locked --root target/site-tools --force
    fi
fi
# Retain the optimized function map in CI, never in the Pages bundle.
tools=target/site-tools
mkdir -p "$tools" target/site-report
optimizer=${WASM_OPT:-wasm-opt}
if ! "$optimizer" --version 2>/dev/null | grep -qE '^wasm-opt version 130( |$)'; then
    case "$(uname -sm)" in
        'Linux x86_64') arch=x86_64; digest=0a18362361ad05465118cd8eeb72edaeec89de6894bc283576ef4e07aa3babcc ;;
        'Linux aarch64') arch=aarch64; digest=e6ae6e09ac40f4e14bc5be6f687c58e2995c84170013975fa641809dd3b480a0 ;;
        *) echo "Install Binaryen 130 and put wasm-opt on PATH" >&2; exit 1 ;;
    esac
    optimizer=$tools/binaryen-version_130/bin/wasm-opt
    if [[ ! -x "$optimizer" ]]; then
        archive="$tools/binaryen.tar.gz"
        curl -fLsS --retry 3 "https://github.com/WebAssembly/binaryen/releases/download/version_130/binaryen-version_130-$arch-linux.tar.gz" -o "$archive"
        echo "$digest  $archive" | sha256sum -c -
        tar -xzf "$archive" -C "$tools" binaryen-version_130/bin/wasm-opt
    fi
fi

cargo build --profile wasm-release --locked -p bbui_site --target wasm32-unknown-unknown
work=$(mktemp -d target/site-build.XXXXXX)
trap 'rm -rf "$work"' EXIT
"$bindgen" --target web --no-typescript --remove-producers-section --out-dir "$work" \
    "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm-release/bbui_site.wasm"
wasm=bbui_site_bg.wasm
"$optimizer" "$work/$wasm" -Oz --symbolmap=target/site-report/functions.map -o "$work/release.wasm"
if command -v libdeflate-gzip >/dev/null; then
    libdeflate-gzip -12 -c "$work/release.wasm" > "$work/$wasm.gz"
else
    gzip -n9c "$work/release.wasm" > "$work/$wasm.gz"
fi
mkdir -p web/site/pkg
mv "$work/bbui_site.js" "$work/$wasm.gz" web/site/pkg/
python3 scripts/site_size.py
