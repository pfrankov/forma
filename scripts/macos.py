"""Produce a relocatable ad hoc signed menu-bar app for the build Mac."""
import json
import plistlib
import shutil
import subprocess
import tempfile
from pathlib import Path
from build import ROOT, build

def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)

def package():
    build()
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--locked", "--format-version", "1"], cwd=ROOT,
    ))
    version, = {pkg["version"] for pkg in metadata["packages"]}
    target = ROOT / "target"
    app = target / "Форма.app"
    if app.exists():
        shutil.rmtree(app)
    bin_dir = app / "Contents/MacOS"
    resources = app / "Contents/Resources"
    for directory in (bin_dir, resources):
        directory.mkdir(parents=True)
    shutil.copy2(ROOT / "web/credits.txt", resources / "credits.txt")
    shutil.copy2(target / "release/forma", bin_dir / "forma-server")
    run("swiftc", "-O", "macos/Launcher.swift", "-o", bin_dir / "Forma")
    with tempfile.TemporaryDirectory(dir=target) as temp:
        icons = Path(temp) / "Forma.iconset"
        icons.mkdir()
        run("swift", "macos/Icon.swift", icons)
        run("iconutil", "-c", "icns", icons, "-o", resources / "Forma.icns")
    with (app / "Contents/Info.plist").open("wb") as stream:
        plistlib.dump(dict(
            CFBundleIdentifier="local.forma.music",
            CFBundleExecutable="Forma", CFBundleName="Форма",
            CFBundleDisplayName="Форма", CFBundlePackageType="APPL",
            CFBundleIconFile="Forma", CFBundleVersion="28",
            CFBundleShortVersionString=version, CFBundleDevelopmentRegion="ru",
            LSUIElement=True, NSHighResolutionCapable=True,
        ), stream)
    for item in (bin_dir / "forma-server", app):
        run("codesign", "--force", "--sign", "-", item)
    run("codesign", "--verify", "--deep", "--strict", app)
    print(app)

if __name__ == "__main__":
    package()
