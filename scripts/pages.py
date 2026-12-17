"""Build the static player for any URL prefix. No credentials or network required."""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import tempfile

from build import ROOT, synth

OUTPUT = ROOT / "target/pages"
REFERENCE = re.compile(r"""(?<=[('" ])\./([A-Za-z0-9_.-]+)(?=[)'"])""")


def player_files():
    # The same allowlist serves the native app. Never publish the source
    # directory, local preferences, render logs, tests, or build caches.
    rust = (ROOT / "src/main.rs").read_text()
    names = re.findall(r'^\s*"/[^"]*"\s*=>\s*"([\w.-]+)"\s*,', rust, re.M)
    if not {"index.html", "processor.js", "credits.txt", "Manrope-OFL.txt"} <= set(names):
        raise ValueError("Incomplete native player manifest")
    if len(names) != len(set(names)):
        raise ValueError("Duplicate asset")
    paths = {name: ROOT / "web" / name for name in names}
    paths["forma.wasm"] = synth()
    if any(p.is_symlink() or not p.is_file() for p in paths.values()):
        raise ValueError("Only regular files can be published")
    return paths


def versioned(text, revision, names):
    # A single revision covers ES imports, worker URLs, fonts and WASM.
    # File names stay valid for already open tabs across a deployment.
    def add_version(match):
        if match[1] not in names:
            raise ValueError(f"Unlisted asset: {match[1]}")
        return f"./{match[1]}?v={revision}"

    return REFERENCE.sub(add_version, text)


def publishable_site(revision):
    paths = player_files()
    if not revision:
        digest = hashlib.sha256()
        for name, path in sorted(paths.items()):
            digest.update(name.encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
        revision = digest.hexdigest()
    if not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", revision):
        raise ValueError("Expected a full Git or content digest")
    with tempfile.TemporaryDirectory(dir=OUTPUT.parent) as folder:
        dest = Path(folder) / "site"
        dest.mkdir()
        for name, path in paths.items():
            if path.suffix in {".html", ".js", ".css"}:
                text = versioned(path.read_text(), revision, paths)
                if name == "index.html":
                    text = text.replace(
                        "</head>", f'<meta name="forma-revision" content="{revision}">\n</head>'
                    )
                (dest / name).write_text(text)
            else:
                shutil.copyfile(path, dest / name)
        if OUTPUT.exists():
            OUTPUT.rename(Path(folder) / "old")
        dest.rename(OUTPUT)
    print(f"Published files prepared in {OUTPUT.relative_to(ROOT)} · {len(paths)} files · {revision}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision")
    publishable_site(parser.parse_args().revision)
