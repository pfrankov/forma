"""Validate the distributed PCM and attributions offline with the standard library."""

import array
import hashlib
import json
import math
import re
import sys
import unittest
import wave
from pathlib import Path
from urllib.parse import urlparse

from contact import contact_frame, file_contact

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "engine/bank"
SOURCES = json.loads((BASE / "sources.json").read_text(encoding="utf-8"))


class SoundBank(unittest.TestCase):
    def test_attack_mark_ignores_a_quiet_lead_in_and_later_louder_hit(self):
        for rate in (16000, 22050, 48000):
            hit = [int(8000 * math.sin(2 * math.pi * i * 320 / rate))
                   for i in range(round(rate * .04))]
            before = [(-1)**i * 14 for i in range(round(.027 * rate))]
            later = [int(x * 1.45) for x in hit]
            self.assertEqual(contact_frame(hit + later, rate, "MALLETS"), 0)
            for scale in (1, 2):
                cue = contact_frame([x * scale for x in before + hit + later], rate, "FRAME")
                self.assertLessEqual(cue, len(before))
                self.assertGreater(cue, len(before) - .006 * rate)
            with self.assertRaises(ValueError):
                contact_frame([0] * rate, rate, "TENOR")

    def test_growing_contact_preserves_a_sharp_first_hit_and_bounds_the_extra_approach(self):
        rate = 24000
        rising = [int(9000 * min(i / (rate * .08), 1.) * math.sin(2 * math.pi * i * 400 / rate))
                  for i in range(round(rate * .11))]
        pluck = contact_frame(rising, rate, "GUITAR")
        for group in ("MALLETS", "TENOR", "HARMON"):
            contact = contact_frame(rising, rate, group)
            self.assertGreater(contact, pluck)
            self.assertLessEqual(contact - pluck, round(rate * .007))
            rising_hit = [10000, -10000] * 80 + rising
            self.assertEqual(contact_frame(rising_hit, rate, group), 0)

    def test_all_regions_are_real_finite_pcm_and_referenced_once(self):
        registry = (BASE / "zones.rs").read_text()
        mapped = re.findall(r'zone!\((\d+), "([^"]+)", ([\d.]+), ([\d.]+), (\d), (\d+)\)', registry)
        files = {p.name for p in BASE.glob("*.wav")}
        self.assertEqual({s["file"] for s in SOURCES}, files)
        self.assertEqual(len(SOURCES), len(files))
        self.assertCountEqual(files, [row[1] for row in mapped])
        names = [s["file"] for s in SOURCES]
        self.assertEqual([s[1] for s in sorted(mapped, key=lambda r: int(r[0]))], names)
        self.assertEqual({int(s[0]) for s in mapped}, set(range(len(names))))
        self.assertIn(f'const NAMES: &str = "{",".join(names)}";', registry)
        by_name = {row[1]: row[2:] for row in mapped}
        for region in SOURCES:
            path = BASE / region["file"]
            with self.subTest(name=path.name):
                center, gain, layer, cue = by_name[path.name]
                self.assertEqual(int(cue), file_contact(path, region["group"]))
                self.assertAlmostEqual(float(center), region["pitch"], delta=0.36)
                self.assertEqual(int(layer), region["velocity"])
                self.assertTrue(0 < float(gain) <= 2.2)
                data = path.read_bytes()
                self.assertEqual(
                    hashlib.sha256(data).hexdigest(), region["prepared_sha256"]
                )
                self.assertEqual(data[36:40], b"data")
                self.assertEqual(data[-8:], bytes(8))
                with wave.open(str(path)) as w:
                    self.assertEqual(w.getnchannels(), 1)
                    self.assertEqual(w.getsampwidth(), 2)
                    self.assertEqual(w.getframerate(), region["rate"])
                    self.assertEqual(len(data), 44 + w.getnframes() * 2)
                    # Upper Wurlitzer notes can sustain half notes at 96 BPM
                    # even when transposed a minor third above their centre.
                    long_key = region["group"] == "WURLI" and region["pitch"] == 73
                    self.assertLessEqual(region["duration"], 1.60 if long_key else 1.45)
                    self.assertTrue(16 < w.getnframes() <= round(region["duration"] * w.getframerate()) + 1)

    def test_loud_hand_drums_are_balanced_by_contact_energy_and_kicks_keep_their_gain(self):
        # These are separate performances. Preserve their onset and colour
        # but avoid a struck log reading as an extra melodic downbeat.
        registry = (BASE / "zones.rs").read_text()
        gains = dict(re.findall(r'zone!\(\d+, "([^"]+)", 0.00, ([\d.]+),', registry))
        contacts = []
        for zone in SOURCES:
            if zone["pitch"]:
                continue
            name = zone["file"]
            with self.subTest(name=name):
                gain = float(gains[name])
                if zone["group"] in {"EIGHT", "NINE", "DRY", "DRUM"}:
                    self.assertEqual(gain, 1)
                    continue
                with wave.open(str(BASE / name)) as f:
                    count = round(0.050 * f.getframerate())
                    x = array.array("h", f.readframes(count))
                    if sys.byteorder != "little":
                        x.byteswap()
                rms = math.sqrt(sum(v*v for v in x) / count) / 32768
                self.assertTrue(0.48 <= gain <= 1)
                self.assertLessEqual(rms * gain, 0.26)
                if zone["group"] in {"BONGO", "CONGA", "LOG", "TOM"}:
                    contacts.append(rms * gain)
        self.assertEqual(len(contacts), 8)
        self.assertLess(max(contacts) / min(contacts), 1.4)

    def test_organ_stops_and_winds_have_the_declared_octave(self):
        # The key on the console need not equal the speaking pitch of
        # its register. Compare both half and full periods in the PCM.
        centers = dict(re.findall(r'zone!\(\d+, "([^"]+)", ([\d.]+),', (BASE / "zones.rs").read_text()))
        for region in SOURCES:
            if region["group"] not in {"CLARION", "ENSEMBLE", "ORGAN", "BRASS", "TENOR", "HARMON"}:
                continue
            with self.subTest(name=region["file"]), wave.open(str(BASE / region["file"])) as sound:
                rate = sound.getframerate()
                sound.setpos(round(0.07 * rate))
                pcm = array.array("h", sound.readframes(round(0.24 * rate)))
                if sys.byteorder != "little":
                    pcm.byteswap()
                hz = 440 * 2 ** ((float(centers[region["file"]]) - 69) / 12)

                def mismatch(cycles):
                    offset = rate * cycles / hz
                    lag = math.floor(offset)
                    t = offset - lag
                    return sum((x - ((1 - t) * pcm[i + lag] + t * pcm[i + lag + 1])) ** 2
                               for i, x in enumerate(pcm[:len(pcm) - lag - 1]))

                # At the stated pitch, repeating half a cycle should leave
                # at least twice the RMS error of a complete cycle.
                self.assertGreater(mismatch(0.5), 4 * mismatch(1.0))

    def test_short_percussion_gates_include_the_real_contact(self):
        # Compare the first millisecond with appreciable energy to the
        # strongest millisecond of the gesture. No file/network decoding.
        for region in SOURCES:
            group = region["group"]
            if group not in {"FRAME", "SHAKER", "SAND", "LOG", "MUTED", "RIM", "NINE_TOP"}:
                continue
            with self.subTest(name=region["file"]), wave.open(str(BASE / region["file"])) as sound:
                size = round(sound.getframerate() / 1000)
                pcm = array.array("h", sound.readframes(size * 150))
                if sys.byteorder != "little":
                    pcm.byteswap()
                power = [
                    sum(x * x for x in pcm[i:i + size])
                    for i in range(0, len(pcm) - size + 1, size)
                ]
                peak = max(power)
                self.assertGreater(peak, 0)
                onset = next(i for i, p in enumerate(power) if p >= 0.065 * peak)
                # A short beater contact and a travelling shaker have
                # different attack windows and independent release times.
                self.assertLessEqual(onset, 10 if group in {"SHAKER", "SAND"} else 4)

    def test_pinned_originals_and_credits_travel_with_the_project(self):
        text = (ROOT / "web/credits.txt").read_text(encoding="utf-8")
        authors = {
            "swag": "D. Smolken",
            "guitar": "Black And Green Guitars",
            "bass": "Sneakybass",
            "meta": "Meta Piano",
            "cosmo": "Karoryfer",
            "sullivan": "Greg Sullivan",
            "vcsl": "Versilian",
            "vsco": "Simon Dalzell",
            "mmlisp": "Janne G:son Berg",
            "fischer": "Michael Fischer",
        }
        urls = {
            "CC0-1.0": "/publicdomain/zero/1.0/",
            "CC-BY-3.0": "/licenses/by/3.0/",
            "CC-BY-4.0": "/licenses/by/4.0/",
        }
        self.assertEqual({s["bank"] for s in SOURCES}, set(authors))
        for region in SOURCES:
            url = urlparse(region["url"])
            self.assertEqual(url.scheme, "https")
            self.assertEqual(url.hostname, "raw.githubusercontent.com")
            revision = url.path.split("/")[3]
            self.assertRegex(revision, "^[0-9a-f]{40}$")
            self.assertRegex(region["source_sha256"], "^[0-9a-f]{64}$")
            self.assertIn(revision, text)
            self.assertIn(authors[region["bank"]], text)
            self.assertIn("https://creativecommons.org" + urls[region["license"]], text)
        self.assertIn(
            'href="./credits.txt"', (ROOT / "web/index.html").read_text(encoding="utf-8")
        )
