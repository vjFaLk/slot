mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot::app::{App, Phase, ANDROID_HIDDEN};
use slot_input::Action;
use slot_store::{read_slot_state, Core, Platform, StateRing, Zone};

#[test]
fn android_hides_the_rows_it_cannot_serve() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_on_android(true);
    let hidden = a.hidden_rows();
    for row in ANDROID_HIDDEN {
        assert!(hidden.contains(&row), "{row:?} still shows");
    }
}

#[test]
fn android_shows_general_controls_tools_and_about() {
    use slot_ui::QuickRow;
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    a.set_on_android(true);
    let hidden = a.hidden_rows();
    assert_eq!(
        QuickRow::General.shown(&hidden),
        [
            QuickRow::General,
            QuickRow::Controls,
            QuickRow::Network,
            QuickRow::Music,
            QuickRow::About
        ]
    );
    assert_eq!(
        QuickRow::Server.shown(&hidden),
        [QuickRow::Server, QuickRow::FetchArt]
    );
}

#[test]
fn the_handhelds_still_show_them() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let a = app_playing_in(d.path(), "Emerald");
    let hidden = a.hidden_rows();
    for row in ANDROID_HIDDEN {
        assert!(!hidden.contains(&row), "{row:?} is hidden on a handheld");
    }
}

#[test]
fn a_doze_on_android_never_powers_off() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_on_android(true);
    a.apply(Action::LidClose);
    assert!(matches!(a.phase(), Phase::Doze { .. }));
    a.on_doze_timeout();
    assert!(!a.powering_off(), "the doze timed out into a power off");
    assert!(
        StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .read_resume()
            .unwrap()
            .is_some(),
        "closing the lid did not make the game durable"
    );
}

#[test]
fn android_takes_the_system_clock_instead_of_asking() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    assert!(matches!(a.phase(), Phase::SetClock { .. }));
    a.use_system_clock(Zone::parse("America/New_York"));
    assert!(!matches!(a.phase(), Phase::SetClock { .. }));
    let state = read_slot_state(d.path());
    assert!(state.clock_set);
    assert_eq!(state.zone, Zone::parse("America/New_York").unwrap());
}

#[test]
fn an_unknown_system_zone_keeps_the_saved_one() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    let before = read_slot_state(d.path()).zone;
    a.use_system_clock(None);
    assert!(!matches!(a.phase(), Phase::SetClock { .. }));
    assert_eq!(read_slot_state(d.path()).zone, before);
}

struct Volumes(
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    slot_power::SimPlatform,
);

impl slot_power::Platform for Volumes {
    fn set_backlight(&mut self, step: u8) {
        self.1.set_backlight(step);
    }
    fn battery(&self) -> Option<slot_power::Battery> {
        self.1.battery()
    }
    fn charge(&self) -> slot_power::Charge {
        self.1.charge()
    }
    fn set_led(&mut self, state: slot_power::LedState) {
        self.1.set_led(state);
    }
    fn poweroff(&mut self) -> ! {
        self.1.poweroff()
    }
    fn restart(&mut self) -> ! {
        self.1.restart()
    }
    fn root(&self) -> &std::path::Path {
        self.1.root()
    }
    fn now(&self) -> i64 {
        self.1.now()
    }
    fn set_clock(&mut self, secs: i64) {
        self.1.set_clock(secs);
    }
    fn set_rumble(&mut self, strength: u16) {
        self.1.set_rumble(strength);
    }
    fn set_volume(&mut self, percent: u8) {
        self.0.lock().unwrap().push(percent);
    }
}

fn android_with_volumes() -> (
    tempfile::TempDir,
    slot::app::App,
    std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    let set = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    a.set_power(slot_power::Power::new(
        Box::new(Volumes(
            set.clone(),
            slot_power::SimPlatform::at(d.path().to_path_buf()),
        )),
        std::time::Duration::from_secs(60),
    ));
    a.set_on_android(true);
    (d, a, set)
}

#[test]
fn android_plays_its_samples_at_full_level() {
    let (_d, a, _) = android_with_volumes();
    assert!(a.volume() < 100);
    assert_eq!(a.applied_volume(), 100);
}

#[test]
fn the_bar_sets_the_system_volume() {
    let (_d, mut a, set) = android_with_volumes();
    let before = a.volume();
    a.apply(Action::VolumeUp);
    let after = a.volume();
    assert!(after > before);
    assert_eq!(set.lock().unwrap().last(), Some(&after));
    assert_eq!(a.applied_volume(), 100);
}

#[test]
fn the_system_volume_fills_the_bar() {
    let (_d, mut a, set) = android_with_volumes();
    a.adopt_system_volume(20);
    assert_eq!(a.volume(), 20);
    assert!(
        set.lock().unwrap().is_empty(),
        "adopting the volume wrote it back"
    );
}

#[test]
fn the_handhelds_scale_their_own_samples() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let a = app_playing_in(d.path(), "Emerald");
    assert!(a.output_volume() < 100);
    assert_eq!(a.applied_volume(), a.output_volume());
}

struct Net(Option<bool>, slot_power::SimPlatform);

impl slot_power::Platform for Net {
    fn set_backlight(&mut self, step: u8) {
        self.1.set_backlight(step);
    }
    fn battery(&self) -> Option<slot_power::Battery> {
        self.1.battery()
    }
    fn charge(&self) -> slot_power::Charge {
        self.1.charge()
    }
    fn set_led(&mut self, state: slot_power::LedState) {
        self.1.set_led(state);
    }
    fn poweroff(&mut self) -> ! {
        self.1.poweroff()
    }
    fn restart(&mut self) -> ! {
        self.1.restart()
    }
    fn root(&self) -> &std::path::Path {
        self.1.root()
    }
    fn now(&self) -> i64 {
        self.1.now()
    }
    fn set_clock(&mut self, secs: i64) {
        self.1.set_clock(secs);
    }
    fn set_rumble(&mut self, strength: u16) {
        self.1.set_rumble(strength);
    }
    fn online(&self) -> Option<bool> {
        self.0
    }
}

fn with_net(online: Option<bool>) -> (tempfile::TempDir, slot::app::App) {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.set_power(slot_power::Power::new(
        Box::new(Net(
            online,
            slot_power::SimPlatform::at(d.path().to_path_buf()),
        )),
        std::time::Duration::from_secs(60),
    ));
    a.set_wifi(slot::wifi::Wifi::inline(Box::new(slot::wifi::Fake::new(
        vec![],
        &[],
    ))));
    (d, a)
}

#[test]
fn the_platform_says_when_it_is_online() {
    let (_d, a) = with_net(Some(true));
    assert!(a.wifi_up());
    let (_d, a) = with_net(Some(false));
    assert!(!a.wifi_up());
}

#[test]
fn a_platform_without_a_view_leaves_it_to_slots_own_wifi() {
    let (_d, a) = with_net(None);
    assert!(!a.wifi_up());
}

#[test]
fn every_row_that_opens_a_page_on_android_has_rows_behind_it() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    a.set_on_android(true);
    let hidden = a.hidden_rows();
    for row in slot_ui::QuickRow::ALL {
        if hidden.contains(&row) {
            continue;
        }
        if let Some(first) = row.child() {
            assert!(
                !first.shown(&hidden).is_empty(),
                "{row:?} shows on Android and opens an empty page"
            );
        }
    }
}

#[test]
fn the_receipt_is_built_at_the_panels_own_pixels() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = App::boot(d.path());
    a.set_panel((720, 480));
    assert_eq!(a.paper_scale(), 1.0);
    a.set_panel((960, 640));
    assert_eq!(a.paper_scale(), 4.0 / 3.0);
}
