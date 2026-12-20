//! The whole game as a state machine: title, character, wave, bonus pick,
//! supply room, results, unlocks. The front-end only draws what it finds here
//! and hands back what the player pressed.

use crate::content::{
    Build, Character, Rarity, Stat, UnlockId, WeaponInst, CHARACTERS, LAST_WAVE, MAX_DANGER,
    SPARE_PARTS_SCRAP, STATS, UNLOCKS,
};
use crate::daily::{self, Day, DAILY_DANGER};
use crate::items;
use crate::meta::Meta;
use crate::rng::Rng;
use crate::save::{self, RunSave, SaveData};
use crate::shop::{self, BuyError, BuyOutcome, Offer, ShopState};
use crate::sim::{Carry, Event, Run, RunState, WaveInput};
use crate::text::Lang;
use crate::waves::MAX_WAVE;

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
    Daily,
    Unlocks,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StatChoice {
    pub stat: Stat,
    pub rarity: Rarity,
}

/// What the player is choosing in the supply room besides shelf rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    None,
    /// Recycle a carried weapon for half its price.
    Sell,
    /// Swap a carried weapon for the shelf offer at this index.
    Swap(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Results {
    pub won: bool,
    pub waves: u32,
    pub kills: u32,
    pub cores: i32,
    pub best: u32,
    pub danger: u8,
    /// True on the prompt after beating wave 20: endless or retire.
    pub choice: bool,
    /// True when this was a shared-seed daily challenge run.
    pub daily: bool,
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
    /// Danger level chosen for the next run (D0 through D3).
    pub danger: u8,
    /// True once a run has chosen to carry on past wave 20.
    pub endless: bool,
    /// The one shelf offer locked for the next shop.
    pub locked: Option<Offer>,
    pub pick: Pick,
    pub pick_cursor: usize,
    /// Today's day code, supplied by the front-end clock. Zero until set.
    pub daily_day: Day,
    /// True when the current or pending run is the daily seed challenge.
    pub daily_active: bool,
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
            danger: meta.danger.min(MAX_DANGER),
            endless: false,
            locked: None,
            pick: Pick::None,
            pick_cursor: 0,
            daily_day: 0,
            daily_active: false,
        }
    }

    /// The front-end hands the rules today's date once at start-up. A valid
    /// day enables the daily menu entry; an invalid one leaves it hidden.
    pub fn set_day(&mut self, day: Day) {
        self.daily_day = if daily::valid(day) { day } else { 0 };
    }

    /// Seed shared by today's daily challenge, or `None` before a day is set.
    pub fn daily_seed(&self) -> Option<u64> {
        if self.daily_day == 0 { None } else { Some(daily::seed_for(self.daily_day)) }
    }

    /// Today's local best wave in the daily challenge.
    pub fn daily_best(&self) -> u32 {
        self.meta.daily_best(self.daily_day)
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
        if self.daily_seed().is_some() {
            items.push(TitleItem::Daily);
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
                self.daily_active = false;
                self.phase = Phase::Character;
                self.cursor = CHARACTERS
                    .iter()
                    .position(|character| self.meta.character_available(*character))
                    .unwrap_or(0);
            }
            TitleItem::Continue => {
                // A saved daily run must keep its shared seed and danger.
                self.daily_active = self.resume_is_daily();
                self.resume();
            }
            TitleItem::Daily => {
                self.daily_active = true;
                self.danger = DAILY_DANGER;
                self.phase = Phase::Character;
                self.cursor = CHARACTERS
                    .iter()
                    .position(|character| self.meta.character_available(*character))
                    .unwrap_or(0);
            }
            TitleItem::Unlocks => {
                self.phase = Phase::Unlocks;
                self.cursor = 0;
            }
        }
    }

    fn set_danger(&mut self, danger: u8) {
        let danger = danger.min(MAX_DANGER);
        if self.danger != danger {
            self.danger = danger;
            self.meta.danger = danger;
            self.save_dirty = true;
        }
    }

    fn update_character(&mut self, intent: &Intent, events: &mut Vec<Event>) {
        if intent.back {
            self.phase = Phase::Title;
            self.cursor = 0;
            self.daily_active = false;
            return;
        }
        if !self.daily_active && intent.left {
            self.set_danger(self.danger.saturating_sub(1));
        }
        if !self.daily_active && intent.right {
            self.set_danger((self.danger + 1).min(MAX_DANGER));
        }
        if intent.up {
            self.cursor = (self.cursor + CHARACTERS.len() - 1) % CHARACTERS.len();
        }
        if intent.down {
            self.cursor = (self.cursor + 1) % CHARACTERS.len();
        }
        self.cursor = self.cursor.min(CHARACTERS.len() - 1);
        if !intent.confirm {
            return;
        }
        let character = CHARACTERS[self.cursor];
        if !self.meta.character_available(character) {
            events.push(Event::Denied);
            return;
        }
        let def = character.def();
        let build = Build::default();
        self.character = character;
        self.kills = 0;
        self.endless = false;
        self.locked = None;
        self.pick = Pick::None;
        if self.daily_active {
            // Everyone on the same day starts from the exact same seed and
            // danger, so wave counts are comparable between players.
            if let Some(seed) = self.daily_seed() {
                self.seed = seed;
            }
            self.danger = DAILY_DANGER;
        } else {
            self.seed = self
                .seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
        }
        self.next_wave = 1;
        self.carry = Some(Carry {
            hp: items::max_hp(&build, &[], def.hp),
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
            items: Vec::new(),
            danger: self.danger,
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
                    let (wave, kills, danger) = self.run.as_ref().map_or(
                        (1, 0, self.danger),
                        |run| (run.wave, run.kills, run.danger),
                    );
                    self.kills += kills;
                    self.finish(false, wave.saturating_sub(1), danger);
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
            RunState::Victory if run.wave > LAST_WAVE => {
                // An endless boss is down: the night shift simply carries on.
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
            RunState::Victory if run.wave == LAST_WAVE && !self.endless => {
                let kills = run.kills;
                let danger = run.danger;
                self.kills += kills;
                self.carry = Some(run.carry());
                self.run = None;
                self.results = Some(Results {
                    won: true,
                    waves: LAST_WAVE,
                    kills: self.kills,
                    cores: 0,
                    best: self.meta.best_at(danger).max(LAST_WAVE),
                    danger,
                    choice: true,
                    daily: self.daily_active,
                });
                self.phase = Phase::Results;
                self.cursor = 0;
            }
            RunState::Defeat | RunState::Victory => {
                let won = run.state == RunState::Victory;
                let (wave, kills, danger) = (run.wave, run.kills, run.danger);
                self.kills += kills;
                self.finish(won, if won { wave } else { wave - 1 }, danger);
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
        let base = self.character.def().hp;
        if let Some(carry) = self.carry.as_mut() {
            let before = items::max_hp(&carry.build, &carry.items, base);
            carry.build.add(choice.stat, choice.rarity.levels());
            let after = items::max_hp(&carry.build, &carry.items, base);
            if choice.stat == Stat::MaxHp && after > before {
                carry.hp += after - before;
            }
            carry.hp = carry.hp.min(after);
        }
        events.push(Event::StatPicked);
        self.enter_shop();
    }

    fn move_shop_cursor(&mut self, intent: &Intent, rows: usize) {
        if rows == 0 {
            self.cursor = 0;
            return;
        }
        if intent.up {
            self.cursor = (self.cursor + rows - 1) % rows;
        }
        if intent.down {
            self.cursor = (self.cursor + 1) % rows;
        }
        self.cursor = self.cursor.min(rows - 1);
    }

    fn update_shop(&mut self, intent: &Intent, events: &mut Vec<Event>) {
        let wave = self.next_wave;
        if self.pick != Pick::None {
            self.update_pick(intent, events, wave);
            return;
        }
        let offers = self.shop.as_ref().map_or(0, |shop| shop.offers.len());
        let rows = offers + 3;
        self.move_shop_cursor(intent, rows);
        if intent.back {
            self.start_wave();
            return;
        }
        if intent.left {
            let has_weapons = self.carry.as_ref().is_some_and(|carry| !carry.weapons.is_empty());
            if has_weapons {
                self.pick = Pick::Sell;
                self.pick_cursor = 0;
            } else {
                events.push(Event::Denied);
            }
            return;
        }
        if intent.right {
            let changed = self.cursor < offers
                && self
                    .shop
                    .as_mut()
                    .is_some_and(|shop| shop.lock(self.cursor));
            if changed {
                events.push(Event::LockToggled);
                self.snapshot(true);
            } else {
                events.push(Event::Denied);
            }
            return;
        }
        if !intent.confirm {
            return;
        }
        let outcome: Result<Event, BuyError> = match self.cursor {
            row if row < offers => {
                let plan = match (self.shop.as_ref(), self.carry.as_ref()) {
                    (Some(shop), Some(carry)) => shop.can_buy(row, &carry.weapons, carry.materials),
                    _ => Err(BuyError::Sold),
                };
                match plan {
                    Ok(_) => match (self.shop.as_mut(), self.carry.as_mut()) {
                        (Some(shop), Some(carry)) => shop
                            .buy(
                                row,
                                &mut carry.materials,
                                &mut carry.build,
                                &mut carry.weapons,
                                &mut carry.items,
                            )
                            .map(|bought| match bought {
                                BuyOutcome::Bought => Event::Purchased,
                                BuyOutcome::Merged => Event::Merged,
                            }),
                        _ => Err(BuyError::Sold),
                    },
                    Err(BuyError::Replace) => {
                        // Weapon slots are full: pick the slot to swap out.
                        let slots = self.carry.as_ref().map_or(0, |carry| carry.weapons.len());
                        if slots > 0 {
                            self.pick = Pick::Swap(row);
                            self.pick_cursor = 0;
                            return;
                        }
                        Err(BuyError::NoSlot)
                    }
                    Err(other) => Err(other),
                }
            }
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
                        if shop.reroll(
                            &mut rng,
                            wave,
                            &meta,
                            &build,
                            &carry.weapons,
                            &carry.items,
                            &mut carry.materials,
                        ) {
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
                    let max_hp = items::max_hp(&carry.build, &carry.items, self.character.def().hp);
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

    /// Choosing a carried weapon to recycle or to swap for a shelf offer.
    fn update_pick(&mut self, intent: &Intent, events: &mut Vec<Event>, wave: u32) {
        let slots = self.carry.as_ref().map_or(0, |carry| carry.weapons.len());
        if slots == 0 {
            self.pick = Pick::None;
            return;
        }
        self.pick_cursor = self.pick_cursor.min(slots - 1);
        if intent.up || intent.left {
            self.pick_cursor = (self.pick_cursor + slots - 1) % slots;
        }
        if intent.down || intent.right {
            self.pick_cursor = (self.pick_cursor + 1) % slots;
        }
        if intent.back {
            self.pick = Pick::None;
            return;
        }
        if !intent.confirm {
            return;
        }
        let slot = self.pick_cursor.min(slots - 1);
        let pick = self.pick;
        let outcome: Result<Event, BuyError> = match (self.shop.as_mut(), self.carry.as_mut()) {
            (Some(shop), Some(carry)) => match pick {
                Pick::Sell => shop
                    .sell(slot, wave, &mut carry.materials, &mut carry.weapons)
                    .map(Event::Sold),
                Pick::Swap(index) => shop
                    .replace(index, slot, wave, &mut carry.materials, &mut carry.weapons)
                    .map(|_| Event::Replaced),
                Pick::None => Err(BuyError::Sold),
            },
            _ => Err(BuyError::Sold),
        };
        match outcome {
            Ok(event) => {
                events.push(event);
                self.pick = Pick::None;
                self.snapshot(true);
            }
            Err(_) => events.push(Event::Denied),
        }
    }

    fn update_results(&mut self, intent: &Intent) {
        let Some(res) = self.results else {
            return;
        };
        if res.choice && self.carry.is_some() {
            if intent.left || intent.up {
                self.cursor = 0;
            }
            if intent.right || intent.down {
                self.cursor = 1;
            }
            if intent.back {
                self.finish(true, res.waves, res.danger);
                return;
            }
            if !intent.confirm {
                return;
            }
            if self.cursor == 0 {
                self.results = None;
                self.endless = true;
                self.next_wave = LAST_WAVE + 1;
                self.enter_shop();
            } else {
                self.finish(true, res.waves, res.danger);
            }
            return;
        }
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
        let count = self.character.choice_count();
        self.choices = pool
            .into_iter()
            .take(count)
            .map(|stat| StatChoice {
                stat,
                rarity: shop::roll_rarity(&mut rng, wave, luck),
            })
            .collect();
    }

    fn enter_shop(&mut self) {
        let wave = self.next_wave;
        let mut rng = Rng::new(self.seed ^ 0x5A5A_0000_0000_0000 ^ wave as u64);
        let (build, weapons, items) = self.carry.as_ref().map_or(
            (Build::default(), Vec::new(), Vec::new()),
            |carry| (carry.build, carry.weapons.clone(), carry.items.clone()),
        );
        let prev: Vec<Offer> = self.locked.take().into_iter().collect();
        self.shop = Some(ShopState::new(
            &mut rng,
            wave,
            &self.meta,
            &build,
            &weapons,
            &items,
            &prev,
        ));
        self.phase = Phase::Shop;
        self.cursor = 0;
        self.pick = Pick::None;
        self.snapshot(true);
    }

    fn start_wave(&mut self) {
        let Some(carry) = self.carry.clone() else {
            self.phase = Phase::Title;
            return;
        };
        if let Some(shop) = &self.shop {
            self.locked = shop.locked();
        }
        let wave = self.next_wave.clamp(1, MAX_WAVE);
        self.shop = None;
        self.choices.clear();
        self.phase = Phase::Wave;
        self.paused = false;
        self.cursor = 0;
        self.pick = Pick::None;
        self.snapshot(false);
        let seed = self.seed ^ (wave as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.run = Some(Run::new(seed, wave, self.character, carry));
        self.carry = None;
    }

    /// Whether the run waiting in the save file is a daily challenge.
    fn resume_is_daily(&self) -> bool {
        self.saved.as_ref().is_some_and(|saved| saved.daily)
    }

    fn resume(&mut self) {
        let Some(saved) = self.saved.clone() else {
            return;
        };
        self.seed = saved.seed;
        self.character = saved.character;
        self.next_wave = saved.next_wave;
        let danger = saved.danger.min(MAX_DANGER);
        self.danger = danger;
        self.endless = saved.next_wave > LAST_WAVE;
        self.locked = saved.locked;
        self.pick = Pick::None;
        self.daily_active = saved.daily;
        self.carry = Some(Carry {
            hp: saved.hp,
            materials: saved.materials,
            build: saved.build,
            weapons: saved.weapons.clone(),
            items: saved.items.clone(),
            danger,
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

    fn finish(&mut self, won: bool, waves: u32, danger: u8) {
        let danger = danger.min(MAX_DANGER);
        let passed = won || self.endless;
        let cores = self.meta.record_run(waves, passed, danger);
        let daily = self.daily_active;
        if daily && self.daily_day != 0 {
            self.meta.record_daily(self.daily_day, waves);
        }
        let best = if daily { self.daily_best() } else { self.meta.best_at(danger) };
        self.results = Some(Results {
            won,
            waves,
            kills: self.kills,
            cores,
            best,
            danger,
            choice: false,
            daily,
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
        self.endless = false;
        self.locked = None;
        self.pick = Pick::None;
    }

    /// Writes the run as it will be found when the player comes back.
    fn snapshot(&mut self, with_offers: bool) {
        let Some(carry) = self.carry.as_ref() else {
            return;
        };
        let (offers, rerolls, repaired, locked) = match (&self.shop, with_offers) {
            (Some(shop), true) => (shop.offers.clone(), shop.rerolls, shop.repaired, None),
            _ => (Vec::new(), 0, false, self.locked),
        };
        self.saved = Some(RunSave {
            seed: self.seed,
            next_wave: self.next_wave,
            character: self.character,
            danger: carry.danger,
            hp: carry.hp,
            materials: carry.materials,
            build: carry.build,
            weapons: carry.weapons.clone(),
            items: carry.items.clone(),
            offers,
            locked,
            rerolls,
            repaired,
            daily: self.daily_active,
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
