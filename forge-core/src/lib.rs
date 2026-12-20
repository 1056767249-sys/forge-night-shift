//! Every rule of Forge Night Shift, with nothing to draw on: the simulation,
//! weapons, heat, waves, upgrades, shop, unlocks, saves and texts. A test in
//! this crate needs no display, no network and no other crate.

pub mod content;
pub mod daily;
pub mod game;
pub mod hazards;
pub mod heat;
pub mod items;
pub mod meta;
pub mod rng;
pub mod ring;
pub mod save;
pub mod shop;
pub mod sim;
pub mod text;
pub mod waves;

pub use content::{
    Build, Character, EnemyKind, Rarity, Stat, UnlockId, WeaponId, WeaponInst, WeaponTag, ARENA_H,
    ARENA_W, DT, LAST_WAVE, MAX_DANGER, MAX_WEAPONS,
};
pub use game::{Game, Intent, Phase, Pick, Results, StatChoice, TitleItem};
pub use heat::Heat;
pub use items::{ItemEffect, ItemGlyph, ItemId, ITEMS};
pub use meta::Meta;
pub use rng::Rng;
pub use save::{RunSave, SaveData};
pub use shop::{BuyError, BuyOutcome, Offer, OfferKind, ShopState};
pub use sim::{Carry, Enemy, Event, Pickup, PickupKind, Run, RunState, WaveInput};
pub use text::{tr, Key, Lang};
pub use waves::{WaveDef, WaveKind};
