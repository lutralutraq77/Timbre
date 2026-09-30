#!/usr/bin/env python3
"""Copy the universal preview and full-featured per-ABI APKs from Gradle output."""
import json
from pathlib import Path
import shutil
import sys

metadata_path, output, version = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
label = sys.argv[4] if len(sys.argv) > 4 else "preview"
if label not in {"preview", "optimized"}:
    raise SystemExit("Expected preview or optimized artifact label")
metadata = json.loads(metadata_path.read_text())
expected = {"universal", "arm64-v8a", "armeabi-v7a", "x86_64"}
artifacts = {}
for element in metadata["elements"]:
    filters = element.get("filters", [])
    abi = next((item["value"] for item in filters if item["filterType"] == "ABI"), "universal")
    if abi in artifacts:
        raise SystemExit(f"Duplicate ABI output: {abi}")
    artifacts[abi] = metadata_path.parent / element["outputFile"]
if set(artifacts) != expected:
    raise SystemExit(f"Expected {sorted(expected)}, found {sorted(artifacts)}")
if len(set(artifacts.values())) != len(artifacts):
    raise SystemExit("ABI outputs share a filename")
for abi, source in artifacts.items():
    suffix = "" if abi == "universal" else f"-{abi}"
    target = output / f"Timbre-{version}{suffix}-{label}.apk"
    shutil.copyfile(source, target)
    print(f"Built {target} ({target.stat().st_size / 1_000_000:.1f} MB)")
