"""Synthetic fixtures for the optional listening-pair search. No audio device."""
import sys
import tempfile
import unittest
from unittest.mock import patch
import wave
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from nearest import RATE, find, pair, section, similarity


class Neighbours(unittest.TestCase):
    def write(self, left, right):
        with wave.open(str(self.file), "wb") as w:
            w.setparams((2, 2, RATE, 0, "NONE", ""))
            w.writeframes(np.stack((left, right), axis=1).astype("<i2").tobytes())

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file = Path(folder.name) / "clip.wav"

    def test_same_phrase_has_a_neighbour_even_at_half_volume_with_the_sides_swapped(self):
        t = np.arange(12 * RATE) / RATE
        a = np.rint(2000 * np.sin(2 * np.pi * 220 * t) * (np.cos(t * 9) + 1))
        b = np.rint(700 * np.sin(2 * np.pi * 143 * t))
        c = np.rint(1600 * np.cos(2 * np.pi * 690 * t))
        self.write(2 * a, 2 * b)
        first = section(self.file, 0)
        self.write(b, c)
        middle = section(self.file, 0)
        self.write(b, a)
        last = section(self.file, 0)
        self.write(c, c)
        other = section(self.file, 0)
        score = similarity(np.stack([first, middle, last, other]))
        self.assertTrue(np.isfinite(score).all())
        self.assertEqual(pair(score, 4), (0, 2))
        i, j = pair(score, 1)
        self.assertEqual(j - i, 1)

    def test_no_centre_or_short_audio_cannot_be_ranked(self):
        x = np.ones(12 * RATE)
        self.write(x, -x)
        with self.assertRaisesRegex(ValueError, "тишина"):
            section(self.file, 0)
        with self.assertRaisesRegex(ValueError, "Короткий"):
            section(self.file, 1)

    def test_each_start_is_rendered_once_and_compared_before_cleanup(self):
        output = self.file.parent / "pairs"
        rendered = []
        compared = []

        def render(path, seed, mode):
            rendered.append(seed)
            path.write_bytes(bytes([seed]))

        def capture(paths, target, start, duration):
            self.assertEqual(target.parent, output)
            compared.append((start, [p.read_bytes() for p in paths]))

        with patch("nearest.subprocess.check_output", return_value=b'[{"seed":4},{"seed":5},{"seed":6}]'), \
             patch("nearest.render", side_effect=render), \
             patch("nearest.section", return_value=np.ones((4, 20))), \
             patch("nearest.similarity", return_value=np.eye(3)), \
             patch("nearest.compare", side_effect=capture):
            find(output, 2, 3, 12, 1)
        self.assertEqual(rendered, [4, 5, 6])
        self.assertEqual(compared, [(0, [bytes([4]), bytes([5])]), (30, [bytes([4]), bytes([5])])])

    def test_bounds_and_existing_outputs_are_checked_before_rendering(self):
        for args in ((4, 8, 1, 1), (2, 81, 1, 1), (2, 3, -1, 1), (2, 5, 2, 0)):
            with self.assertRaises(ValueError):
                find(self.file, *args)
        self.file.write_bytes(b"keep")
        with self.assertRaises(FileExistsError):
            find(self.file, 2, 4, 123, 1)
        self.assertEqual(self.file.read_bytes(), b"keep")


if __name__ == "__main__":
    unittest.main()
