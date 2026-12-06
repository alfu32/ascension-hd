#!/usr/bin/env python3
# Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
"""Build the HD AppImage (+ zsync) from the release binary.

    cargo build --release --locked -p ascension-hd
    python3 tools/release/appimage.py --arch x86_64   # -> dist/ascension-hd-X-linux-<arch>.AppImage

appimagetool and the type 2 runtime are pinned by SHA-256 in packaging/appimage-inputs.json (the
same pins as the public game), as are the runtime's licence notices, fetched at build time into
usr/share/doc. appimagetool runs with APPIMAGE_EXTRACT_AND_RUN=1, so FUSE is not required.
Everything the game reads at run time is compiled into the binary.
"""

import argparse
import hashlib
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import tempfile
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP = "ascension-hd"
REPO = ("alfu32", "ascension-hd")


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def download(url: str, digest: str, dest: Path, attempts: int = 4) -> Path:
    """Download once into `dest` and verify the pinned SHA-256 (retries network errors)."""
    if dest.is_file() and sha256(dest) == digest:
        return dest
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(dest.suffix + ".part")
    for attempt in range(1, attempts + 1):
        try:
            request = urllib.request.Request(url, headers={"User-Agent": "release-script"})
            with urllib.request.urlopen(request, timeout=120) as r, tmp.open("wb") as f:
                while chunk := r.read(1 << 20):
                    f.write(chunk)
            break
        except OSError:
            if attempt == attempts:
                raise
            time.sleep(5 * attempt)
    if sha256(tmp) != digest:
        raise SystemExit(f"{url}: SHA-256 mismatch")
    tmp.replace(dest)
    return dest


def host_arch() -> str:
    m = platform.machine().lower()
    return {"amd64": "x86_64", "arm64": "aarch64"}.get(m, m)


def version() -> str:
    text = (ROOT / "Cargo.toml").read_text()
    return re.search(r'^version = "([^"]+)"', text, flags=re.M).group(1)


def pins() -> dict:
    return json.loads((ROOT / "packaging/appimage-inputs.json").read_text())


def tools(arch: str, cache: Path):
    p = pins()
    selected = p.get(arch, p) if arch != "x86_64" else p
    host = host_arch()
    host_pins = p.get(host, p) if host != "x86_64" else p
    tool = download(host_pins["tool"]["url"], host_pins["tool"]["sha256"], cache / f"appimagetool-{host}.AppImage")
    tool.chmod(tool.stat().st_mode | stat.S_IEXEC)
    runtime = download(selected["runtime"]["url"], selected["runtime"]["sha256"], cache / f"runtime-{arch}")
    return tool, runtime


def build_appdir(appdir: Path, binary: Path, ver: str, cache: Path):
    if appdir.exists():
        shutil.rmtree(appdir)
    usr = appdir / "usr"
    (usr / "bin").mkdir(parents=True)
    shutil.copy2(binary, usr / "bin" / APP)
    desktop = (ROOT / f"packaging/linux/{APP}.desktop").read_text().replace("@VERSION@", ver)
    for d in (appdir, usr / "share/applications"):
        d.mkdir(parents=True, exist_ok=True)
        (d / f"{APP}.desktop").write_text(desktop)
    icon = ROOT / f"packaging/{APP}.png"
    shutil.copy2(icon, appdir / f"{APP}.png")
    shutil.copy2(icon, appdir / ".DirIcon")
    hicolor = usr / "share/icons/hicolor/512x512/apps"
    hicolor.mkdir(parents=True)
    shutil.copy2(icon, hicolor / f"{APP}.png")
    doc = usr / f"share/doc/{APP}"
    doc.mkdir(parents=True)
    for name in ("LICENSE", "THIRD-PARTY-NOTICES.md"):
        shutil.copy2(ROOT / name, doc / name)
    for notice in pins().get("notices", []):
        dest = doc / "appimage-runtime" / notice["file"]
        download(notice["url"], notice["sha256"], cache / "notices" / notice["file"])
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(cache / "notices" / notice["file"], dest)
    shutil.copy2(ROOT / "packaging/linux/AppRun", appdir / "AppRun")
    (appdir / "AppRun").chmod(0o755)


def verify(image: Path, ver: str):
    """The finished AppImage holds the desktop entry, icon and binary, and starts."""
    problems = []
    env = dict(os.environ, APPIMAGE_EXTRACT_AND_RUN="1")
    with tempfile.TemporaryDirectory() as tmp:
        for pattern in (f"{APP}.desktop", f"{APP}.png", ".DirIcon", "usr/bin/*"):
            subprocess.run([str(image.resolve()), "--appimage-extract", pattern], cwd=tmp, env=env,
                           check=True, stdout=subprocess.DEVNULL)
        root = Path(tmp) / "squashfs-root"
        for f in (f"{APP}.desktop", f"{APP}.png", ".DirIcon", f"usr/bin/{APP}"):
            if not (root / f).exists():
                problems.append(f"{f} missing in the AppImage")
        if f"X-AppImage-Version={ver}" not in (root / f"{APP}.desktop").read_text():
            problems.append("the desktop entry does not carry the version")
    out = subprocess.run([str(image.resolve()), "--version"], capture_output=True, text=True, env=env, cwd="/")
    if out.returncode != 0 or not re.search(r"\d+\.\d+\.\d+", out.stdout):
        problems.append(f"--version printed {out.stdout.strip()!r} {out.stderr.strip()!r}")
    if problems:
        raise SystemExit("AppImage check failed:\n  " + "\n  ".join(problems))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--binary", type=Path, default=ROOT / "target/release" / APP)
    ap.add_argument("--arch", default=host_arch())
    ap.add_argument("--output", type=Path, default=ROOT / "dist")
    a = ap.parse_args()
    ver = version()
    if not a.binary.is_file():
        raise SystemExit(f"{a.binary} not found; run cargo build --release first")
    cache = ROOT / "target/appimage-tools"
    tool, runtime = tools(a.arch, cache)
    appdir = ROOT / "target/appimage/AscensionHD.AppDir"
    build_appdir(appdir, a.binary, ver, cache)
    a.output.mkdir(parents=True, exist_ok=True)
    image = a.output / f"{APP}-{ver}-linux-{a.arch}.AppImage"
    update = f"gh-releases-zsync|{REPO[0]}|{REPO[1]}|latest|{APP}-*-linux-{a.arch}.AppImage.zsync"
    cmd = [str(tool), "--no-appstream", "--runtime-file", str(runtime), "-u", update,
           str(appdir), str(image.resolve())]
    env = dict(os.environ, APPIMAGE_EXTRACT_AND_RUN="1", ARCH=a.arch, VERSION=ver)
    subprocess.run(cmd, check=True, env=env, cwd=a.output)
    verify(image, ver)
    for f in [image, *a.output.glob(image.name + ".zsync")]:
        (f.parent / (f.name + ".sha256")).write_text(f"{sha256(f)}  {f.name}\n")
    print(image)


if __name__ == "__main__":
    main()
