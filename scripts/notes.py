"""Locate close notes for listening in an existing render.mjs or audition.mjs log."""
import argparse
import csv
import json
import math
from itertools import groupby
from pathlib import Path
from typing import NamedTuple

from compare import RATE


class Note(NamedTuple):
    time: float
    row: int
    pitch: int
    seconds: float
    instrument: int
    voice: int
    bar: int
    step: int


def played(path):
    # Step time is not the attack. Fingers of the same chord can arrive out of order.
    with path.open(encoding="utf8") as source:
        for e in csv.DictReader(source, delimiter="\t"):
            at = float(e["time"]) + float(e["delay"])
            duration = float(e["seconds"])
            if not math.isfinite(at + duration) or duration < 0:
                raise ValueError(f"Недопустимое время ноты в {path}")
            yield Note(at, int(e["row"]), int(e["pitch"]), duration, int(e["instrument"]),
                       int(e["voice"]), int(e["bar"]), int(e["step"]))


def score(path, start, length):
    # Cut on the same PCM frames as read_section. A delayed finger from
    # the previous bar can land inside the audible interval.
    begin = round(start * RATE)
    end = begin + round(length * RATE)
    notes = []
    for note in played(path.with_suffix(".tsv")):
        onset = round(note.time * RATE)
        if begin <= onset < end:
            notes.append(note._replace(time=round((onset - begin) / RATE, 6),
                                       seconds=round(note.seconds, 6)))
    if not notes:
        raise ValueError(f"Пустая партитура {path.name}")
    return sorted(notes)


def overlaps(events):
    """Compare written gates, not pedal, room or residual sound after damping."""
    lines = sorted(e for e in events
                   if (e.row in (5, 6) or e.row == 7 and e.instrument in (12, 56)) and e.seconds > 0)
    active = []
    between = 0
    near = []
    for note in lines:
        at = round(note.time * RATE)
        end = round((note.time + note.seconds) * RATE)
        if end <= at:
            continue
        active = [(old, stop) for old, stop in active if stop > at]
        for old, stop in active:
            between += old.row != note.row
            interval = abs(old.pitch - note.pitch)
            # A minor ninth is easy to miss if both registers are
            # checked in isolation. Leave consonant octaves alone.
            if interval > 1 and not (old.row != note.row and interval % 12 in (1, 11)):
                continue
            near.append({
                "time": round(at / RATE, 6),
                "bar": note.bar,
                "step": note.step + 1,
                "rows": [old.row, note.row],
                "pitches": [old.pitch, note.pitch],
                "ms": round(1000 * (min(stop, end) - at) / RATE, 3),
            })
        active.append((note, end))
    return {"timedNotes": len(lines), "betweenParts": between, "close": near}


def support(events):
    """Audit complete Pulse bars using logged gate times, including the fingers' delays."""
    total = matched = with_bass = 0
    errors = []
    for bar, notes in groupby(events, key=lambda n: n.bar):
        keys = {}
        low = {}
        hand = []
        for n in notes:
            if n.row == 4:
                low[n.step] = n
            elif n.row == 5 and (n.step not in keys or n.pitch > keys[n.step].pitch):
                keys[n.step] = n
            elif n.row == 6 and not 48 <= n.instrument <= 55:
                # A sequenced pluck, sustained answer or wind phrase is
                # checked against the full grid below. Only an inner
                # accompaniment note must fit within a single held key.
                hand.append(n)
        for n in hand:
            total += 1
            issues = []
            if len(hand) != 1:
                issues.append("multiple")
            call = keys.get(max((s for s in keys if s < n.step), default=-1))
            after = keys.get(min((s for s in keys if s > n.step), default=16))
            bass = low.get(max((s for s in low if s <= n.step), default=-1))
            if (not call or n.step in keys or n.step - call.step > 3
                    or not call.time < n.time < call.time + call.seconds):
                issues.append("outside")
            elif round((n.time + n.seconds) * RATE) > round((call.time + call.seconds) * RATE):
                issues.append("late")
            if call and call.pitch - n.pitch not in (3, 4, 5, 7, 8, 9):
                issues.append("interval")
            if after and (after.pitch - n.pitch) % 12 == 0:
                issues.append("anticipation")
            if (not bass or n.pitch - bass.pitch < 7
                    or (n.pitch - bass.pitch) % 12 in (1, 6, 11)):
                issues.append("bass")
            with_bass += int(n.step in low)
            if issues:
                if len(errors) < 16:
                    errors.append(dict(bar=bar, step=n.step + 1, time=round(n.time, 3),
                                       note=n.pitch, reasons=issues))
            else:
                matched += 1
    return dict(total=total, matched=matched, onBass=with_bass, firstIssues=errors)


def ensemble(events, grid):
    """Cross-check different kinds of support against performed gates and the actual grid."""
    if not grid:
        raise ValueError("Пустая сетка исполнения")
    frames = {(s["bar"], s["step"]): s for s in grid}
    melody = {}
    for n in events:
        if n.row == 5:
            k = (n.bar, n.step)
            if k not in melody or n.pitch > melody[k].pitch:
                melody[k] = n
    lead = None
    issues = []
    inside = sustained = answers = carried = exposed = doubled = blocked = 0
    on_chord = unison = 0

    def reject(n, reason):
        if len(issues) < 16:
            issues.append(dict(bar=n.bar, step=n.step + 1, time=round(n.time, 3), reason=reason))

    layers = {}
    for n in events:
        k = (n.bar, n.step)
        if n.row >= 4:
            layers.setdefault(k, {}).setdefault(n.row, []).append(n)
    returns = instruments = changes = 0
    for i, f in enumerate(grid):
        if "ground" in f:
            bar, step = f["bar"], f["step"]
            rows = layers.get((bar, step), {})
            changes += 1
            def flag(reason):
                if len(issues) < 16:
                    issues.append(dict(bar=bar, step=step + 1, time=round(f["time"], 3), reason=reason))
            grip, lead = f.get("comping", (0, 0))
            playing = bool(grip & (1 << step))
            if playing:
                if (not rows.get(7) or any(n.instrument != 12 for n in rows[7])
                        or not any(n.pitch == lead for row in (5, 6) for n in rows.get(row, []))):
                    flag("grip")
                pitches = [n.pitch % 12 for row in (5, 6, 7) for n in rows.get(row, [])]
                if len(set(pitches)) < 3:
                    flag("thin-grip")
            for row, mask in enumerate(f["part"], start=4):
                if row == 7:
                    mask |= grip
                heard = rows.get(row, [])
                # Excerpts may end between the score tick and the attack.
                if bool(mask & (1 << step)) != bool(heard) and i + 1 < len(grid):
                    flag(f"mask-{row}")
                for n in heard:
                    if not (1 << (n.pitch % 12)) & f["chord"]:
                        reject(n, "chord")
            simultaneous = ((6 in rows and f["ground"][2] in (2, 3) and 5 in rows)
                            or (7 in rows and not playing and (5 in rows or 6 in rows)))
            if simultaneous:
                flag("onset")
            if 6 in rows:
                instruments += 1
                # Diagnose its surrounding space only after a unique
                # entrance is established. An onset error already names
                # a collision on this step.
                if not simultaneous and f["ground"] == [2, 2, 2]:
                    if any(n.instrument not in range(52, 56) for n in rows[6]):
                        flag("sustained-instrument")
                    if f["part"][1] & (7 << step):
                        flag("crowded-answer")
                    if (7 in rows and not playing) or f["part"][3]:
                        flag("second-sustain")
            if "echo" in f:
                returns += 1
                source, pitch, gain = f["echo"]
                if source != (step - 3) % 16 or not 0 < gain <= 1:
                    flag("delay")
                elif i >= 3:
                    before = grid[i - 3]
                    actual = layers.get((before["bar"], before["step"]), {}).get(6, [])
                    if before["step"] != source or before.get("send") != gain or not any(n.pitch == pitch for n in actual):
                        flag("echo-source")
            if i >= 3 and "send" in grid[i - 3] and "echo" not in f:
                flag("missing-echo")
        blocked += int(f.get("blocked", False))
        if f["mode"] < 2 and not f["step"] and "line" in f:
            bar, _, pitch, _ = f["line"]
            carried += int(bar < f["bar"])
            if pitch in f.get("held", []):
                doubled += 1
            elif f.get("held"):
                exposed += 1
    for n in sorted((n for n in events if n.row in (5, 6)), key=lambda v: v.time):
        k = n.bar, n.step
        f = frames.get(k)
        if f is None:
            reject(n, "grid")
            continue
        if "ground" in f:
            continue
        if n.row == 5:
            if f.get("held"):
                on_chord += 1
                unison += int(n.pitch in f["held"])
            lead = melody[k]
            continue
        mode = f["mode"]
        if mode == 1 or k in melody:
            reject(n, "unexpected-attack")
        elif mode in (0, 2):
            inside += 1
            link = f.get("inside")
            before = melody.get((n.bar, link[0])) if link else None
            if not before or lead != before or before.pitch != link[1]:
                reject(n, "source")
                continue
            if (n.time <= before.time or n.step <= before.step
                    or round((n.time + n.seconds) * RATE) > round((before.time + before.seconds) * RATE)):
                reject(n, "outside")
            if before.pitch - n.pitch not in (3, 4, 5, 7, 8, 9):
                reject(n, "interval")
            if link[3] and (link[3] - n.pitch) % 12 == 0:
                reject(n, "anticipation")
            if mode == 0 and (link[2] != f["pedal"] or n.pitch in f.get("held", [])):
                reject(n, "accompaniment")
        elif mode == 3 and "line" in f:
            bar, step, pitch, left = f["line"]
            if not lead or (lead.bar, lead.step, lead.pitch) != (bar, step, pitch):
                reject(n, "source")
                continue
            if left > 0:
                sustained += 1
                if (lead.time + lead.seconds <= n.time or n.pitch >= pitch
                        or (pitch - n.pitch) % 12 not in (3, 4, 5, 7, 8, 9)):
                    reject(n, "crossing")
            else:
                answers += 1
                if lead.time + lead.seconds > n.time + 1 / RATE:
                    reject(n, "release")
    performance = dict(inside=inside, underMelody=sustained, afterMelody=answers, carriedBars=carried,
                heldApart=exposed, heldUnisons=doubled, overChord=on_chord, unisonsAtEntry=unison,
                blockedSteps=blocked, firstIssues=issues)
    if changes:
        performance["development"] = dict(steps=changes, playedFigures=instruments, echoes=returns)
    return performance


def inspect(path, pulse, ensemble_log=False):
    events = list(played(path))
    result = overlaps(events)
    if ensemble_log:
        grid = json.loads(path.with_suffix(".ensemble.json").read_text())
        result["ensemble"] = ensemble(events, grid)
    if pulse:
        result["support"] = support(events)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Поиск унисонов и полутонов, включая малые ноны между партиями.")
    parser.add_argument("--pulse", action="store_true",
                        help="Проверить подголосок в полных тактах «Пульса»")
    parser.add_argument("--ensemble", action="store_true",
                        help="Сверить ноты и связи с сеткой .ensemble.json при ENSEMBLE=1")
    parser.add_argument("files", type=Path, nargs="+", help="Таблицы TSV при NOTES=1")
    args = parser.parse_args()
    print(json.dumps({str(p): inspect(p, args.pulse, args.ensemble) for p in args.files}, ensure_ascii=False, indent=2))
