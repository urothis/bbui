#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"
expected_version="$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)"
if [[ -z "$expected_version" ]]; then
  printf 'Could not find wasm-bindgen in Cargo.lock.\n' >&2
  exit 1
fi
tool_dir="$repo_root/target/assistant-web-tools"
if command -v wasm-bindgen >/dev/null 2>&1 && [[ "$(wasm-bindgen --version)" == "wasm-bindgen $expected_version" ]]; then
  wasm_bindgen="$(command -v wasm-bindgen)"
else
  wasm_bindgen="$tool_dir/bin/wasm-bindgen"
  if [[ ! -x "$wasm_bindgen" ]] || [[ "$("$wasm_bindgen" --version)" != "wasm-bindgen $expected_version" ]]; then
    cargo install wasm-bindgen-cli --version "$expected_version" --locked --root "$tool_dir" --force
  fi
fi
cargo build -p bbui --example assistant_showcase --target wasm32-unknown-unknown --release --locked
"$wasm_bindgen" \
  target/wasm32-unknown-unknown/release/examples/assistant_showcase.wasm \
  --target web \
  --out-dir web/assistant_showcase/pkg
gzip -n -9 -c web/assistant_showcase/pkg/assistant_showcase_bg.wasm \
  > web/assistant_showcase/pkg/assistant_showcase_bg.wasm.gz
printf 'Serve web/assistant_showcase over HTTP and open it in a WebGPU browser.\n'
