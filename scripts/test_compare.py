import io
import math
import struct
import tempfile
import unittest
import wave
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

from compare import RATE, SILENCE, compare, match_level, measure


class Comparisons(unittest.TestCase):
    def test_remeasure_a_long_tail_without_reprocessing_quantized_audio(self):
        # Measured loudness and true peak from an isolated harp.
        with patch("compare.convert", side_effect=[b"trial", b"done"]) as convert, \
                patch("compare.measure", side_effect=[(-23.3, -9.), (-23., -8.7)]):
            pcm, loud, peak = match_level(b"original", -44.4, -30.4, -23, "harp")
        self.assertEqual((pcm, loud, peak), (b"done", -23, -8.7))
        self.assertEqual([c.args[0] for c in convert.call_args_list], [b"original"] * 2)
        gains = [float(c.args[2][7:-2]) for c in convert.call_args_list]
        self.assertAlmostEqual(gains[1] - gains[0], 0.3)

    def test_peak_limit_and_nonconvergence_remain_errors(self):
        for reading, maximum in [((-23., -0.8), 1), ((-23.4, -8.), 3)]:
            with patch("compare.convert", return_value=b"bytes") as convert, \
                    patch("compare.measure", return_value=reading):
                with self.assertRaises(ValueError):
                    match_level(b"original", -37, -16, -23, "guard")
                self.assertEqual(convert.call_count, maximum)

    def test_local_pair_matches_level_and_preserves_sources(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            a = root / "a.raw"
            b = root / "b.wav"
            out = root / "comparison.wav"
            values = [math.sin(i * 2 * math.pi * 440 / RATE) for i in range(RATE)]
            a.write_bytes(b"".join(struct.pack("<ff", x / 12, -x / 24) for x in values))
            with wave.open(str(b), "wb") as f:
                f.setparams((2, 2, RATE, 0, "NONE", ""))
                f.writeframes(b"".join(struct.pack("<hh", int(17777*x), int(7777*x)) for x in values))
            sources = a.read_bytes(), b.read_bytes()
            with redirect_stdout(io.StringIO()):
                compare([a, b], out, 0, 1)
            self.assertEqual(sources, (a.read_bytes(), b.read_bytes()))
            with wave.open(str(out)) as f:
                left = f.readframes(RATE)
                self.assertEqual(f.readframes(len(SILENCE)//4), SILENCE)
                right = f.readframes(RATE)
                self.assertEqual(f.readframes(1), b"")
            for data in [left, right]:
                loud, peak = measure(data, "s16le")
                self.assertAlmostEqual(loud, -23, delta=0.25)
                self.assertLess(peak, -1.2)
            for target, start, length in [(a, 0, 1), (b, 0, 1), (out, 1, 1), (out, 0, 0)]:
                with self.assertRaises(ValueError):
                    compare([a, b], target, start, length)
            with self.assertRaises(ValueError):
                measure(bytes(RATE*8))
