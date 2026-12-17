//! Sixteenth-note masks shared by the sounding parts and the inspector.
use super::motif::Motif;
use crate::ensemble::Reply;
#[derive(Clone, Copy, Default)]
pub(super) struct Sequence {
    pub reply: Reply,
    pub accent: Option<(u8, crate::trace::Voicing)>,
    pub motif: Motif,
    pub raw: u16,
    pub free: u16,
    pub limit: u8,
    pub wanted: u16,
    pub skins_raw: u16,
    pub bass: u16,
    pub join_from: u8,
    pub harmony: u16,
    pub figure: u16,
    pub tie: u8,
    pub held: u8,
    pub kick: u16,
    pub hats: u16,
    pub pedal: u16,
    pub open: u16,
    pub clap: u16,
    pub shaker: u16,
    pub shake_raw: u16,
    pub echo_accents: u16,
    pub relax: bool,
    pub skins: u16,
    pub blocked: u16,
}

impl Sequence {
    pub fn accents(&self) -> u16 {
        self.harmony | self.figure | self.skins
    }
}
