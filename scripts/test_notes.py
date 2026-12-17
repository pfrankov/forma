import tempfile
import unittest
from pathlib import Path

from notes import Note, ensemble, overlaps, played, score, support


def attack(at=0, row=5, pitch=60, duration=0.6):
    return Note(at, row, pitch, duration, 12, 14, 1, 0)


class WrittenGates(unittest.TestCase):
    def test_a_long_stroke_owns_its_next_eighth_and_its_register(self):
        held = attack(row=6, pitch=62)._replace(instrument=53)
        base = dict(bar=1, step=0, mode=2, time=0., chord=(1 << 2), ground=[2, 2, 2])
        def audit(figure=held, keys=0, bow=0):
            f = dict(base, part=[0, keys, 1, bow])
            return [e["reason"] for e in ensemble([figure], [f])["firstIssues"]]
        self.assertEqual(audit(keys=1 << 4), [])
        self.assertEqual(audit(keys=1 << 2), ["crowded-answer"])
        self.assertEqual(audit(bow=1 << 3), ["second-sustain"])
        self.assertEqual(audit(held._replace(instrument=48)), ["sustained-instrument"])
        self.assertEqual(support([held])["total"], 0)

    def test_inner_voice_cannot_outlast_its_source_or_reuse_a_desk(self):
        voice = attack(pitch=65, duration=1.0)
        right = attack(at=0.4, row=6, pitch=60, duration=0.5)._replace(step=2)
        frame = dict(bar=1, mode=0, pedal=36, held=[48, 55, 63])
        slots = [dict(frame, step=0), dict(frame, step=2, inside=[0, 65, 36, 0])]
        report = ensemble([voice, right], slots)
        self.assertEqual(report["firstIssues"], [])
        self.assertEqual((report["overChord"], report["unisonsAtEntry"]), (1, 0))
        slots[0]["held"] = [48, 55, 65]
        self.assertEqual(ensemble([voice, right], slots)["unisonsAtEntry"], 1)
        bad = right._replace(seconds=0.7)
        slots[1]["held"] = [48, 55, 60]
        self.assertEqual([s["reason"] for s in ensemble([voice, bad], slots)["firstIssues"]],
                         ["outside", "accompaniment"])

    def test_an_echo_needs_a_real_source_even_across_a_bar(self):
        lead = attack(pitch=72, duration=1.5)._replace(step=14)
        figure = attack(at=1.6, row=6, pitch=67)._replace(bar=2)
        slots = [dict(bar=1, step=14, mode=3), dict(bar=2, step=0, mode=3, line=[1, 14, 72, 0])]
        out = ensemble([lead, figure], slots)
        self.assertEqual((out["afterMelody"], out["firstIssues"]), (1, []))
        slots[1]["line"][2] = 74
        self.assertEqual(ensemble([lead, figure], slots)["firstIssues"][0]["reason"], "source")


    def test_a_three_step_tap_is_not_a_second_attack(self):
        pluck = attack(0, row=6, pitch=60, duration=0.09)._replace(step=14, instrument=49)
        slots = [dict(bar=1 + i // 16, step=i % 16, mode=2, time=(i - 14) / 8, chord=1,
                      ground=[1, 1, 1], part=[0, 0, (1 << 14) if i < 16 else 0, 0])
                 for i in range(14, 19)]
        slots[0]["send"] = 0.72
        slots[3]["echo"] = [14, 60, 0.72]
        check = ensemble([pluck], slots)
        self.assertEqual(check["firstIssues"], [])
        self.assertEqual(check["development"], dict(steps=5, playedFigures=1, echoes=1))
        self.assertEqual(support([pluck])["total"], 0)
        slots[3]["echo"][1] = 72
        self.assertEqual(ensemble([pluck], slots)["firstIssues"][0]["reason"], "echo-source")
        slots[3].pop("echo")
        self.assertEqual(ensemble([pluck], slots)["firstIssues"][0]["reason"], "missing-echo")

    def test_breaks_and_wind_avoid_a_second_onset_but_echo_keeps_its_grid(self):
        phrase = [attack(row=5), attack(row=6, pitch=67)]
        for ground in (1, 2, 3):
            tick = dict(bar=1, step=0, mode=2, time=0, chord=129,
                        ground=[ground] * 3, part=[0, 1, 1, 0])
            found = [issue["reason"] for issue in ensemble(phrase, [tick])["firstIssues"]]
            self.assertEqual(found, [] if ground == 1 else ["onset"])

    def test_electric_grip_requires_its_actual_source_and_different_pitch_classes(self):
        pluck = attack(0, row=6, pitch=53)._replace(instrument=49)
        keys = [attack(0, row=7, pitch=p) for p in [48, 62, 69]]
        frame = dict(bar=1, step=0, mode=2, time=0, chord=565, ground=[1, 1, 1],
                     part=[0, 0, 1, 0], comping=[1, 53])
        def audit(notes, **options):
            return [i["reason"] for i in ensemble(notes, [dict(frame, **options)])["firstIssues"]]
        self.assertEqual(audit([pluck, *keys]), [])
        self.assertEqual(overlaps([pluck, *keys])["close"], [])
        self.assertEqual(overlaps([pluck, attack(0, row=7, pitch=53)])["close"][0]["rows"], [6, 7])
        self.assertIn("grip", audit(keys))
        self.assertIn("grip", audit([pluck, *keys], comping=[1, 60]))
        self.assertIn("thin-grip", audit([pluck, keys[0], keys[0]._replace(pitch=60)]))
        self.assertIn("onset", audit([pluck, *keys], comping=[0, 0]))

    def test_bowed_half_step_crossings_and_duplicate_attacks_are_visible(self):
        up = attack(0, row=6, pitch=60)._replace(instrument=51)
        chord = attack(0.01, row=7, pitch=73)._replace(instrument=56)
        slots = [dict(bar=1, step=0, mode=2, time=0, chord=1,
                      ground=[2, 2, 2], part=[0, 1, 1, 1]),
                 dict(bar=1, step=1, mode=2, time=0.10, chord=1,
                      ground=[2, 2, 2], part=[0, 1, 1, 1])]
        result = ensemble([up, chord], slots)
        self.assertEqual([issue["reason"] for issue in result["firstIssues"]], ["mask-5", "chord", "onset"])
        self.assertEqual(overlaps([up, chord])["close"][0]["rows"], [6, 7])

    def test_late_attack_across_the_bar_matches_the_listening_plot(self):
        log = ("time\tbar\tstep\trow\tinstrument\tpitch\tseconds\tdelay\tvoice\n"
               "1.94\t1\t15\t5\t12\t60\t0.1\t0.08\t14\n"
               "2\t2\t0\t6\t32\t61\t0.06\t0\t21\n")
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "song.tsv"
            path.write_text(log)
            result = overlaps(played(path))
            view = score(path, 2, 0.09)
        self.assertEqual([(n.time, n.pitch) for n in view], [(0, 61), (0.02, 60)])
        self.assertEqual(result["betweenParts"], 1)
        self.assertEqual(result["close"], [
            dict(time=2.02, bar=1, step=16, rows=[6, 5], pitches=[61, 60], ms=40.0),
        ])

    def test_touching_gates_open_duration_and_other_registers_are_not_clashes(self):
        notes = [attack(), attack(0.6, row=6), attack(0.3, row=6, duration=0),
                 attack(0.1, row=6, pitch=72), attack(0.2, row=7)._replace(instrument=1)]
        self.assertEqual(overlaps(notes), dict(timedNotes=3, betweenParts=1, close=[]))

    def test_a_minor_ninth_between_lines_survives_the_octave_check(self):
        notes = [attack(pitch=55), attack(0.2, row=6, pitch=68, duration=0.217),
                 attack(0.9, row=6, pitch=68)]
        self.assertEqual(overlaps(notes)["close"], [
            dict(time=0.2, bar=1, step=1, rows=[5, 6], pitches=[55, 68], ms=217.0),
        ])

    def test_distinguish_a_restrike_from_two_parts_in_unison(self):
        result = overlaps([attack(), attack(0.59, duration=0.03), attack(0.61, row=6)])
        self.assertEqual(result["betweenParts"], 1)
        self.assertEqual([n["rows"] for n in result["close"]], [[5, 5], [5, 6]])
        self.assertEqual([n["ms"] for n in result["close"]], [10.0, 10.0])


class PulseSupport(unittest.TestCase):
    def test_delayed_inner_voice_sits_below_the_top_finger(self):
        key = attack(0.13, pitch=55, duration=0.91)._replace(step=1)
        hand = attack(0.25, row=6, pitch=51, duration=0.68)._replace(step=2)
        bass = attack(0.26, row=4, pitch=36)._replace(step=2)
        end = attack(1.59, pitch=50)._replace(step=13)
        # The bass and inner voice share a step but not the exact sample.
        line = [key, key._replace(pitch=46), hand, bass, end]
        self.assertEqual(support(line), dict(total=1, matched=1, onBass=1, firstIssues=[]))
        line[2] = hand._replace(time=0.37)
        self.assertEqual(support(line)["firstIssues"][0]["reasons"], ["late"])
        line[2] = hand._replace(pitch=50)
        self.assertEqual(support(line)["firstIssues"][0]["reasons"], ["anticipation"])

    def test_a_separate_opening_or_a_new_attack_in_a_rest_is_not_support(self):
        hand = attack(0, row=6, pitch=51)
        line = [hand, hand._replace(pitch=58), attack(0.13, pitch=55)._replace(step=1),
                hand._replace(bar=2, time=2.1)]
        result = support(line)
        self.assertEqual(result["matched"], 0)
        self.assertEqual(result["total"], 3)
        self.assertTrue(all("outside" in e["reasons"] for e in result["firstIssues"]))
        self.assertEqual(result["firstIssues"][-1]["bar"], 2)
        self.assertIn("multiple", result["firstIssues"][0]["reasons"])
