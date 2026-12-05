mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot::audio::{ring_capacity, Ring};
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, SlotState};
use slot_ui::QuickRow;
use tempfile::TempDir;

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn open_at(a: &mut App, row: QuickRow) {
    a.apply(Action::QuickMenu);
    let mut path = vec![row];
    while let Some(parent) = path.last().and_then(|r| r.parent()) {
        path.push(parent);
    }
    for (depth, step) in path.iter().rev().enumerate() {
        if depth > 0 {
            press(a, Btn::A);
        }
        for _ in 0..step.position(&a.hidden_rows()) {
            press(a, Btn::Down);
        }
    }
    assert_eq!(a.quick_menu(), Some(row), "the bar never reached {row:?}");
}

fn write_tone(path: &Path, secs: u32) {
    const RATE: u32 = 44_100;
    let frames = RATE * secs;
    let data_len = frames * 4;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for n in 0..frames {
        let s = (f64::from(n) * 440.0 * std::f64::consts::TAU / f64::from(RATE)).sin();
        let v = (s * 12_000.0) as i16;
        wav.extend_from_slice(&v.to_le_bytes());
        wav.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, wav).unwrap();
}

fn on_shelf(tracks: &[&str]) -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    for t in tracks {
        write_tone(&d.path().join("Music").join(t), 2);
    }
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .expect("write slot.state");
    let (a, _) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    (d, a)
}

/// One player at a time: the output's music tap is shared by the whole process.
fn one_player() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn heard(ring: &Ring, within: Duration) -> bool {
    let until = Instant::now() + within;
    let mut out = vec![0i16; 1024];
    while Instant::now() < until {
        ring.fill(&mut out);
        if out.iter().any(|&s| s != 0) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn music_sits_on_the_main_menu_and_b_comes_back_to_its_row() {
    let (_d, mut a) = on_shelf(&["Album/01 First.wav"]);
    assert!(QuickRow::MAIN.contains(&QuickRow::Music));
    assert_eq!(QuickRow::Music.parent(), None);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Music), "{:?}", a.phase());
    press(&mut a, Btn::B);
    assert_eq!(a.quick_menu(), Some(QuickRow::Music));
}

fn names(a: &App) -> Vec<String> {
    let page = a.music_page().expect("the music page is open");
    page.tracks.iter().map(|t| t.name.clone()).collect()
}

#[test]
fn music_opens_on_its_albums_and_a_opens_one() {
    let (_d, mut a) = on_shelf(&["Album/02 Second.wav", "Album/01 First.wav", "Loose.wav"]);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    let page = a.music_page().expect("the music page is open");
    assert_eq!(page.heading, "Albums");
    assert_eq!(page.meta, "2 albums");
    assert_eq!(names(&a), ["All Songs", "Album", "Singles"]);
    let counts: Vec<&str> = page.tracks.iter().map(|t| t.album.as_str()).collect();
    assert_eq!(counts, ["3 songs", "2 songs", "1 song"]);

    press(&mut a, Btn::A);
    let page = a.music_page().unwrap();
    assert_eq!(page.heading, "All Songs");
    assert_eq!(names(&a), ["01 First", "02 Second", "Loose"]);
    assert_eq!(page.tracks[0].album, "Album");
    assert_eq!(page.tracks[2].album, "");
    assert!(!page.loaded);
    press(&mut a, Btn::Down);
    assert_eq!(a.music_page().unwrap().cursor, 1);
    press(&mut a, Btn::Up);
    press(&mut a, Btn::Up);
    assert_eq!(a.music_page().unwrap().cursor, 2, "up from the top wraps");

    press(&mut a, Btn::B);
    assert_eq!(a.music_page().unwrap().heading, "Albums");
    press(&mut a, Btn::Down);
    press(&mut a, Btn::A);
    assert_eq!(a.music_page().unwrap().heading, "Album");
    assert_eq!(names(&a), ["01 First", "02 Second"]);
    press(&mut a, Btn::B);
    press(&mut a, Btn::B);
    assert_eq!(a.quick_menu(), Some(QuickRow::Music));
}

#[test]
fn songs_with_no_folders_skip_the_album_list() {
    let (_d, mut a) = on_shelf(&["One.wav", "Two.wav"]);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    assert_eq!(a.music_page().unwrap().heading, "All Songs");
    assert_eq!(names(&a), ["One", "Two"]);
    press(&mut a, Btn::B);
    assert_eq!(a.quick_menu(), Some(QuickRow::Music));
}

#[test]
fn select_turns_shuffle_on_and_off() {
    let (_d, mut a) = on_shelf(&["One.wav"]);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    let shuffle = |a: &App| {
        let page = a.music_page().unwrap();
        page.legends
            .iter()
            .find(|l| l.label.starts_with("Shuffle"))
            .map(|l| l.label.clone())
    };
    assert_eq!(shuffle(&a).as_deref(), Some("Shuffle Off"));
    press(&mut a, Btn::Select);
    assert_eq!(shuffle(&a).as_deref(), Some("Shuffle On"));
    press(&mut a, Btn::Select);
    assert_eq!(shuffle(&a).as_deref(), Some("Shuffle Off"));
}

#[test]
fn an_empty_card_says_where_music_goes() {
    let (_d, mut a) = on_shelf(&[]);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    let page = a.music_page().expect("the music page is open");
    assert!(page.tracks.is_empty());
    assert_eq!(page.status, "Put music in Music");
    press(&mut a, Btn::A);
    assert!(!a.music_page().unwrap().loaded);
}

#[test]
fn a_plays_through_the_output_and_x_r1_and_y_run_it() {
    let _one = one_player();
    let (_d, mut a) = on_shelf(&["Album/01 First.wav", "Album/02 Second.wav"]);
    let ring = Ring::new(ring_capacity(48_000));
    ring.reopen(48_000);
    ring.set_idle(true);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    a.tick_ms(a.now() + 16);
    assert!(
        heard(&ring, Duration::from_secs(3)),
        "nothing came out of the output"
    );
    let page = a.music_page().unwrap();
    assert!(page.loaded && !page.paused);
    assert_eq!(page.now, Some(0));
    assert_eq!(page.title, "01 First");

    press(&mut a, Btn::X);
    assert!(a.music_page().unwrap().paused);
    let mut out = vec![0i16; 1024];
    ring.fill(&mut out);
    assert!(out.iter().all(|&s| s == 0), "paused music still sounded");
    press(&mut a, Btn::X);
    assert!(heard(&ring, Duration::from_secs(3)), "it never resumed");

    press(&mut a, Btn::R1);
    let until = Instant::now() + Duration::from_secs(3);
    while a.music_page().unwrap().now != Some(1) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(a.music_page().unwrap().now, Some(1), "R1 never skipped");

    press(&mut a, Btn::Y);
    let until = Instant::now() + Duration::from_secs(3);
    while a.music_page().unwrap().loaded && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!a.music_page().unwrap().loaded, "Y never stopped it");
}

#[test]
fn music_plays_on_through_a_shut_lid_and_the_power_off_waits_for_it() {
    let _one = one_player();
    let (_d, mut a) = on_shelf(&["Album/01 First.wav"]);
    let ring = Ring::new(ring_capacity(48_000));
    ring.reopen(48_000);
    ring.set_idle(true);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    assert!(heard(&ring, Duration::from_secs(3)));
    a.apply(Action::LidClose);
    assert!(matches!(a.phase(), Phase::Doze { cart: None }));
    a.tick_ms(a.now() + 16);
    assert!(a.music_through_lid());
    assert!(
        heard(&ring, Duration::from_secs(3)),
        "the lid stopped the music"
    );
    a.tick_ms(a.now() + 10 * 60 * 1000);
    assert!(!a.powering_off(), "powered off under playing music");
    a.apply(Action::LidOpen);
    assert!(matches!(a.phase(), Phase::Shelf));
}

#[test]
fn a_shut_lid_with_nothing_playing_still_powers_off() {
    let (_d, mut a) = on_shelf(&["Album/01 First.wav"]);
    a.apply(Action::LidClose);
    a.tick_ms(a.now() + 16);
    assert!(!a.music_through_lid());
    a.tick_ms(a.now() + 10 * 60 * 1000);
    assert!(a.powering_off(), "a quiet shut lid never powered off");
}

#[test]
fn the_volume_bar_shows_over_the_music_page() {
    let (_d, mut a) = on_shelf(&["One.wav"]);
    open_at(&mut a, QuickRow::Music);
    press(&mut a, Btn::A);
    let draws = |a: &App| {
        let mut out = Vec::new();
        a.draw(&mut out);
        out.len()
    };
    let plain = draws(&a);
    a.apply(Action::VolumeUp);
    a.tick_ms(a.now() + 16);
    assert!(draws(&a) > plain, "the volume bar never drew");
}
