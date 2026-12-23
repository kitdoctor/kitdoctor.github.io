# GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
"""Render the static site and publish the specific packages it links to."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

from package import BUILD, VERSION, PACKAGES, NAMES, hashes, validate, require

REPO = "kitdoctor/kitdoctor.github.io"
TAG = f"v{VERSION}-build.{BUILD}"
URL = f"https://github.com/{REPO}"
FILES = (*NAMES, "SHA256SUMS")


def metadata():
    sha = os.environ["GITHUB_SHA"]
    run = os.environ["GITHUB_RUN_ID"]
    require(re.fullmatch("[0-9a-f]{40}", sha) and run.isdecimal(), "Bad workflow reference")
    require(re.fullmatch(r"\d+\.\d+\.\d+", VERSION) and BUILD.isdecimal(), "Invalid version")
    return sha, run


def site():
    sha, run = metadata()
    out = Path("public")
    out.mkdir(exist_ok=True)
    demo = out / f"demo-{sha}"
    demo.mkdir(exist_ok=True)
    wasm = Path("dist/web/kitdoctor_bg.wasm")
    require(wasm.read_bytes().startswith(b"\0asm\x01\0\0\0"), "Missing WebAssembly demo")
    for file in (wasm, Path("dist/web/kitdoctor.js")):
        require(not file.is_symlink() and file.stat().st_size, file.name)
        shutil.copyfile(file, demo / file.name)
    shutil.copyfile("pages/demo.html", demo / "index.html")
    for name in ("LICENSE", "NOTICE", "THIRD_PARTY.txt"):
        shutil.copyfile(name, out / (name if name.endswith(".txt") else name + ".txt"))
    assets = f"{URL}/releases/download/{TAG}"
    html = Path("pages/index.html").read_text(encoding="utf8")
    for key, value in dict(REPO=URL, COMMIT=sha, VERSION=VERSION, BUILD=BUILD,
                           PIPELINE=run, ASSETS=assets).items():
        require(f"@{key}@" in html, "Missing site marker " + key)
        html = html.replace(f"@{key}@", value)
    require(not re.search(r"@[A-Z]+@", html), "Unresolved marker")
    for name in FILES:
        require(f'href="{assets}/{name}"' in html, "Missing download " + name)
    require(f"{URL}/tree/{sha}" in html and f"{URL}/actions/runs/{run}" in html, "Missing provenance")
    (out / "index.html").write_text(html, encoding="utf8")


def api(endpoint):
    return json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/{endpoint}"]))


def release():
    sha, run = metadata()
    require(os.environ["GITHUB_REPOSITORY"].lower() == REPO and
            os.environ["GITHUB_REF"] == "refs/heads/main", "Only upstream main can release")
    require(api("branches/main")["commit"]["sha"] == sha, "A newer commit superseded this build")
    require({p.name for p in PACKAGES.iterdir()} == set(FILES), "Unexpected release files")
    for name in NAMES:
        validate(name)
    sums = hashes()
    require((PACKAGES / "SHA256SUMS").read_bytes() == sums.encode(), "Checksums changed in transit")
    # Retrying deployment must never overwrite assets or reset their download counts.
    if not api(f"git/matching-refs/tags/{TAG}"):
        notes = (f"[Download KitDoctor](https://kitdoctor.github.io/) · [Source]({URL}/tree/{sha})"
                 f" · [Build and tests]({URL}/actions/runs/{run})\n\n"
                 "Windows x64, macOS (Apple silicon and Intel), Linux x64 and corresponding source. "
                 "Windows builds are unsigned. The universal Mac app is built and checked on Linux, with no macOS launch test. It is ad hoc signed and has no notarization.\n\n"
                 f"Original project © KitDoctor contributors · [Attribution]({URL}/blob/{sha}/NOTICE)\n\n"
                 "SHA-256\n\n```\n" + sums + "```")
        subprocess.run(["gh", "release", "create", TAG, "--repo", REPO, "--target", sha,
                        "--title", f"KitDoctor {VERSION} · Build {BUILD}", "--notes", notes, "--latest",
                        *(str(PACKAGES / n) for n in FILES)], check=True)
    release_info = api(f"releases/tags/{TAG}")
    require(api(f"git/ref/tags/{TAG}")["object"]["sha"] == sha, "Wrong release revision")
    require(not release_info["draft"] and not release_info["prerelease"], "Not a public release")
    assets = {item["name"]: item for item in release_info["assets"]}
    require(set(assets) == set(FILES) and all(a["state"] == "uploaded" for a in assets.values()),
            "Release assets incomplete")
    for name in FILES:
        digest = "sha256:" + hashlib.sha256((PACKAGES / name).read_bytes()).hexdigest()
        require(assets[name]["digest"] == digest, "Published asset differs: " + name)
    print(f"Verified {TAG} at {sha}")


if __name__ == "__main__":
    {"site": site, "release": release}[sys.argv[1]]()
