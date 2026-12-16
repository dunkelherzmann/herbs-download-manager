//! The download speed without the window (Part II §2, S30): on the Dock icon, or the status area's or notification
//! area's icon drawn as the number in a 4×7 pixel font. The window hands it to the system once a second while
//! anything downloads and S30 is on, and takes it back when nothing does. A recorder stands in for each system.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{Fake, noon, sample};
use egui::{Theme, vec2};
use egui_kittest::Harness;
use hd_core::manager::{Row, Status};
use hdm_app::desktop::{Desktop, Speed, speed_picture};
use hdm_app::main_window::MainWindow;
use hdm_app::system::System;

fn speed(bytes_per_second: u64) -> Speed {
    Speed { bytes_per_second, downloading: 2 }
}

#[test]
fn the_icon_s_number_is_in_mb_s_with_one_decimal_under_10_and_whole_from_10() {
    assert_eq!(speed(2_100_000).number(), "2.1");
    assert_eq!(speed(0).number(), "0.0");
    assert_eq!(speed(50_000).number(), "0.1", "half a tenth rounds up");
    assert_eq!(speed(9_940_000).number(), "9.9");
    assert_eq!(speed(9_960_000).number(), "10", "9.96 rounds to 10.0, which is whole");
    assert_eq!(speed(12_400_000).number(), "12");
    assert_eq!(speed(998_700_000).number(), "999");
    assert_eq!(speed(2_500_000_000).number(), "999", "999 at most");
}

#[test]
fn the_label_and_the_hover_text_give_the_speed_in_full() {
    assert_eq!(speed(2_100_000).label(), "↓ 2.1 MB/s");
    assert_eq!(speed(2_100_000).short_label(), "2.1 MB/s");
    assert_eq!(speed(2_100_000).tip(), "Herb\u{2019}s Download Manager · ↓ 2.1 MB/s · 2 downloading");
    assert_eq!(Speed { bytes_per_second: 340_000, downloading: 1 }.tip(), "Herb\u{2019}s Download Manager · ↓ 340 KB/s · 1 downloading");
}

/// The picture's pixels as 'W' (white), 'B' (the blue, opaque) and '.' (see-through), row by row.
fn pixels(number: &str, size: u32) -> Vec<String> {
    speed_picture(number, size)
        .chunks_exact(4 * size as usize)
        .map(|row| {
            row.chunks_exact(4)
                .map(|p| match p {
                    [255, 255, 255, 255] => 'W',
                    [_, _, _, 255] => 'B',
                    [_, _, _, 0] => '.',
                    _ => '~',
                })
                .collect()
        })
        .collect()
}

#[test]
fn the_icon_is_the_number_in_white_pixels_centred_on_a_blue_rounded_square() {
    let rows = pixels("2.1", 16);
    // "2.1": 4 + 1 + 1 + 1 + 4 = 11 pixels wide, so 2 from the left (the mockup's rounding); 7 high, so 4 from the top.
    let digits = [
        "...WW......W....",
        "..W..W....WW....",
        ".....W.....W....",
        "....W......W....",
        "...W.......W....",
        "..W........W....",
        "..WWWW.W..WWW...",
    ];
    for (k, want) in digits.iter().enumerate() {
        let got: String = rows[4 + k].chars().map(|c| if c == 'W' { 'W' } else { '.' }).collect();
        assert_eq!(&got, want, "row {}", 4 + k);
    }
    assert_eq!(&rows[0][..1], ".", "the corner is rounded off");
    assert_eq!(&rows[8][..1], "B", "the edge is blue");
    assert!(rows[0][6..10].chars().all(|c| c == 'B'), "the top edge is blue between the corners: {}", rows[0]);
}

#[test]
fn the_widest_number_fits_16_pixels_and_larger_icons_draw_it_bigger() {
    let bits = |number: &str, size: u32| pixels(number, size).concat().matches('W').count();
    // Each 9 has 13 lit pixels: all of them drawn, none cut off at the edges.
    assert_eq!(bits("999", 16), 39);
    let rows = pixels("999", 16);
    assert!(rows.iter().all(|r| !r.starts_with('W') && !r.ends_with('W')), "a pixel to spare on each side");
    assert_eq!(bits("2.1", 24), bits("2.1", 16), "at 20 and 24 px the same font, centred");
    assert_eq!(bits("2.1", 32), 4 * bits("2.1", 16), "from 32 px each pixel is drawn 2×2");
    assert_eq!(bits("2,1", 16), bits("2.1", 16) + 1, "a decimal comma has a tail");
}

#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Vec<Option<Speed>>>>);

impl Desktop for Recorder {
    fn hide(&mut self, _: &egui::Context) {}
    fn show(&mut self, _: &egui::Context) {}
    fn keep_awake(&mut self, _: bool) {}
    fn finished(&mut self, _: &Row) {}
    fn failed(&mut self, _: &Row, _: &str) {}
    fn speed(&mut self, speed: Option<&Speed>) {
        self.0.borrow_mut().push(speed.copied());
    }
}

struct App(MainWindow);

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.0.draw(ui);
    }
}

fn harness(fake: &Fake, desktop: &Recorder) -> Harness<'static, App> {
    let window = MainWindow::new(Box::new(fake.clone()), System::CURRENT).with_clipboard(|| None).with_clock(noon).with_desktop(desktop.clone());
    let mut h = Harness::builder()
        .with_size(vec2(hdm_app::FIRST_SIZE[0], hdm_app::FIRST_SIZE[1]))
        .with_theme(Theme::Light)
        .with_os(common::OS)
        .with_step_dt(0.25)
        .with_context_setup(|ctx| {
            hdm_app::theme::install(ctx);
            ctx.set_embed_viewports(true);
        })
        .build_eframe(|_| App(window));
    h.run_steps(3);
    h
}

/// Past the second after which the speed is handed over again.
fn a_second_later(h: &mut Harness<'static, App>) {
    std::thread::sleep(std::time::Duration::from_millis(1_050));
    h.run_steps(2);
}

fn running(fake: &Fake) -> (u64, usize) {
    let rows = fake.0.lock().unwrap().rows.clone();
    let running: Vec<&Row> = rows.iter().filter(|r| r.status.is_running()).collect();
    (running.iter().map(|r| r.speed).sum(), running.len())
}

#[test]
fn the_total_speed_is_handed_over_once_a_second_while_anything_downloads_and_taken_back_after() {
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    let (total, n) = running(&fake);
    assert!(n >= 2 && total > 0, "the sample has downloads running");
    let mut h = harness(&fake, &desktop);
    assert_eq!(*desktop.0.borrow(), [Some(Speed { bytes_per_second: total, downloading: n })]);
    a_second_later(&mut h);
    assert_eq!(desktop.0.borrow().len(), 1, "not handed over again while the speed stays the same");
    for row in fake.0.lock().unwrap().rows.iter_mut().filter(|r| r.status.is_running()).take(1) {
        row.speed += 1_000_000;
    }
    h.run_steps(2);
    assert_eq!(desktop.0.borrow().len(), 1, "at most once a second");
    a_second_later(&mut h);
    assert_eq!(desktop.0.borrow().last(), Some(&Some(Speed { bytes_per_second: total + 1_000_000, downloading: n })));
    for row in fake.0.lock().unwrap().rows.iter_mut().filter(|r| r.status.is_running()) {
        row.status = Status::Paused;
    }
    a_second_later(&mut h);
    assert_eq!(desktop.0.borrow().last(), Some(&None), "nothing downloads: the app's own icon again");
}

#[test]
fn turned_off_in_settings_the_speed_never_shows() {
    let (fake, desktop) = (Fake::with(sample()), Recorder::default());
    fake.0.lock().unwrap().no_speed = true;
    let mut h = harness(&fake, &desktop);
    a_second_later(&mut h);
    assert!(desktop.0.borrow().iter().all(Option::is_none), "{:?}", desktop.0.borrow());
    fake.0.lock().unwrap().no_speed = false;
    a_second_later(&mut h);
    assert!(desktop.0.borrow().last().is_some_and(Option::is_some), "on again: it shows within a second");
}

#[test]
fn gnome_s_icon_is_a_white_down_arrow_on_nothing_at_every_size() {
    let at16: Vec<String> = hdm_app::desktop::arrow_picture(16)
        .chunks_exact(4 * 16)
        .map(|row| row.chunks_exact(4).map(|p| match p { [255, 255, 255, 255] => '#', [_, _, _, 0] => '.', _ => '~' }).collect())
        .collect();
    assert_eq!(at16[2], ".......##.......");
    assert_eq!(at16[8], "..##...##...##..");
    assert_eq!(at16[11], ".....######.....");
    assert_eq!(at16[13], ".......##.......");
    assert!(at16.iter().all(|row| row == &row.chars().rev().collect::<String>()), "the arrow is symmetric: {at16:#?}");
    let drawn: Vec<usize> = (0..16).filter(|&y| at16[y].contains('#')).collect();
    assert_eq!((drawn[0], 15 - drawn[drawn.len() - 1]), (2, 2), "as much room above as below: {at16:#?}");
    for size in [16u32, 22, 24, 32, 48] {
        let px = hdm_app::desktop::arrow_picture(size);
        assert_eq!(px.len(), (size * size * 4) as usize);
        assert!(px.chunks_exact(4).all(|p| p == [255, 255, 255, 255] || p[3] == 0), "only white and see-through at {size}");
        assert!(px.chunks_exact(4).any(|p| p[3] == 255), "something drawn at {size}");
    }
    // From 32 px each grid pixel is drawn 2×2.
    let at32 = hdm_app::desktop::arrow_picture(32);
    assert_eq!(&at32[(4 * 32 + 14) * 4..][..4], [255, 255, 255, 255]);
    assert_eq!(&at32[(5 * 32 + 15) * 4..][..4], [255, 255, 255, 255]);
}
