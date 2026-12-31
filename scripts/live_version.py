"""Read the latest successful main build. This helper never downloads an ISO."""
import json
import re
import sys
import tomllib
import urllib.request

REPO = "boxtimur003-collab/macostimor"
API = "https://api.github.com/repos/" + REPO


def read(url):
    req = urllib.request.Request(url, headers={"User-Agent": "Timor-Live-Update-Check"})
    with urllib.request.urlopen(req, timeout=8) as response:
        return response.read(1024 * 1024).decode("utf-8")


def latest(fetch=read):
    query = "/actions/workflows/timor-iso.yml/runs?branch=main&event=push&status=success&per_page=1"
    run = json.loads(fetch(API + query))["workflow_runs"][0]
    sha, rid = run["head_sha"], run["id"]
    if (run["head_branch"] != "main" or run["conclusion"] != "success"
            or run["event"] != "push" or not re.fullmatch("[a-f0-9]{40}", sha)
            or type(rid) is not int or rid <= 0):
        raise ValueError("Unexpected build")
    manifest = fetch(f"https://raw.githubusercontent.com/{REPO}/{sha}/Cargo.toml")
    version = tomllib.loads(manifest)["package"]["version"]
    if not re.fullmatch(r"[0-9]+[.][0-9]+[.][0-9]+", version):
        raise ValueError("Invalid version")
    artifacts = json.loads(fetch(f"{API}/actions/runs/{rid}/artifacts"))["artifacts"]
    aid = next((item["id"] for item in artifacts
                if item["name"] == "Timor-OS-Live-amd64" and item["expired"] is False
                and item["size_in_bytes"] > 0 and type(item["id"]) is int and item["id"] > 0), 0)
    return version, rid, aid


if __name__ == "__main__":
    try:
        print(*latest())
    except (OSError, ValueError, IndexError, KeyError, TypeError):
        sys.exit(1)
