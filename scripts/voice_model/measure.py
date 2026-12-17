"""Optional calibration, separate from the app and all normal builds.

Measure the CC0 reference notes specified by the local manifest. Verify each
source blob and discard its decoded frames after estimating the partials.
Usage: python3 scripts/voice_model/measure.py destination.npz
"""

import hashlib
import json
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from urllib.parse import quote

import numpy as np
from scipy.signal import butter, sosfilt

HERE = Path(__file__).resolve().parent
REVISIONS = {
    "VCSL": ("sgossner", "c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e"),
    "Meta-open-sound": (
        "facebookincubator",
        "514c926efecdb3c7812bf00eedf8e5c8d61dd681",
    ),
    "VSCO-2-CE": ("sgossner", "440300901dfe9275fd84e0b7763af1f8443ae62e"),
}
R = 24000
H = 28
TIMES = np.array(
    [
        0.005,
        0.013,
        0.026,
        0.045,
        0.078,
        0.13,
        0.21,
        0.325,
        0.5,
        0.77,
        1.14,
        1.69,
        2.48,
        3.60,
    ]
)


def estimate(s, f, kind):
    h = np.arange(1, 14)
    freqs = f * (1 + np.linspace(-0.023, 0.023, 241))
    b = (
        np.linspace(0.0, 0.00084, 47)
        if kind in ("grand", "upright")
        else np.linspace(0.0, 0.00021, 17)
    )
    ratios = h[None, :] * np.sqrt((1 + b[:, None] * h**2) / (1 + b[:, None]))
    d = np.rint(2 * freqs[None, :, None] * ratios[:, None, :]).astype(int)
    v = s[d.clip(0, len(s) - 1)] ** 0.52
    score = (v / np.sqrt(h)).sum(-1)
    i, j = np.unravel_index(np.argmax(score), score.shape)
    return freqs[j], b[i]


def analyse(y, midi, kind):
    expected = 440 * 2 ** ((midi - 69) / 12)
    y = sosfilt(
        butter(2, min(0.42 * expected, 74.0), btype="highpass", fs=R, output="sos"),
        y,
        axis=0,
    )
    # Use the first mechanical or tonal onset, excluding noise at the head.
    xx = np.max(np.abs(y), axis=1)
    start = max(int(np.argmax(xx > xx.max() * 0.068)) - 12, 0)
    y = y[start:]
    size = min(len(y), int(R * 1.15))
    if not size or np.max(xx) < 1e-6:
        raise ValueError("silent")
    p = np.linalg.norm(
        np.fft.rfft(y[:size] * np.hanning(size)[:, None], n=2 * R, axis=0), axis=1
    )
    f, b = estimate(p, expected, kind)
    h = np.arange(1, H + 1)
    hz = h * f * np.sqrt((1 + b * h * h) / (1 + b))
    z = np.pad(y, ((R // 4, 4 * R), (0, 0)))
    amp = []
    for t in TIMES:
        dur = max(2.95 / f, min(0.136, 0.012 + t * 0.77))
        samples = round(R * dur / 2) * 2
        center = int(R * t) + R // 4
        a = z[center - samples // 2 : center + samples // 2]
        w = np.hanning(samples)
        nfft = 8192
        mag = np.fft.rfft(a * w[:, None], axis=0, n=nfft)
        power = np.sum(np.abs(mag) ** 2, axis=1) / (nfft * np.sum(w * w))
        axis = np.fft.rfftfreq(nfft, d=1 / R)
        cum = np.r_[0, np.cumsum(power)]
        radius = np.minimum(0.44 * f, np.maximum(1.80 / dur, hz * 0.014))
        left, right = np.searchsorted(axis, [hz - radius, hz + radius])
        signal = cum[right] - cum[left]
        floor = np.percentile(power[10:3000], 25)
        signal = np.maximum(signal - (right - left) * floor, 0.0)
        amp.append((hz < 8900.0) * signal)
    a = np.maximum(0, np.array(amp))
    peak = np.sqrt(np.max(a.sum(1)))
    if not (np.isfinite(peak) and peak > 1e-7):
        raise ValueError("Empty or non-finite reference")
    return np.sqrt(a) / peak, b


def measure(row):
    name, midi, _, _, repo, path, sha = row
    org, rev = REVISIONS[repo]
    url = f"https://raw.githubusercontent.com/{org}/{repo}/{rev}/" + quote(path)
    blob = subprocess.check_output(
        [
            "curl",
            "-fLsS",
            "--connect-timeout",
            "8",
            "--max-time",
            "35",
            "--retry",
            "1",
            "--max-filesize",
            "9600000",
            url,
        ]
    )
    digest = hashlib.sha1(
        b"blob " + str(len(blob)).encode() + bytes(1) + blob
    ).hexdigest()
    if digest != sha:
        raise ValueError(f"Unexpected Git object for {path}")
    decoded = subprocess.check_output(
        [
            "ffmpeg",
            "-nostdin",
            "-loglevel",
            "error",
            "-i",
            "pipe:0",
            "-t",
            "4.8",
            "-ar",
            "24000",
            "-ac",
            "2",
            "-f",
            "f32le",
            "pipe:1",
        ],
        input=blob,
        timeout=25,
    )
    signal = np.frombuffer(decoded, dtype="<f4").reshape(-1, 2)
    return analyse(signal, midi, name)


def main(destination):
    manifest = json.loads((HERE / "measurements.json").read_text())
    if len(manifest) != 475:
        raise ValueError("Unexpected number of references")
    with ThreadPoolExecutor(max_workers=3) as pool:
        estimates = list(pool.map(measure, manifest))
    response, stretch = zip(*estimates)
    with Path(destination).open("xb") as file:
        np.savez_compressed(
            file,
            response=np.round(np.array(response) * 32768).astype(np.uint16),
            stretch=np.array(stretch, dtype=np.float32),
        )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
