"""Check the exact artifact published by Pages. No third-party parser required."""
import gzip
import json
import os
import re
from collections import Counter
from pathlib import Path

MIB = 1024 * 1024
REPORT = Path("target/site-report")
SITE = Path("web/site")
MODULE = SITE / "pkg/bbui_site_bg.wasm.gz"


def uint(buf, offset):
    """Decode a WASM unsigned LEB128 field."""
    value = 0
    for shift in range(0, 35, 7):
        byte = buf[offset]
        offset += 1
        value |= (byte & 127) << shift
        if byte < 128:
            return value, offset
    raise ValueError("invalid u32")


def sections(wasm):
    if not wasm.startswith(b"\0asm\1\0\0\0"):
        raise ValueError("not a WASM module")
    i = 8
    while i < len(wasm):
        kind = wasm[i]
        size, i = uint(wasm, i + 1)
        if i + size > len(wasm):
            raise ValueError("truncated WASM section")
        if kind == 0:
            n, start = uint(wasm, i)
            name = wasm[start:start + n]
            if name in (b"name", b"producers") or name.startswith(b".debug"):
                raise ValueError(f"debug metadata shipped: {name!r}")
        else:
            yield kind, wasm[i:i + size]
        i += size


def contributors(code):
    count, i = uint(code, 0)
    # The final function map lists imports first. Iterator order is function index order.
    names = (REPORT / "functions.map").read_bytes().splitlines()
    if len(names) < count:
        raise ValueError("incomplete Binaryen function map")
    totals = Counter()
    for symbol in names[-count:]:
        size, i = uint(code, i)
        # Binaryen uses WAT hex escapes for spaces and brackets.
        plain = re.sub(rb"\\[0-9a-f]{2}", b" ", symbol)
        match = re.search(rb"(\w+) [0-9a-f]{16} ", plain)
        crate = match[1].decode() if match else "unattributed"
        totals[crate] += size
        i += size
    if i != len(code):
        raise ValueError("invalid WASM code section")
    return totals


def main():
    modules = [p for p in SITE.rglob("*") if p.name.endswith((".wasm", ".wasm.gz", ".wasm.br"))]
    if modules != [MODULE]:
        raise ValueError(f"expected one compressed site module, got {modules}")
    wasm = gzip.decompress(MODULE.read_bytes())
    parts = dict(sections(wasm))
    # Codec tables can contain magic bytes. Require image headers, not bare signatures.
    image = re.search(rb"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR|"
                      rb"\xff\xd8\xff[\xe0-\xef]..(?:JFIF|Exif)|RIFF....WEBPVP|"
                      rb"GIF8[79]a....[\x80-\xff]..(?=.{8})", parts[11], re.S)
    if image or any(re.search(r"!\[[^\]]*\]\(", p.read_text()) for p in Path("crates/bbui_site/lessons").glob("*.md")):
        raise ValueError("replace embedded images with a live BBUI example")
    totals = contributors(parts[10])
    sizes = {"raw": len(wasm), "gzip": MODULE.stat().st_size}
    budgets = {"raw": 36 * MIB, "gzip": 11 * MIB}
    base = REPORT / "main.gz"
    prior = {}
    if base.exists():
        prior = {"raw": len(gzip.decompress(base.read_bytes())), "gzip": base.stat().st_size}
    lines = ["## BBUI WASM", "", "| Payload | MiB | Budget | Δ vs deployed main |",
             "|---|---:|---:|---:|"]
    for key, size in sizes.items():
        delta = f"{(size - prior[key])/MIB:+.2f} MiB" if prior else "unavailable"
        lines.append(f"| {key} | {size/MIB:.2f} | {budgets[key]/MIB:.0f} MiB | {delta} |")
    lines.extend(["", "Largest code contributors by first Rust crate in the optimized symbol. "
                  "Shared generics make this attribution approximate.", ""])
    for crate, size in totals.most_common(10):
        lines.append(f"- `{crate}` {size/MIB:.2f} MiB")
    (REPORT / "sizes.json").write_text(json.dumps(dict(sizes, code=totals), indent=2) + "\n")
    summary = "\n".join(lines) + "\n"
    print(summary)
    if "GITHUB_STEP_SUMMARY" in os.environ:
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f:
            f.write(summary)
    if any(sizes[k] > budgets[k] for k in sizes):
        raise SystemExit("Site payload exceeded its size budget")


if __name__ == "__main__":
    main()
