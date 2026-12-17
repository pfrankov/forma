"""Create level-matched excerpts from local stereo renders. No device output."""
import argparse
import math
import re
import subprocess
import wave
from pathlib import Path

RATE = 48000
PCM = ["-f", "f32le", "-ar", str(RATE), "-ac", "2"]
SILENCE = bytes(round(RATE * 0.35) * 4)


def convert(data, *filters):
    return subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", "-v", "error", *PCM, "-i", "pipe:0",
         *filters, "-ar", str(RATE), "-ac", "2", "-f", "s16le", "pipe:1"],
        input=data, capture_output=True, timeout=30, check=True,
    ).stdout


def read_section(path, at, seconds):
    start, size = round(at * RATE), round(seconds * RATE)
    if path.suffix.lower() == ".raw":
        with path.open("rb") as f:
            f.seek(start * 8)
            data = f.read(size * 8)
        spec = PCM
    elif path.suffix.lower() == ".wav":
        with wave.open(str(path)) as f:
            if (f.getframerate(), f.getnchannels(), f.getsampwidth()) != (RATE, 2, 2):
                raise ValueError("Нужен стереорендер WAV 48 кГц, 16 бит.")
            if start + size > f.getnframes():
                raise ValueError("Выбранный фрагмент длиннее исходного файла.")
            f.setpos(start)
            data = f.readframes(size)
        spec = ["-f", "s16le", "-ar", str(RATE), "-ac", "2"]
    else:
        raise ValueError("Нужен WAV или стереофайл .raw из проверки инструментов.")
    if len(data) != size * (8 if spec == PCM else 4):
        raise ValueError("Недостаточно отсчётов в выбранном фрагменте.")
    fades = f"afade=in:st=0:d=0.008,afade=out:st={seconds - 0.16}:d=0.16"
    return subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", "-v", "error", *spec, "-i", "pipe:0",
         "-af", fades, *PCM, "pipe:1"], input=data, capture_output=True, timeout=30,
        check=True,
    ).stdout


def measure(data, kind="f32le"):
    result = subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", "-f", kind, "-ar", str(RATE),
         "-ac", "2", "-i", "pipe:0", "-af", "ebur128=peak=true", "-f", "null", "-"],
        input=data, capture_output=True, timeout=30, check=True,
    )
    text = result.stderr.decode().rsplit("Summary:", 1)[-1]
    levels = re.search(r"I:\s+(-?[0-9.]+) LUFS", text)
    peaks = re.search(r"Peak:\s+(-?[0-9.]+) dBFS", text)
    if not levels or not peaks or float(levels[1]) <= -69:
        raise ValueError("Не удалось измерить громкость. Проверьте, есть ли звук.")
    return float(levels[1]), float(peaks[1])


def match_level(audio, loud, peak, target, name):
    # EBU R128 excludes very quiet windows. With a long decay, increasing
    # gain can change which windows count. Re-evaluate the quantized result
    # and always render from the original samples, never from a prior pass.
    gain = target - loud
    for _ in range(3):
        part = convert(audio, "-af", f"volume={gain}dB")
        final, measured_peak = measure(part, "s16le")
        if measured_peak > -1.2:
            raise ValueError(f"Недостаточный запас по уровню в {name}")
        if abs(final - target) <= 0.25:
            return part, final, measured_peak
        gain = min(gain + target - final, -1.5 - peak)
    raise ValueError(f"Громкость {name} не удалось выровнять до {target:.2f} LUFS")


def compare(files, output, at, seconds):
    if (not 2 <= len(files) <= 6 or not 0 <= at <= 720
            or not 1 <= seconds <= 25 or not math.isfinite(seconds + at)):
        raise ValueError("Сравнивайте 2–6 фрагментов длиной от 1 до 25 секунд.")
    if output.suffix.lower() != ".wav" or any(output.resolve() == p.resolve() for p in files):
        raise ValueError("Результат должен быть отдельным WAV.")
    segments = [read_section(p, at, seconds) for p in files]
    levels = [measure(x) for x in segments]
    target = min(-23.0, min(loud - peak - 1.7 for loud, peak in levels))
    parts = []
    for name, audio, (loud, before_peak) in zip(files, segments, levels):
        part, final, peak = match_level(audio, loud, before_peak, target, name.name)
        print(f"{name.name}   {loud:.1f} → {final:.1f} LUFS   {peak:.1f} dBTP")
        parts.append(part)
    with wave.open(str(output), "wb") as w:
        w.setparams((2, 2, RATE, 0, "NONE", ""))
        w.writeframes(SILENCE.join(parts))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Сравнение локальных рендеров без воспроизведения.")
    parser.add_argument("output", type=Path)
    parser.add_argument("files", type=Path, nargs="+")
    parser.add_argument("--at", type=float, default=0)
    parser.add_argument("--seconds", type=float, default=5)
    args = parser.parse_args()
    compare(args.files, args.output, args.at, args.seconds)
