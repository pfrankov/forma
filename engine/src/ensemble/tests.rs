use super::*;
use crate::instruments::Strike;

fn line(at: u8, pitch: i32, seconds: f32, delay: f32) -> Lane<Strike> {
    let mut line = Lane::default();
    line.advance(1., 0.);
    line.write(at, Strike::held(pitch, 0.01, seconds, 0.4), delay);
    line
}

fn under(lead: &Lane<Strike>, held: [i32; 3]) -> Option<Inside> {
    lead.accompany(Chord::new(39, 5, true), 0, held, |_, _| {
        Some(Place {
            low: 36,
            low_at: 1,
            cost: 0,
            margin: 0.06,
        })
    })
    .best
}

#[test]
fn three_roles_respond_to_the_same_change_of_pitch() {
    let mut answer = Vec::new();
    let mut figure = Vec::new();
    let mut desks = Vec::new();
    for p in [67, 70] {
        let voice = line(2, p, 1.5, 0.056);
        assert_eq!(voice.heard(1).pitch, 0);
        assert_eq!(voice.counterpoint(0, [51, 55, 60]).lead.pitch, 0);
        let inner = under(&voice, [0; 3]).unwrap();
        assert_eq!(inner.link.pitch, p);
        assert!(inner.link.target > 2);
        assert!(inner.seconds + 0.06 <= voice.heard(inner.link.target).left);
        answer.push(inner.rank.note());
        let moving = voice.counterpoint(4, [51, 55, 60]);
        assert!(!moving.space.clear(p - 12));
        assert!(!moving.space.clear(p - 2));
        figure.push(moving.shape(70, 2));
        let chord = Chord::new(39, 5, true);
        let v = voice.presence().voices(
            chord,
            chord,
            Desks {
                first: [51, 58, 67],
                last: [51, 58, 67],
                centres: [51, 58, 67],
                keep: 15,
                bass: 36,
            },
        );
        let chosen = [v.low, v.mid, v.high];
        assert!(!chosen.contains(&(p as f32)));
        desks.push(chosen);
    }
    assert_eq!(answer, [63, 67]);
    assert_ne!(figure[0], figure[1]);
    assert_ne!(desks[0], desks[1]);
}

#[test]
fn do_not_play_a_future_or_released_voice() {
    let late = line(0, 67, 1., 0.52);
    let answer = under(&late, [0; 3]).unwrap();
    assert_eq!(answer.link.target, 3);
    assert!(under(&line(0, 67, 0.38, 0.), [0; 3]).is_none());
    let mut held = line(3, 67, 1.8, 0.);
    assert_eq!(under(&held, [0; 3]).unwrap().rank.note(), 63);
    // A future target belongs to the singer even if this note ends first.
    held.write(12, Strike::held(75, 0.02, 0.75, 0.5), 0.);
    let reply = under(&held, [0; 3]).unwrap();
    assert_eq!(reply.link.next, 75);
    assert_ne!(distance(reply.rank.note(), 75), 0);
    assert!(under(&line(3, 67, 1.8, 0.), [58, 60, 63]).is_none());
}

#[test]
fn carry_uses_the_old_clock_and_is_forgotten_after_a_full_rest() {
    let mut v = Lane::default();
    v.advance(1., 0.16);
    v.write(9, Strike::held(61, 0.01, 0.4, 0.5), 0.);
    v.write(15, Strike::held(65, 0.01, 0.76, 0.4), 0.05);
    v.advance(0.8, 0.);
    let start = v.heard(0);
    assert_eq!(
        (start.pitch, start.at, start.motion, start.carried),
        (65, 15, 4, true)
    );
    assert!((start.left - 0.6).abs() < 1e-5);
    assert!((v.presence().seconds - 0.6).abs() < 1e-5);
    assert_eq!(v.presence().focus.pitch, 65);
    assert!(v.heard(2).left > 0. && v.heard(4).left < 0.);
    assert!(under(&v, [0; 3]).is_none());
    v.advance(0.8, 0.);
    assert_eq!(v.heard(10).pitch, 0);
    assert_eq!(v.presence().fraction, 0.);
}

#[test]
fn an_answer_remembers_the_direction_of_the_interval_in_the_rest() {
    let echo = |from| {
        let mut voice = line(0, from, 0.5, 0.);
        voice.write(4, Strike::held(65, 0.01, 0.5, 0.5), 0.03);
        let part = voice.counterpoint(9, [53, 60, 69]);
        assert!(part.lead.left < 0.);
        part.shape(70, 0)
    };
    assert!(echo(60) > echo(70));
}
