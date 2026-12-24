#!/usr/bin/env python3
"""Updates packaging/windows/winget/*.yaml with the exact version and MSI SHA-256."""
import hashlib
import pathlib
import re
import sys

if len(sys.argv) < 3:
    print("Usage: update-winget.py <version> <path-to-msi>")
    sys.exit(1)

version = sys.argv[1].lstrip("v")
msi_path = pathlib.Path(sys.argv[2])
sha256 = hashlib.sha256(msi_path.read_bytes()).hexdigest().upper()

winget_dir = pathlib.Path(__file__).resolve().parent / "winget"
for yaml_file in winget_dir.glob("*.yaml"):
    text = yaml_file.read_text(encoding="utf-8")
    text = re.sub(r"(?m)^PackageVersion: .*$", f"PackageVersion: {version}", text)
    text = re.sub(
        r"(?m)^    InstallerUrl: .*$",
        f"    InstallerUrl: https://github.com/dr-lexus-dr/Dictator-Telegram/releases/download/v{version}/Dictator-{version}-x86_64.msi",
        text,
    )
    text = re.sub(r"(?m)^    InstallerSha256: .*$", f"    InstallerSha256: {sha256}", text)
    yaml_file.write_text(text, encoding="utf-8")
print(f"Updated winget manifests for v{version} (SHA256={sha256})")
