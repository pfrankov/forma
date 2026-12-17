"""Find two similar performances for listening. Offline, no player or user profile."""
import argparse
import json
import subprocess
import tempfile
import wave
from itertools import pairwise
from pathlib import Path

import numpy as np
from compare import RATE, compare

HERE = Path(__file__).resolve().parent
WINDOW = 4096
HOP = 960
EDGES = [24, 54, 90, 140, 200, 290, 430, 680, 980, 1440, 2200, 3600, 5500, 7800, 11500, 15000]
FREQ = np.fft.rfftfreq(WINDOW, 1 / RATE)
BANDS = np.array([(a <= FREQ) & (FREQ < b) for a, b in pairwise(EDGES)], dtype="f")
TAPER = np.hanning(WINDOW).astype("f")


def section(path, start):
    """Centred signal in 20 ms steps. Ignore tiny tails and overall gain."""
    with wave.open(str(path)) as source:
        if source.getparams()[:3] != (2, 2, RATE):
            raise ValueError("Нужен стереорендер 48 кГц.")
        source.setpos(start * RATE)
        samples = np.frombuffer(source.readframes(12 * RATE), "<i2")
    if len(samples) != 24 * RATE:
        raise ValueError("Короткий фрагмент.")
    mono = samples.reshape(-1, 2).astype("f").mean(axis=1)
    rms = np.sqrt(np.mean(mono * mono))
    if rms < 1:
        raise ValueError("Почти тишина в центре стереополя.")
    frames = np.lib.stride_tricks.sliding_window_view(mono / rms, WINDOW)[::HOP]
    spectrum = np.abs(np.fft.rfft(frames * TAPER, axis=1)) ** 2
    level = 10 * np.log10(1e-4 + BANDS @ spectrum.T)
    return np.maximum(level, level.max() - 68)[:, :460]


def correlation(data):
    a = data.reshape(len(data), -1)
    a = a - a.mean(axis=0, keepdims=True)
    a /= np.maximum(1e-8, np.linalg.norm(a, axis=1, keepdims=True))
    return a @ a.T


def similarity(level):
    # A search heuristic, not a measure of perceived quality. Keep intensity,
    # attacks, distribution of energy and broad dynamics as separate terms.
    quantiles = np.quantile(level, [0.05, 0.25, 0.5, 0.8, 0.95], axis=2).transpose(1, 0, 2)
    return (
        0.42 * correlation(level)
        + 0.17 * correlation(np.diff(level, axis=2))
        + 0.25 * correlation(quantiles)
        + 0.16 * correlation(level.mean(axis=1))
    )


def pair(score, distance):
    i, j = np.triu_indices(len(score), 1)
    valid = j - i <= distance
    i, j = i[valid], j[valid]
    at = score[i, j].argmax()
    return int(i[at]), int(j[at])


def render(path, seed, mode):
    subprocess.run(
        ["node", HERE / "render.mjs", path, str(mode), "42", str(seed)],
        stdout=subprocess.DEVNULL,
        timeout=120,
        check=True,
    )


def find(output, mode, count, entropy, distance):
    if output.exists() or output.is_symlink():
        raise FileExistsError("Задайте новую папку для результатов.")
    if not (0 <= mode <= 3 and 3 <= count <= 80 and 1 <= distance <= 80
            and 0 <= entropy <= 0xffffffff):
        raise ValueError("Проверьте режим, размер серии, число и максимальный интервал.")
    plans = json.loads(subprocess.check_output(
        ["node", HERE / "starts.mjs", str(mode), str(count), str(entropy)], timeout=60
    ))
    with tempfile.TemporaryDirectory() as scratch:
        # A bounded set of temporary 42 s takes. Reuse the exact audio of
        # the selected pair, including its tails, for both comparisons.
        files = []
        levels = []
        for i, row in enumerate(plans, 1):
            take = Path(scratch) / f"{i}.wav"
            render(take, row["seed"], mode)
            files.append(take)
            levels.append([section(take, t) for t in (0, 30)])
            if i % 8 == 0 or i == count:
                print(f"Рассчитано {i} из {count}", flush=True)
        early, late = (similarity(values) for values in np.stack(levels).transpose(1, 0, 2, 3))
        both = 0.5 * (early + late)
        indices = pair(both, distance)
        report = {"mode": mode, "entropy": entropy, "distance": distance, "starts": plans}
        for label, selected in [
            ("start", pair(early, distance)),
            ("later", pair(late, distance)),
            ("adjacent", pair(both, 1)),
            ("both", indices),
        ]:
            report[label] = [i + 1 for i in selected]
        chosen = [files[i] for i in indices]
        a, b = report["both"]
        print(f"Для слуховой проверки выбраны запуски {a} и {b}.")
        output.mkdir(parents=True)
        for at in (0, 30):
            compare(chosen, output / f"{at}.wav", at, 9.65)
        (output / "starts.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("directory", type=Path)
    cli.add_argument("--mode", type=int, default=2)
    cli.add_argument("--count", type=int, default=16)
    cli.add_argument("--entropy", type=int, default=247932814)
    cli.add_argument("--distance", type=int, default=80)
    args = cli.parse_args()
    find(args.directory, args.mode, args.count, args.entropy, args.distance)
