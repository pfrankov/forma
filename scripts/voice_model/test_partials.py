import unittest

import numpy as np
from partials import RATE, analyse


class HarmonicEstimate(unittest.TestCase):
    def test_louder_overtones_and_shorter_decay(self):
        seconds = np.arange(int(RATE * 0.42)) / RATE
        for freq in [49.1, 60.0, 75.5, 98.0, 110.2]:
            phase = seconds * (2 * np.pi * freq)
            sample = (
                np.cos(phase)
                + 1.46 * np.sin(2 * phase)
                + 1.81 * np.sin(3 * phase)
                + 0.28 * np.sin(7 * phase) * np.exp(-9 * seconds)
            )
            data = analyse(sample)
            self.assertAlmostEqual(data["f0_hz"], freq, delta=0.35)
            weights = data["db_relative_to_first_fundamental"]
            self.assertLess(weights[0][0], weights[0][1])
            self.assertLess(weights[0][1], weights[0][2])
            self.assertLess(weights[-1][6], weights[0][6] - 16)

    def test_empty_and_invalid(self):
        for x in (np.zeros(RATE), np.ones(120), np.full(RATE, np.nan)):
            with self.assertRaises(ValueError):
                analyse(x)
