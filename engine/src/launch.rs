//! Before a session, rate candidate scores against the openings the browser
//! remembers. No samples, clocks, storage or rerolls in the audio callback.
use crate::{
    Tone, harmony::Scene, neon::Neon, phrase::Idea, pulse::Pulse, score::Score, synth::Random,
};

/// Each score describes its real opening in the same order: style or home,
/// entrance, lead, low/second voice, pitch class, timbre, rhythm, contour.
/// The high bit marks a non-empty history entry.
pub(crate) fn pack(fields: [u8; 8]) -> u32 {
    let mut value = 1 << 31;
    for (i, f) in fields.into_iter().enumerate() {
        debug_assert!(f < if i == 7 { 8 } else { 16 });
        value |= u32::from(f) << (4 * i);
    }
    value
}

pub(super) fn signature(seed: u32, sound: Tone) -> u32 {
    let (mut composer, key) = Score::opening(seed);
    match sound.mix.mode() {
        2 => Pulse::new(composer.next(), key, sound.plan).signature(),
        3 => Neon::new(seed, key).signature(key),
        mode => {
            let scene = if mode == 0 {
                Scene::Still
            } else {
                Scene::Sleep
            };
            Idea::new(&mut composer, scene).signature(key, sound.enabled)
        }
    }
}

// All three fields were already stored in the local score signature.
// A previous release need not recreate the random draw or load the bank.
fn musical_stamp(code: u32) -> (crate::pulse::Method, u8) {
    use crate::pulse::{Method, Style::*};
    let style = [Minimal, Dub, Deep, House][(code & 3) as usize];
    let drum = crate::circuit::kit::kick(((code >> 20) & 15) as u8);
    (
        Method::opening(style, ((code >> 24) & 15) as u8, ((code >> 28) & 7) as u8),
        drum.zone.index,
    )
}

// Four wind registrations and two picked strings share the same
// four-bit field as the keys. The ground distinguishes their IDs.
fn lead(code: u32) -> u32 {
    let family = (code >> 2) & 3;
    if matches!(family, 1 | 2) {
        16 + ((code >> 8) & 7)
    } else {
        (code >> 8) & 15
    }
}
fn cost(item: u32, history: [u32; 4], club: bool) -> u32 {
    let mut sum = 0;
    for (i, old) in history.into_iter().enumerate() {
        if old == 0 {
            continue;
        }
        let diff = old ^ item;
        let same = |index: u32| u32::from((diff >> (index * 4)) & 15 == 0);
        // Avoid the previous style and gesture first. Weight recent starts
        // more strongly, without prescribing a four-record rotation.
        let entry = same(1);
        let home = if club {
            u32::from(diff & 3 == 0)
        } else {
            same(0)
        };
        let voice = if club {
            u32::from(lead(old) == lead(item))
        } else {
            same(2)
        };
        let key = same(4);
        if i == 0 {
            sum += 8000 * u32::from(diff == 0) + 1400 * entry;
            sum += if club { 3200 * home } else { 700 * key };
            if club && diff & 12 == 0 {
                sum += if item & 12 == 0 { 385 } else { 1750 };
            }
        }
        sum += [8, 4, 2, 1][i]
            * ((if club { 7 } else { 2 }) * home
                + 12 * entry
                + 6 * voice
                + 4 * same(3)
                + 5 * key
                + 3 * same(5)
                + 2 * same(6)
                + 2 * same(7));
    }
    sum
}

// The instrument name alone does not describe a heard opening. These
// three-bit families come from the performance's first cast, including
// the sustained body that can be on its own for eight bars.
pub(super) fn opening_cast(seed: u32, mode: u8) -> u32 {
    let mut opening = crate::timbre::Casting::default();
    opening.begin(seed, 1, mode);
    let family = |row| u32::from(opening.active.voice(row).family());
    family(5) | family(if mode == 2 { 0 } else { 7 }) << 3 | family(4) << 6 | family(6) << 9
}

fn colour_cost(new: u32, recent: u32, mode: u8) -> u32 {
    let compare = |old: u32| {
        let same = |i: u32| u32::from((new ^ old) & (7 << (3 * i)) == 0);
        let (melody, bed) = match mode {
            1 => (137, 361),
            2 => (78, 49),
            _ => (242, 198),
        };
        melody * same(0) + bed * same(1) + 43 * same(2) + 17 * same(3)
    };
    compare(recent) + compare(recent >> 12) / 4
}

// The browser remembers one byte per lead, one bit per opening. There
// is no sequence of timestamps or seeds. The bank is read once per launch.
fn heard(item: u32, masks: [u32; 6]) -> bool {
    let lead = lead(item);
    let entrance = (item >> 4) & 7;
    (masks[(lead / 4) as usize] & (1 << ((lead % 4) * 8 + entrance))) != 0
}

pub(super) fn choose(
    initial: u32,
    sound: Tone,
    recent: u32,
    history: [u32; 4],
    by_style: [u32; 4],
    heard_pairs: [u32; 6],
    older: u32,
) -> u32 {
    if history[0] == 0 {
        return initial;
    }
    let mode = sound.mix.mode();
    let club = mode == 2;
    // Refresh the shortlist in *every* mode, even with a repeated source
    // of entropy. Keeping the same forty seeds used to create short cycles.
    let search = initial
        ^ history[0].rotate_left(11)
        ^ history[1].rotate_right(5)
        ^ history[2].rotate_left(17)
        ^ history[3].rotate_right(9)
        ^ recent;
    let mut best = (u32::MAX, initial);
    for i in 0..40 {
        let mut rng = Random::at(search, i, 0x4355_4501);
        let seed = rng.next();
        let candidate = signature(seed, sound);
        let mut loss = cost(candidate, history, club) + rng.next() % 31;
        if !club {
            loss += 360 * u32::from((candidate ^ history[0]) & 0xf00 == 0);
        }
        if club {
            let (phrase, body) = musical_stamp(candidate);
            let (last, kick) = musical_stamp(history[0]);
            loss += 197 * u32::from((candidate ^ history[0]) & 0xf000 == 0);
            loss += 313 * u32::from(phrase == last) + 311 * u32::from(body == kick);
            loss += 152 * u32::from(heard(candidate, heard_pairs));
            // A new colour that has never entered this browser should
            // get a hearing even if it shares a drum or a tonal centre.
            // Once each lead has spoken this term is constant.
            let id = lead(candidate);
            let strokes = (heard_pairs[(id / 4) as usize] >> (8 * (id % 4))) & 255;
            loss += 437 * u32::from(strokes != 0);
            // Compare actual lead registrations, even after their full
            // opening score has expired. A single-style import has four
            // leads, so prefer the least recently used one within the bag.
            let played = |item: u32| item != 0 && lead(item) == lead(candidate);
            if let Some(i) = history.iter().position(|item| played(*item)) {
                loss += [480, 340, 265, 210][i];
            } else {
                let mut prior = older;
                for i in 0..7 {
                    if prior == 0 {
                        break;
                    }
                    if prior % 23 == lead(candidate) + 1 {
                        loss += 174 - i * 20;
                        break;
                    }
                    prior /= 23;
                }
            }
            let prior = by_style[(candidate & 3) as usize];
            if prior != 0 {
                let diff = prior ^ candidate;
                let (before, repeated) = musical_stamp(prior);
                loss += 53 * u32::from(before == phrase) + 97 * u32::from(repeated == body);
                // The two high bits of the house rhythm distinguish the
                // four ways its kick, bass and comping fit together.
                if candidate & 3 == 3 {
                    loss += 290 * u32::from(diff & 0x0c00_0000 == 0);
                }
                // A long absence is no reason to repeat the last timbre
                // when a style returns. Do not enforce an order of styles.
                loss += 520 * u32::from(lead(prior) == lead(candidate))
                    + 164 * u32::from(diff & 0x00f0 == 0)
                    + 96 * u32::from(diff & 0xf000 == 0)
                    + 26 * u32::from(diff & 0xf00000 == 0);
            }
        }
        if loss < best.0 {
            loss += colour_cost(opening_cast(seed, mode), recent, mode);
            if loss < best.0 {
                best = (loss, seed);
            }
        }
    }
    best.1
}
