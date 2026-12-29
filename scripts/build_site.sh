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
cargo build --release --locked -p bbui_site --target wasm32-unknown-unknown
"$bindgen" --target web --no-typescript --out-dir web/site/pkg target/wasm32-unknown-unknown/release/bbui_site.wasm
test "$(find web/site -name '*.wasm' | wc -l)" -eq 1
wc -c web/site/pkg/bbui_site_bg.wasm
# One compressed module for static hosts, including those without content negotiation.
gzip -nf -6 web/site/pkg/bbui_site_bg.wasm
wc -c web/site/pkg/bbui_site_bg.wasm.gz
