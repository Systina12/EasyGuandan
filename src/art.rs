//! The lakeside welcome screen, table inlay and suit medallions. Original vector artwork.
use crate::cards::{self, rank_of, suit_of, Rng};
use crate::client::{area, Area};
use crate::draw::*;
use crate::session::rank;
fn rnd(rng: &mut Rng) -> f32 {
    (rng.next_u64() >> 40) as f32 / (1 << 24) as f32
}
fn mountain(d: &mut D, r: &mut Rng, points: &[(f32, f32)], base: f32, c: u32, b: u32, a: u8) {
    fn edge(p: &mut Vec<(f32, f32)>, r: &mut Rng, u: (f32, f32), v: (f32, f32)) {
        let w = v.0 - u.0;
        if w < 3. {
            p.push(v);
            return;
        }
        let m = (
            u.0 + w * (0.42 + 0.16 * rnd(r)),
            (u.1 + v.1) * 0.5 + (rnd(r) - 0.5) * (w * 0.18 + (v.1 - u.1).abs() * 0.21),
        );
        edge(p, r, u, m);
        edge(p, r, m, v)
    }
    let mut line = vec![points[0]];
    for p in points.windows(2) {
        edge(&mut line, r, p[0], p[1])
    }
    let mut s = line.clone();
    s.push((s.last().unwrap().0, base));
    s.push((points[0].0, base));
    let top = points.iter().map(|p| p.1).reduce(f32::min).unwrap();
    d.grad(&poly(&s, true), top, base, c, b, a);
    d.line(&line, 1.8, 0xffdaa1, (a as f32 * 0.63) as u8);
}
fn pine(d: &mut D, r: &mut Rng, x: f32, y: f32, s: f32, c: u32) {
    let tr = d.tr;
    d.tr = tr.pre_translate(x, y).pre_scale(s, s);
    let mut stem = Pen::new();
    stem.move_to(-4., 0.);
    stem.quad_to(4., -22., -3., -40.);
    stem.quad_to(-4., -56., 13., -68.);
    stem.quad_to(-1., -50., 3., -39.);
    stem.quad_to(10., -19., 4., 0.);
    stem.close();
    d.fill(&stem.finish().unwrap(), c, 255);
    for (dx, dy, w) in [
        (-22., -34., 23.),
        (25., -43., 25.),
        (-9., -55., 22.),
        (12., -68., 23.),
        (21., -28., 14.),
    ] {
        let mut p = Pen::new();
        p.move_to(0., dy + 13.);
        p.quad_to(dx * 0.9, dy + 7., dx, dy);
        d.outline(&p.finish().unwrap(), 2.8, c, 235);
        for _ in 0..18 {
            let tt = rnd(r) * 2. - 1.;
            let px = dx + tt * w * 0.85;
            let py = dy + rnd(r) * 3.5 + tt * tt * 3.;
            d.fill(
                &ellipse(px, py, 2.2 + rnd(r) * 6., 1.4 + rnd(r) * 5.),
                c,
                235,
            );
        }
        for _ in 0..6 {
            let tt = rnd(r) * 2. - 1.;
            d.fill(
                &ellipse(
                    dx + tt * w * 0.8,
                    dy - 3. + rnd(r) * 3. + tt * tt * 3.,
                    1. + rnd(r) * 4.,
                    1.5,
                ),
                0xe4bf77,
                135,
            );
        }
    }
    d.tr = tr;
}
fn tower(d: &mut D, x: f32, y: f32, s: f32) {
    let tr = d.tr;
    d.tr = tr.pre_translate(x, y).pre_scale(s, s);
    let ink = 0x103f3b;
    let trim = 0xe9ae60;
    d.boxy(area(-46., -10., 92., 11.), 1., ink, 255);
    for i in 0..5 {
        let w = 31. - i as f32 * 3.;
        let y = -37. * i as f32;
        let roof = y - 30.;
        d.boxy(area(-w, roof, 2. * w, 31.), 0., ink, 255);
        d.boxy(
            area(-w + 3., roof + 4., w * 2. - 6., 18.),
            0.,
            0xca7850,
            255,
        );
        for j in -2..=2 {
            let xx = j as f32 * w * 0.34;
            d.boxy(area(xx - 2.6, roof + 8., 5., 10.), 0., 0xffe290, 255);
            d.boxy(area(xx - 0.6, roof + 8., 1.2, 10.), 0., ink, 255);
        }
        d.boxy(area(-w - 7., y - 7., w * 2. + 14., 4.), 0., ink, 255);
        d.line(&[(-w - 7., y - 8.), (w + 7., y - 8.)], 1.5, trim, 255);
        let top = roof - if i == 4 { 28. } else { 15. };
        let outer = w + 18.;
        let mut p = Pen::new();
        p.move_to(-outer, roof - 13.);
        p.quad_to(-outer * 0.8, roof + 1., 0., top);
        p.quad_to(outer * 0.8, roof + 1., outer, roof - 13.);
        p.quad_to(w + 7., roof + 3., w, roof + 3.);
        p.line_to(-w, roof + 3.);
        p.quad_to(-w - 7., roof + 3., -outer, roof - 13.);
        p.close();
        let roof_path = p.finish().unwrap();
        d.fill(&roof_path, ink, 255);
        d.outline(&roof_path, 1.1, trim, 255);
        for sign in [-1., 1.] {
            d.line(
                &[(sign * w * 0.97, roof), (sign * w * 0.97, y - 8.)],
                2.5,
                ink,
                255,
            );
            d.line(
                &[(sign * outer, roof - 13.), (sign * outer, roof - 6.)],
                1.,
                trim,
                200,
            );
            d.circle(sign * outer, roof - 4., 1.8, trim, 255)
        }
    }
    d.line(&[(0., -202.), (0., -227.)], 2., ink, 255);
    for i in 0..4 {
        d.circle(0., -207. - i as f32 * 4., 3. - i as f32 * 0.46, ink, 255)
    }
    d.tr = tr;
}
fn swallow(d: &mut D, x: f32, y: f32, s: f32, tilt: f32) {
    let t = d.tr;
    d.tr = t.pre_translate(x, y).pre_rotate(tilt).pre_scale(s, s);
    let mut b = Pen::new();
    b.move_to(-32., -9.);
    b.quad_to(-17., -8., -2., 2.);
    b.quad_to(10., -11., 32., -12.);
    b.quad_to(16., -5., 4., 6.);
    b.line_to(7., 10.);
    b.line_to(0., 8.);
    b.line_to(-5., 12.);
    b.line_to(-5., 7.);
    b.quad_to(-15., -3., -32., -9.);
    b.close();
    d.fill(&b.finish().unwrap(), 0x233e3b, 240);
    d.tr = t;
}
fn lake(d: &mut D, r: &mut Rng) {
    let mut path = Pen::new();
    path.move_to(840., 673.);
    path.line_to(1925., 673.);
    path.line_to(1925., 1095.);
    path.line_to(320., 1095.);
    path.close();
    d.grad(
        &path.finish().unwrap(),
        675.,
        1100.,
        0xffe9bc,
        0x55a8a6,
        225,
    );
    // Soft, broken reflections of distant ridges.
    for i in 0..840 {
        let x = 760. + rnd(r) * 1270.;
        let y = 675. + rnd(r) * 435.;
        let rim = 685. + (x - 920.) * 0.4 + 40. * (x / 44.).sin();
        let color = if i % 3 == 0 { 0xfff6cf } else { 0x267b78 };
        let a = if y < rim { 60 } else { 24 };
        d.fill(
            &ellipse(x, y, 6. + rnd(r) * 68., 0.35 + 1.6 * rnd(r)),
            color,
            a,
        )
    }
    for _ in 0..138 {
        let y = rnd(r) * 306.;
        d.fill(
            &ellipse(
                1410. + (rnd(r) - 0.5) * (53. + y * 0.88),
                683. + y,
                rnd(r) * 57. + 1.,
                0.4 + rnd(r) * 2.,
            ),
            0xffe692,
            180,
        )
    }
}
fn boat(d: &mut D, x: f32, y: f32, s: f32) {
    let t = d.tr;
    d.tr = t.pre_translate(x, y).pre_scale(s, s);
    d.fill(&ellipse(0., 2., 103., 4.), 0x235d54, 120);
    for i in 1..=6 {
        d.fill(
            &ellipse(
                (i * 51 % 30) as f32 - 19.,
                i as f32 * 4.,
                51. - 5. * i as f32,
                1.3,
            ),
            0xa0583e,
            (140 - 19 * i) as u8,
        )
    }
    let mut b = Pen::new();
    b.move_to(-91., -20.);
    b.quad_to(-49., -5., 93., -16.);
    b.line_to(75., 0.);
    b.line_to(-62., 0.);
    b.quad_to(-80., -4., -91., -20.);
    b.close();
    d.fill(&b.finish().unwrap(), 0x512f25, 255);
    d.line(&[(-75., -11.), (-49., -8.), (81., -10.)], 2., 0xffd18c, 235);
    d.boxy(area(-42., -42., 90., 28.), 1., 0xab4d30, 255);
    for i in 0..4 {
        d.boxy(
            area(-38. + 22. * i as f32, -37., 17., 18.),
            1.,
            0xffcd72,
            235,
        )
    }
    d.fill(
        &poly(
            &[(-57., -41.), (-40., -52.), (42., -52.), (60., -41.)],
            true,
        ),
        0x273e36,
        255,
    );
    d.line(&[(-57., -41.), (60., -41.)], 2., 0x922e21, 255);
    d.line(&[(58., -26.), (109., 10.)], 2., 0x4d3c2c, 255);
    d.tr = t;
}
pub fn landscape(d: &mut D) {
    let mut rng = Rng::new(109);
    d.pix.fill(col(PAPER, 255));
    d.grad(
        &rounded(area(0., 0., 1920., 1080.), 0.),
        0.,
        1080.,
        0xfff3d4,
        0xf0dfbe,
        255,
    );
    for i in 1..=5 {
        d.circle(1410., 230., 84. + i as f32 * 16., 0xffb363, 13)
    }
    d.grad(
        &ellipse(1410., 230., 84., 84.),
        146.,
        319.,
        0xf1834e,
        0xffcc77,
        250,
    );
    for &(x, y, s, t) in &[
        (1040., 131., 0.76, -13.),
        (1126., 92., 0.52, -10.),
        (1165., 157., 0.84, 13.),
        (988., 173., 0.45, 6.),
    ] {
        swallow(d, x, y, s, t)
    }
    mountain(
        d,
        &mut rng,
        &[
            (255., 552.),
            (562., 386.),
            (738., 403.),
            (823., 332.),
            (886., 354.),
            (1077., 241.),
            (1180., 329.),
            (1250., 276.),
            (1388., 336.),
            (1452., 297.),
            (1595., 329.),
            (1810., 140.),
            (1965., 216.),
        ],
        686.,
        0x88adb0,
        0xffedd0,
        145,
    );
    mountain(
        d,
        &mut rng,
        &[
            (390., 665.),
            (767., 521.),
            (928., 411.),
            (956., 421.),
            (1071., 366.),
            (1198., 384.),
            (1330., 409.),
            (1623., 272.),
            (1806., 239.),
            (1950., 117.),
        ],
        685.,
        0x498a91,
        0xfcf2d9,
        212,
    );
    mountain(
        d,
        &mut rng,
        &[
            (692., 665.),
            (1008., 535.),
            (1188., 433.),
            (1321., 510.),
            (1486., 492.),
            (1653., 386.),
            (1777., 436.),
            (1945., 376.),
        ],
        696.,
        0x267377,
        0xdef2d2,
        208,
    );
    lake(d, &mut rng);
    mountain(
        d,
        &mut rng,
        &[
            (954., 679.),
            (1260., 603.),
            (1311., 605.),
            (1465., 552.),
            (1541., 519.),
            (1640., 504.),
            (1699., 517.),
            (1940., 408.),
        ],
        680.,
        0x075955,
        0x7ba88b,
        255,
    );
    for _ in 0..58 {
        let x = 1350. + rnd(&mut rng) * 620.;
        let y = 619. - (x - 1350.) * 0.23 + rnd(&mut rng) * 63.;
        let s = 0.22 + rnd(&mut rng) * 0.5;
        pine(d, &mut rng, x, y, s, 0x145f56)
    }
    tower(d, 1602., 539., 1.29);
    for &(x, y, s) in &[
        (1492., 586., 0.88),
        (1555., 564., 0.66),
        (1643., 567., 1.25),
        (1750., 544., 1.94),
        (1809., 510., 1.15),
        (1920., 552., 3.24),
        (1410., 644., 0.79),
    ] {
        pine(d, &mut rng, x, y, s, 0x08443f)
    }
    for _ in 0..24 {
        let x = 1511. + rnd(&mut rng) * 550.;
        let w = 50. + rnd(&mut rng) * 135.;
        let y = 672. + rnd(&mut rng) * 16.;
        d.fill(&ellipse(x, y, w, 3. + rnd(&mut rng) * 14.), 0x114c49, 140)
    }
    let mut b = Pen::new();
    b.move_to(894., 689.);
    b.cubic_to(1042., 665., 1069., 559., 1191., 559.);
    b.cubic_to(1313., 559., 1339., 655., 1500., 680.);
    b.line_to(1498., 687.);
    b.line_to(1291., 687.);
    b.cubic_to(1290., 558., 1093., 558., 1092., 687.);
    b.line_to(894., 689.);
    b.close();
    let arch = b.finish().unwrap();
    d.grad(&arch, 558., 686., 0x0a463e, 0x287569, 240);
    d.outline(&arch, 2., 0xf8df99, 250);
    let mut prev = (933., 665.);
    for i in 0..=30 {
        let x = 933. + i as f32 * 17.5;
        let y = 544. + 125. * (1. - (-((x - 1191.) / 147.).powi(2)).exp());
        d.line(&[(x, y - 6.), (x, y + 21.)], 3.7, 0x164b47, 255);
        d.circle(x, y - 7., 3.5, 0x214f43, 255);
        d.line(&[prev, (x, y)], 3.2, 0x15493f, 245);
        prev = (x, y)
    }
    boat(d, 1360., 782., 1.13);
    mountain(
        d,
        &mut rng,
        &[
            (744., 1120.),
            (1261., 1035.),
            (1486., 964.),
            (1569., 953.),
            (1727., 802.),
            (1857., 782.),
            (1952., 699.),
        ],
        1176.,
        0x126965,
        0x0b3436,
        255,
    );
    for &(x, y, s) in &[
        (1781., 872., 2.),
        (1904., 865., 3.73),
        (1720., 916., 1.41),
        (1617., 993., 1.35),
        (1535., 1013., 0.9),
        (1475., 1059., 1.),
        (1830., 905., 1.9),
    ] {
        pine(d, &mut rng, x, y, s, 0x0a3f3e)
    }
    // Leave an uncluttered, luminous panel on the same silk ground instead of boxing in the menu.
    let w = d.pix.width() as usize;
    let h = d.pix.height() as f32;
    for (n, px) in d.pix.data_mut().chunks_exact_mut(4).enumerate() {
        let x = (n % w) as f32 / w as f32;
        let y = (n / w) as f32 / h;
        let blend = (1. - (x - 0.29) * 3.85).clamp(0., 1.);
        let f = blend * blend * (3. - 2. * blend);
        for (v, c) in px
            .iter_mut()
            .zip([219. - y * 20., 244. - y * 14., 255. - y * 8.])
        {
            *v = (*v as f32 * (1. - f) + c * f) as u8
        }
    }
    mountain(
        d,
        &mut rng,
        &[
            (-10., 930.),
            (58., 937.),
            (173., 996.),
            (277., 1010.),
            (448., 1062.),
            (760., 1108.),
        ],
        1140.,
        0x5f9b8e,
        0xacc8ac,
        138,
    );
    mountain(
        d,
        &mut rng,
        &[(-10., 983.), (168., 1029.), (311., 1108.)],
        1140.,
        0x307567,
        0x659787,
        185,
    );
    pine(d, &mut rng, 26., 1037., 1.6, 0x164f46);
    pine(d, &mut rng, 76., 1066., 0.92, 0x1a6556);
    d.ink_noise(4);
}
pub fn table(d: &mut D) {
    let w = d.pix.width() as usize;
    let h = d.pix.height() as usize;
    for (n, px) in d.pix.data_mut().chunks_exact_mut(4).enumerate() {
        let x = (n % w) as f32 / w as f32;
        let y = (n / w) as f32 / h as f32;
        let t = (1. - 2.98 * (x - 0.5).powi(2) - 3.65 * (y - 0.44).powi(2)).max(0.);
        px.copy_from_slice(&[
            (56. + 40. * t) as u8,
            (59. + 53. * t) as u8,
            (4. + 9. * t) as u8,
            255,
        ])
    }
    let mut r = Rng::new(112);
    for flip in [false, true] {
        let tr = d.tr;
        if flip {
            d.tr = tr.pre_translate(1920., 0.).pre_scale(-1., 1.)
        }
        mountain(
            d,
            &mut r,
            &[
                (-10., 466.),
                (80., 549.),
                (122., 536.),
                (261., 595.),
                (313., 564.),
                (490., 639.),
                (710., 670.),
            ],
            801.,
            0x83c6a2,
            0x166156,
            44,
        );
        mountain(
            d,
            &mut r,
            &[
                (-20., 538.),
                (97., 627.),
                (176., 602.),
                (234., 662.),
                (487., 731.),
            ],
            810.,
            0x6fa986,
            0x034339,
            47,
        );
        for (x, y, s) in [(18., 696., 1.5), (77., 722., 0.7), (276., 749., 0.55)] {
            pine(d, &mut r, x, y, s, 0x10483f)
        }
        d.tr = tr;
    }
    d.outline(&ellipse(960., 540., 1255., 475.), 1.7, 0xd0cc85, 42);
    d.outline(&ellipse(960., 540., 1230., 462.), 1.5, 0xd0cc85, 28);
    d.boxy(area(0., 0., 1920., 101.), 0., 0x042f30, 245);
    d.boxy(area(0., 100., 1920., 2.5), 0., 0xffda8b, 142);
    d.ink_noise(3);
}
pub fn badge(d: &mut D, p: u8, x: f32, y: f32, r: f32, active: bool) {
    let script = ["竹", "兰", "荷", "梅"][p as usize];
    let face = [0xf3d88f, 0xf9c8a7, 0xc6eed7, 0xf4bdb3][p as usize];
    let fg = [0x1b543f, 0x87391d, 0x135248, 0x962e2d][p as usize];
    if active {
        d.circle(x, y, r + 12., GOLD, 32);
        d.circle(x, y, r + 6., GOLD, 255)
    }
    d.circle(x, y, r + 2., 0x092e29, 238);
    d.circle(x, y, r, face, 255);
    d.outline(&ellipse(x, y, r - 5., r - 5.), 1.4, fg, 157);
    d.brush(script, x, y + 0.1 * r, r * 1.38, fg)
}
pub fn card(d: &mut D, c: u8, lv: u8, a: Area, selected: bool, hover: bool, compact: bool) {
    card_detail(d, c, lv, a, selected, hover, compact, true)
}
pub fn card_detail(
    d: &mut D,
    c: u8,
    lv: u8,
    a: Area,
    selected: bool,
    hover: bool,
    compact: bool,
    full: bool,
) {
    let tr = d.tr;
    d.tr = tr.pre_translate(a.x, a.y).pre_scale(a.w / 160., a.h / 231.);
    let suit = suit_of(c);
    let wild = c == cards::wild_type(lv);
    let level = lv == rank_of(c);
    let ink = if suit == 1 || suit == 3 || c == 53 {
        RED
    } else {
        INK
    };
    let r = area(0., 0., 160., 231.);
    d.boxy(area(-4., 3., 168., 235.), 15., 0x00131b, 45);
    d.boxy(area(-2., 3., 164., 231.), 14., 0x001016, 64);
    let (top, bot) = if selected {
        (0xfff6bb, 0xffda66)
    } else if hover {
        (0xffffff, 0xc8f9e7)
    } else if wild {
        (0xfff6ed, 0xffdfd5)
    } else {
        (0xffffff, 0xfaf8f2)
    };
    d.grad(&rounded(r, 13.), 0., 231., top, bot, 255);
    let border = if selected {
        0xf1a016
    } else if hover {
        0x67edbd
    } else {
        0xb5b2a6
    };
    d.edge(
        r.expand(-1.25),
        12.,
        if selected || hover { 4. } else { 1.65 },
        border,
        255,
    );
    let x = if compact { 32. } else { 33. };
    if c >= 52 {
        d.fitted(if c == 52 { "小" } else { "大" }, x, 44., 49., ink, 52.);
        d.fitted("王", x, 103., 50., ink, 52.);
        if full {
            let crown = [
                (64., 88.),
                (87., 103.),
                (104., 76.),
                (118., 103.),
                (145., 88.),
                (135., 137.),
                (76., 137.),
            ];
            d.fill(&poly(&crown, true), ink, 255);
            d.line(&[(80., 145.), (132., 145.)], 5., ink, 255);
            for (cx, cy) in [(64., 86.), (104., 74.), (145., 86.)] {
                d.circle(cx, cy, 5., ink, 255)
            }
        }
    } else {
        d.fitted(
            rank(rank_of(c)),
            x,
            44.,
            if compact { 74. } else { 77. },
            ink,
            56.,
        );
        d.suit(suit, x, 111., 43., ink);
        if full {
            d.suit(suit, 104., 143., 60., ink);
        }
    }
    if selected {
        d.circle(x, 187., 20., 0x165446, 255);
        d.line(
            &[(x - 10., 186.), (x - 3., 194.), (x + 11., 179.)],
            5.,
            WHITE,
            255,
        );
        if level {
            d.boxy(
                area(6., 138., 54., 28.),
                7.,
                if wild { RED } else { 0x14655b },
                255,
            );
            d.label(if wild { "配" } else { "级" }, x, 151., 24., WHITE)
        }
    } else if level {
        d.boxy(
            area(9., 160., 48., 47.),
            10.,
            if wild { RED } else { 0x14655b },
            255,
        );
        d.label(if wild { "配" } else { "级" }, x, 182., 34., WHITE)
    } else if c < 52 && full {
        d.suit(suit, 132., 198., 22., ink)
    }
    d.tr = tr;
}
