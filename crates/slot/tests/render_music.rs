#![cfg(target_os = "macos")]

mod common;

use std::collections::VecDeque;

use common::{clocked, tmp_root_with_carts};
use slot::app::Phase;
use slot::frontend::Frontend;
use slot_gfx::{Compositor, HeadlessSurface, OUT_H, OUT_W};
use slot_input::{Btn, InputSource, Millis, RawEvent};
use slot_power::SimPlatform;
use slot_ui::QuickRow;

struct Script(VecDeque<Vec<RawEvent>>);

impl InputSource for Script {
    fn poll(&mut self, _now: Millis) -> Vec<RawEvent> {
        self.0.pop_front().unwrap_or_default()
    }
}

fn tap(f: &mut Frontend, input: &mut Script, btn: Btn) {
    input.0.push_back(vec![RawEvent::Down(btn)]);
    f.advance(input);
    input.0.push_back(vec![RawEvent::Up(btn)]);
    f.advance(input);
}

fn composed(f: &mut Frontend, c: &mut Compositor, name: &str) -> Vec<u8> {
    f.compose(c);
    let px = c.read_frame();
    if let Ok(dir) = std::env::var("SCRATCH_PNG_DIR") {
        let path = format!("{dir}/music-{name}.png");
        let file = std::fs::File::create(&path).expect("create png");
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), OUT_W, OUT_H);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .expect("png header")
            .write_image_data(&px)
            .expect("png data");
        println!("wrote {path}");
    }
    px
}

#[test]
fn the_music_page_renders_from_the_main_menu() {
    let Ok(surface) = HeadlessSurface::new() else {
        return;
    };
    let Ok(mut c) = Compositor::new(&surface) else {
        return;
    };
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    clocked(d.path());
    let album = d.path().join("Music/An Album");
    std::fs::create_dir_all(&album).unwrap();
    for name in ["01 First.mp3", "02 Second.mp3", "03 Third.flac"] {
        std::fs::write(album.join(name), b"").unwrap();
    }
    let mut f = Frontend::boot(Box::new(SimPlatform::at(d.path().to_path_buf())));
    f.upload_faces(&mut c);
    let mut input = Script(VecDeque::new());
    tap(&mut f, &mut input, Btn::Menu);
    let hidden = f.app().hidden_rows();
    for _ in 0..QuickRow::Music.position(&hidden) {
        tap(&mut f, &mut input, Btn::Down);
    }
    assert_eq!(f.app().quick_menu(), Some(QuickRow::Music));
    composed(&mut f, &mut c, "menu");
    tap(&mut f, &mut input, Btn::A);
    assert!(matches!(f.app().phase(), Phase::Music));
    composed(&mut f, &mut c, "albums");
    tap(&mut f, &mut input, Btn::Select);
    tap(&mut f, &mut input, Btn::Down);
    tap(&mut f, &mut input, Btn::A);
    tap(&mut f, &mut input, Btn::Down);
    let px = composed(&mut f, &mut c, "page");
    let lit = px.chunks_exact(4).filter(|p| p[0] > 0xc0).count();
    assert!(lit > 2000, "the page drew {lit} bright pixels");
}
