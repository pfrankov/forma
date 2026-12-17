//! A small ensemble stays together for the whole 32-bar piece. The next
//! score can introduce another singer at its boundary, with the same low
//! players still sounding. Respect the listener's choice of available seats.
use crate::{
    harmony::Scene,
    score::Mix,
    stage::{Part, flag},
    synth::{Colour, Random},
};
use Part::{Bass, Bow, Keys, Kit, Pluck, Wind, Wood};

#[derive(Clone)]
pub struct Arrangement {
    pub melody: Option<Part>,
    pub companion: Option<Part>,
    pub keyboard: Colour,
    pub group: u8,
    pub sparse: bool,
    pub lift: bool,
    pub intro: u32,
    pub intensity: f32,
    scene: Option<Scene>,
    age: u32,
    available: u8,
    random: Random,
}
impl Arrangement {
    pub fn new(seed: u32) -> Self {
        Self {
            melody: None,
            companion: None,
            keyboard: Colour::Grand,
            group: 0,
            sparse: false,
            lift: false,
            intro: 0,
            intensity: 0.,
            scene: None,
            age: 0,
            available: 0,
            random: Random::new(seed ^ 0x8a2570a),
        }
    }

    // Same casting for the local start memory and for performance.
    // The foundation never enters this draw. Edits can only remove a
    // candidate. A phrase never hands the melody to a new soloist.
    pub fn singer(available: u8, colour: usize) -> Option<Part> {
        let chairs = [Keys, Wind, Wood, Pluck];
        (0..4)
            .map(|i| chairs[(colour + i) % 4])
            .find(|p| available & flag(*p) != 0)
    }
    pub fn singer_colour(&self) -> Option<Colour> {
        self.melody.map(|chair| match chair {
            Pluck => Colour::String,
            Wood => Colour::Harp,
            Wind => Colour::Pipe,
            Keys => self.keyboard,
            _ => unreachable!("foundation instruments do not carry the melody"),
        })
    }
    fn cast(&mut self, scene: Scene, available: u8, colour: usize) {
        self.melody = self
            .melody
            .filter(|p| available & flag(*p) != 0)
            .or_else(|| Self::singer(available, colour));
        self.companion = match self.melody {
            Some(p) if p != Keys && available & flag(Keys) != 0 && scene != Scene::Sleep => {
                Some(Keys)
            }
            _ => None,
        };
        self.available = available;
    }
    fn nocturne(colour: usize) -> Colour {
        [
            Colour::Tine,
            Colour::Grand,
            Colour::Piano,
            Colour::Harmonium,
        ][colour]
    }
    pub fn prelude(scene: Scene, opening: usize) -> u32 {
        match scene {
            Scene::Still => [2, 0, 1, 0][opening],
            Scene::Sleep => [8, 4, 2, 0][opening],
        }
    }
    pub fn bar(&mut self, m: Mix, scene: Scene, enabled: u8, opening: usize, colour: usize) {
        let entering = self.scene != Some(scene);
        if entering {
            self.scene = Some(scene);
            self.age = 0;
            self.melody = None;
            self.companion = None;
            self.available = 0;
            self.keyboard = match scene {
                Scene::Sleep => Self::nocturne(colour),
                Scene::Still if self.random.unit() < 0.42 => Colour::Piano,
                _ => Colour::Grand,
            };
        }
        let base = flag(Bass) | flag(Bow);
        let intro = Self::prelude(scene, opening);
        let age = self.age;
        let permitted = enabled & !flag(Kit);
        let foundation = base & permitted;
        self.intro = if foundation != 0 {
            intro.saturating_sub(age)
        } else {
            0
        };
        let available = if self.intro > 0 { 0 } else { permitted & !base };
        let new_piece = age > 0 && age.is_multiple_of(32);
        if new_piece {
            if scene == Scene::Still {
                self.melody = None;
            } else {
                self.keyboard = Self::nocturne(colour);
            }
        }
        if new_piece || self.available != available {
            self.cast(scene, available, colour);
        }
        self.group = foundation | self.melody.map_or(0, flag) | self.companion.map_or(0, flag);
        let period = if m.variety > 0.70 {
            8
        } else if m.variety > 0.42 {
            16
        } else {
            32
        };
        self.lift = (age + 1).is_multiple_of(period);
        self.sparse = age % 8 == 7 && age >= intro;
        let phrase = [0.76, 0.87, 0.93, 0.67, 0.82, 1., 0.91, 0.52][age as usize % 8];
        let part = [0.78, 1., 0.59, 0.94][(age as usize / 8) % 4];
        self.intensity = (0.69 + 0.31 * phrase) * (1. + m.variety * (part - 1.));
        self.age += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_scene_keeps_the_ensemble_while_phrases_and_density_change() {
        for (scene, enabled, intro, base) in [
            (Scene::Still, 125, 2, flag(Bass) | flag(Bow)),
            (Scene::Sleep, 41, 8, flag(Bass) | flag(Bow)),
        ] {
            let mut counts = [0; 2];
            for (i, variety) in [0., 1.].into_iter().enumerate() {
                let mut form = Arrangement::new(10344);
                let m = Mix {
                    variety,
                    ..Default::default()
                };
                let mut chosen = None;
                let mut weights = std::collections::BTreeSet::new();
                for bar in 0..512 {
                    form.bar(m, scene, enabled, 0, 0);
                    assert_eq!(form.group & !enabled, 0);
                    assert_eq!(form.group & base, base);
                    if bar < intro {
                        assert_eq!(form.group, base);
                        assert!(form.melody.is_none());
                    } else {
                        assert!(form.melody.is_some());
                        let now = (form.group, form.melody, form.companion);
                        assert_eq!(*chosen.get_or_insert(now), now);
                        if scene == Scene::Sleep {
                            assert_eq!(form.group, 41);
                        }
                        if form.companion.is_some() {
                            assert_ne!(form.companion, form.melody);
                        }
                        weights.insert(form.intensity.to_bits());
                    }
                    assert!(form.group.count_ones() <= 4);
                    if form.lift {
                        assert_eq!(bar % 8, 7);
                        counts[i] += 1;
                    }
                }
                assert!(weights.len() >= 6);
            }
            assert_eq!(counts, [16, 64]);
        }
    }
    #[test]
    fn muting_a_part_never_removes_the_others_or_revives_a_disabled_player() {
        for mask in 0..128 {
            for scene in [Scene::Still, Scene::Sleep] {
                let mut a = Arrangement::new(98);
                let m = Mix {
                    variety: 0.76,
                    ..Default::default()
                };
                for i in 0..90 {
                    let enabled = if i < 46 { mask } else { 127 - mask };
                    let valid = enabled & !flag(Kit);
                    a.bar(m, scene, enabled, mask as usize % 4, mask as usize % 4);
                    assert_eq!(a.group & !valid, 0);
                    assert_eq!(a.group == 0, valid == 0);
                }
            }
        }
    }
}
