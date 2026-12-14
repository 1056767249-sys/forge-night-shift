//! Forge Night Shift's rules: the whole game without a screen.
//!
//! The front-end draws what these types hold and feeds them the player's
//! buttons; nothing here knows about windows, pixels or sound, so every rule
//! can be tested on any machine.

pub mod rng;

pub use rng::Rng;
