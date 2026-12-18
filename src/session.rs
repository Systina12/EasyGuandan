//! A saved deal is a seed plus a list of legal plays, never a second implementation of the rules.
use crate::cards::*;
use crate::game::{Game, Phase, Rules};
use crate::moves::{Kind, Move};
use serde_json::{json, Value};
use std::path::PathBuf;
pub struct Match {
    pub g: Game,
    seed: u64,
    actions: Vec<Vec<u8>>,
    pub elapsed: u64,
}
impl Match {
    pub fn start(seed: u64) -> Self {
        Self {
            g: Game::new(seed, Rules::default()),
            seed,
            actions: vec![],
            elapsed: 0,
        }
    }
    pub fn commit(&mut self, m: &Move) -> Result<(), String> {
        self.g.apply(m)?;
        let mut v = vec![m.kind as u8, m.key];
        v.extend_from_slice(&m.cards);
        self.actions.push(v);
        Ok(())
    }
    pub fn next_round(&mut self) {
        if self.g.phase == Phase::RoundOver {
            self.g.next_round();
            self.elapsed = 0;
            self.actions.push(vec![]);
        }
    }
    fn parse(v: &Value) -> Option<Self> {
        let mut s = Self::start(v["seed"].as_u64()?);
        for a in v["moves"].as_array()? {
            let a = a.as_array()?;
            if a.is_empty() {
                if s.g.phase != Phase::RoundOver {
                    return None;
                }
                s.next_round();
            } else {
                if !(2..=12).contains(&a.len()) {
                    return None;
                }
                let raw: Vec<u8> = a
                    .iter()
                    .map(|x| x.as_u64()?.try_into().ok())
                    .collect::<Option<_>>()?;
                let k = Kind::from_u8(raw[0])?;
                let cards = &raw[2..];
                if cards.iter().any(|&x| x >= 54)
                    || (k == Kind::Pass && (!cards.is_empty() || raw[1] != 0))
                {
                    return None;
                }
                s.commit(&Move::new(k, raw[1], cards.to_vec())).ok()?;
            }
        }
        s.elapsed = v["elapsed"].as_u64()?;
        Some(s)
    }
    fn encode(&self) -> Value {
        json!({"seed":self.seed,"moves":self.actions,"elapsed":self.elapsed})
    }
}
#[derive(Clone, Copy, Default, PartialEq)]
pub struct DayTime {
    pub date: u32,
    pub ms: u64,
}
pub struct Profile {
    pub game: Option<Match>,
    pub date: u32,
    pub today: u64,
    pub sound: bool,
    pub quick: bool,
    pub windowed: bool,
    pub save_failed: bool,
    pub filename: Option<PathBuf>,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            game: None,
            date: 0,
            today: 0,
            sound: true,
            quick: false,
            windowed: false,
            save_failed: false,
            filename: None,
        }
    }
}
impl Profile {
    pub fn load(path: PathBuf) -> Self {
        let mut p = Self {
            filename: Some(path.clone()),
            ..Self::default()
        };
        if let Some(v) = std::fs::read(path)
            .ok()
            .and_then(|d| serde_json::from_slice::<Value>(&d).ok())
        {
            p.game = Match::parse(&v["game"]);
            p.date = v["date"].as_u64().unwrap_or(0) as u32;
            p.today = v["today"].as_u64().unwrap_or(0);
            p.sound = v["sound"].as_bool().unwrap_or(true);
            p.quick = v["quick"].as_bool().unwrap_or(false);
            p.windowed = v["windowed"].as_bool().unwrap_or(false);
        }
        p
    }
    pub fn save(&mut self) {
        let Some(path) = &self.filename else { return };
        let bytes=json!({"game":self.game.as_ref().map(Match::encode),"date":self.date,"today":self.today,
       "sound":self.sound,"quick":self.quick,"windowed":self.windowed}).to_string();
        let work = path.with_extension("new");
        let result = (|| -> std::io::Result<()> {
            if let Some(p) = path.parent() {
                std::fs::create_dir_all(p)?
            }
            std::fs::write(&work, bytes)?;
            std::fs::rename(&work, path)
        })();
        self.save_failed = result.is_err();
    }
    pub fn tick(&mut self, delta: u64, at: DayTime, active: bool) {
        let same_day = self.date == at.date;
        if !same_day {
            self.date = at.date;
            self.today = 0
        }
        if active {
            self.today = self
                .today
                .saturating_add(if same_day { delta } else { delta.min(at.ms) });
            if let Some(g) = self.game.as_mut() {
                g.elapsed = g.elapsed.saturating_add(delta)
            }
        }
    }
}
pub fn hand(g: &Game) -> Vec<u8> {
    let mut v = hand_to_vec(&g.hands[0]);
    v.sort_by_key(|&c| (strength(rank_of(c), g.level), suit_of(c)));
    v
}
pub fn rank(r: u8) -> &'static str {
    match r {
        13 => "小王",
        14 => "大王",
        _ => RANK_NAMES[r as usize],
    }
}
pub fn describe(m: &Move, lv: u8) -> String {
    use Kind::*;
    let k = m.kind;
    let val = || {
        rank(match m.key {
            13 => lv,
            14 => 13,
            15 => 14,
            n => n,
        })
    };
    match k {
        Pass | JokerBomb => k.name().into(),
        Tribute => format!("还贡  {}", rank(rank_of(m.cards[0]))),
        Straight | StraightFlush | Tube | Plate => {
            let n = match k {
                Tube => 3,
                Plate => 2,
                _ => 5,
            };
            format!(
                "{}  {}–{}",
                k.name(),
                rank(seq_rank(m.key)),
                rank(seq_rank(m.key + n - 1))
            )
        }
        Bomb => format!("{} 张炸弹  {}", m.cards.len(), val()),
        FullHouse => format!("三带二  三张 {}", val()),
        _ => format!("{}  {}", k.name(), val()),
    }
}
/// Order the central play, not the player's hand. A wild occupies the slot
/// it replaces; a triple leads the pair and low aces lead A2345.
pub fn center_order(m: &Move, level: u8) -> Vec<u8> {
    use Kind::*;
    let wild = wild_type(level);
    let mut cards = m.cards.clone();
    match m.kind {
        Straight | StraightFlush | Plate | Tube => {
            let step = match m.kind {
                Plate => 3,
                Tube => 2,
                _ => 1,
            };
            cards.retain(|&c| c != wild);
            let mut result = Vec::with_capacity(m.cards.len());
            for j in 0..m.cards.len() {
                let wanted = seq_rank(m.key + (j / step) as u8);
                let next = cards
                    .iter()
                    .position(|&c| rank_of(c) == wanted)
                    .map(|i| cards.remove(i))
                    .unwrap_or(wild);
                result.push(next)
            }
            result
        }
        FullHouse => {
            cards.sort_by_key(|&c| {
                if c == wild {
                    1
                } else if strength(rank_of(c), level) == m.key {
                    0
                } else {
                    2
                }
            });
            cards
        }
        _ => cards,
    }
}
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
pub fn name(p: u8) -> &'static str {
    ["我", "下家", "对家", "上家"][p as usize]
}
pub fn place(n: usize) -> &'static str {
    ["头游", "二游", "三游", "末游"][n]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midnight() {
        let mut p = Profile {
            game: Some(Match::start(7)),
            date: 20261215,
            today: 63000,
            ..Profile::default()
        };
        p.tick(
            1500,
            DayTime {
                date: 20261216,
                ms: 236,
            },
            true,
        );
        assert_eq!(p.today, 236);
        assert_eq!(p.game.as_ref().unwrap().elapsed, 1500);
        p.tick(
            9000,
            DayTime {
                date: 20261216,
                ms: 9236,
            },
            false,
        );
        assert_eq!(p.today, 236);
        assert_eq!(clock(3600000), "1:00:00");
        assert_eq!(clock(61999), "01:01");
    }
    #[test]
    fn replay_match() {
        let mut s = Match::start(8003);
        let mut rng = Rng::new(660);
        let mut phases = [false; 4];
        for i in 0..10000 {
            phases[s.g.phase as usize] = true;
            let h = hand(&s.g);
            assert!(h
                .windows(2)
                .all(|w| strength(rank_of(w[0]), s.g.level) <= strength(rank_of(w[1]), s.g.level)));
            if i % 187 == 0
                || matches!(
                    s.g.phase,
                    Phase::Return | Phase::MatchOver | Phase::RoundOver
                )
            {
                let r = Match::parse(&s.encode()).unwrap();
                assert_eq!(s.g.level, r.g.level);
                assert_eq!(s.g.team_level, r.g.team_level);
                assert_eq!(s.g.hands, r.g.hands);
                assert_eq!(s.g.current, r.g.current);
                assert_eq!(s.g.history, r.g.history);
                assert_eq!(s.g.phase, r.g.phase);
            }
            match s.g.phase {
                Phase::Play | Phase::Return => {
                    let ms = s.g.legal_moves();
                    s.commit(&ms[rng.below(ms.len() as u64) as usize]).unwrap();
                }
                Phase::RoundOver => s.next_round(),
                Phase::MatchOver => break,
            }
        }
        assert_eq!(phases, [true; 4]);
    }
}
