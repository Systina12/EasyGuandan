//! Resolution-independent, software-rendered graphics. Pixels are BGRA for a Win32 DIB.
use crate::client::Area;
use std::{cell::RefCell, collections::HashMap, sync::OnceLock};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Point, SpreadMode,
    Stroke,
};
pub use tiny_skia::{Path, PathBuilder as Pen, Pixmap, Rect, Transform};
use ttf_parser::{Face, OutlineBuilder};
pub const PAPER: u32 = 0xfff5dd;
pub const DARK: u32 = 0x123d37;
pub const GOLD: u32 = 0xffdb80;
pub const AQUA: u32 = 0x9ae4d2;
pub const RED: u32 = 0xc3232f;
pub const INK: u32 = 0x122333;
pub const WHITE: u32 = 0xffffff;
pub fn col(c: u32, a: u8) -> Color {
    Color::from_rgba8(c as u8, (c >> 8) as u8, (c >> 16) as u8, a)
}
pub fn paint(c: u32, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(col(c, a));
    p.anti_alias = true;
    p
}
pub fn rounded(a: Area, r: f32) -> Path {
    let r = r.min(a.w * 0.5).min(a.h * 0.5);
    let x = a.x;
    let y = a.y;
    let w = a.w;
    let h = a.h;
    let k = r * 0.447715;
    if r <= 0. {
        return Pen::from_rect(Rect::from_xywh(x, y, w, h).unwrap());
    }
    let mut p = Pen::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish().unwrap()
}
pub fn poly(v: &[(f32, f32)], closed: bool) -> Path {
    let mut p = Pen::new();
    p.move_to(v[0].0, v[0].1);
    for &(x, y) in &v[1..] {
        p.line_to(x, y)
    }
    if closed {
        p.close()
    }
    p.finish().unwrap()
}
pub fn ellipse(x: f32, y: f32, rx: f32, ry: f32) -> Path {
    Pen::from_oval(Rect::from_xywh(x - rx, y - ry, rx * 2., ry * 2.).unwrap()).unwrap()
}
struct Outline(Pen);
impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y)
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y)
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y)
    }
    fn close(&mut self) {
        self.0.close()
    }
}
type Glyph = (Option<Path>, f32);
fn fonts() -> &'static [Face<'static>; 2] {
    static DATA: OnceLock<[Face<'static>; 2]> = OnceLock::new();
    DATA.get_or_init(|| {
        [
            Face::parse(include_bytes!("../assets/body.otf"), 0).unwrap(),
            Face::parse(include_bytes!("../assets/brush.ttf"), 0).unwrap(),
        ]
    })
}
thread_local! {static GLYPHS:RefCell<HashMap<(usize,char),Glyph>>=RefCell::new(HashMap::new());}
fn glyph(f: usize, ch: char) -> Glyph {
    GLYPHS.with(|cache| {
        cache
            .borrow_mut()
            .entry((f, ch))
            .or_insert_with(|| {
                let mut face = &fonts()[f];
                if face.glyph_index(ch).is_none() {
                    face = &fonts()[0]
                }
                #[cfg(not(windows))]
                if face.glyph_index(ch).is_none() {
                    eprintln!("missing glyph {:?} {}", ch, ch as u32)
                }
                let id = face
                    .glyph_index(ch)
                    .or_else(|| face.glyph_index('?'))
                    .unwrap();
                let s = 1. / face.units_per_em() as f32;
                let mut out = Outline(Pen::new());
                face.outline_glyph(id, &mut out);
                let path = out
                    .0
                    .finish()
                    .and_then(|v| v.transform(Transform::from_scale(s, -s)));
                (path, face.glyph_hor_advance(id).unwrap_or(1000) as f32 * s)
            })
            .clone()
    })
}
pub struct D {
    pub pix: Pixmap,
    pub tr: Transform,
}
impl D {
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            pix: Pixmap::new(w, h).unwrap(),
            tr: Transform::from_scale(w as f32 / 1920., h as f32 / 1080.),
        }
    }
    pub fn fill(&mut self, p: &Path, c: u32, a: u8) {
        self.pix
            .fill_path(p, &paint(c, a), FillRule::Winding, self.tr, None)
    }
    pub fn grad(&mut self, p: &Path, y: f32, y2: f32, c: u32, b: u32, a: u8) {
        let mut brush = Paint::default();
        brush.shader = LinearGradient::new(
            Point::from_xy(0., y),
            Point::from_xy(0., y2),
            vec![
                GradientStop::new(0., col(c, a)),
                GradientStop::new(1., col(b, a)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap();
        self.pix
            .fill_path(p, &brush, FillRule::Winding, self.tr, None)
    }
    pub fn outline(&mut self, p: &Path, w: f32, c: u32, a: u8) {
        let pen = Stroke {
            width: w,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pix.stroke_path(p, &paint(c, a), &pen, self.tr, None)
    }
    pub fn line(&mut self, pts: &[(f32, f32)], w: f32, c: u32, a: u8) {
        self.outline(&poly(pts, false), w, c, a)
    }
    pub fn boxy(&mut self, b: Area, r: f32, c: u32, a: u8) {
        if r <= 0. {
            if let Some(rect) = Rect::from_xywh(b.x, b.y, b.w, b.h) {
                self.pix.fill_rect(rect, &paint(c, a), self.tr, None)
            }
        } else {
            self.fill(&rounded(b, r), c, a)
        }
    }
    pub fn edge(&mut self, b: Area, r: f32, w: f32, c: u32, a: u8) {
        self.outline(&rounded(b, r), w, c, a)
    }
    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: u32, a: u8) {
        self.fill(&ellipse(x, y, r, r), c, a)
    }
    pub fn label(&mut self, text: &str, x: f32, y: f32, size: f32, c: u32) {
        self.text(text, x, y, size, c, 0.5, 1800., 0)
    }
    pub fn left(&mut self, text: &str, x: f32, y: f32, size: f32, c: u32) {
        self.text(text, x, y, size, c, 0., 1800., 0)
    }
    pub fn fitted(&mut self, text: &str, x: f32, y: f32, size: f32, c: u32, cap: f32) {
        self.text(text, x, y, size, c, 0.5, cap, 0)
    }
    pub fn brush(&mut self, text: &str, x: f32, y: f32, size: f32, c: u32) {
        self.text(text, x, y, size, c, 0.5, 1800., 1)
    }
    pub fn text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        c: u32,
        align: f32,
        cap: f32,
        f: usize,
    ) {
        let glyphs: Vec<Glyph> = text.chars().map(|ch| glyph(f, ch)).collect();
        let em = glyphs.iter().map(|g| g.1).sum::<f32>();
        let sx = size.min(cap / em.max(0.1));
        let mut xx = x - align * sx * em;
        let base = y + size * (if f == 1 { 0.346 } else { 0.376 });
        let mut p = Pen::new();
        for (curve, advance) in glyphs {
            if let Some(path) =
                curve.and_then(|q| q.transform(Transform::from_row(sx, 0., 0., size, xx, base)))
            {
                p.push_path(&path);
            }
            xx += advance * sx;
        }
        if let Some(path) = p.finish() {
            self.fill(&path, c, 255)
        }
    }
    pub fn suit(&mut self, s: u8, x: f32, y: f32, w: f32, c: u32) {
        let mut p = Pen::new();
        if s == 3 {
            p.move_to(0., -0.61);
            p.line_to(0.48, 0.);
            p.line_to(0., 0.61);
            p.line_to(-0.48, 0.);
            p.close()
        } else if s == 1 {
            p.move_to(0., 0.51);
            p.cubic_to(-0.13, 0.32, -0.52, 0.08, -0.52, -0.23);
            p.cubic_to(-0.52, -0.54, -0.16, -0.61, 0., -0.31);
            p.cubic_to(0.16, -0.61, 0.52, -0.54, 0.52, -0.23);
            p.cubic_to(0.52, 0.08, 0.13, 0.32, 0., 0.51);
            p.close()
        } else {
            if s == 0 {
                p.move_to(0., -0.59);
                p.cubic_to(0.16, -0.35, 0.5, -0.16, 0.5, 0.09);
                p.cubic_to(0.5, 0.37, 0.19, 0.45, 0., 0.216);
                p.cubic_to(-0.19, 0.45, -0.5, 0.37, -0.5, 0.09);
                p.cubic_to(-0.5, -0.16, -0.16, -0.35, 0., -0.59);
                p.close()
            } else {
                p.push_circle(0., -0.285, 0.255);
                p.push_circle(0., -0.03, 0.152);
                p.push_circle(-0.244, 0.084, 0.255);
                p.push_circle(0.244, 0.084, 0.255);
            }
            p.move_to(-0.055, 0.12);
            p.line_to(0.055, 0.12);
            p.quad_to(0.064, 0.444, 0.211, 0.535);
            p.line_to(-0.211, 0.535);
            p.quad_to(-0.064, 0.444, -0.055, 0.12);
            p.close();
        }
        let t = self.tr.pre_concat(Transform::from_row(w, 0., 0., w, x, y));
        self.pix.fill_path(
            &p.finish().unwrap(),
            &paint(c, 255),
            FillRule::Winding,
            t,
            None,
        )
    }
    pub fn diamond(&mut self, x: f32, y: f32, r: f32, c: u32, a: u8) {
        self.fill(
            &poly(&[(x - r, y), (x, y - r), (x + r, y), (x, y + r)], true),
            c,
            a,
        );
    }
    pub fn rule(&mut self, x: f32, y: f32, half: f32, c: u32) {
        self.diamond(x, y, 6.5, c, 220);
        for sign in [-1., 1.] {
            self.line(&[(x + sign * 13., y), (x + sign * half, y)], 1.7, c, 190);
            self.diamond(x + sign * (half + 6.), y, 3.2, c, 200)
        }
    }
    pub fn shade(&mut self, r: Area, corner: f32) {
        for i in [8., 4., 1.] {
            let mut a = r.expand(i);
            a.y += i * 0.5 + 4.;
            self.boxy(a, corner + i, 0x001623, if i == 1. { 42 } else { 17 })
        }
    }
    pub fn ink_noise(&mut self, strength: i32) {
        let mut state = 12891u32;
        for px in self.pix.data_mut().chunks_exact_mut(4) {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let g = ((state >> 24) as i32 - 128) * strength / 128;
            for v in &mut px[0..3] {
                *v = (*v as i32 + g).clamp(0, 255) as u8
            }
        }
    }
}
