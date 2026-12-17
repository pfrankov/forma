//! Release the conflicting source, never the whole chord or room.
//! Compare the incoming gesture and the retiring voices before audio starts.
//! All time constants are in seconds. Pitch is absolute, not a class.
#[derive(Clone, Copy)]
pub struct Onset {
    pub pitch: i32,
    pub delay: f32,
}

impl Onset {
    pub fn note(pitch: i32, delay: f32) -> Self {
        Self {
            pitch,
            delay: delay.max(0.),
        }
    }
    pub fn against(self, old: i32) -> Option<f32> {
        match self.pitch.abs_diff(old) {
            0 => Some(0.018),
            1 => Some(0.028),
            _ => None,
        }
    }
    pub fn after(self, rate: f32) -> u32 {
        ((self.delay - 0.009).max(0.) * rate) as u32
    }
}

/// A pending damper is independent of the natural note-off. A note that
/// has already entered its release keeps that curve until the new attack.
#[derive(Default, Clone, Copy)]
pub struct DamperTime {
    due: u32,
    fade: f32,
}
impl DamperTime {
    pub fn schedule(&mut self, after: u32, fade: f32) -> bool {
        let due = after.saturating_add(1);
        if self.due == 0 || due < self.due {
            self.due = due;
            self.fade = fade;
            return true;
        }
        if due == self.due && fade < self.fade {
            self.fade = fade;
            return true;
        }
        false
    }
    #[inline]
    pub fn apply(&mut self, release: &mut f32) {
        if self.due != 0 {
            self.due -= 1;
            if self.due == 0 {
                *release = release.min(self.fade)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn register_and_due_time_are_both_significant() {
        let a = Onset::note(61, 0.109);
        assert!(a.against(61).unwrap() < a.against(60).unwrap());
        assert_eq!(a.against(62), a.against(60));
        for pitch in [49, 50, 59, 63, 72, 73] {
            assert!(a.against(pitch).is_none())
        }
        assert!(a.after(48000.).abs_diff(4800) <= 1);
        assert_eq!(Onset::note(50, 0.001).after(44100.), 0);
    }
}

#[test]
fn an_existing_release_keeps_its_curve_until_the_new_finger_arrives() {
    let mut r = DamperTime::default();
    let mut level = 0.97;
    assert!(r.schedule(31, 0.88));
    assert!(!r.schedule(31, 0.93));
    for _ in 0..31 {
        r.apply(&mut level);
        assert_eq!(level, 0.97);
    }
    r.apply(&mut level);
    assert_eq!(level, 0.88);
    assert!(r.schedule(0, 0.93));
    r.apply(&mut level);
    assert_eq!(level, 0.88);
}
