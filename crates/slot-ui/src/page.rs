//! What the music page shares with the rest of the drawing: button legends and laying one
//! picture over another. Ported from unslot.

use crate::bitmaps::ButtonLegend;

/// Lays `src`, `w` by `h`, over the picture at `x`, `y` with its alpha.
pub fn over(dst: &mut [u8], face_w: u32, src: &[u8], w: u32, h: u32, x: u32, y: u32) {
    for row in 0..h {
        for col in 0..w {
            let s = ((row * w + col) * 4) as usize;
            let a = u32::from(src[s + 3]);
            if a == 0 {
                continue;
            }
            let d = (((y + row) * face_w + x + col) * 4) as usize;
            for c in 0..3 {
                dst[d + c] =
                    ((u32::from(src[s + c]) * a + u32::from(dst[d + c]) * (255 - a)) / 255) as u8;
            }
            dst[d + 3] = (a + u32::from(dst[d + 3]) * (255 - a) / 255) as u8;
        }
    }
}

/// What a button does on a page: its legend, or two for a pair such as L1 and R1, and the word
/// for it, drawn as the quick menu's footer draws its own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Legend {
    pub buttons: Vec<ButtonLegend>,
    pub label: String,
}

impl Legend {
    pub fn new(button: ButtonLegend, label: &str) -> Legend {
        Legend {
            buttons: vec![button],
            label: label.into(),
        }
    }

    pub fn pair(first: ButtonLegend, second: ButtonLegend, label: &str) -> Legend {
        Legend {
            buttons: vec![first, second],
            label: label.into(),
        }
    }
}

/// An RGBA picture scaled down to `h` tall and as wide as keeps its shape, each pixel the
/// average of the ones it covers, weighted by their alpha so the edges do not darken.
pub fn shrink(src: &[u8], sw: u32, sh: u32, h: u32) -> (Vec<u8>, u32) {
    const TAPS: u32 = 4;
    let w = ((sw * h) as f32 / sh as f32).round().max(1.0) as u32;
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for ty in 0..TAPS {
                for tx in 0..TAPS {
                    let sx = ((x * TAPS + tx) * sw / (w * TAPS)).min(sw - 1);
                    let sy = ((y * TAPS + ty) * sh / (h * TAPS)).min(sh - 1);
                    let p = ((sy * sw + sx) * 4) as usize;
                    let a = u32::from(src[p + 3]);
                    for c in 0..3 {
                        sum[c] += u32::from(src[p + c]) * a;
                    }
                    sum[3] += a;
                }
            }
            let at = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                out[at + c] = sum[c].checked_div(sum[3]).unwrap_or(0) as u8;
            }
            out[at + 3] = (sum[3] / (TAPS * TAPS)) as u8;
        }
    }
    (out, w)
}
