//! Recorded card and wooden-desk Foley; the WAV clips are embedded and work offline.
use crate::client::Cue;

pub fn bytes(cue: Cue) -> &'static [u8] {
    match cue {
        Cue::Pick => include_bytes!("../assets/foley/pick.wav"),
        Cue::Slip => include_bytes!("../assets/foley/slip.wav"),
        Cue::Pass => include_bytes!("../assets/foley/pass.wav"),
        Cue::Turn => include_bytes!("../assets/foley/turn.wav"),
        Cue::Deal => include_bytes!("../assets/foley/deal.wav"),
        Cue::Win => include_bytes!("../assets/foley/win.wav"),
        Cue::Finish => include_bytes!("../assets/foley/finish.wav"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valid_waves() {
        for cue in [
            Cue::Pick,
            Cue::Slip,
            Cue::Pass,
            Cue::Turn,
            Cue::Deal,
            Cue::Win,
            Cue::Finish,
        ] {
            let r = bytes(cue);
            assert_eq!(&r[..4], b"RIFF");
            assert_eq!(
                r.len() - 8,
                u32::from_le_bytes(r[4..8].try_into().unwrap()) as usize
            );
            assert!(r[44..].iter().any(|x| *x != 0));
        }
    }
}
