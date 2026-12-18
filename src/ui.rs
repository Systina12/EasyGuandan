use crate::{art, cards::*, client::*, draw::*, game::Phase, moves::Kind, session::*};
use Act::*;

#[derive(PartialEq)]
struct HandState {
    cards: Vec<u8>,
    level: u8,
    selected: u32,
    focus: Option<usize>,
    hover: Option<usize>,
    returning: bool,
}
impl HandState {
    fn capture(a: &App) -> Option<Self> {
        if !a.playing || a.modal.is_some() || a.deal_end > a.now {
            return None;
        }
        if a.flight
            .as_ref()
            .is_some_and(|f| f.seat == 0 && !f.mv.is_pass() && a.now - f.started < 350)
        {
            return None;
        }
        let hover = match a.hover {
            Some(Card(k)) => Some(k),
            _ => None,
        };
        Some(Self {
            cards: a.hand.clone(),
            level: a.game().level,
            selected: a.selected,
            focus: a.focus,
            hover,
            returning: a.my_turn() && a.game().phase == Phase::Return,
        })
    }
}
// A settled hand is already in the back buffer. Keep those pixels when only
// the clocks, opponents or centre play change. Card faces are cached per deal.
type Faces = std::collections::HashMap<(u8, bool, bool, bool), Pixmap>;
// The heads-up display is independent of moving cards. Reuse it between
// consecutive frames of a throw, rather than re-rasterising the surrounding UI.
#[derive(PartialEq)]
struct HudState {
    turn: u64,
    time: (u64, u64),
    controls: (Option<Act>, Option<Act>),
    selected: u32,
    choice: usize,
    notice: String,
    busy: bool,
    sound: bool,
    save_failed: bool,
}
impl HudState {
    fn capture(a: &App) -> Self {
        let button = |value: Option<Act>| value.filter(|x| !matches!(x, Card(_)));
        Self {
            turn: a.epoch,
            time: (a.elapsed() / 1000, a.profile.today / 1000),
            controls: (button(a.hover), button(a.pressed)),
            selected: a.selected,
            choice: a.choice,
            notice: a.notice.clone(),
            busy: a.busy(),
            sound: a.profile.sound,
            save_failed: a.profile.save_failed,
        }
    }
}
#[derive(Default)]
struct Hud {
    key: Option<HudState>,
    pixels: Vec<u8>,
    targets: Vec<(Act, Area)>,
}
pub struct View {
    hud: Hud,
    background: Pixmap,
    table: bool,
    pub draw: D,
    hand: Option<HandState>,
    faces: Faces,
    round: (u32, u8),
}

impl View {
    pub fn new(w: u32, h: u32, table: bool) -> Self {
        let mut draw = D::new(w, h);
        if table {
            art::table(&mut draw)
        } else {
            art::landscape(&mut draw)
        }
        let background = draw.pix.clone();
        Self {
            draw,
            background,
            table,
            hud: Hud::default(),
            hand: None,
            faces: Faces::new(),
            round: (0, 0),
        }
    }
    pub fn frame(&mut self, app: &mut App) {
        let hand = HandState::capture(app);
        let reuse = hand.is_some() && self.hand == hand;
        self.hand = hand;
        if app.playing {
            let round = (app.game().round_no, app.game().level);
            if self.round != round || self.faces.len() > 94 {
                self.faces.clear();
                self.round = round;
            }
        } else {
            self.faces.clear();
        }
        let key = app.playing.then(|| HudState::capture(app));
        let hud_ready = key.is_some() && key == self.hud.key;
        let split =
            ((self.draw.pix.height() as usize) * 769 / 1080) * self.draw.pix.width() as usize * 4;
        if self.table != app.playing {
            if app.playing {
                art::table(&mut self.draw)
            } else {
                art::landscape(&mut self.draw)
            }
            self.background
                .data_mut()
                .copy_from_slice(self.draw.pix.data());
            self.table = app.playing;
        } else {
            let pixels = self.draw.pix.data_mut();
            let top = if hud_ready {
                &self.hud.pixels[..]
            } else {
                &self.background.data()[..split]
            };
            pixels[..split].copy_from_slice(top);
            if !reuse {
                pixels[split..].copy_from_slice(&self.background.data()[split..]);
            }
        }
        let mut ui = Ui {
            a: app,
            d: &mut self.draw,
            targets: Vec::with_capacity(48),
            faces: &mut self.faces,
            reuse,
        };
        if app.playing {
            if hud_ready {
                ui.targets.extend_from_slice(&self.hud.targets)
            } else {
                ui.top();
                ui.players();
                ui.prompt();
                ui.controls();
                self.hud.pixels.resize(split, 0);
                self.hud.pixels.copy_from_slice(&ui.d.pix.data()[..split]);
                self.hud.targets.clone_from(&ui.targets);
            }
            ui.passes();
            ui.cards();
            ui.middle();
        } else {
            ui.welcome()
        }
        self.hud.key = key;
        if let Some(m) = app.modal {
            ui.overlay(m)
        }
        app.geometry = ui.targets;
        app.dirty = false
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Style {
    Jade,
    Amber,
    Cream,
    Soft,
    Quiet,
    Gray,
    Inactive,
}
use Style::*;
struct Ui<'a> {
    a: &'a App,
    d: &'a mut D,
    targets: Vec<(Act, Area)>,
    faces: &'a mut Faces,
    reuse: bool,
}
impl Ui<'_> {
    fn btn(&mut self, a: Act, b: Area, title: &str, sz: f32, s: Style) {
        let disabled = matches!(s, Gray | Inactive);
        let hot = self.a.hover == Some(a) && !disabled;
        let down = hot && self.a.pressed == Some(a);
        let mut r = b;
        if !disabled {
            self.targets.push((a, b))
        }
        if down {
            r.y += 3.
        } else if hot {
            r.y -= 2.
        }
        let rad = (r.h * 0.24).min(24.);
        let (top, bot, rim, fg) = match s {
            Jade => (0x14786d, 0x075448, 0x074f46, WHITE),
            Amber => (0xffea9b, 0xf4b548, 0xdf9227, 0x3a2a18),
            Cream => (0xfff9e9, 0xf6e7c7, 0xc59b5c, DARK),
            Soft => (0x1b6d62, 0x0c514b, 0x74afa1, WHITE),
            Quiet => (0x104f4d, 0x0b4441, 0x438578, PAPER),
            Gray => (0x29645e, 0x1b554e, 0x4e877a, 0x99bab1),
            Inactive => (0xefe7d3, 0xe4dbc3, 0xc9bca0, 0x88836f),
        };
        if !disabled && s != Quiet {
            self.d.boxy(
                area(r.x, r.y + if down { 1. } else { 5. }, r.w, r.h),
                rad,
                0x041c17,
                if s == Cream { 36 } else { 69 },
            )
        }
        self.d.grad(&rounded(r, rad), r.y, r.y + r.h, top, bot, 255);
        self.d.edge(
            r.expand(-1.),
            rad,
            if hot { 3. } else { 1.9 },
            if hot {
                if s == Cream {
                    DARK
                } else {
                    GOLD
                }
            } else {
                rim
            },
            235,
        );
        if hot && !down {
            self.d.boxy(r, rad, WHITE, 20)
        } else if down {
            self.d.boxy(r, rad, 0x000000, 29)
        }
        if s == Jade || s == Amber {
            self.d.edge(
                r.expand(-6.),
                rad - 4.,
                1.6,
                if s == Jade { 0xffda90 } else { 0xfffae0 },
                205,
            )
        }
        if r.w >= 400. {
            for dx in [-1., 1.] {
                self.d.diamond(
                    r.cx() + dx * (r.w * 0.5 - 41.),
                    r.cy(),
                    7.,
                    if s == Jade { GOLD } else { rim },
                    220,
                )
            }
        }
        self.d.fitted(title, r.cx(), r.cy() - 1., sz, fg, r.w - 18.);
    }
    fn welcome(&mut self) {
        let saved = self
            .a
            .profile
            .game
            .as_ref()
            .is_some_and(|s| s.g.phase != Phase::MatchOver);
        let x = 480.;
        // Small fan above the calligraphic mark. Backs, indices and suits are all vector paths.
        let t = self.d.tr;
        for (i, c) in [32u8, 37, 42, 47, 49].into_iter().enumerate() {
            let j = i as f32 - 2.;
            self.d.tr = t.pre_rotate_at(j * 13., x, 375.);
            art::card(
                self.d,
                c,
                16,
                area(x - 57., 74., 114., 164.),
                false,
                false,
                true,
            );
        }
        self.d.tr = t;
        self.d.brush("闲庭掼蛋", x - 10., 390., 181., 0xf9d598);
        self.d.brush("闲庭掼蛋", x - 12., 386., 181., 0x113e3c);
        self.d.boxy(area(845., 327., 49., 99.), 8., 0xb22f23, 255);
        self.d.edge(area(849., 331., 41., 91.), 6., 1.8, PAPER, 230);
        self.d.brush("单", 869., 357., 37., PAPER);
        self.d.brush("机", 869., 396., 37., PAPER);
        self.d.rule(x, 499., 191., 0xa37b3c);
        let caption = match &self.a.profile.game {
            Some(s) if s.g.phase == Phase::MatchOver => "上一场已结束，开始新的一场".into(),
            Some(s) => format!(
                "已保存  ·  第 {} 局  ·  打 {}",
                s.g.round_no,
                rank(s.g.level)
            ),
            _ => "一人上桌，三位电脑牌友相伴".into(),
        };
        self.d.label(&caption, x, 557., 34., 0x39584b);
        self.btn(
            Start,
            area(186., 621., 588., 123.),
            if saved {
                "继续游戏"
            } else {
                "开始游戏"
            },
            55.,
            Jade,
        );
        if saved {
            self.btn(Restart, area(186., 779., 185., 86.), "重新开局", 32., Cream);
            self.btn(Rules, area(386., 779., 188., 86.), "玩法说明", 32., Cream);
            self.btn(Quit, area(589., 779., 185., 86.), "退出游戏", 32., Cream);
        } else {
            self.btn(Rules, area(186., 779., 279., 90.), "玩法说明", 36., Cream);
            self.btn(Quit, area(495., 779., 279., 90.), "退出游戏", 36., Cream);
        }
        if self.a.profile.today > 0 {
            self.d.label(
                &format!("今日已打  {}", clock(self.a.profile.today)),
                x,
                934.,
                32.,
                DARK,
            )
        }
        self.btn(
            Sound,
            area(1540., 37., 156., 64.),
            if self.a.profile.sound {
                "声音 开"
            } else {
                "声音 关"
            },
            29.,
            Cream,
        );
        self.btn(
            Window,
            area(1712., 37., 164., 64.),
            if self.a.profile.windowed {
                "全屏"
            } else {
                "窗口模式"
            },
            29.,
            Cream,
        );
        if self.a.profile.save_failed {
            self.d.label("未能写入存档", x, 996., 28., RED)
        }
    }
    fn top(&mut self) {
        let a = self.a;
        let g = a.game();
        let d = &mut self.d;
        d.brush("闲庭掼蛋", 153., 53., 58., 0xffe2ab);
        d.line(&[(294., 24.), (294., 79.)], 1.7, 0xc3d7be, 145);
        d.fitted(
            &format!("第 {} 局", g.round_no),
            406.,
            49.,
            37.,
            WHITE,
            197.,
        );
        d.left("本局用时", 546., 50., 31., 0xc5e3d7);
        d.text(&clock(a.elapsed()), 693., 50., 43., WHITE, 0., 197., 0);
        d.left("今日已打", 923., 50., 31., 0xc5e3d7);
        d.text(&clock(a.profile.today), 1070., 50., 43., WHITE, 0., 207., 0);
        self.btn(History, area(1312., 16., 183., 68.), "出牌记录", 29., Quiet);
        self.btn(
            Sound,
            area(1510., 16., 173., 68.),
            if a.profile.sound {
                "声音 开"
            } else {
                "声音 关"
            },
            29.,
            Quiet,
        );
        self.btn(Menu, area(1698., 16., 183., 68.), "菜单", 31., Quiet);
        let d = &mut self.d;
        let levels = if a.ended() {
            g.last_result.as_ref().unwrap().levels_before
        } else {
            g.team_level
        };
        d.boxy(area(36., 125., 421., 92.), 22., 0x042d2e, 171);
        d.edge(area(36., 125., 421., 92.), 22., 1.7, 0xcce6c6, 104);
        d.left("我方", 61., 171., 34., AQUA);
        d.fitted(rank(levels[0]), 183., 171., 53., WHITE, 66.);
        d.line(&[(241., 146.), (241., 196.)], 2., 0xb3cbbb, 140);
        d.left("对方", 263., 171., 34., 0xffc3a1);
        d.fitted(rank(levels[1]), 388., 171., 53., WHITE, 66.);
        d.boxy(area(1514., 125., 367., 92.), 22., 0x042d2e, 182);
        d.edge(area(1514., 125., 367., 92.), 22., 2., GOLD, 180);
        d.left("本局打", 1545., 171., 36., PAPER);
        d.fitted(rank(g.level), 1717., 171., 59., GOLD, 83.);
        d.boxy(area(1781., 136., 80., 70.), 12., PAPER, 255);
        d.suit(1, 1803., 172., 25., RED);
        d.fitted(rank(g.level), 1836., 171., 38., RED, 37.);
    }
    fn players(&mut self) {
        let a = self.a;
        let g = a.game();
        let d = &mut self.d;
        for p in 0..4u8 {
            let active = p == g.current && !a.ended();
            let count = hand_count(&g.hands[p as usize]);
            let finished = g.finished.iter().position(|&v| v == p);
            let status = if let Some(n) = finished {
                place(n).to_string()
            } else {
                format!("剩 {} 张", count)
            };
            let color = if let Some(n) = finished {
                if n == 0 {
                    GOLD
                } else {
                    PAPER
                }
            } else if active {
                GOLD
            } else {
                WHITE
            };
            match p {
                2 => {
                    art::badge(d, 2, 837., 183., 52., active);
                    d.left("对家", 911., 154., 35., WHITE);
                    d.boxy(area(1003., 132., 96., 45.), 13., 0x84edd1, 244);
                    d.label("队友", 1051., 154., 28., DARK);
                    d.left(&status, 911., 209., 35., color);
                }
                0 => {
                    art::badge(d, 0, 102., 700., 52., active);
                    d.left("我", 179., 678., 35., PAPER);
                    d.left(&status, 179., 730., 35., color)
                }
                _ => {
                    let x = if p == 3 { 184. } else { 1736. };
                    art::badge(d, p, x, 348., 67., active);
                    d.label(name(p), x, 464., 40., PAPER);
                    d.label(&status, x, 522., 38., color);
                }
            }
        }
    }
    fn passes(&mut self) {
        let a = self.a;
        let g = a.game();
        let d = &mut self.d;
        if a.ended() || g.is_leading() && a.now - a.turn_start >= 680 {
            return;
        }
        for p in 0..4u8 {
            if p == g.current || g.is_finished(p) {
                continue;
            }
            let passed = g
                .history
                .iter()
                .rev()
                .take_while(|(_, m)| m.is_pass())
                .any(|(s, _)| *s == p);
            if passed {
                let (x, y) = match p {
                    0 => (315., 658.),
                    1 => (1538., 423.),
                    2 => (1193., 183.),
                    _ => (382., 423.),
                };
                let anim = a.flight.as_ref().filter(|v| v.seat == p).map_or(0., |v| {
                    ((v.started + 300).saturating_sub(a.now) as f32 / 300.).powi(2)
                });
                let y = y + anim * 27.;
                d.boxy(area(x - 68., y - 33., 136., 66.), 33., 0x002b2c, 187);
                d.label("不出", x, y, 35., 0xdbeee6);
            }
        }
    }
    fn middle(&mut self) {
        let a = self.a;
        let g = a.game();
        let d = &mut self.d;
        let last = g.history.iter().rev().find(|(_, m)| !m.is_pass());
        let flight = a.flight.as_ref();
        let returning = g.phase == Phase::Return || (g.history.is_empty() && !g.tribute.is_empty());
        if returning {
            let n = g.tribute.len();
            for (i, t) in g.tribute.iter().enumerate() {
                let x = 960. + (i as f32 - (n - 1) as f32 * 0.5) * 229.;
                d.fitted(
                    &format!(
                        "{} {} {}",
                        name(t.from),
                        if t.is_return { "还给" } else { "进贡给" },
                        name(t.to)
                    ),
                    x,
                    301.,
                    30.,
                    PAPER,
                    218.,
                );
                let dst = area(x - 65., 337., 130., 187.);
                let m = flight.filter(|v| v.mv.kind == Kind::Tribute && i + 1 == n);
                let r = animated(dst, 0, 1, m, a.now);
                art::card(d, t.card, g.level, r, false, false, true)
            }
        } else if let Some((p, m)) =
            last.filter(|_| g.last_move.is_some() || a.ended() || a.now - a.turn_start < 680)
        {
            let cards = center_order(m, g.level);
            let s = format!("{}  ·  {}", name(*p), describe(m, g.level));
            let label = if m.is_bomb() { GOLD } else { PAPER };
            d.label(&s, 960., 288., 38., label);
            if m.is_bomb() {
                d.diamond(672., 288., 9., GOLD, 230);
                d.diamond(1248., 288., 9., GOLD, 230)
            }
            for (i, &c) in cards.iter().enumerate() {
                let n = cards.len();
                let dst = table_card(n, i);
                let f = flight.filter(|f| f.seat == *p && !f.mv.is_pass());
                let r = animated(dst, i, n, f, a.now);
                art::card(d, c, g.level, r, false, false, true)
            }
        } else {
            let who = if g.current == 0 {
                "您"
            } else {
                name(g.current)
            };
            let caption = if g.jiefeng {
                format!("{}接风", who)
            } else if g.anti_tribute && g.history.is_empty() {
                format!("抗贡，{}先出", who)
            } else if g.history.is_empty() {
                format!("{}先出牌", who)
            } else {
                format!("{}领出", who)
            };
            d.rule(960., 315., 164., 0xe1cd87);
            d.label(&caption, 960., 397., 58., PAPER);
            d.rule(960., 482., 164., 0xe1cd87);
        }
    }
    fn prompt(&mut self) {
        let a = self.a;
        let g = a.game();
        let d = &mut self.d;
        let (caption, color) = if a.ended() {
            ("本局结束".into(), GOLD)
        } else if !a.my_turn() {
            let msg = if g.phase == Phase::Return {
                "正在还贡"
            } else {
                "正在出牌"
            };
            (format!("{}{}", name(g.current), msg), PAPER)
        } else if !a.notice.is_empty() {
            (a.notice.clone(), GOLD)
        } else if a.must_pass {
            ("没有能跟的牌，请点“不出”".into(), GOLD)
        } else if !a.choices.is_empty() {
            let m = &a.choices[a.choice];
            let extra = if a.choices.len() > 1 {
                format!("   {}/{}", a.choice + 1, a.choices.len())
            } else {
                String::new()
            };
            (
                format!(
                    "已选 {} 张   ·   {}{}",
                    m.cards.len(),
                    describe(m, g.level),
                    extra
                ),
                GOLD,
            )
        } else if a.selected != 0 {
            (a.invalid().to_owned(), 0xffdda4)
        } else if g.phase == Phase::Return {
            let to = g.pending_returns[0].1;
            (format!("请还给{}一张牌，点“提示”可帮您选", name(to)), GOLD)
        } else if g.is_leading() {
            ("轮到您了，请选牌".into(), GOLD)
        } else {
            ("轮到您了，请出牌或不出".into(), GOLD)
        };
        let n = (caption.chars().count() as f32 * 38. + 94.).clamp(360., 1040.);
        d.boxy(area(960. - n * 0.5, 560., n, 70.), 35., 0x042e2b, 137);
        d.fitted(&caption, 960., 594., 35., color, n - 35.);
        if a.profile.save_failed {
            d.label("未能写入存档", 1672., 609., 27., GOLD)
        }
    }
    fn controls(&mut self) {
        let a = self.a;
        let returning = a.game().phase == Phase::Return;
        self.btn(
            Clear,
            area(410., 657., 220., 94.),
            "重选",
            38.,
            if a.selected != 0 { Soft } else { Gray },
        );
        self.btn(
            Hint,
            area(654., 657., 220., 94.),
            "提示",
            38.,
            if a.my_turn() && !a.must_pass && a.now >= a.deal_end {
                Soft
            } else {
                Gray
            },
        );
        self.btn(
            Pass,
            area(898., 657., 245., 94.),
            "不出",
            40.,
            if a.passing() && !a.busy() {
                if a.must_pass {
                    Amber
                } else {
                    Cream
                }
            } else {
                Gray
            },
        );
        self.btn(
            Play,
            area(1168., 653., 310., 102.),
            if returning { "还贡" } else { "出牌" },
            46.,
            if a.can_play() { Amber } else { Gray },
        );
        if a.choices.len() > 1 {
            self.btn(Change, area(1517., 664., 207., 82.), "换牌型", 34., Soft)
        }
    }
    fn cards(&mut self) {
        let a = self.a;
        let g = a.game();
        let n = a.hand.len();
        let d = &mut self.d;
        if n == 0 {
            if self.reuse {
                return;
            }
            d.label("您已出完，看看牌友怎么打", 960., 933., 46., PAPER);
            return;
        }
        let remaining = a.deal_end.saturating_sub(a.now) as f32;
        let options = if a.my_turn() && g.phase == Phase::Return {
            g.return_options()
        } else {
            vec![]
        };
        for (i, &c) in a.hand.iter().enumerate() {
            let mut b = a.card_rect(i);
            let active = a.hover == Some(Card(i)) || a.focus == Some(i);
            let dim = !options.is_empty() && !options.iter().any(|m| m.cards[0] == c);
            if a.pick_ready() && !dim {
                self.targets.push((Card(i), b))
            }
            if self.reuse {
                continue;
            }
            let offset = ((remaining - (n - i - 1) as f32 * 8.) / 310.).clamp(0., 1.);
            b.y += offset * offset * 290.;
            let sx = d.tr.sx;
            let sy = d.tr.sy;
            let full = i + 1 == n || n <= 12;
            let face = self
                .faces
                .entry((c, a.has(i), active, full))
                .or_insert_with(|| {
                    let mut s = D::new((sx * 170.).ceil() as u32, (sy * 244.).ceil() as u32);
                    s.tr = Transform::from_scale(sx, sy);
                    art::card_detail(
                        &mut s,
                        c,
                        g.level,
                        area(5., 3., 160., 231.),
                        a.has(i),
                        active,
                        false,
                        full,
                    );
                    s.pix
                });
            d.pix.draw_pixmap(
                ((b.x - 5.) * sx).round() as i32,
                ((b.y - 3.) * sy).round() as i32,
                face.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            if dim {
                d.boxy(b, 13., 0x264743, 92)
            }
            if active && a.focus == Some(i) {
                d.edge(b.expand(-4.), 12., 5., 0x105bbb, 255)
            }
        }
    }

    fn panel(&mut self, b: Area, title: &str) {
        let d = &mut self.d;
        d.shade(b, 35.);
        d.grad(&rounded(b, 35.), b.y, b.y + b.h, 0xfff9e8, 0xf8e9cd, 255);
        d.edge(b.expand(-9.), 29., 2.2, 0xcabe8b, 230);
        d.label(title, b.cx(), b.y + 75., 50., DARK);
        for side in [-1., 1.] {
            d.rule(b.cx() + side * 258., b.y + 78., 88., 0xad874b)
        }
    }
    fn page(&mut self, b: Area, page: usize, last: usize) {
        let y = b.y + b.h - 127.;
        self.btn(
            Prev,
            area(b.x + 83., y, 201., 83.),
            "上一页",
            35.,
            if page == 0 { Inactive } else { Jade },
        );
        self.d.label(
            &format!("{} / {}", page + 1, last + 1),
            b.x + 390.,
            y + 39.,
            35.,
            DARK,
        );
        self.btn(
            Next,
            area(b.x + 497., y, 201., 83.),
            "下一页",
            35.,
            if page >= last { Inactive } else { Jade },
        );
        self.btn(
            Back,
            area(b.x + b.w - 391., y, 297., 83.),
            "返回",
            38.,
            Jade,
        );
    }
    fn rules(&mut self, p: usize) {
        let b = area(292., 94., 1336., 892.);
        self.panel(b, ["如何操作", "牌型大小", "升级进贡"][p]);
        let lines = match p {
            0 => [
                (
                    "选牌",
                    "点一下选中，再点取消。按住鼠标从一张划到另一张可连选。",
                ),
                ("重选", "点“重选”或点鼠标右键，收回所有选中的牌。"),
                ("出牌", "选好后点“出牌”。同一手牌有多种打法时可点“换牌型”。"),
                ("提示", "点“提示”只帮您选牌，不会出牌。再点可换另一手。"),
                ("不出", "不想跟牌时点“不出”。自己领出时，必须出牌。"),
                ("休息", "点“菜单”可以暂停。退出会自动保存，下次可接着打。"),
            ],
            1 => [
                (
                    "顺序",
                    "手牌从小到大排。普通牌 2 到 A，其次是级牌、小王、大王。",
                ),
                ("逢人配", "红桃级牌标“配”，可代替除大小王外的牌。"),
                ("跟牌", "单张、对子、三同张、三带二，比同牌型的点数。"),
                ("连牌", "顺子要五张。三连对要三组对子，钢板要两组三同张。"),
                (
                    "炸弹",
                    "四张起炸。按张数、点数比大小。同花顺大过五炸，小于六炸。",
                ),
                ("天王炸", "两张大王和两张小王一起出，能压住所有牌。"),
            ],
            _ => [
                (
                    "搭档",
                    "您和正对面的牌友是一队。每人 27 张，先出完的是头游。",
                ),
                ("接风", "有人出完最后一手，其他人都不跟，由他的队友领出。"),
                (
                    "升级",
                    "头游一队获胜。队友是二游、三游、末游，分别升三、二、一级。",
                ),
                (
                    "过 A",
                    "打 A 的一方拿头游且队友不是末游即过关。三次未过回到 2。",
                ),
                (
                    "进贡",
                    "末游进贡；双下则两人都进贡。进贡方合计两张大王可抗贡。",
                ),
                (
                    "还贡",
                    "自动进贡最大牌，不含红桃级牌。收贡后选一张亮着的牌还贡。",
                ),
            ],
        };
        for (i, (k, t)) in lines.into_iter().enumerate() {
            let y = b.y + 184. + 93. * i as f32;
            self.d
                .boxy(area(b.x + 60., y - 32., 149., 64.), 16., 0xd3e6d1, 255);
            self.d.label(k, b.x + 134., y, 33., 0x125746);
            self.d.text(t, b.x + 238., y, 34., DARK, 0., b.w - 290., 0);
        }
        self.d.line(
            &[(b.x + 60., b.y + 710.), (b.x + b.w - 60., b.y + 710.)],
            2.,
            0xb9a572,
            130,
        );
        self.page(b, p, 2)
    }
    fn logs(&mut self, page: usize) {
        let b = area(260., 68., 1400., 944.);
        let g = self.a.game();
        let n = g.history.len() + g.tribute.len();
        self.panel(b, "出牌记录");
        let d = &mut self.d;
        d.fitted(
            &format!(
                "第 {} 局   ·   打 {}   ·   最新的在上面",
                g.round_no,
                rank(g.level)
            ),
            960.,
            b.y + 143.,
            30.,
            0x53775c,
            1016.,
        );
        if n == 0 {
            d.label("还没有出牌", 960., 526., 48., 0x456558)
        }
        for row in 0..6 {
            let idx = row + 6 * page;
            if idx >= n {
                break;
            }
            let i = n - idx - 1;
            let (person, action, cards) = if i < g.tribute.len() {
                let t = &g.tribute[i];
                (
                    t.from,
                    format!(
                        "{}{}",
                        if t.is_return { "还给" } else { "进贡给" },
                        name(t.to)
                    ),
                    vec![t.card],
                )
            } else {
                let (p, m) = &g.history[i - g.tribute.len()];
                (*p, describe(m, g.level), center_order(m, g.level))
            };
            let y = b.y + 231. + row as f32 * 96.;
            d.boxy(
                area(b.x + 47., y - 43., b.w - 94., 86.),
                16.,
                if person % 2 == 0 { 0xdae8d6 } else { 0xf2dfc0 },
                255,
            );
            d.fitted(&(i + 1).to_string(), b.x + 110., y, 30., 0x6b765d, 71.);
            d.label(
                name(person),
                b.x + 210.,
                y,
                37.,
                if person % 2 == 0 { 0x075749 } else { 0x883624 },
            );
            d.fitted(&action, b.x + 412., y, 34., DARK, 274.);
            for (j, &c) in cards.iter().enumerate() {
                let x = b.x + 590. + j as f32 * 74.;
                let ink = if c == 53 || suit_of(c) % 2 == 1 {
                    RED
                } else {
                    INK
                };
                d.boxy(area(x, y - 34., 65., 68.), 9., WHITE, 250);
                if c >= 52 {
                    d.fitted(rank(rank_of(c)), x + 32., y, 30., ink, 57.)
                } else {
                    d.suit(suit_of(c), x + 16., y, 21., ink);
                    d.fitted(rank(rank_of(c)), x + 43., y, 36., ink, 34.);
                }
            }
        }
        self.page(b, page, n.saturating_sub(1) / 6);
    }
    fn message(&mut self) {
        let a = self.a;
        let g = a.game();
        let t = g.last_result.as_ref().unwrap();
        let b = area(399., 124., 1122., 832.);
        let who = if t.win_team == 0 { "我方" } else { "对方" };
        let title = if t.match_over {
            format!("{}过关", who)
        } else {
            format!("{}获胜", who)
        };
        self.panel(b, &title);
        let d = &mut self.d;
        let line = if t.match_over {
            "成功过 A，本场结束".to_string()
        } else if t.a_reset {
            format!(
                "打 A 三次未过，{}回到 2",
                if g.level == t.levels_before[0] && t.levels_after[0] == 0 {
                    "我方"
                } else {
                    "对方"
                }
            )
        } else if t.levels_before[t.win_team as usize] == 12 {
            format!("{}继续打 A", who)
        } else {
            format!(
                "{}升 {} 级，下局打 {}",
                who,
                t.levels_after[t.win_team as usize] - t.levels_before[t.win_team as usize],
                rank(t.levels_after[t.win_team as usize])
            )
        };
        d.label(&line, 960., b.y + 164., 40., 0x975526);
        let double = t.order[0] % 2 == t.order[1] % 2;
        for (i, &p) in t.order.iter().enumerate() {
            let x = b.x + 171. + i as f32 * 260.;
            let y = b.y + 363.;
            d.boxy(
                area(x - 117., y - 135., 234., 270.),
                20.,
                if p % 2 == 0 { 0xd9ead6 } else { 0xf5e0c4 },
                255,
            );
            d.label(
                if double && i >= 2 { "双下" } else { place(i) },
                x,
                y - 91.,
                34.,
                DARK,
            );
            art::badge(d, p, x, y - 4., 56., false);
            d.label(name(p), x, y + 87., 37., DARK);
        }
        d.label(
            &format!(
                "我方  {}     ·     对方  {}     ·     用时  {}",
                rank(t.levels_after[0]),
                rank(t.levels_after[1]),
                clock(a.elapsed())
            ),
            960.,
            b.y + 574.,
            38.,
            DARK,
        );
        self.btn(
            Home,
            area(b.x + 94., b.y + 662., 328., 103.),
            "回主界面",
            39.,
            Cream,
        );
        self.btn(
            Continue,
            area(b.x + 469., b.y + 662., 558., 103.),
            if t.match_over {
                "再来一场"
            } else {
                "下一局"
            },
            48.,
            Jade,
        );
    }
    fn overlay(&mut self, m: Modal) {
        self.targets.clear();
        self.d.boxy(area(0., 0., 1920., 1080.), 0., 0x001413, 158);
        match m {
            Modal::Rules(p) => self.rules(p),
            Modal::History(p) => self.logs(p),
            Modal::Result => self.message(),
            Modal::Restart => {
                self.panel(area(466., 288., 988., 504.), "重新开局");
                self.d
                    .label("当前进度将被替换，要从 2 重新打吗？", 960., 502., 39., DARK);
                self.btn(Back, area(578., 596., 348., 106.), "取消", 42., Cream);
                self.btn(New, area(993., 596., 348., 106.), "重新开始", 42., Jade)
            }
            Modal::Menu => {
                self.panel(area(483., 118., 954., 844.), "暂停休息");
                let profile = &self.a.profile;
                self.d.label(
                    if profile.save_failed {
                        "存档失败，请检查磁盘空间"
                    } else {
                        "进度已保存"
                    },
                    960.,
                    277.,
                    33.,
                    if profile.save_failed { RED } else { 0x46705d },
                );
                self.btn(Back, area(573., 350., 774., 104.), "继续游戏", 48., Jade);
                self.btn(Rules, area(573., 492., 371., 90.), "玩法说明", 36., Cream);
                self.btn(
                    Speed,
                    area(976., 492., 371., 90.),
                    if profile.quick {
                        "电脑出牌：快速"
                    } else {
                        "电脑出牌：正常"
                    },
                    34.,
                    Cream,
                );
                self.btn(
                    Sound,
                    area(573., 613., 371., 90.),
                    if profile.sound {
                        "声音：开"
                    } else {
                        "声音：关"
                    },
                    36.,
                    Cream,
                );
                self.btn(
                    Window,
                    area(976., 613., 371., 90.),
                    if profile.windowed {
                        "切换全屏"
                    } else {
                        "窗口模式"
                    },
                    36.,
                    Cream,
                );
                self.btn(Home, area(573., 764., 371., 98.), "回主界面", 36., Cream);
                self.btn(Quit, area(976., 764., 371., 98.), "退出游戏", 36., Cream);
            }
        }
    }
}
fn animated(dst: Area, i: usize, n: usize, flight: Option<&Flight>, now: u64) -> Area {
    let Some(f) = flight else { return dst };
    let t = (now.saturating_sub(f.started + i as u64 * 6) as f32 / 286.).clamp(0., 1.);
    if t >= 1. {
        return dst;
    }
    let origin = if f.seat == 0 {
        f.origins
            .get(i)
            .copied()
            .unwrap_or(area(881., 794., 160., 231.))
    } else {
        let (x, y) = match f.seat {
            1 => (1640., 354.),
            2 => (957., 191.),
            _ => (282., 354.),
        };
        area(
            x - 32. + (i as f32 - (n as f32 - 1.) * 0.5) * 15.,
            y - 38.,
            64.,
            92.,
        )
    };
    let u = 1. - (1. - t).powi(3);
    let curve = 4. * t * (1. - t);
    let lerp = |p: f32, q: f32| p + (q - p) * u;
    let w = lerp(origin.w, dst.w) + curve * 8.;
    let h = lerp(origin.h, dst.h) + curve * 11.;
    area(
        lerp(origin.cx(), dst.cx()) - w * 0.5,
        lerp(origin.cy(), dst.cy()) - h * 0.5 - curve * if f.seat == 2 { 22. } else { 78. },
        w,
        h,
    )
}
