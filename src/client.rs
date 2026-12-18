//! Offline table controller. The thinking thread never holds UI state or a window handle.
use crate::game::{Game, Phase};
use crate::moves::{classify, Kind, Move};
use crate::session::*;
use crate::{agent, net::Net, seed};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Start,
    Restart,
    New,
    Quit,
    Menu,
    Home,
    Rules,
    Sound,
    Window,
    History,
    Back,
    Prev,
    Next,
    Speed,
    Play,
    Pass,
    Hint,
    Clear,
    Change,
    Continue,
    Card(usize),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modal {
    Menu,
    Rules(usize),
    History(usize),
    Restart,
    Result,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    Pick,
    Slip,
    Pass,
    Turn,
    Deal,
    Win,
    Finish,
}
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn area(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}
impl Area {
    pub fn hit(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn expand(self, n: f32) -> Self {
        area(self.x - n, self.y - n, self.w + 2. * n, self.h + 2. * n)
    }
}
pub fn held(n: usize, i: usize, up: bool) -> Area {
    let gap = if n < 2 {
        0.
    } else {
        (1698. / (n - 1) as f32).min(171.)
    };
    area(
        880. - (n.saturating_sub(1) as f32) * gap * 0.5 + i as f32 * gap,
        if up { 776. } else { 817. },
        160.,
        231.,
    )
}
pub fn table_card(n: usize, i: usize) -> Area {
    let gap = if n < 2 {
        0.
    } else {
        (844. / (n - 1) as f32).min(139.)
    };
    area(
        895. - (n.saturating_sub(1) as f32) * gap * 0.5 + i as f32 * gap,
        337.,
        130.,
        187.,
    )
}
pub struct Flight {
    pub seat: u8,
    pub mv: Move,
    pub origins: Vec<Area>,
    pub started: u64,
}
struct Sweep {
    start: usize,
    old: u32,
    x: f32,
}
enum Answer {
    Play(u64, Move),
    Hint(u64, Vec<Move>),
}
pub struct Brain {
    tx: Sender<(u64, Game)>,
    rx: Receiver<Answer>,
}
impl Brain {
    pub fn spawn() -> Self {
        let (tx, tasks) = channel::<(u64, Game)>();
        let (done, rx) = channel();
        std::thread::Builder::new()
            .name("牌友".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                let ai = Net::load(include_bytes!("../assets/guandan.gdm")).expect("内置模型");
                while let Ok((turn, g)) = tasks.recv() {
                    let answer = if g.current == 0 {
                        let v = agent::evaluate(&ai, &g)
                            .into_iter()
                            .map(|v| v.0)
                            .filter(|m| !m.is_pass())
                            .collect();
                        Answer::Hint(turn, v)
                    } else {
                        let m = agent::choose(&ai, &g, false);
                        Answer::Play(turn, m)
                    };
                    if done.send(answer).is_err() {
                        break;
                    }
                }
            })
            .expect("启动电脑牌友");
        Self { tx, rx }
    }
}
pub struct App {
    pub profile: Profile,
    pub playing: bool,
    pub modal: Option<Modal>,
    return_menu: bool,
    pub hand: Vec<u8>,
    pub selected: u32,
    pub choices: Vec<Move>,
    pub choice: usize,
    pub notice: String,
    pub hover: Option<Act>,
    pub focus: Option<usize>,
    pub pressed: Option<Act>,
    pub flight: Option<Flight>,
    pub now: u64,
    pub deal_end: u64,
    pub turn_start: u64,
    pub turn_delay: u64,
    pub cue: Option<Cue>,
    pub exit: bool,
    pub dirty: bool,
    pub must_pass: bool,
    pub geometry: Vec<(Act, Area)>,
    drag: Option<Sweep>,
    pub(crate) epoch: u64,
    scheduled: bool,
    ready: Option<Move>,
    hints: Option<Vec<Move>>,
    hint_index: usize,
    requested_hint: bool,
    last_save: u64,
}
impl App {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            playing: false,
            modal: None,
            return_menu: false,
            hand: vec![],
            selected: 0,
            choices: vec![],
            choice: 0,
            notice: String::new(),
            hover: None,
            focus: None,
            pressed: None,
            flight: None,
            now: 0,
            deal_end: 0,
            turn_start: 0,
            turn_delay: 0,
            cue: None,
            exit: false,
            dirty: true,
            must_pass: false,
            geometry: vec![],
            drag: None,
            epoch: 0,
            scheduled: false,
            ready: None,
            hints: None,
            hint_index: 0,
            requested_hint: false,
            last_save: 0,
        }
    }
    pub fn game(&self) -> &Game {
        &self.profile.game.as_ref().unwrap().g
    }
    pub fn elapsed(&self) -> u64 {
        self.profile.game.as_ref().unwrap().elapsed
    }
    pub fn ended(&self) -> bool {
        self.playing && matches!(self.game().phase, Phase::MatchOver | Phase::RoundOver)
    }
    pub fn my_turn(&self) -> bool {
        self.playing && !self.ended() && self.game().current == 0
    }
    pub fn passing(&self) -> bool {
        self.my_turn() && self.game().phase == Phase::Play && !self.game().is_leading()
    }
    pub fn can_play(&self) -> bool {
        self.my_turn() && !self.choices.is_empty() && !self.busy()
    }
    pub fn busy(&self) -> bool {
        self.now < self.deal_end
            || self
                .flight
                .as_ref()
                .is_some_and(|f| self.now - f.started < 350)
    }
    pub fn pick_ready(&self) -> bool {
        self.playing
            && !self.ended()
            && self.modal.is_none()
            && self.now >= self.deal_end
            && (self.game().phase == Phase::Play || self.my_turn())
            && !self.game().is_finished(0)
    }
    pub fn has(&self, i: usize) -> bool {
        self.selected & (1 << i) != 0
    }
    pub fn card_rect(&self, i: usize) -> Area {
        held(self.hand.len(), i, self.has(i))
    }
    pub fn selected_cards(&self) -> Vec<u8> {
        self.hand
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(i, c)| self.has(i).then_some(c))
            .collect()
    }
    pub fn active(&self) -> bool {
        self.playing && !self.ended() && self.modal.is_none()
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<Act> {
        self.geometry
            .iter()
            .rev()
            .find_map(|&(a, r)| r.hit(x, y).then_some(a))
    }
    fn save(&mut self) {
        self.profile.save();
        self.last_save = self.now
    }
    pub fn save_now(&mut self) {
        self.save()
    }
    fn reset_turn(&mut self) {
        self.epoch += 1;
        self.scheduled = false;
        self.ready = None;
        self.hints = None;
        self.hint_index = 0;
        self.requested_hint = false;
        self.turn_start = self.now;
        self.dirty = true;
        self.notice.clear();
        let h = hand(self.game());
        if h != self.hand {
            self.selected = 0;
            self.focus = None;
            self.drag = None;
            self.hand = h;
        }
        self.must_pass = self.passing() && self.game().legal_moves().iter().all(Move::is_pass);
        self.recognize();
    }
    fn deal(&mut self, fresh: bool) {
        self.playing = true;
        self.modal = None;
        self.return_menu = false;
        self.selected = 0;
        self.focus = None;
        self.hover = None;
        self.flight = None;
        self.reset_turn();
        self.deal_end = self.now + if fresh { 530 } else { 0 };
        self.turn_delay = if fresh { 1150 } else { 750 };
        if self.game().phase == Phase::Return {
            self.turn_delay += 800
        }
        if self.ended() {
            self.modal = Some(Modal::Result)
        }
        if fresh {
            self.cue = Some(Cue::Deal)
        }
        self.save();
    }
    pub fn new_deal(&mut self, seed: u64) {
        self.profile.game = Some(Match::start(seed));
        self.deal(true)
    }
    fn commit(&mut self, m: Move) {
        let p = self.game().current;
        let origins = if p == 0 {
            let mut pool: Vec<_> = (0..self.hand.len()).filter(|&i| self.has(i)).collect();
            center_order(&m, self.game().level)
                .into_iter()
                .filter_map(|c| {
                    let i = pool.iter().position(|&j| self.hand[j] == c)?;
                    Some(self.card_rect(pool.remove(i)))
                })
                .collect()
        } else {
            vec![]
        };
        let prev = self.game().trick_id;
        if self.profile.game.as_mut().unwrap().commit(&m).is_err() {
            self.notice = "这手牌不能出，请重新选牌".into();
            self.dirty = true;
            return;
        }
        let pass = m.is_pass();
        self.flight = Some(Flight {
            seat: p,
            mv: m,
            started: self.now,
            origins,
        });
        if p == 0 {
            self.selected = 0;
            self.focus = None;
            self.drag = None
        }
        self.reset_turn();
        self.turn_delay = if self.ended() {
            1750
        } else if self.game().trick_id != prev {
            1480
        } else if self.game().phase == Phase::Return
            || self.flight.as_ref().unwrap().mv.kind == Kind::Tribute
        {
            1500
        } else if pass {
            780
        } else {
            1170
        };
        self.cue = Some(if pass { Cue::Pass } else { Cue::Slip });
        self.save();
    }
    fn recognize(&mut self) {
        self.choices.clear();
        self.choice = 0;
        self.dirty = true;
        if !self.my_turn() || self.selected == 0 {
            return;
        }
        let mut cards = self.selected_cards();
        cards.sort_unstable();
        let g = self.game();
        let mut ways = if g.phase == Phase::Return {
            g.return_options()
                .into_iter()
                .filter(|m| m.cards == cards)
                .collect()
        } else {
            g.legal_interpretations(&cards)
        };
        // A suited straight should propose 同花顺 first, but still allow its regular interpretation.
        ways.sort_by_key(|m| std::cmp::Reverse((m.kind, m.key)));
        self.choices = ways;
    }
    pub fn invalid(&self) -> &'static str {
        if self.game().phase == Phase::Return {
            return "请选择一张可还的牌";
        }
        if classify(&self.selected_cards(), self.game().level).is_empty() {
            "选中的牌不成牌型"
        } else {
            "这手牌压不住桌上的牌"
        }
    }
    pub fn choose_idx(&mut self, i: usize) {
        if self.pick_ready() && i < self.hand.len() {
            if self.game().phase == Phase::Return {
                if !self
                    .game()
                    .return_options()
                    .iter()
                    .any(|m| m.cards[0] == self.hand[i])
                {
                    self.notice = "请还一张亮着的牌".into();
                    self.dirty = true;
                    return;
                }
                self.selected = if self.has(i) { 0 } else { 1 << i }
            } else {
                self.selected ^= 1 << i
            }
            self.requested_hint = false;
            self.notice.clear();
            self.cue = Some(Cue::Pick);
            self.recognize()
        }
    }
    pub fn apply_hint(&mut self) {
        self.requested_hint = false;
        let Some(h) = &self.hints else {
            self.requested_hint = true;
            self.notice = "正在看牌…".into();
            self.dirty = true;
            return;
        };
        if h.is_empty() {
            self.notice = "没有可跟的牌，请点“不出”".into();
            self.dirty = true;
            return;
        }
        let mv = h[self.hint_index % h.len()].clone();
        self.hint_index += 1;
        self.selected = 0;
        self.focus = None;
        self.notice.clear();
        for c in &mv.cards {
            if let Some(i) = (0..self.hand.len()).find(|&i| !self.has(i) && self.hand[i] == *c) {
                self.selected |= 1 << i;
            }
        }
        self.recognize();
        self.choice = self.choices.iter().position(|m| *m == mv).unwrap_or(0);
        self.cue = Some(Cue::Pick);
    }
    pub fn tick(&mut self, ms: u64, at: DayTime, brain: Option<&Brain>) {
        let active = self.active();
        let old = self.profile.today / 1000;
        let date = self.profile.date;
        let old_elapsed = self.profile.game.as_ref().map_or(0, |s| s.elapsed / 1000);
        self.profile.tick(ms, at, active);
        if self.profile.today / 1000 != old
            || self.profile.date != date
            || self
                .profile
                .game
                .as_ref()
                .is_some_and(|s| s.elapsed / 1000 != old_elapsed)
        {
            self.dirty = true
        }
        if let Some(b) = brain {
            while let Ok(a) = b.rx.try_recv() {
                match a {
                    Answer::Play(e, m) if e == self.epoch => self.ready = Some(m),
                    Answer::Hint(e, h) if e == self.epoch => {
                        self.hints = Some(h);
                        if self.requested_hint {
                            self.apply_hint()
                        }
                    }
                    _ => {}
                }
            }
        }
        if !self.playing || self.modal.is_some() {
            return;
        }
        let previous = self.now;
        self.now += ms;
        if previous < self.deal_end {
            self.dirty = true
        }
        if let Some(f) = &self.flight {
            if previous < f.started + 354
                || (previous < f.started + 680 && self.now >= f.started + 680)
            {
                self.dirty = true
            }
            if previous < f.started + 360 && self.now >= f.started + 360 && self.my_turn() {
                self.cue = Some(Cue::Turn)
            }
        }
        if self.ended() {
            if self.now - self.turn_start >= self.turn_delay {
                self.cue = Some(if self.game().last_result.as_ref().unwrap().win_team == 0 {
                    Cue::Win
                } else {
                    Cue::Finish
                });
                self.open(Modal::Result)
            }
            return;
        }
        if self.now - self.last_save >= 12000 {
            self.save()
        }
        if !self.scheduled {
            if let Some(b) = brain {
                let g = self.game().clone();
                self.scheduled = b.tx.send((self.epoch, g)).is_ok();
            }
        }
        if !self.my_turn() {
            let delay = if self.profile.quick {
                (self.turn_delay * 60 / 100).max(440)
            } else {
                self.turn_delay
            };
            if self.now - self.turn_start >= delay && self.drag.is_none() {
                if let Some(m) = self.ready.take() {
                    self.commit(m)
                }
            }
        }
    }
    pub fn cancel_pointer(&mut self) {
        if let Some(d) = self.drag.take() {
            self.selected = d.old;
            self.recognize()
        }
        self.pressed = None;
        self.hover = None;
        self.dirty = true
    }
    pub fn deactivate(&mut self) {
        self.cancel_pointer();
        if self.active() {
            self.open(Modal::Menu)
        }
        self.save();
    }
    pub fn pointer_down(&mut self, x: f32, y: f32) {
        let target = self.hit(x, y);
        self.pressed = target;
        self.hover = target;
        self.focus = None;
        self.dirty = true;
        if let Some(Act::Card(i)) = target {
            if self.pick_ready() {
                if self.game().phase == Phase::Play {
                    self.drag = Some(Sweep {
                        start: i,
                        old: self.selected,
                        x,
                    })
                }
                self.choose_idx(i)
            }
        }
    }
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        let hit = self.hit(x, y);
        if hit != self.hover {
            self.hover = hit;
            self.dirty = true
        }
        if let Some(d) = &self.drag {
            let n = self.hand.len();
            if n == 0 {
                return;
            }
            let i = if (x - d.x).abs() < 9. {
                d.start
            } else {
                (0..n)
                    .rev()
                    .find(|&i| x >= held(n, i, false).x)
                    .unwrap_or(0)
            };
            let (a, b) = (i.min(d.start), i.max(d.start));
            let mask = ((1u32 << (b + 1)) - 1) ^ ((1u32 << a) - 1);
            let selected = if d.old & (1 << d.start) == 0 {
                d.old | mask
            } else {
                d.old & !mask
            };
            if selected != self.selected {
                self.selected = selected;
                self.recognize()
            }
        }
    }
    pub fn pointer_up(&mut self, x: f32, y: f32) {
        let down = self.pressed.take();
        self.dirty = true;
        if self.drag.is_some() {
            self.pointer_move(x, y);
            self.drag = None;
            self.hover = None;
            return;
        }
        if let Some(a) = down {
            if !matches!(a, Act::Card(_)) && self.hit(x, y) == Some(a) {
                self.act(a)
            }
        }
    }
    pub fn open(&mut self, m: Modal) {
        self.return_menu = self.modal == Some(Modal::Menu);
        self.modal = Some(m);
        self.cancel_pointer();
        self.geometry.clear();
        self.save()
    }
    pub fn escape(&mut self) {
        if self.modal.is_some() {
            self.act(Act::Back)
        } else if self.playing {
            if self.selected != 0 {
                self.act(Act::Clear)
            } else {
                self.act(Act::Menu)
            }
        }
    }
    pub fn key(&mut self, key: usize) {
        use Act::*;
        if self.modal.is_some() {
            match key {
                27 => self.escape(),
                37 => self.act(Prev),
                39 => self.act(Next),
                13 => match self.modal.unwrap() {
                    Modal::Result => self.act(Continue),
                    Modal::Menu | Modal::History(_) | Modal::Rules(_) => self.act(Back),
                    _ => {}
                },
                _ => {}
            }
            return;
        }
        if key == 122 {
            self.act(Window);
            return;
        }
        if key == 112 {
            self.act(Rules);
            return;
        }
        if !self.playing {
            if key == 13 {
                self.act(Start)
            }
            return;
        }
        match key {
            27 => self.escape(),
            13 => self.act(Play),
            80 => self.act(Pass),
            72 => self.act(Hint),
            8 | 46 => self.act(Clear),
            9 => self.act(Change),
            37 | 39 | 35 | 36 if self.pick_ready() && !self.hand.is_empty() => {
                let end = self.hand.len() - 1;
                self.focus = Some(match key {
                    36 => 0,
                    35 => end,
                    37 => self.focus.map_or(end, |i| i.saturating_sub(1)),
                    _ => self.focus.map_or(0, |i| (i + 1).min(end)),
                });
                self.dirty = true;
            }
            32 if self.pick_ready() => {
                if let Some(i) = self.focus {
                    self.choose_idx(i)
                }
            }
            _ => {}
        }
    }
    pub fn act(&mut self, a: Act) {
        use Act::*;
        self.dirty = true;
        self.hover = None;
        match a {
            Start => {
                if self
                    .profile
                    .game
                    .as_ref()
                    .map_or(true, |s| s.g.phase == Phase::MatchOver)
                {
                    self.new_deal(seed())
                } else {
                    self.deal(false)
                }
            }
            Restart => self.open(Modal::Restart),
            New => self.new_deal(seed()),
            Continue => {
                if self.ended() {
                    if self.game().phase == Phase::MatchOver {
                        self.new_deal(seed())
                    } else {
                        self.profile.game.as_mut().unwrap().next_round();
                        self.deal(true)
                    }
                }
            }
            Quit => {
                self.save();
                self.exit = true
            }
            Home => {
                self.playing = false;
                self.modal = None;
                self.geometry.clear();
                self.save()
            }
            Menu => {
                if self.active() {
                    self.open(Modal::Menu)
                }
            }
            Rules => self.open(Modal::Rules(0)),
            History => {
                if self.playing {
                    self.open(Modal::History(0))
                }
            }
            Back => {
                if self.modal == Some(Modal::Result) {
                    self.act(Home)
                } else {
                    self.modal = if self.return_menu {
                        Some(Modal::Menu)
                    } else {
                        None
                    };
                    self.return_menu = false;
                    self.geometry.clear()
                }
            }
            Next | Prev => {
                if let Some(m) = self.modal {
                    let change = |i: usize, max: usize| {
                        if a == Next {
                            (i + 1).min(max)
                        } else {
                            i.saturating_sub(1)
                        }
                    };
                    self.modal = Some(match m {
                        Modal::Rules(p) => Modal::Rules(change(p, 2)),
                        Modal::History(p) => Modal::History(change(
                            p,
                            (self.game().history.len() + self.game().tribute.len())
                                .saturating_sub(1)
                                / 6,
                        )),
                        o => o,
                    })
                }
            }
            Sound => {
                self.profile.sound = !self.profile.sound;
                self.cue = Some(Cue::Pick);
                self.save()
            }
            Speed => {
                self.profile.quick = !self.profile.quick;
                self.save()
            }
            Window => {
                self.profile.windowed = !self.profile.windowed;
                self.save()
            }
            Clear if self.pick_ready() => {
                self.selected = 0;
                self.requested_hint = false;
                self.notice.clear();
                self.recognize()
            }
            Hint if self.my_turn() && self.pick_ready() => self.apply_hint(),
            Change if self.choices.len() > 1 => {
                self.choice = (self.choice + 1) % self.choices.len();
                self.notice.clear()
            }
            Pass if self.active() && self.passing() && !self.busy() => self.commit(Move::pass()),
            Play if self.active() && self.can_play() => {
                self.commit(self.choices[self.choice].clone())
            }
            _ => {}
        }
    }
}
