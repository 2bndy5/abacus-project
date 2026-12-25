//! What the window needs for the TI calculator: how it runs, and its input.

use super::theme::Colors;
use super::ti::{self, Picture};
use super::ti_input::TiInput;
use super::{Command, shortcuts};
use crate::ti::{Pace, Ti};
use eframe::egui::{Context, Popup, Rect, Ui};
use std::time::Duration;
use web_time::Instant;

/// The most time that is made up for in one frame, in seconds. A window that was not drawn for a
/// while does not have to catch up.
const MOST: f64 = 0.1;
/// The same while the calculator is off, when frames are rare.
const MOST_OFF: f64 = 2.0;
/// How long a frame may work, so that the window still reacts.
const WORK: Duration = Duration::from_millis(10);

/// The TI calculator in the window.
#[derive(Default)]
pub struct TiMode {
    ti: Option<Ti>,
    picture: Picture,
    input: TiInput,
    /// When it ran last, in seconds. `None` while it is paused.
    ran_at: Option<f64>,
}

impl TiMode {
    /// One with this calculator, which is not kept.
    pub fn with_ti(ti: Ti) -> Self {
        Self {
            ti: Some(ti),
            ..Self::default()
        }
    }

    /// The calculator, if there is one.
    pub fn ti(&self) -> Option<&Ti> {
        self.ti.as_ref()
    }

    /// Follows the input, and lets the calculator run for the time since the last frame. Returns
    /// the shortcuts of Abacus.
    pub fn update(&mut self, ctx: &Context, rect: Rect) -> Vec<Command> {
        let is_covered = Popup::is_any_open(ctx);
        let Some(ti) = &mut self.ti else {
            return shortcuts(ctx);
        };
        let places = ti::places(rect);
        let commands = self.input.follow(ctx, &places, is_covered, ti);
        self.run(ctx);
        commands
    }

    fn run(&mut self, ctx: &Context) {
        let Some(ti) = &mut self.ti else {
            return;
        };
        let now = ctx.input(|input| input.time);
        let most = if ti.pace() == Pace::Off {
            MOST_OFF
        } else {
            MOST
        };
        let passed = now - self.ran_at.unwrap_or(now);
        let start = Instant::now();
        ti.run(passed.min(most), || start.elapsed() < WORK);
        self.ran_at = Some(now);
        ctx.request_repaint_after(match ti.pace() {
            Pace::Busy => Duration::ZERO,
            Pace::Waiting => Duration::from_millis(50),
            Pace::Off => Duration::from_secs(1),
        });
    }

    /// Stops until the next [`update`](Self::update), with no key down.
    pub fn pause(&mut self) {
        if self.ran_at.take().is_some()
            && let Some(ti) = &mut self.ti
        {
            self.input.let_go(ti);
        }
    }

    /// Draws the screen and the keys.
    pub fn draw(&mut self, ui: &mut Ui, rect: Rect, colors: &Colors) {
        let Some(ti) = &mut self.ti else {
            return;
        };
        let places = ti::places(rect);
        ti::screen(ui, places.screen, ti, &mut self.picture);
        let pressed = ti::keys(ui, &places, ti, self.input.down(), colors);
        if !pressed.is_empty() {
            ti.tap(pressed);
        }
    }
}
