//! The music player's screen, ported from unslot's built-in apps: a desk of dark cloth with a
//! record out of its sleeve and the songs beside it. Drawn whole each time what it shows changes.

mod music;
mod skin;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use crate::page::{over, Legend};
use crate::plate::UndoFace;
use crate::text;

type Rect = (u32, u32, u32, u32);

/// The apps' icons, from the symbols font.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Glyph {
    Folder,
    FolderOpen,
    File,
    Picture,
    Video,
    Audio,
    Text,
    Pdf,
    Book,
    Script,
    Archive,
    Game,
    Play,
    Pause,
    Next,
    Previous,
    Card,
    Copy,
    Cut,
    Paste,
    Delete,
    Rename,
    NewFolder,
    Album,
    Check,
    Chevron,
    PlayCircle,
    Film,
    Pictures,
    Music,
    Shelf,
    UpFolder,
    Alert,
    Close,
}

impl Glyph {
    pub(crate) fn char(self) -> char {
        match self {
            Glyph::Folder => '\u{f024b}',
            Glyph::FolderOpen => '\u{f0770}',
            Glyph::File => '\u{f0214}',
            Glyph::Picture => '\u{f02e9}',
            Glyph::Video => '\u{f022b}',
            Glyph::Audio => '\u{f0223}',
            Glyph::Text => '\u{f0219}',
            Glyph::Pdf => '\u{f0226}',
            Glyph::Book => '\u{f05da}',
            Glyph::Script => '\u{f018d}',
            Glyph::Archive => '\u{f05c4}',
            Glyph::Game => '\u{f0297}',
            Glyph::Play => '\u{f040a}',
            Glyph::Pause => '\u{f03e4}',
            Glyph::Next => '\u{f04ad}',
            Glyph::Previous => '\u{f04ae}',
            Glyph::Card => '\u{f0479}',
            Glyph::Copy => '\u{f018f}',
            Glyph::Cut => '\u{f0190}',
            Glyph::Paste => '\u{f0192}',
            Glyph::Delete => '\u{f01b4}',
            Glyph::Rename => '\u{f03eb}',
            Glyph::NewFolder => '\u{f0257}',
            Glyph::Album => '\u{f0025}',
            Glyph::Check => '\u{f012c}',
            Glyph::Chevron => '\u{f0142}',
            Glyph::PlayCircle => '\u{f040c}',
            Glyph::Film => '\u{f0230}',
            Glyph::Pictures => '\u{f02f9}',
            Glyph::Music => '\u{f075a}',
            Glyph::Shelf => '\u{f125f}',
            Glyph::UpFolder => '\u{f19f0}',
            Glyph::Alert => '\u{f05d6}',
            Glyph::Close => '\u{f0156}',
        }
    }
}

/// A track's cover: from the file itself, or a picture beside it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cover {
    Bytes(Arc<Vec<u8>>),
    File(PathBuf),
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct MusicPage {
    pub title: String,
    pub artist: String,
    pub cover: Option<Cover>,
    pub secs: u32,
    pub total: Option<u32>,
    /// Whether a track is in, and whether it is going.
    pub loaded: bool,
    pub paused: bool,
    /// The heading over the tracks: "Up next", "All songs".
    pub heading: String,
    pub tracks: Vec<MusicTrack>,
    /// The one playing among them.
    pub now: Option<usize>,
    pub cursor: usize,
    /// What went wrong, or where to put music for a player with none.
    pub status: String,
    /// What the header says of the list, in place of a count of its songs.
    pub meta: String,
    pub legends: Vec<Legend>,
}

/// A song in the music's list.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct MusicTrack {
    pub name: String,
    /// The folder it is in, as its album; empty for one loose in the music's folder.
    pub album: String,
}

impl MusicPage {
    /// The page filling a screen `w` by `h`.
    pub fn screen(&self, w: u32, h: u32) -> UndoFace {
        let mut s = Sheet::new(w, h);
        s.tight = true;
        self.draw(&mut s);
        s.face()
    }
}

/// The first of `count` things in view, `shown` at a time, keeping `cursor` in view and as near
/// the middle as the ends allow; in steps of `step`, for a grid's rows.
fn first_shown(count: usize, cursor: usize, shown: usize, step: usize) -> usize {
    let (rows, at, shown_rows) = (count.div_ceil(step), cursor / step, shown / step);
    if rows <= shown_rows {
        return 0;
    }
    at.saturating_sub(shown_rows.saturating_sub(1) / 2)
        .min(rows - shown_rows)
        * step
}

/// The icons the page draws, from unslot's cut of the symbols font: slot's own cut has other
/// icons and none of these.
fn app_symbols_font() -> Option<&'static fontdue::Font> {
    static FONT: OnceLock<Option<fontdue::Font>> = OnceLock::new();
    FONT.get_or_init(|| {
        fontdue::Font::from_bytes(
            include_bytes!("../assets/AppSymbols.ttf").as_slice(),
            fontdue::FontSettings::default(),
        )
        .ok()
    })
    .as_ref()
}

fn clock(secs: u32) -> String {
    match secs >= 3600 {
        true => format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
        false => format!("{}:{:02}", secs / 60, secs % 60),
    }
}

/// A track's cover, square, kept for the track playing.
fn cover(c: &Cover, side: u32) -> Option<Arc<Vec<u8>>> {
    type CachedCover = Option<(Cover, Option<Arc<Vec<u8>>>)>;
    static LAST: OnceLock<Mutex<CachedCover>> = OnceLock::new();
    let last = LAST.get_or_init(Mutex::default);
    let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((was, px)) = last.as_ref() {
        if was == c {
            return px.clone();
        }
    }
    let decoded = match c {
        Cover::Bytes(bytes) => crate::art::decode_bytes(bytes),
        Cover::File(path) => crate::art::decode_near(path, side, side),
    };
    let px = decoded
        .and_then(|(src, sw, sh)| crate::art::cover_rgba(&src, sw, sh, side, side))
        .map(Arc::new);
    *last = Some((c.clone(), px.clone()));
    px
}

#[derive(Copy, Clone)]
enum Align {
    Left,
    Centre,
    Right,
}

/// A picture being drawn, with what the apps draw on it.
struct Sheet {
    px: Vec<u8>,
    w: u32,
    h: u32,
    /// Words set as written, their letters not spaced out as the menus space theirs.
    tight: bool,
}

impl Sheet {
    fn new(w: u32, h: u32) -> Sheet {
        Sheet {
            px: vec![0u8; (w * h * 4) as usize],
            w,
            h,
            tight: false,
        }
    }

    /// How `s` is set at `px` on this sheet.
    fn layout(&self, font: &fontdue::Font, s: &str, px: f32) -> text::Layout {
        let mut layout = text::fit_as_written(font, s, f32::MAX, px, px);
        if self.tight {
            layout.tracking = 0.0;
        }
        layout
    }

    fn face(self) -> UndoFace {
        UndoFace {
            rgba: self.px,
            w: self.w,
            h: self.h,
        }
    }

    /// Lays `c` over the pixel at `x`, `y`, `cover` of it.
    fn blend(&mut self, x: u32, y: u32, c: [u8; 4], cover: f32) {
        if x >= self.w || y >= self.h {
            return;
        }
        let a = c[3] as f32 / 255.0 * cover.clamp(0.0, 1.0);
        if a <= 0.0 {
            return;
        }
        let at = ((y * self.w + x) * 4) as usize;
        let d = &mut self.px[at..at + 4];
        if a >= 1.0 {
            d.copy_from_slice(&[c[0], c[1], c[2], 0xff]);
            return;
        }
        let da = d[3] as f32 / 255.0;
        let out = a + da * (1.0 - a);
        for i in 0..3 {
            let mixed = (c[i] as f32 * a + d[i] as f32 * da * (1.0 - a)) / out;
            d[i] = mixed.round().clamp(0.0, 255.0) as u8;
        }
        d[3] = (out * 255.0).round() as u8;
    }

    fn fill(&mut self, (x, y, w, h): (u32, u32, u32, u32), c: [u8; 4]) {
        for py in y..(y + h).min(self.h) {
            for px in x..(x + w).min(self.w) {
                self.blend(px, py, c, 1.0);
            }
        }
    }

    /// How much of the pixel at `px`, `py` in a `w` by `h` box with corners `r` round is inside.
    fn inside(px: u32, py: u32, w: u32, h: u32, r: u32) -> f32 {
        let r = r.min(w / 2).min(h / 2) as f32;
        if r <= 0.0 {
            return 1.0;
        }
        let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
        let dx = fx - fx.clamp(r, w as f32 - r);
        let dy = fy - fy.clamp(r, h as f32 - r);
        (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0)
    }

    fn round(&mut self, (x, y, w, h): (u32, u32, u32, u32), r: u32, c: [u8; 4]) {
        for py in 0..h {
            for px in 0..w {
                let cover = Self::inside(px, py, w, h, r);
                self.blend(x + px, y + py, c, cover);
            }
        }
    }

    fn image(&mut self, src: &[u8], w: u32, h: u32, x: u32, y: u32) {
        over(&mut self.px, self.w, src, w, h, x, y);
    }

    fn glyph(&mut self, glyph: Glyph, cx: u32, cy: u32, px: f32, ink: [u8; 4]) {
        let Some(font) = app_symbols_font() else {
            return;
        };
        let (m, cov) = font.rasterize(glyph.char(), px);
        let x0 = cx as i32 - m.width as i32 / 2;
        let y0 = cy as i32 - m.height as i32 / 2;
        for gy in 0..m.height {
            for gx in 0..m.width {
                let a = cov[gy * m.width + gx];
                let (x, y) = (x0 + gx as i32, y0 + gy as i32);
                if a > 0 && x >= 0 && y >= 0 {
                    self.blend(x as u32, y as u32, ink, a as f32 / 255.0);
                }
            }
        }
    }

    fn text_width(&self, s: &str, px: f32) -> f32 {
        let Some(font) = text::label_font() else {
            return 0.0;
        };
        let layout = self.layout(font, s, px);
        text::line_width(font, s, layout.px, layout.tracking)
    }

    /// `s` as written in the box, on one line, cut short with dots where it is too long.
    fn text(
        &mut self,
        (x, y, w, h): (u32, u32, u32, u32),
        s: &str,
        ink: [u8; 4],
        px: f32,
        align: Align,
    ) {
        let Some(font) = text::label_font() else {
            return;
        };
        if s.is_empty() || w == 0 {
            return;
        }
        let room = w as f32 - 2.0;
        let mut line = s.to_string();
        if self.text_width(&line, px) > room {
            let mut chars: Vec<char> = s.chars().collect();
            while !chars.is_empty() {
                chars.pop();
                let cut: String = chars.iter().collect::<String>().trim_end().to_string() + "...";
                if self.text_width(&cut, px) <= room {
                    line = cut;
                    break;
                }
            }
        }
        let layout = self.layout(font, &line, px);
        let set =
            (text::line_width(font, &line, layout.px, layout.tracking).ceil() as u32 + 2).min(w);
        let bx = match align {
            Align::Left => x,
            Align::Centre => x + (w - set) / 2,
            Align::Right => x + w - set,
        };
        let cov = text::coverage(set, h, &layout);
        for (i, a) in cov.into_iter().enumerate() {
            if a > 0 {
                let (px_, py) = (bx + i as u32 % set, y + i as u32 / set);
                self.blend(px_, py, ink, a as f32 / 255.0);
            }
        }
    }

    /// Paints `rect`, each pixel `colour` by where it is in it, as much as `shape`, a distance
    /// outside the shape at a point, says is inside.
    fn shape(
        &mut self,
        (x, y, w, h): Rect,
        shape: impl Fn(f32, f32) -> f32,
        colour: impl Fn(u32, u32) -> [u8; 4],
    ) {
        for py in y..(y + h).min(self.h) {
            for px in x..(x + w).min(self.w) {
                let cover = (0.5 - shape(px as f32 + 0.5, py as f32 + 0.5)).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.blend(px, py, colour(px - x, py - y), cover);
                }
            }
        }
    }

    /// A box with round corners shading from `top` to `bottom`.
    fn gradient(&mut self, rect: Rect, r: u32, top: [u8; 4], bottom: [u8; 4]) {
        let last = rect.3.max(2) - 1;
        self.shape(rect, edge_of(rect, r), |_, y| {
            mix(top, bottom, y as f32 / last as f32)
        });
    }

    /// A line `width` wide just inside the edge of a box with round corners.
    fn stroke(&mut self, rect: Rect, r: u32, width: f32, c: [u8; 4]) {
        let edge = edge_of(rect, r);
        self.shape(
            rect,
            |x, y| {
                let d = edge(x, y);
                d.max(-d - width)
            },
            |_, _| c,
        );
    }

    /// A soft shadow `blur` wide around a box with round corners.
    fn shadow(&mut self, (x, y, w, h): Rect, r: u32, blur: u32, c: [u8; 4]) {
        let edge = edge_of((x, y, w, h), r);
        let b = blur.max(1) as f32;
        let (x0, y0) = (x.saturating_sub(blur), y.saturating_sub(blur));
        for py in y0..(y + h + blur).min(self.h) {
            for px in x0..(x + w + blur).min(self.w) {
                let d = edge(px as f32 + 0.5, py as f32 + 0.5);
                let a = (1.0 - d / b).clamp(0.0, 1.0);
                if a > 0.0 {
                    self.blend(px, py, c, a * a);
                }
            }
        }
    }

    /// `s` with `shade` a pixel above or below it, `dy`, as if pressed into the surface or
    /// standing up from it.
    #[allow(clippy::too_many_arguments)]
    fn etched(
        &mut self,
        (x, y, w, h): Rect,
        s: &str,
        ink: [u8; 4],
        px: f32,
        align: Align,
        shade: [u8; 4],
        dy: i32,
    ) {
        let sy = (y as i32 + dy).max(0) as u32;
        self.text((x, sy, w, h), s, shade, px, align);
        self.text((x, y, w, h), s, ink, px, align);
    }

    /// As [`Sheet::glyph`], with `shade` a pixel above or below it.
    #[allow(clippy::too_many_arguments)]
    fn etched_glyph(
        &mut self,
        glyph: Glyph,
        cx: u32,
        cy: u32,
        px: f32,
        ink: [u8; 4],
        shade: [u8; 4],
        dy: i32,
    ) {
        self.glyph(glyph, cx, (cy as i32 + dy).max(0) as u32, px, shade);
        self.glyph(glyph, cx, cy, px, ink);
    }

    /// The part `rect` of a sheet the same size as this one, laid over it.
    fn copy_from(&mut self, src: &[u8], (x, y, w, h): Rect) {
        for py in y..(y + h).min(self.h) {
            let from = ((py * self.w + x) * 4) as usize;
            let to = ((py * self.w + (x + w).min(self.w)) * 4) as usize;
            self.px[from..to].copy_from_slice(&src[from..to]);
        }
    }
}

/// How far the point `px`, `py` is outside a box with corners `r` round: less than nothing
/// inside it.
fn edge(px: f32, py: f32, (x, y, w, h): (f32, f32, f32, f32), r: f32) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let qx = (px - x - w / 2.0).abs() - (w / 2.0 - r);
    let qy = (py - y - h / 2.0).abs() - (h / 2.0 - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn edge_of((x, y, w, h): Rect, r: u32) -> impl Fn(f32, f32) -> f32 {
    let b = (x as f32, y as f32, w as f32, h as f32);
    move |px, py| edge(px, py, b, r as f32)
}

/// `a` turning to `b` as `t` goes from nothing to one.
fn mix(a: [u8; 4], b: [u8; 4], t: f32) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

/// A colour from its hex, solid.
const fn rgb(hex: u32) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0xff]
}

/// A colour from its hex, `a` solid.
const fn rgba(hex: u32, a: u8) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, a]
}
