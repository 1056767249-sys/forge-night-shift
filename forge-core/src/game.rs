//! The whole game as a state machine: title, character, wave, bonus pick,
//! supply room, results, unlocks. The front-end only draws what it finds here
//! and hands back what the player pressed.

use crate::content::{
    Build, Character, Rarity, Stat, UnlockId, WeaponInst, CHARACTERS, LEVEL_CHOICES, LAST_WAVE,
    SPARE_PARTS_SCRAP, STATS, UNLOCKS,
};
use crate::meta::Meta;
use crate::rng::Rng;
use crate::save::{self, RunSave, SaveData};
use crate::shop::{self, BuyError, BuyOutcome, ShopState};
use crate::sim::{Carry, Event, Run, RunState, WaveInput};
use crate::text::Lang;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Intent {
    pub move_x: f32,
    pub move_y: f32,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
    pub pause: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Title,
    Character,
    Wave,
    LevelUp,
    Shop,
    Results,
    Unlocks,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TitleItem {
    Start,
    Continue,
    Unlocks,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StatChoice {
    pub stat: Stat,
    pub rarity: Rarity,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Results {
    pub won: bool,
    pub waves: u32,
    pub kills: u32,
    pub cores: i32,
    pub best: u32,
}

pub struct Game {
    pub lang: Lang,
    pub meta: Meta,
    pub phase: Phase,
    pub cursor: usize,
    pub paused: bool,
    pub run: Option<Run>,
    pub carry: Option<Carry>,
    pub choices: Vec<StatChoice>,
    pub shop: Option<ShopState>,
    pub results: Option<Results>,
    pub saved: Option<RunSave>,
    pub save_dirty: bool,
    pub seed: u64,
    pub character: Character,
    pub next_wave: u32,
    pub kills: u32,
}

impl Game {
    pub fn new(lang: Lang, seed: u64, save: Option<SaveData>) -> Game {
        let (meta, saved) = match save {
            Some(data) => (data.meta, data.run),
            None => (Meta::default(), None),
        };
        Game {
            lang,
            meta,
            phase: Phase::Title,
            cursor: 0,
            paused: false,
            run: None,
            carry: None,
            choices: Vec::new(),
            shop: None,
            results: None,
            saved,
            save_dirty: false,
            seed,
            character: Character::Apprentice,
            next_wave: 1,
            kills: 0,
        }
    }

    pub fn save_data(&self) -> SaveData {
        SaveData {
            meta: self.meta,
            run: self.saved.clone(),
        }
    }

    pub fn save_text(&self) -> String {
        save::encode(&self.save_data())
    }

    pub fn title_items(&self) -> Vec<TitleItem> {
        let mut items = vec![TitleItem::Start];
        if self.saved.is_some() {
            items.push(TitleItem::Continue);
        }
        items.push(TitleItem::Unlocks);
        items
    }

    pub fn shop_rows(&self) -> usize {
        self.shop.as_ref().map_or(0, |shop| shop.offers.len() + 3)
    }

    pub fn update(&mut self, intent: &Intent) -> Vec<Event> {
        let mut events = Vec::new();
        match self.phase {
            Phase::Title => self.update_title(intent),
            Phase::Character => self.update_character(intent, &mut events),
            Phase::Wave => self.update_wave(intent, &mut events),
            Phase::LevelUp => self.update_level_up(intent, &mut events),
            Phase::Shop => self.update_shop(intent, &mut events),
            Phase::Results => self.update_results(intent),
            Phase::Unlocks => self.update_unlocks(intent, &mut events),
        }
        events
    }

    fn update_title(&mut self, intent: &Intent) {
        let items = self.title_items();
        move_cursor(&mut self.cursor, intent, items.len());
        if !intent.confirm || items.is_empty() {
            return;
        }
        match items[self.cursor.min(items.len() - 1)] {
            TitleItem::Start => {
                self.phase = Phase::Character;
                self.cursor = CHARACTERS
                    .iter()
                    .position(|character| self.meta.character_available(*character))
                    .unwrap_or(0);
            }
            TitleItem::Continue => self.resume(),
            TitleItem::Unlocks => {
                self.phase = Phase::Unlocks;
                self.cursor = 0;
            }
        }
    }

    fn update_character(&mut self, intent: &Intent, events: &mut Vec<Event>) {
        move_cursor(&mut self.cursor, intent, CHARACTERS.len());
        if intent.back {
            self.phase = Phase::Title;
            self.cursor = 0;
            return;
        }
        if !intent.confirm {
            return;
        }
        let character = CHARACTERS[self.cursor.min(CHARACTERS.len() - 1)];
        if !self.meta.character_available(character) {
            events.push(Event::Denied);
            return;
        }
        let def = character.def();
        let build = Build::default();
        self.character = character;
        self.kills = 0;
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.next_wave = 1;
        self.carry = Some(Carry {
            hp: build.max_hp(def.hp),
            materials: if self.meta.is_unlocked(UnlockId::Parts) {
                SPARE_PARTS_SCRAP
            } else {
                0
            },
            build,
            weapons: def
                .weapons
                .iter()
                .map(|id| WeaponInst::new(*id, 1))
                .collect(),
        });
        self.start_wave();
    }

    fn update_wave(&mut self, intent: &Intent, events: &mut Vec<Event>) {
        if intent.pause && !self.paused {
            self.paused = true;
            self.cursor = 0;
            return;
        }
        if self.paused {
            if intent.up || intent.down || intent.left || intent.right {
                self.cursor = 1 - self.cursor.min(1);
            }
            if intent.back {
                self.paused = false;
            } else if intent.confirm {
                if self.cursor == 0 {
                    self.paused = false;
                } else {
                    let wave = self.run.as_ref().map_or(1, |run| run.wave);
                    self.kills += self.run.as_ref().map_or(0, |run| run.kills);
                    self.finish(false, wave.saturating_sub(1));
                }
            }
            return;
        }
        let Some(run) = self.run.as_mut() else {
            return;
        };
        let wave_events = run.step(WaveInput {
            move_x: intent.move_x,
            move_y: intent.move_y,
            vent: intent.confirm,
        });
        events.extend(wave_events);
        match run.state {
            RunState::Running => {}
            RunState::Cleared => {
                let wave = run.wave;
                self.kills += run.kills;
                self.carry = Some(run.carry());
                self.next_wave = wave + 1;
                let build = self.carry.as_ref().map_or(Build::default(), |carry| carry.build);
                self.roll_choices(wave, &build);
                self.run = None;
                self.phase = Phase::LevelUp;
                self.cursor = 0;
            }
            RunState::Defeat | RunState::Victory => {
                let won = run.state == RunState::Victory;
                let (wave, kills) = (run.wave, run.kills);
                self.kills += kills;
                self.finish(won, if won { wave } else { wave - 1 });
            }
        }
    }

    fn update_level_up(&mut self, intent: &Intent, events: &mut Vec<Event>) {
        let count = self.choices.len();
        if count == 0 {
            self.enter_shop();
            return;
        }
        move_cursor(&mut self.cursor, intent, count);
        if !intent.confirm {
            return;
        }
        let choice = self.choices[self.cursor.min(count - 1)];
        if let Some(carry) = self.carry.as_mut() {
            carry.build.add(choice.stat, choice.rarity.levels());
            if choice.stat == Stat::MaxHp {
                carry.hp += 6.0 * choice.rarity.levels() as f32;
            }
        }
        events.push(Event::StatPicked);
        self.enter_shop();
    }

    fn update_shop(&mut self, intent: &Intent, events: &mut Vec<Event>) {
        let offers = self.shop.as_ref().map_or(0, |shop| shop.offers.len());
        let rows = offers + 3;
        move_cursor(&mut self.cursor, intent, rows);
        if intent.back {
            self.start_wave();
            return;
        }
        if !intent.confirm {
            return;
        }
        let wave = self.next_wave;
        let outcome = match self.cursor {
            row if row < offers => match (self.shop.as_mut(), self.carry.as_mut()) {
                (Some(shop), Some(carry)) => shop
                    .buy(row, &mut carry.materials, &mut carry.build, &mut carry.weapons)
                    .map(|bought| match bought {
                        BuyOutcome::Bought => Event::Purchased,
                        BuyOutcome::Merged => Event::Merged,
                    }),
                _ => Err(BuyError::Sold),
            },
            row if row == offers => {
                match (self.shop.as_mut(), self.carry.as_mut()) {
                    (Some(shop), Some(carry)) => {
                        let mut rng = Rng::new(
                            self.seed
                                ^ 0x5A5A_0000_0000_0000
                                ^ (wave as u64)
                                ^ ((shop.rerolls as u64 + 1) * 0x1234_5678),
                        );
                        let meta = self.meta;
                        let build = carry.build;
                        if shop.reroll(&mut rng, wave, &meta, &build, &carry.weapons, &mut carry.materials) {
                            Ok(Event::Purchased)
                        } else {
                            Err(BuyError::NotEnough)
                        }
                    }
                    _ => Err(BuyError::Sold),
                }
            }
            row if row == offers + 1 => match (self.shop.as_mut(), self.carry.as_mut()) {
                (Some(shop), Some(carry)) => {
                    let max_hp = carry.build.max_hp(self.character.def().hp);
                    shop.repair(wave, &mut carry.materials, &mut carry.hp, max_hp)
                        .map(|()| Event::Purchased)
                }
                _ => Err(BuyError::Sold),
            },
            _ => {
                self.start_wave();
                return;
            }
        };
        match outcome {
            Ok(event) => {
                events.push(event);
                self.snapshot(true);
            }
            Err(_) => events.push(Event::Denied),
        }
    }

    fn update_results(&mut self, intent: &Intent) {
        if intent.confirm || intent.back {
            self.results = None;
            self.phase = Phase::Title;
            self.cursor = 0;
        }
    }

    fn update_unlocks(&mut self, intent: &Intent, events: &mut Vec<Event>) {
        move_cursor(&mut self.cursor, intent, UNLOCKS.len());
        if intent.back {
            self.phase = Phase::Title;
            self.cursor = 0;
            return;
        }
        if !intent.confirm {
            return;
        }
        let id = UNLOCKS[self.cursor.min(UNLOCKS.len() - 1)];
        if self.meta.buy(id) {
            events.push(Event::Unlock(id));
            self.save_dirty = true;
        } else {
            events.push(Event::Denied);
        }
    }

    fn roll_choices(&mut self, wave: u32, build: &Build) {
        let mut rng = Rng::new(self.seed ^ 0xA5A5_0000_0000_0000 ^ wave as u64);
        let mut pool = STATS.to_vec();
        rng.shuffle(&mut pool);
        let luck = build.luck();
        self.choices = pool
            .into_iter()
            .take(LEVEL_CHOICES)
            .map(|stat| StatChoice {
                stat,
                rarity: shop::roll_rarity(&mut rng, wave, luck),
            })
            .collect();
    }

    fn enter_shop(&mut self) {
        let wave = self.next_wave;
        let mut rng = Rng::new(self.seed ^ 0x5A5A_0000_0000_0000 ^ wave as u64);
        let (build, weapons) = self.carry.as_ref().map_or(
            (Build::default(), Vec::new()),
            |carry| (carry.build, carry.weapons.clone()),
        );
        self.shop = Some(ShopState::new(&mut rng, wave, &self.meta, &build, &weapons));
        self.phase = Phase::Shop;
        self.cursor = 0;
        self.snapshot(true);
    }

    fn start_wave(&mut self) {
        let Some(carry) = self.carry.clone() else {
            self.phase = Phase::Title;
            return;
        };
        let wave = self.next_wave.clamp(1, LAST_WAVE);
        self.shop = None;
        self.choices.clear();
        self.phase = Phase::Wave;
        self.paused = false;
        self.cursor = 0;
        self.snapshot(false);
        let seed = self.seed ^ (wave as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.run = Some(Run::new(seed, wave, self.character, carry));
        self.carry = None;
    }

    fn resume(&mut self) {
        let Some(saved) = self.saved.clone() else {
            return;
        };
        self.seed = saved.seed;
        self.character = saved.character;
        self.next_wave = saved.next_wave;
        self.carry = Some(Carry {
            hp: saved.hp,
            materials: saved.materials,
            build: saved.build,
            weapons: saved.weapons.clone(),
        });
        if saved.offers.is_empty() {
            self.start_wave();
        } else {
            self.shop = Some(ShopState {
                offers: saved.offers.clone(),
                rerolls: saved.rerolls,
                repaired: saved.repaired,
            });
            self.phase = Phase::Shop;
            self.cursor = 0;
        }
    }

    fn finish(&mut self, won: bool, waves: u32) {
        let cores = self.meta.record_run(waves, won);
        self.results = Some(Results {
            won,
            waves,
            kills: self.kills,
            cores,
            best: self.meta.best_wave,
        });
        self.run = None;
        self.carry = None;
        self.shop = None;
        self.choices.clear();
        self.saved = None;
        self.paused = false;
        self.phase = Phase::Results;
        self.cursor = 0;
        self.save_dirty = true;
    }

    /// Writes the run as it will be found when the player comes back.
    fn snapshot(&mut self, with_offers: bool) {
        let Some(carry) = self.carry.as_ref() else {
            return;
        };
        let (offers, rerolls, repaired) = match (&self.shop, with_offers) {
            (Some(shop), true) => (shop.offers.clone(), shop.rerolls, shop.repaired),
            _ => (Vec::new(), 0, false),
        };
        self.saved = Some(RunSave {
            seed: self.seed,
            next_wave: self.next_wave,
            character: self.character,
            hp: carry.hp,
            materials: carry.materials,
            build: carry.build,
            weapons: carry.weapons.clone(),
            offers,
            rerolls,
            repaired,
        });
        self.save_dirty = true;
    }
}

fn move_cursor(cursor: &mut usize, intent: &Intent, len: usize) {
    if len == 0 {
        *cursor = 0;
        return;
    }
    if intent.up || intent.left {
        *cursor = (*cursor + len - 1) % len;
    }
    if intent.down || intent.right {
        *cursor = (*cursor + 1) % len;
    }
    *cursor = (*cursor).min(len - 1);
}
