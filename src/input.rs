//! The player's hands: gizlet/device-input reads the buttons, and one frame
//! of them becomes what the game wants to know. The mapping, the dead zones
//! and the A/B swap are the player's own, from the device-input config.

use forge_core::Intent;
use gizlet_device_input::{Button, Input};

/// How long Select and Start are held together before the game quits.
const QUIT_HOLD: f32 = 1.5;

pub struct Controls {
    input: Input,
    held: [bool; 16],
    quit_hold: f32,
}

impl Controls {
    pub fn new() -> Controls {
        Controls {
            input: Input::default(),
            held: [false; 16],
            quit_hold: 0.0,
        }
    }

    /// This frame's intent, and whether the player asked to quit.
    pub fn read(&mut self, time: f64, dt: f32) -> (Intent, bool) {
        let frame = self.input.read(time);
        let was = self.held;
        for button in Button::ALL {
            self.held[button as usize] = frame.mapped.down(button);
        }
        // Pressed since the last read counts even if the button was let go
        // again before this frame, so a quick tap is never lost.
        let pressed = |button: Button| frame.active(button) && !was[button as usize];

        let mut intent = Intent {
            up: pressed(Button::Up),
            down: pressed(Button::Down),
            left: pressed(Button::Left),
            right: pressed(Button::Right),
            confirm: pressed(Button::A),
            back: pressed(Button::B),
            pause: pressed(Button::Start),
            ..Intent::default()
        };

        let mut x = 0.0;
        let mut y = 0.0;
        if frame.mapped.down(Button::Left) {
            x -= 1.0;
        }
        if frame.mapped.down(Button::Right) {
            x += 1.0;
        }
        if frame.mapped.down(Button::Up) {
            y -= 1.0;
        }
        if frame.mapped.down(Button::Down) {
            y += 1.0;
        }
        let (stick_x, stick_y) = frame.mapped.sticks[0];
        x += stick_x;
        y += stick_y;
        let length = x.hypot(y);
        if length > 1.0 {
            x /= length;
            y /= length;
        }
        intent.move_x = x;
        intent.move_y = y;

        let both = frame.mapped.down(Button::Select) && frame.mapped.down(Button::Start);
        self.quit_hold = if both { self.quit_hold + dt } else { 0.0 };
        (intent, self.quit_hold >= QUIT_HOLD)
    }
}
