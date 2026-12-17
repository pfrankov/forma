"""Measure the evolving harmonic balance of a single sustained note.

Usage: python3 scripts/voice_model/partials.py FILE --at 0.01 --length 0.36
Requires NumPy and FFmpeg. Local input only. Emits numbers, never audio.
"""

import argparse
import json
import math
import subprocess
from pathlib import Path

import numpy as np

RATE = 24000
PARTIALS = 32


def decode(path, at, length):
    raw = subprocess.check_output(
        [
            "ffmpeg",
            "-nostdin",
            "-loglevel",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-ss",
            str(at),
            "-i",
            str(path.resolve(strict=True)),
            "-t",
            str(length),
            "-vn",
            "-ar",
            str(RATE),
            "-ac",
            "1",
            "-f",
            "f32le",
            "pipe:1",
        ],
        timeout=20,
    )
    return np.frombuffer(raw, dtype="<f4").astype(np.float64)


def pitch(signal, low, high):
    """Estimate f0 even when the strongest peaks are at 2 f0 or 3 f0."""
    spectrum = abs(np.fft.rfft(signal * np.hanning(len(signal)), n=4 * RATE))
    candidates = np.arange(low, high + 0.025, 0.05)
    strength = np.zeros_like(candidates)
    for h in range(1, 11):
        bins = np.rint(candidates * h * 4).astype(int)
        strength += np.sqrt(spectrum[bins] / h)
    return float(candidates[np.argmax(strength)])


def project(signal, frequency):
    """Fit quadrature components jointly so neighbouring peaks don't overlap."""
    n = np.arange(1, PARTIALS + 1)
    audible = frequency * n < RATE * 0.45
    phase = (2 * np.pi * frequency / RATE) * np.outer(
        np.arange(len(signal)), n[audible]
    )
    design = np.column_stack((np.cos(phase), np.sin(phase), np.ones(len(signal))))
    window = np.hanning(len(signal))
    c = np.linalg.lstsq(design * window[:, None], signal * window, rcond=1e-7)[0]
    count = audible.sum()
    response = np.zeros(PARTIALS)
    response[audible] = np.hypot(c[:count], c[count : 2 * count])
    return response


def analyse(signal, low=38, high=180):
    if not 20 <= low < high <= 1000:
        raise ValueError("Require 20 <= low < high <= 1000 Hz")
    if not 0.18 * RATE <= len(signal) <= 3 * RATE:
        raise ValueError("Provide 0.18–3 seconds of a single sustained note")
    if not np.isfinite(signal).all() or np.max(abs(signal)) < 1e-6:
        raise ValueError("Silent or invalid input")
    f0 = pitch(signal, low, high)
    width = min(len(signal) // 2, max(round(4.5 * RATE / f0), 1440))
    offsets = np.linspace(0, len(signal) - width, 6).astype(int)
    amplitudes = np.array([project(signal[k : k + width], f0) for k in offsets])
    if amplitudes[0, 0] < np.max(amplitudes) / 100:
        raise ValueError("The fundamental is too weak to normalise this note")
    levels = 20 * np.log10(np.maximum(amplitudes / amplitudes[0, 0], 1e-5))
    return {
        "f0_hz": round(f0, 2),
        "harmonic_numbers": list(range(1, PARTIALS + 1)),
        "window_centres_ms": ((offsets + width / 2) * 1000 / RATE).round(2).tolist(),
        "db_relative_to_first_fundamental": levels.round(2).tolist(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file", type=Path)
    parser.add_argument("--at", type=float, default=0)
    parser.add_argument("--length", type=float, default=0.38)
    parser.add_argument("--low", type=float, default=38)
    parser.add_argument("--high", type=float, default=180)
    args = parser.parse_args()
    if not 0.18 <= args.length <= 3 or not math.isfinite(args.at) or args.at < 0:
        parser.error("Require 0.18–3 seconds, starting at a finite non-negative time")
    signal = decode(args.file, args.at, args.length)
    print(json.dumps(analyse(signal, args.low, args.high), indent=2))


if __name__ == "__main__":
    main()
