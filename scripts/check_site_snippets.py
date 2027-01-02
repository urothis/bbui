"""Run the catalog through rustc using the site's real dependency set."""
import os
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory(dir=root / "crates/bbui_site/examples", prefix="catalog_") as temp:
    target = Path(temp)
    source = target / "main.rs"
    command = ["--locked", "-p", "bbui_site"]
    subprocess.run(
        ["cargo", "test", *command, "--bin", "bbui_site", "export_snippets", "--", "--ignored"],
        cwd=root, env=dict(os.environ, BBUI_SNIPPETS=str(source)), check=True,
    )
    print(f"Checking {source.read_text().count('fn check_')} Rust fragments", flush=True)
    subprocess.run(["cargo", "check", *command, "--example", target.name], cwd=root, check=True)
