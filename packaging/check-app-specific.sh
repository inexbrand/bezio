#!/usr/bin/env bash
# Bezio's package identity checks, run by the Packaging lint workflow (.github/workflows/packaging-lint.yml):
# both Flatpak manifests name the app id and the `bezio` command and agree on the sandbox, and the
# freedesktop files carry the same app id.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

python3 - <<'PYEOF'
import xml.etree.ElementTree as ET
import yaml

APP_ID = "com.inexbrand.bezio"
manifests = []
for name in (APP_ID + ".yml", APP_ID + ".bundle.yml"):
    with open("packaging/linux/flatpak/" + name) as source:
        manifest = yaml.safe_load(source)
    assert manifest["id"] == APP_ID and manifest["command"] == "bezio", name
    manifests.append(manifest)
for key in ("runtime", "runtime-version", "sdk", "finish-args"):
    assert manifests[0][key] == manifests[1][key], f"Flatpak manifests disagree on {key}"

desktop = open(f"packaging/linux/{APP_ID}.desktop").read()
for line in (f"Icon={APP_ID}", f"StartupWMClass={APP_ID}", "Exec=bezio %F", "application/x-bezio"):
    assert line in desktop, f"desktop entry lacks {line}"

meta = ET.parse(f"packaging/linux/{APP_ID}.metainfo.xml.in").getroot()
assert meta.findtext("id") == APP_ID, "metainfo id"
assert meta.find("launchable").text == APP_ID + ".desktop", "metainfo launchable"

ns = {"m": "http://www.freedesktop.org/standards/shared-mime-info"}
mime = ET.parse(f"packaging/linux/{APP_ID}.mime.xml").getroot()
types = {t.get("type"): [g.get("pattern") for g in t.findall("m:glob", ns)] for t in mime.findall("m:mime-type", ns)}
assert types.get("application/x-bezio") == ["*.bezio", "*.vectorcraft", "*.drawcraft"], types

plist = open("packaging/macos/Info.plist.in").read()
assert f"<string>{APP_ID}</string>" in plist and "<string>bezio</string>" in plist, "Info.plist identity"
print("Bezio package identity ok")
PYEOF
