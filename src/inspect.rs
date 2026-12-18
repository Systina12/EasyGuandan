//! Opt-in headless verification of the same window-independent controller, pixels and AI.
//! Run the ignored test with XIANTING_FRAMES set to an empty output folder.
use crate::{art, client::*, draw::*, session::*, ui::View};
use std::{fs, path::PathBuf, time::Instant};
use Act::*;
fn path() -> PathBuf {
    std::env::var_os("XIANTING_FRAMES")
        .expect("set XIANTING_FRAMES")
        .into()
}
fn snap(v: &mut View, a: &mut App, file: &str) {
    let t = Instant::now();
    v.frame(a);
    eprintln!(
        "{} {}x{} {}us",
        file,
        v.draw.pix.width(),
        v.draw.pix.height(),
        t.elapsed().as_micros()
    );
    fs::write(path().join(format!("{file}.bgra")), v.draw.pix.data()).unwrap()
}
fn pt(a: &App, id: Act) -> (f32, f32) {
    let r = a
        .geometry
        .iter()
        .find(|(x, _)| *x == id)
        .unwrap_or_else(|| panic!("{:?} not on screen", id))
        .1;
    (
        if matches!(id, Card(_)) {
            r.x + 27.
        } else {
            r.cx()
        },
        r.cy(),
    )
}
fn click(v: &mut View, a: &mut App, id: Act) {
    if a.dirty {
        v.frame(a)
    }
    let (x, y) = pt(a, id);
    assert_eq!(a.hit(x, y), Some(id));
    a.pointer_move(x, y);
    a.pointer_down(x, y);
    a.pointer_up(x, y)
}
fn advance(a: &mut App, ms: u64, b: Option<&Brain>) {
    a.tick(
        ms,
        DayTime {
            date: 20261216,
            ms: 300000 + a.now + ms,
        },
        b,
    )
}
fn icon() {
    let mut d = D::new(256, 256);
    d.tr = Transform::identity();
    d.grad(
        &rounded(area(3., 3., 250., 250.), 57.),
        0.,
        256.,
        0x228a73,
        0x063f38,
        255,
    );
    d.edge(area(9., 9., 238., 238.), 51., 4., GOLD, 255);
    d.tr = d.tr.pre_rotate_at(-17., 128., 204.);
    art::card(
        &mut d,
        48,
        16,
        area(68., 51., 103., 150.),
        false,
        false,
        true,
    );
    d.tr = Transform::identity().pre_rotate_at(12., 128., 204.);
    art::card(
        &mut d,
        49,
        16,
        area(100., 43., 113., 164.),
        false,
        false,
        true,
    );
    fs::write(path().join("icon.bgra"), d.pix.data()).unwrap();
}
#[test]
#[ignore]
fn capture() {
    fs::create_dir_all(path()).unwrap();
    icon();
    let mut v = View::new(3840, 2160, false);
    let mut a = App::new(Profile::default());
    snap(&mut v, &mut a, "welcome");
    click(&mut v, &mut a, Rules);
    snap(&mut v, &mut a, "help");
    click(&mut v, &mut a, Next);
    snap(&mut v, &mut a, "help2");
    click(&mut v, &mut a, Next);
    snap(&mut v, &mut a, "help3");
    click(&mut v, &mut a, Back);
    click(&mut v, &mut a, Start);
    assert!(a.playing);
    assert_eq!(a.hand.len(), 27);
    a.new_deal(43);
    advance(&mut a, 1400, None);
    assert!(a.my_turn());
    eprintln!("hand {:?}", a.hand);
    snap(&mut v, &mut a, "first");
    let (x, y) = pt(&a, Card(1));
    let (x2, y2) = pt(&a, Card(7));
    a.pointer_down(x, y);
    a.pointer_move(x2, y2);
    a.pointer_up(x2, y2);
    assert_eq!(a.selected, 254);
    snap(&mut v, &mut a, "drag");
    click(&mut v, &mut a, Clear);
    let ids: Vec<_> = a
        .hand
        .iter()
        .enumerate()
        .filter(|(_, c)| **c == 17 || **c == 19)
        .map(|(i, _)| i)
        .collect();
    for id in ids {
        click(&mut v, &mut a, Card(id));
    }
    assert!(a.can_play());
    snap(&mut v, &mut a, "choose");
    click(&mut v, &mut a, Play);
    advance(&mut a, 115, None);
    snap(&mut v, &mut a, "moving");
    advance(&mut a, 790, None);
    snap(&mut v, &mut a, "table");
    click(&mut v, &mut a, Menu);
    snap(&mut v, &mut a, "pause");
    click(&mut v, &mut a, Home);
    snap(&mut v, &mut a, "resume");
    click(&mut v, &mut a, Restart);
    snap(&mut v, &mut a, "newgame");
    click(&mut v, &mut a, Back);
    click(&mut v, &mut a, Start);
    let t = Instant::now();
    for _ in 0..12 {
        v.frame(&mut a)
    }
    eprintln!("12 UHD frames: {:?}", t.elapsed());
    if std::env::var_os("XIANTING_PLAY").is_none() {
        return;
    }
    let ai = Brain::spawn();
    let mut views = 0;
    let mut ai_views = 0;
    let mut seen = 0;
    let mut count = 0;
    let start = Instant::now();
    while a.modal != Some(Modal::Result) {
        assert!(start.elapsed().as_secs() < 360);
        let before = a.game().history.len();
        advance(&mut a, 85, Some(&ai));
        if a.my_turn() && !a.busy() {
            if a.must_pass {
                click(&mut v, &mut a, Pass)
            } else if a.can_play() {
                if views < 2 && a.game().last_move.is_some() {
                    snap(&mut v, &mut a, &format!("turn{}", views));
                    views += 1;
                }
                click(&mut v, &mut a, Play)
            } else if a.notice.is_empty() {
                click(&mut v, &mut a, Hint)
            }
        }
        let after = a.game().history.len();
        if before != after {
            assert_eq!(after, before + 1);
            let f = a.flight.as_ref().unwrap();
            seen |= 1 << f.seat;
            if f.seat != 0 && ai_views < 3 && !f.mv.is_pass() {
                advance(&mut a, 140, Some(&ai));
                snap(&mut v, &mut a, &format!("flight{}", ai_views));
                ai_views += 1;
            }
            if after == 14 {
                click(&mut v, &mut a, History);
                snap(&mut v, &mut a, "log");
                click(&mut v, &mut a, Next);
                snap(&mut v, &mut a, "log2");
                click(&mut v, &mut a, Back);
            }
            count += 1;
        } else {
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }
    eprintln!(
        "real play: {} events in {:?}, seats {:#06b}",
        count,
        start.elapsed(),
        seen
    );
    assert_eq!(seen, 15);
    snap(&mut v, &mut a, "result");
    click(&mut v, &mut a, Continue);
    assert_eq!(a.game().round_no, 2);
    advance(&mut a, 840, Some(&ai));
    snap(&mut v, &mut a, "second");
}

fn table() -> (App, View) {
    let mut a = App::new(Profile::default());
    a.new_deal(43);
    advance(&mut a, 790, None);
    let mut v = View::new(960, 540, true);
    v.frame(&mut a);
    (a, v)
}
#[test]
fn controls_mouse_sweep_keyboard_and_pass() {
    let (mut a, mut v) = table();
    a.act(Pass);
    a.key(13);
    assert!(a.game().history.is_empty());
    let (x, y) = pt(&a, Card(8));
    let (xx, yy) = pt(&a, Card(10));
    a.pointer_down(xx, yy);
    a.pointer_move(x, y);
    a.pointer_up(x, y);
    assert_eq!(a.selected_cards(), vec![17, 19, 19]);
    assert!(a.can_play());
    click(&mut v, &mut a, Card(9));
    assert_eq!(a.selected_cards(), vec![17, 19]);
    assert!(a.can_play());
    a.escape();
    assert_eq!(a.selected, 0);
    a.key(36);
    a.key(32);
    assert!(a.has(0));
    a.key(39);
    a.key(32);
    assert!(a.has(1));
    assert!(a.can_play());
    a.key(13);
    assert_eq!(a.game().current, 1);
    assert!(a.busy());
    a.key(13);
    assert_eq!(a.game().history.len(), 1);
    let f = a.flight.as_ref().unwrap();
    assert_eq!(f.seat, 0);
    assert_eq!(f.origins.len(), 2);
    assert_eq!(a.hand.len(), 25);
    advance(&mut a, 355, None);
    assert!(!a.busy());
    click(&mut v, &mut a, Card(5));
    assert!(a.has(5));
    click(&mut v, &mut a, Clear);
    assert_eq!(a.selected, 0);
}
#[test]
fn pointer_slop_and_cancel() {
    let (mut a, mut v) = table();
    click(&mut v, &mut a, Card(4));
    click(&mut v, &mut a, Card(5));
    v.frame(&mut a);
    let r = a.card_rect(4);
    let (x, y) = (r.x - 1., r.cy());
    a.pointer_down(x, y);
    a.pointer_move(x + 82., y);
    a.cancel_pointer();
    assert_eq!(a.selected, 48);
    let (x, y) = (r.x + 66., r.y + 19.);
    assert_eq!(a.hit(x, y), Some(Card(5)));
    a.pointer_down(x, y);
    a.pointer_up(x - 2., y);
    assert_eq!(a.selected, 16);
    a.pointer_down(2., 2.);
    a.pointer_up(651., 611.);
    assert_eq!(a.selected, 16);
}
#[test]
fn invalid_hand_does_not_advance() {
    let (mut a, mut v) = table();
    click(&mut v, &mut a, Card(0));
    click(&mut v, &mut a, Card(2));
    assert!(!a.can_play());
    assert_eq!(a.invalid(), "选中的牌不成牌型");
    a.key(13);
    assert_eq!(a.selected, 5);
    assert_eq!(a.game().history.len(), 0);
    click(&mut v, &mut a, Clear);
    click(&mut v, &mut a, Card(22));
    click(&mut v, &mut a, Play);
    assert_eq!(a.game().history[0].1.cards, vec![45]);
    assert_eq!(a.selected, 0);
}
#[test]
fn two_interpretations_and_exact_visual_order() {
    use crate::{cards::*, moves::*};
    let (mut a, mut v) = table();
    let cards = vec![4, 8, 12, 16, 20];
    let g = &mut a.profile.game.as_mut().unwrap().g;
    g.hands[0] = hand_from_cards(&cards);
    a.hand = cards;
    a.dirty = true;
    for i in 0..5 {
        click(&mut v, &mut a, Card(i))
    }
    assert_eq!(a.choices.len(), 2);
    assert_eq!(a.choices[a.choice].kind, Kind::StraightFlush);
    click(&mut v, &mut a, Change);
    assert_eq!(a.choices[a.choice].kind, Kind::Straight);
    click(&mut v, &mut a, Play);
    assert_eq!(a.game().history[0].1.kind, Kind::Straight);
    let w = wild_type(7);
    let m = classify(&[w, 0, 5, 12, 48], 7)
        .into_iter()
        .find(|m| m.kind == Kind::Straight && m.key == 0)
        .unwrap();
    assert_eq!(center_order(&m, 7), vec![48, 0, 5, w, 12]);
    let m = classify(&[w, 5, 6, 37, 36], 7)
        .into_iter()
        .find(|m| m.kind == Kind::FullHouse && m.key == 9)
        .unwrap();
    assert_eq!(center_order(&m, 7), vec![36, 37, w, 5, 6]);
    for seed in 1..48 {
        let mut g = crate::game::Game::new(seed, crate::game::Rules::default());
        g.level = (seed % 13) as u8;
        for mv in g.legal_moves() {
            let mut played = center_order(&mv, g.level);
            played.sort_unstable();
            assert_eq!(played, mv.cards);
            assert!(!describe(&mv, g.level).is_empty());
        }
    }
}
#[test]
fn pause_resume_and_local_storage() {
    let file = std::env::temp_dir().join(format!(
        "牌局测试{}-{}.json",
        std::process::id(),
        crate::seed()
    ));
    let mut a = App::new(Profile::load(file.clone()));
    a.new_deal(43);
    advance(&mut a, 1250, None);
    a.choose_idx(0);
    a.key(13);
    a.act(Sound);
    a.act(Speed);
    a.act(Window);
    let history = a.game().history.clone();
    let hands = a.game().hands;
    a.deactivate();
    assert_eq!(a.modal, Some(Modal::Menu));
    advance(&mut a, 61000, None);
    assert_eq!((a.elapsed(), a.profile.today), (1250, 1250));
    a.act(Rules);
    a.act(Next);
    a.act(Next);
    a.act(Next);
    assert_eq!(a.modal, Some(Modal::Rules(2)));
    a.escape();
    assert_eq!(a.modal, Some(Modal::Menu));
    a.act(Home);
    assert!(!a.playing);
    a.act(Quit);
    assert!(a.exit);
    assert!(!a.profile.save_failed);
    let mut b = App::new(Profile::load(file.clone()));
    b.key(13);
    assert_eq!(b.game().history, history);
    assert_eq!(b.game().hands, hands);
    assert_eq!(b.elapsed(), 1250);
    assert_eq!(b.profile.today, 1250);
    assert!(b.profile.windowed && b.profile.quick && !b.profile.sound);
    b.act(Menu);
    b.act(Home);
    b.act(Restart);
    b.escape();
    assert_eq!(b.profile.game.as_ref().unwrap().g.history, history);
    b.act(Restart);
    b.act(New);
    assert_eq!(b.game().history.len(), 0);
    assert_eq!(b.profile.today, 1250);
    assert_eq!(b.elapsed(), 0);
    std::fs::remove_file(file).unwrap();
}
#[test]
fn screen_cache_and_target_bounds() {
    let (mut a, mut v) = table();
    for i in 0..27 {
        let (x, y) = pt(&a, Card(i));
        assert_eq!(a.hit(x, y), Some(Card(i)))
    }
    let original = v.draw.pix.data().to_vec();
    let same = |pix: &[u8], pos: u32| {
        if original.as_slice() == pix {
            return;
        }
        let mut min_x = 960;
        let mut min_y = 540;
        let mut max_x = 0;
        let mut max_y = 0;
        let mut count = 0;
        for (i, (a, b)) in original
            .chunks_exact(4)
            .zip(pix.chunks_exact(4))
            .enumerate()
        {
            if a != b {
                count += 1;
                min_x = min_x.min(i % 960);
                max_x = max_x.max(i % 960);
                min_y = min_y.min(i / 960);
                max_y = max_y.max(i / 960);
            }
        }
        panic!("line {pos} difference {count} px at ({min_x},{min_y})..({max_x},{max_y})")
    };
    v.frame(&mut a);
    same(v.draw.pix.data(), line!());
    click(&mut v, &mut a, Card(1));
    v.frame(&mut a);
    assert!(original.as_slice() != v.draw.pix.data());
    click(&mut v, &mut a, Clear);
    v.frame(&mut a);
    same(v.draw.pix.data(), line!());
    click(&mut v, &mut a, History);
    v.frame(&mut a);
    assert!(a.hit(150., 883.).is_none());
    assert!(a.hit(490., 920.).is_none());
    click(&mut v, &mut a, Back);
    v.frame(&mut a);
    same(v.draw.pix.data(), line!());
    click(&mut v, &mut a, Menu);
    click(&mut v, &mut a, Rules);
    for _ in 0..2 {
        click(&mut v, &mut a, Next)
    }
    assert_eq!(a.modal, Some(Modal::Rules(2)));
    click(&mut v, &mut a, Back);
    assert_eq!(a.modal, Some(Modal::Menu));
    click(&mut v, &mut a, Back);
    assert!(a.modal.is_none());
    v.frame(&mut a);
    same(v.draw.pix.data(), line!());
}
#[test]
fn weighted_seats_and_manual_hints() {
    let brain = Brain::spawn();
    let (mut a, mut v) = table();
    let start = Instant::now();
    click(&mut v, &mut a, Hint);
    while a.selected == 0 {
        advance(&mut a, 16, Some(&brain));
        assert!(start.elapsed().as_secs() < 30);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(a.can_play());
    assert_eq!(a.game().history.len(), 0);
    click(&mut v, &mut a, Play);
    let human = a.game().history[0].1.clone();
    while a.game().history.len() < 4 {
        advance(&mut a, 86, Some(&brain));
        assert!(start.elapsed().as_secs() < 60);
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    assert_eq!(a.game().history[0].1, human);
    let seats: Vec<_> = a.game().history.iter().map(|(p, _)| *p).collect();
    assert_eq!(seats, vec![0, 1, 2, 3]);
}

#[test]
fn return_is_exactly_one_eligible_card() {
    use crate::game::Phase;
    let mut a = App::new(Profile::default());
    let mut found = false;
    for seed in 1..50 {
        let mut s = Match::start(seed);
        s.g.prev_order = Some([0, 1, 2, 3]);
        s.g.banker = 0;
        s.g.team_level = [4, 0];
        s.g.start_round();
        if s.g.phase == Phase::Return && s.g.return_options().len() >= 2 {
            a.profile.game = Some(s);
            found = true;
            break;
        }
    }
    assert!(found);
    a.act(Start);
    assert!(a.my_turn());
    assert_eq!(a.hand.len(), 28);
    let mut v = View::new(1280, 720, true);
    v.frame(&mut a);
    let options = a.game().return_options();
    let valid: Vec<_> = a
        .hand
        .iter()
        .enumerate()
        .filter(|(_, c)| options.iter().any(|m| m.cards[0] == **c))
        .map(|(i, _)| i)
        .collect();
    for i in 0..28 {
        let r = a.card_rect(i);
        assert_eq!(
            a.hit(r.x + 29., r.cy()) == Some(Card(i)),
            valid.contains(&i)
        );
    }
    click(&mut v, &mut a, Card(valid[0]));
    click(&mut v, &mut a, Card(valid[1]));
    assert_eq!(a.selected.count_ones(), 1);
    assert!(a.has(valid[1]));
    click(&mut v, &mut a, Play);
    assert_eq!(a.game().phase, Phase::Play);
    assert_eq!(a.hand.len(), 27);
    assert_eq!(a.game().tribute.len(), 2);
    assert!(a.game().tribute[1].is_return)
}
#[test]
fn held_row_and_trick_geometry() {
    for n in 1..=28 {
        let mut previous = -1.;
        for i in 0..n {
            let r = held(n, i, false);
            assert!(r.x >= 28. && r.x + r.w <= 1892.);
            assert!(r.y + r.h <= 1055.);
            assert!(i == 0 || r.x - previous >= 62.);
            assert_eq!(r.y - held(n, i, true).y, 41.);
            previous = r.x;
        }
    }
    for n in 1..=10 {
        let start = table_card(n, 0);
        let end = table_card(n, n - 1);
        assert_eq!(start.x + end.x + end.w, 1920.);
        assert!(start.x > 416. && end.x + end.w < 1504.);
    }
}
