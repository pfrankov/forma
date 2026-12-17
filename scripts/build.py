"""Compile the synthesizer before embedding it in the native server."""
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def compile_package(name, *args):
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir",
                    "target", "-p", name, *args], cwd=ROOT, check=True)


def synth():
    target = "wasm32-unknown-unknown"
    compile_package("forma-synth", "--target", target)
    return ROOT / "target" / target / "release" / "forma_synth.wasm"


def build():
    synth()
    compile_package("forma")


if __name__ == "__main__":
    build()
