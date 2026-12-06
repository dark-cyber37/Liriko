#!/usr/bin/env python3
"""Write the Tauri updater feed for one channel (used by step 4's one-click install).

  update-feed.py <channel> <version> <tag> <label> <dist dir> <out dir> [existing beta.json]

Feeds live as assets of the pre-release "update-feed":
  stable.json  newest stable          (stable builds read this)
  beta.json    newest beta OR stable  (beta builds read this; a stable newer than the last beta replaces it)
  dev.json     newest dev build       (dev builds read this)
Versions are semver: "0.3.1", "0.3.0-beta.3", "0.4.0-dev.80".
"""
import glob, json, os, re, sys
from datetime import datetime, timezone

channel, version, tag, label, dist, out = sys.argv[1:7]
old_beta = sys.argv[7] if len(sys.argv) > 7 else ""
repo = os.environ.get("GITHUB_REPOSITORY", "dark-cyber37/Liriko")

exe = [f for f in glob.glob(os.path.join(dist, "*.exe")) if os.path.exists(f + ".sig")]
if not exe:
    print("No signed installer (.exe + .exe.sig): updater feed skipped. Add the TAURI_SIGNING_PRIVATE_KEY secret.")
    sys.exit(0)
exe = exe[0]
signature = open(exe + ".sig", encoding="utf-8").read().strip()

if channel == "stable":
    feed_version = version
elif channel == "beta":
    feed_version = label                                  # 0.3.0-beta.3
else:
    feed_version = f"{version}-dev.{label.split('-')[-1]}"  # 0.4.0-dev.80

feed = {
    "version": feed_version,
    "notes": f"https://github.com/{repo}/releases/tag/{tag}",
    "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {
        "windows-x86_64": {
            "signature": signature,
            "url": f"https://github.com/{repo}/releases/download/{tag}/{os.path.basename(exe)}",
        }
    },
}

def key(v):
    """'0.3.0' > '0.3.0-beta.3' > '0.3.0-beta.2'."""
    m = re.match(r"(\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?", v or "")
    if not m:
        return (-1,)
    a, b, c, pre = m.groups()
    return (int(a), int(b), int(c), int(pre) if pre else 10**9)

os.makedirs(out, exist_ok=True)
written = []
def write(name):
    with open(os.path.join(out, name), "w", encoding="utf-8") as f:
        json.dump(feed, f, indent=2)
    written.append(name)

if channel == "stable":
    write("stable.json")
    prev = ""
    if old_beta and os.path.exists(old_beta):
        try:
            prev = json.load(open(old_beta, encoding="utf-8")).get("version", "")
        except ValueError:
            prev = ""
    if key(feed_version) > key(prev):
        write("beta.json")  # beta testers move on to the stable release
elif channel == "beta":
    write("beta.json")
else:
    write("dev.json")

print("updater feed:", ", ".join(written), "->", feed_version)
