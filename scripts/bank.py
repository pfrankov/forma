"""Prepare the offline Pulse multisamples. Ordinary builds never fetch anything."""

import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
import urllib.parse
import wave
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from scipy import signal

from contact import contact_frame

BANK = Path(__file__).resolve().parents[1] / "engine/bank"
RATE = 48000


def original(item, cache):
    url = item["url"]
    source = urllib.parse.urlparse(url)
    if source.hostname != "raw.githubusercontent.com" or source.scheme != "https":
        raise ValueError(url)
    path = cache / item["bank"] / urllib.parse.unquote(Path(source.path).name)
    if not path.exists():
        path.parent.mkdir(exist_ok=True, parents=True)
        data = subprocess.run(
            ["curl", "-fsS", "--max-time", "45", "--max-filesize", "5000000", url],
            check=True,
            capture_output=True,
            timeout=50,
        ).stdout
        if hashlib.sha256(data).hexdigest() != item["source_sha256"]:
            raise ValueError(url)
        path.write_bytes(data)
    if hashlib.sha256(path.read_bytes()).hexdigest() != item["source_sha256"]:
        raise ValueError(path)
    audio = subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-v",
            "error",
            "-i",
            str(path),
            "-ac",
            "1",
            "-ar",
            str(RATE),
            "-t",
            "5",
            "-f",
            "f32le",
            "pipe:1",
        ],
        check=True,
        timeout=15,
        capture_output=True,
    ).stdout
    return np.frombuffer(audio, dtype="<f4").astype(float)


def tuning(x, nominal):
    if not nominal:
        return 0.0
    # Measure the stable harmonic peaks after the strike; the loudest
    # partial of the Unitra registers is frequently not the fundamental.
    section = x[round(0.055 * RATE) : round(0.49 * RATE)]
    response = np.abs(np.fft.rfft(section * np.hanning(len(section)), RATE * 4))
    base = 440.0 * 2 ** ((nominal - 69.0) / 12.0)
    cents = np.arange(-36, 37, dtype=float)
    frequency = base * 2 ** (cents / 1200.0)
    power = sum(
        np.interp(frequency * n * 4, np.arange(len(response)), response) / n**0.4
        for n in range(1, 7)
    )
    return nominal + 0.01 * cents[power.argmax()]


def trim_gesture(audio, group):
    """Centre the useful contact inside a short percussion gate.

    The first nonzero sample can be a preparatory motion. Measure 3 ms
    windows after filtering. Leave room for grains to approach the shaker
    wall, but put the frame contact under the beater's much shorter gate.
    """
    if group not in {"FRAME", "SAND", "SHAKER"}:
        return audio
    width = round(0.003 * RATE)
    count = min(len(audio) // width, 50)
    if not count:
        return audio
    power = np.mean(audio[: count * width].reshape(count, width) ** 2, axis=1)
    fraction, lead = (0.25, 0.0015) if group == "FRAME" else (0.10, 0.006)
    start = int(np.argmax(power >= fraction * np.max(power))) * width - round(lead * RATE)
    if start < round(0.004 * RATE):
        return audio
    # The edge of an analysed window can be anywhere in the waveform.
    crossings = np.flatnonzero(np.diff(np.signbit(audio[start - 48 : start + 1])))
    if crossings.size:
        start += int(crossings[-1]) - 47
    return audio[start:]


def contact_gain(group, pcm, rate):
    """Tame excess energy of a short strike without boosting quiet brushes."""
    if group in {"EIGHT", "NINE", "DRY", "DRUM"}:
        return 1.0  # Kick bodies are tuned separately in the rack.
    frames = round(rate * 0.050)
    portion = pcm[:frames].astype(np.float64) / 32768.0
    rms = np.sqrt(np.dot(portion, portion) / frames)
    return (0.195 / max(rms, 0.195)) ** 0.75


def convert(index, item, cache, target_dir):
    audio = original(item, cache)
    start = max(0, np.argmax(np.abs(audio) > 0.025 * np.max(np.abs(audio))) - 12)
    audio = signal.sosfilt(
        signal.butter(2, item["highpass"], "highpass", fs=RATE, output="sos"),
        audio[start:],
    )
    audio = trim_gesture(audio, item["group"])
    center = tuning(audio, item["pitch"])
    rate = item["rate"]
    audio = audio[: round(RATE * item["duration"])]
    # Keep the very first millisecond. Fade before the finite sample runs out.
    n = int(min(len(audio) * 0.12, RATE * (0.045 if center else 0.012)))
    audio[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    audio[:7] *= np.linspace(0, 1, 7)
    data = signal.resample_poly(audio, rate, RATE, window=("kaiser", 8.6))
    peak = np.max(np.abs(data))
    data = data * (0.94 / peak)
    if not np.all(np.isfinite(data)) or len(data) < 16:
        raise ValueError(item["file"])
    data[-4:] = 0
    pcm = np.rint(data * 32767.0).astype("<i2")
    if center:
        rms = np.sqrt(np.mean(data[: round(rate * 0.12)] ** 2))
        if item["group"] in {"TENOR", "HARMON"}:
            # The air arrives after the initial tongue. Normalizing that
            # click alone would over-amplify notes with a late crescendo.
            width = round(rate * 0.08)
            windows = data[: len(data) // width * width].reshape(-1, width)
            body = np.sqrt(np.mean(windows**2, axis=1))
            rms = max(rms, float(np.quantile(body, 0.90)))
        gain = min(2.2, 0.32 / rms)
    else:
        gain = contact_gain(item["group"], pcm, rate)
    with wave.open(str(target_dir / item["file"]), "wb") as w:
        w.setparams((1, 2, rate, 0, "NONE", ""))
        w.writeframes(pcm.tobytes())
    return f'    zone!({index}, "{item["file"]}", {center:.2f}, {gain:.4f}, {item["velocity"]}, {contact_frame(pcm, rate, item["group"])}),'


def prepare(cache, target_dir):
    items = json.loads((BANK / "sources.json").read_text())
    if not 0 < len(items) <= 256 or len({p["file"] for p in items}) != len(items):
        raise ValueError("bank size or duplicates")
    groups = {}
    with ThreadPoolExecutor(4) as pool:
        for item, entry in zip(
            items, pool.map(lambda v: convert(*v, cache, target_dir), enumerate(items))
        ):
            groups.setdefault(item["group"], []).append(entry)
    bank = [
        "// Generated by scripts/bank.py. Each zone is an isolated note or drum hit."
    ]
    for name, lines in groups.items():
        bank.extend([f"pub(crate) const {name}: &[Zone] = &[", *lines, "];"])
    names = ",".join(item["file"] for item in items)
    bank.append(f'pub(crate) const NAMES: &str = "{names}";')
    (target_dir / "zones.rs").write_text("\n".join(bank) + "\n")


def build(cache, output):
    """Finish every source and confirm its digest before replacing any note."""
    sources = json.loads((BANK / "sources.json").read_text())
    with tempfile.TemporaryDirectory() as directory:
        target = Path(directory)
        prepare(cache, target)
        for item in sources:
            digest = hashlib.sha256((target / item["file"]).read_bytes()).hexdigest()
            if digest != item["prepared_sha256"]:
                raise ValueError(
                    "Prepared PCM differs from the recorded edition: " + item["file"]
                )
        if not (target / "zones.rs").read_bytes() == (BANK / "zones.rs").read_bytes():
            raise ValueError("Voice map differs from the recorded edition")
        output.mkdir(parents=True, exist_ok=True)
        for file in target.iterdir():
            shutil.copyfile(file, output / file.name)
        print(f"Verified {len(sources)} local one-shots and their pitch/velocity map.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cache", type=Path)
    parser.add_argument("--output", type=Path, default=BANK)
    args = parser.parse_args()
    build(args.cache, args.output)
