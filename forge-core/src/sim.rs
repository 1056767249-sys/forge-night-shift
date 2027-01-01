//! One run of the game: the arena, the robot, the slag, and every rule that
//! plays out between them. No drawing and no input devices in here.

use crate::content::{
    danger_touch_mult, set_bonus, Build, Character, EnemyKind, SetBonus, WeaponId, WeaponInst,
    ARENA_H, ARENA_W, BASE_SPEED, DT, MAX_ENEMIES, PLAYER_RADIUS,
};
use crate::hazards::{self, Hazard, HazardKind};
use crate::heat::{Heat, BASE_COOLING, OVERHEAT_SPEED};
use crate::items::{self, item_totals, tag_bonus, ItemEffect, ItemId, ITEMS};
use crate::rng::Rng;
use crate::waves::{self, Scale, WaveDef, WaveKind};
use std::f32::consts::{PI, TAU};

const CELL: f32 = 80.0;
const GRID_W: usize = 20;
const GRID_H: usize = 15;
const BULLET_SPEED: f32 = 620.0;
const ENEMY_BULLET_SPEED: f32 = 175.0;
const PICKUP_SPEED: f32 = 340.0;
const SAWS_SPIN: f32 = 3.2;
const TOUCH_COOLDOWN: f32 = 0.6;
const HURT_GRACE: f32 = 0.3;
/// Chance a plain slag drops a healing weld-heart.
const HEART_DROP_CHANCE: f32 = 0.02;
/// How much of its health a weld-heart restores.
const HEART_HEAL: f32 = 0.15;
/// How far a Sparky's critical arc reaches for a second slag.
const ARC_CRIT_RANGE: f32 = 240.0;
/// What a crate gives when every item is already bolted on.
const CRATE_OVERFLOW_SCRAP: i32 = 15;
/// How many things a treasure wave scatters at its start.
const TREASURE_CRATES: usize = 2;
const TREASURE_HEARTS: usize = 1;
/// Longest a slag creature keeps burning after a fire weapon sets it alight.
const BURN_TIME: f32 = 2.4;
/// Longest a chill slows a slag creature down.
const CHILL_TIME: f32 = 1.8;
/// A chilled slag creature moves at this fraction of its speed.
const CHILL_SPEED: f32 = 0.58;
/// The Furnace Heart only yields a little of that slow.
const CHILL_BOSS_SPEED: f32 = 0.84;
/// Burn damage per second while a slag creature stands in a lava pool.
const LAVA_BURN: f32 = 9.0;
/// How long the vent and hurt animation poses are shown.
const VENT_ANIM_TIME: f32 = 0.30;
const HURT_ANIM_TIME: f32 = 0.26;
/// How long a creature holds its attack (lunge) pose.
const LUNGE_TIME: f32 = 0.22;
/// How long the emerge pose shows after a creature spawns.
pub const EMERGE_TIME: f32 = 0.34;

/// The burn a fire weapon applies, as a share of the hit's damage per second.
fn burn_power(weapon: WeaponId, damage: f32) -> f32 {
    match weapon {
        WeaponId::Torch => damage * 0.42,
        WeaponId::Flamer => damage * 0.34,
        WeaponId::Molotov => damage * 0.30,
        WeaponId::Beacon => damage * 0.22,
        WeaponId::SteamCannon => damage * 0.20,
        _ => 0.0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunState {
    Running,
    Cleared,
    Defeat,
    Victory,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Shoot { x: f32, y: f32, weapon: WeaponId },
    Slam { x: f32, y: f32, radius: f32, weapon: WeaponId },
    Swing { x: f32, y: f32, angle: f32, half: f32, range: f32, weapon: WeaponId },
    Blast { x: f32, y: f32, radius: f32, weapon: Option<WeaponId> },
    Arc { x0: f32, y0: f32, x1: f32, y1: f32 },
    ArcCrit { x0: f32, y0: f32, x1: f32, y1: f32 },
    Pulse { x: f32, y: f32, radius: f32, weapon: WeaponId },
    Beam { x0: f32, y0: f32, x1: f32, y1: f32, width: f32, weapon: WeaponId },
    Flame { x: f32, y: f32, angle: f32, half: f32, range: f32, weapon: WeaponId },
    /// What a projectile leaves where it lands, per weapon.
    Impact { x: f32, y: f32, weapon: WeaponId },
    Hit { x: f32, y: f32, crit: bool, killed: bool },
    Leech { x: f32, y: f32 },
    Dodged { x: f32, y: f32 },
    EnemyDied { x: f32, y: f32, kind: EnemyKind },
    EnemyShot { x: f32, y: f32 },
    PlayerHurt(f32),
    Vent { heat: f32, radius: f32 },
    Overheat,
    JamCleared,
    Pickup(i32),
    Healed { x: f32, y: f32, amount: f32 },
    ItemFound { x: f32, y: f32, item: ItemId },
    Sold(i32),
    Replaced,
    LockToggled,
    BossPhase(u8),
    WaveStart(u32),
    WaveCleared(u32),
    Victory,
    Defeat,
    Purchased,
    Merged,
    Denied,
    StatPicked,
    Unlock(crate::content::UnlockId),
}

/// What the player steers with during a wave.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaveInput {
    pub move_x: f32,
    pub move_y: f32,
    pub vent: bool,
}

/// What carries over from one wave to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    pub hp: f32,
    pub materials: i32,
    pub build: Build,
    pub weapons: Vec<WeaponInst>,
    pub items: Vec<ItemId>,
    pub danger: u8,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub facing: (f32, f32),
    /// True while the stick is held: the robot is walking this step.
    pub moving: bool,
    pub hp: f32,
    pub max_hp: f32,
    pub materials: i32,
    pub weapons: Vec<WeaponInst>,
    pub heat: Heat,
    pub hurt_cd: f32,
    /// Short timers that pick the vent and hurt animation frames.
    pub vent_anim: f32,
    pub hurt_anim: f32,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub id: u32,
    pub kind: EnemyKind,
    pub x: f32,
    pub y: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub radius: f32,
    pub speed: f32,
    pub touch: f32,
    pub armor: f32,
    pub touch_cd: f32,
    pub saw_cd: f32,
    pub flash: f32,
    pub shoot_cd: f32,
    pub heal_cd: f32,
    pub dash_cd: f32,
    pub dash: f32,
    pub phase: u8,
    pub dead: bool,
    pub elite: bool,
    /// Seconds since it spawned (drives the emerge pose).
    pub age: f32,
    /// Brief countdown after an attack (drives the lunge pose).
    pub lunge: f32,
    /// Seconds of burn left, and the damage per second it deals.
    pub burn: f32,
    pub burn_power: f32,
    /// Seconds of chill (slow) left.
    pub chill: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bullet {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub damage: f32,
    pub crit: bool,
    pub life: f32,
    pub weapon: WeaponId,
    /// How many more enemies it can pass through.
    pub pierce: u8,
    /// The last enemy it struck, so a piercing bolt cannot hit it twice.
    pub skip_id: u32,
}

/// Something thrown that bursts when it lands: a slag flask or a dropped anvil.
#[derive(Clone, Copy, Debug)]
pub struct Lob {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub t: f32,
    pub dur: f32,
    pub radius: f32,
    pub damage: f32,
    pub crit_chance: f32,
    pub weapon: WeaponId,
}

#[derive(Clone, Copy, Debug)]
pub struct EnemyBullet {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub damage: f32,
    pub life: f32,
}

/// What a pickup lying on the floor gives when the robot reaches it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickupKind {
    Scrap,
    Heart,
    Crate,
}

#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub value: i32,
    pub kind: PickupKind,
    pub taken: bool,
}

struct Grid {
    cells: Vec<Vec<usize>>,
}

impl Grid {
    fn new() -> Grid {
        Grid {
            cells: vec![Vec::new(); GRID_W * GRID_H],
        }
    }

    fn cell_of(x: f32, y: f32) -> (usize, usize) {
        let gx = ((x / CELL) as usize).min(GRID_W - 1);
        let gy = ((y / CELL) as usize).min(GRID_H - 1);
        (gx, gy)
    }

    fn rebuild(&mut self, enemies: &[Enemy]) {
        for cell in &mut self.cells {
            cell.clear();
        }
        for (index, enemy) in enemies.iter().enumerate() {
            if enemy.dead {
                continue;
            }
            let (gx, gy) = Grid::cell_of(enemy.x, enemy.y);
            self.cells[gy * GRID_W + gx].push(index);
        }
    }
}

pub struct Run {
    pub wave: u32,
    pub character: Character,
    pub build: Build,
    pub items: Vec<ItemId>,
    pub danger: u8,
    pub def: WaveDef,
    pub scale: Scale,
    pub state: RunState,
    pub time_left: f32,
    pub elapsed: f32,
    pub player: Player,
    pub enemies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    pub lobs: Vec<Lob>,
    pub enemy_bullets: Vec<EnemyBullet>,
    pub pickups: Vec<Pickup>,
    pub orbit: f32,
    pub hazards: Vec<Hazard>,
    pub kills: u32,
    pub boss_id: Option<u32>,
    bonus: SetBonus,
    /// Cached sum of every owned item's effect; rebuilt when an item arrives.
    effect: ItemEffect,
    mix: Vec<(EnemyKind, f32)>,
    budget: f32,
    interval: f32,
    spent: f32,
    spawn_timer: f32,
    next_id: u32,
    rng: Rng,
    grid: Grid,
    events: Vec<Event>,
    scratch: Vec<usize>,
}

/// Item set-bonus boosts grow the part of a set bonus above its baseline.
fn boosted_set_bonus(base: SetBonus, boost: f32) -> SetBonus {
    let k = 1.0 + boost;
    SetBonus {
        attack_speed: 1.0 + (base.attack_speed - 1.0) * k,
        damage: 1.0 + (base.damage - 1.0) * k,
        heat_gain: (1.0 - (1.0 - base.heat_gain) * k).max(0.35),
        crit: base.crit * k,
    }
}

impl Run {
    pub fn new(seed: u64, wave: u32, character: Character, carry: Carry) -> Run {
        let def = waves::wave_def(wave);
        let danger = carry.danger.min(crate::content::MAX_DANGER);
        let scale = waves::scale(wave, danger);
        let effect = item_totals(&carry.items);
        let max_hp = items::max_hp(&carry.build, &carry.items, character.def().hp);
        let bonus = boosted_set_bonus(set_bonus(&carry.weapons), effect.set_bonus);
        let budget = def.budget * waves::kind_budget_mult(def.kind) * waves::danger_budget(danger);
        let interval = (def.interval * waves::kind_interval_mult(def.kind)).max(0.08);
        let mut run = Run {
            wave,
            character,
            build: carry.build,
            items: carry.items,
            danger,
            def,
            scale,
            state: RunState::Running,
            time_left: def.duration,
            elapsed: 0.0,
            player: Player {
                x: ARENA_W / 2.0,
                y: ARENA_H / 2.0,
                facing: (1.0, 0.0),
                moving: false,
                hp: carry.hp.clamp(1.0, max_hp),
                max_hp,
                materials: carry.materials,
                weapons: carry.weapons,
                heat: Heat::default(),
                hurt_cd: 0.0,
                vent_anim: 0.0,
                hurt_anim: 0.0,
            },
            enemies: Vec::new(),
            bullets: Vec::new(),
            lobs: Vec::new(),
            enemy_bullets: Vec::new(),
            pickups: Vec::new(),
            orbit: 0.0,
            hazards: hazards::layout(seed, wave),
            kills: 0,
            boss_id: None,
            bonus,
            effect,
            mix: waves::mix(wave),
            budget,
            interval,
            spent: 0.0,
            spawn_timer: 1.0,
            next_id: 1,
            rng: Rng::new(seed),
            grid: Grid::new(),
            events: Vec::new(),
            scratch: Vec::new(),
        };
        run.events.push(Event::WaveStart(wave));
        for _ in 0..waves::elite_count(wave) {
            run.spawn_elite();
        }
        if def.kind == WaveKind::Treasure {
            run.scatter_treasure();
        }
        run
    }

    fn effect(&self) -> ItemEffect {
        self.effect
    }

    /// A carried gear set changes what every weapon does.
    fn damage_mult(&self) -> f32 {
        (self.build.damage_mult() * self.character.def().damage_mult * self.bonus.damage
            + self.effect().damage)
            .max(0.15)
    }

    fn attack_speed(&self) -> f32 {
        let heat_rate = if self.character == Character::Vulcan {
            1.0 + 0.5 * self.player.heat.value / 100.0
        } else {
            1.0
        };
        (self.build.attack_speed()
            * self.character.def().attack_speed
            * self.bonus.attack_speed
            * (1.0 + self.effect().attack_speed)
            * heat_rate)
            .max(0.2)
    }

    fn heat_gain_mult(&self) -> f32 {
        (self.build.heat_gain_mult()
            * self.character.def().heat_mult
            * self.bonus.heat_gain
            * (1.0 + self.effect().heat_gain))
            .max(0.1)
    }

    fn speed_mult(&self) -> f32 {
        (self.build.speed_mult() * self.character.def().speed_mult * (1.0 + self.effect().speed))
            .max(0.35)
    }

    fn armor(&self) -> f32 {
        let base = self.build.armor() + self.character.def().armor + self.effect().armor;
        if self.character == Character::Rigger {
            base * 2.0
        } else {
            base
        }
    }

    fn crit_chance(&self) -> f32 {
        (self.build.crit_chance()
            + self.character.def().crit
            + self.effect().crit
            + self.bonus.crit)
            .min(0.9)
    }

    fn dodge_chance(&self) -> f32 {
        (self.build.dodge_chance() + self.effect().dodge).min(0.6)
    }

    fn lifesteal_chance(&self) -> f32 {
        (self.build.lifesteal_chance() + self.effect().lifesteal).min(0.5)
    }

    fn regen(&self) -> f32 {
        self.build.regen() + self.effect().regen
    }

    fn pickup_range(&self) -> f32 {
        self.build.pickup_range() * (1.0 + self.effect().pickup_range)
    }

    fn material_mult(&self) -> f32 {
        self.build.material_mult() * (1.0 + self.effect().material)
    }

    fn luck_mult(&self) -> f32 {
        self.build.luck_mult() * (1.0 + 0.04 * self.effect().luck as f32)
    }

    fn vent_mult(&self) -> f32 {
        (self.build.vent_mult() * (1.0 + self.effect().vent)).max(0.2)
    }

    pub fn carry(&self) -> Carry {
        Carry {
            hp: self.player.hp,
            materials: self.player.materials,
            build: self.build,
            weapons: self.player.weapons.clone(),
            items: self.items.clone(),
            danger: self.danger,
        }
    }

    pub fn boss(&self) -> Option<&Enemy> {
        let id = self.boss_id?;
        self.enemies.iter().find(|enemy| enemy.id == id && !enemy.dead)
    }

    /// Plays one tick and hands back what happened in it.
    pub fn step(&mut self, input: WaveInput) -> Vec<Event> {
        if self.state == RunState::Running {
            self.elapsed += DT;
            if self.def.timed {
                self.time_left -= DT;
            }
            let cooling = BASE_COOLING
                * self.build.cooling_mult()
                * self.character.def().cooling
                * (1.0 + self.effect().cooling).max(0.25);
            if self.player.heat.tick(DT, cooling) {
                self.events.push(Event::JamCleared);
            }
            self.player.hurt_cd = (self.player.hurt_cd - DT).max(0.0);
            self.player.vent_anim = (self.player.vent_anim - DT).max(0.0);
            self.player.hurt_anim = (self.player.hurt_anim - DT).max(0.0);
            self.orbit += DT * SAWS_SPIN;

            self.move_player(input);
            self.update_hazards();
            let regen = self.regen() * DT;
            self.player.hp = (self.player.hp + regen).min(self.player.max_hp);

            self.spawn();
            self.tick_statuses();
            self.move_enemies();
            self.separate();
            if input.vent {
                self.vent();
            }
            self.fire_weapons();
            self.update_saws();
            self.update_lobs();
            self.update_bullets();
            self.touch_player();
            self.update_enemy_bullets();
            self.update_pickups();
            self.sweep();
        }
        std::mem::take(&mut self.events)
    }

    fn update_hazards(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let underfoot: Vec<Hazard> = self.hazards.iter()
            .filter(|h| hazards::covers(h, px, py, PLAYER_RADIUS))
            .copied()
            .collect();
        let mut push = (0.0, 0.0);
        for hazard in underfoot {
            match hazard.kind {
                HazardKind::Lava => {
                    self.player.heat.add(16.0 * DT);
                    self.hurt_player(7.0 * DT);
                }
                HazardKind::Conveyor => {
                    push.0 += hazard.dir.0 * 105.0 * DT;
                    push.1 += hazard.dir.1 * 105.0 * DT;
                }
                HazardKind::Coolant => {
                    self.player.heat.value = (self.player.heat.value - 26.0 * DT).max(0.0);
                }
            }
        }
        self.player.x = (self.player.x + push.0).clamp(PLAYER_RADIUS, ARENA_W - PLAYER_RADIUS);
        self.player.y = (self.player.y + push.1).clamp(PLAYER_RADIUS, ARENA_H - PLAYER_RADIUS);
        let belts: Vec<Hazard> = self.hazards.iter()
            .filter(|h| h.kind == HazardKind::Conveyor)
            .copied()
            .collect();
        let lava: Vec<Hazard> = self.hazards.iter()
            .filter(|h| h.kind == HazardKind::Lava)
            .copied()
            .collect();
        let coolant: Vec<Hazard> = self.hazards.iter()
            .filter(|h| h.kind == HazardKind::Coolant)
            .copied()
            .collect();
        let mut ignite = Vec::new();
        let mut chill = Vec::new();
        for (index, enemy) in self.enemies.iter_mut().enumerate() {
            if enemy.dead {
                continue;
            }
            for belt in &belts {
                if hazards::covers(belt, enemy.x, enemy.y, enemy.radius) {
                    enemy.x = (enemy.x + belt.dir.0 * 60.0 * DT)
                        .clamp(enemy.radius, ARENA_W - enemy.radius);
                    enemy.y = (enemy.y + belt.dir.1 * 60.0 * DT)
                        .clamp(enemy.radius, ARENA_H - enemy.radius);
                }
            }
            if lava.iter().any(|h| hazards::covers(h, enemy.x, enemy.y, enemy.radius)) {
                ignite.push(index);
            }
            if coolant.iter().any(|h| hazards::covers(h, enemy.x, enemy.y, enemy.radius)) {
                chill.push(index);
            }
        }
        // Lava scolds the slag that walks over it; coolant chills them.
        for index in ignite {
            self.ignite(index, LAVA_BURN);
        }
        for index in chill {
            self.chill_enemy(index, 0.5);
        }
    }

    /// Burns tick down and deal their damage per second, with no knockback
    /// and no hit flash; a slag creature cooked by the burn simply dies.
    fn tick_statuses(&mut self) {
        let burn_mult = 1.0 + self.effect().burn.max(0.0);
        let mut fatal = std::mem::take(&mut self.scratch);
        fatal.clear();
        for (index, enemy) in self.enemies.iter_mut().enumerate() {
            if enemy.dead || enemy.burn <= 0.0 {
                continue;
            }
            enemy.burn = (enemy.burn - DT).max(0.0);
            if enemy.burn <= 0.0 {
                enemy.burn_power = 0.0;
            }
            enemy.hp -= enemy.burn_power * burn_mult * DT;
            if enemy.hp <= 0.0 && !fatal.contains(&index) {
                fatal.push(index);
            }
        }
        for &index in fatal.iter() {
            if !self.enemies[index].dead {
                self.kill_enemy(index);
            }
        }
        fatal.clear();
        self.scratch = fatal;
    }

    /// Sets a slag creature alight: refreshes the timer and keeps the
    /// strongest burn it was hit with.
    fn ignite(&mut self, index: usize, power: f32) {
        let enemy = &mut self.enemies[index];
        if enemy.dead || power <= 0.0 {
            return;
        }
        enemy.burn = BURN_TIME.max(enemy.burn);
        enemy.burn_power = enemy.burn_power.max(power);
    }

    /// Chills a slag creature so it crawls for a moment.
    fn chill_enemy(&mut self, index: usize, time: f32) {
        let enemy = &mut self.enemies[index];
        if enemy.dead {
            return;
        }
        enemy.chill = time.max(enemy.chill);
    }

    fn move_player(&mut self, input: WaveInput) {
        let (mut mx, mut my) = (input.move_x, input.move_y);
        let length = mx.hypot(my);
        if length > 1.0 {
            mx /= length;
            my /= length;
        }
        self.player.moving = length > 0.05;
        if self.player.moving {
            self.player.facing = (mx / length.min(1.0), my / length.min(1.0));
        }
        let speed = BASE_SPEED * self.speed_mult();
        self.player.x += mx * speed * DT;
        self.player.y += my * speed * DT;
        self.player.x = self.player.x.clamp(PLAYER_RADIUS, ARENA_W - PLAYER_RADIUS);
        self.player.y = self.player.y.clamp(PLAYER_RADIUS, ARENA_H - PLAYER_RADIUS);
    }

    fn spawn(&mut self) {
        if self.def.boss && self.boss_id.is_none() {
            let (x, y) = waves::boss_spawn_point(self.player.x, self.player.y);
            self.boss_id = Some(self.spawn_enemy_at(EnemyKind::Boss, x, y));
            self.events.push(Event::BossPhase(0));
        }
        self.spawn_timer -= DT;
        if self.spawn_timer > 0.0
            || self.spent >= self.budget
            || self.enemies.len() >= MAX_ENEMIES
        {
            return;
        }
        self.spawn_timer += self.interval;
        let kind = waves::pick_kind(&mut self.rng, &self.mix);
        let (x, y) = waves::spawn_point(&mut self.rng, self.player.x, self.player.y);
        self.spawn_enemy_at(kind, x, y);
        self.spent += kind.def().cost;
    }

    fn spawn_enemy_at(&mut self, kind: EnemyKind, x: f32, y: f32) -> u32 {
        self.spawn_enemy(kind, x, y, false)
    }

    fn spawn_elite(&mut self) {
        let kind = waves::pick_kind(&mut self.rng, &self.mix);
        let (x, y) = waves::spawn_point(&mut self.rng, self.player.x, self.player.y);
        self.spawn_enemy(kind, x, y, true);
    }

    fn spawn_enemy(&mut self, kind: EnemyKind, x: f32, y: f32, elite: bool) -> u32 {
        let def = kind.def();
        let elite = elite && kind != EnemyKind::Boss;
        let hp = if kind == EnemyKind::Boss {
            def.hp * waves::endless_boss_hp(self.wave)
        } else {
            def.hp * self.scale.hp * if elite { 6.0 } else { 1.0 }
        };
        let touch = if kind == EnemyKind::Boss {
            def.touch * if self.wave > crate::content::LAST_WAVE {
                self.scale.touch / waves::scale(crate::content::LAST_WAVE, 0).touch
            } else {
                danger_touch_mult(self.danger)
            }
        } else {
            def.touch * self.scale.touch * if elite { 1.5 } else { 1.0 }
        };
        let id = self.next_id;
        self.next_id += 1;
        self.enemies.push(Enemy {
            id,
            kind,
            x,
            y,
            hp,
            max_hp: hp,
            radius: if elite { def.radius * 1.45 } else { def.radius },
            speed: def.speed * if elite { 0.9 } else { 1.0 },
            touch,
            armor: def.armor,
            touch_cd: 0.0,
            saw_cd: 0.0,
            flash: 0.0,
            shoot_cd: 1.5 + self.rng.unit() * 1.5,
            heal_cd: 0.5,
            dash_cd: 6.0,
            dash: 0.0,
            phase: 0,
            dead: false,
            elite,
            age: 0.0,
            lunge: 0.0,
            burn: 0.0,
            burn_power: 0.0,
            chill: 0.0,
        });
        id
    }

    fn move_enemies(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let chill_boost = 1.0 + self.effect().chill.max(0.0);
        for enemy in &mut self.enemies {
            if enemy.dead {
                continue;
            }
            enemy.age += DT;
            enemy.touch_cd = (enemy.touch_cd - DT).max(0.0);
            enemy.saw_cd = (enemy.saw_cd - DT).max(0.0);
            enemy.flash = (enemy.flash - DT).max(0.0);
            enemy.lunge = (enemy.lunge - DT).max(0.0);
            enemy.chill = (enemy.chill - DT).max(0.0);
            enemy.shoot_cd -= DT;
            enemy.heal_cd -= DT;
            enemy.dash_cd -= DT;
            enemy.dash = (enemy.dash - DT).max(0.0);

            let dx = px - enemy.x;
            let dy = py - enemy.y;
            let distance = dx.hypot(dy).max(1.0);
            let (ux, uy) = (dx / distance, dy / distance);
            let (mut mx, mut my) = (ux, uy);
            let mut speed = enemy.speed;
            if enemy.chill > 0.0 {
                let base = if enemy.kind == EnemyKind::Boss { CHILL_BOSS_SPEED } else { CHILL_SPEED };
                speed *= (1.0 - (1.0 - base) * chill_boost).clamp(0.2, 1.0);
            }
            match enemy.kind {
                EnemyKind::Molten => {
                    if distance < 170.0 {
                        (mx, my) = (-ux, -uy);
                    } else if distance < 260.0 {
                        (mx, my) = (-uy, ux);
                    }
                }
                EnemyKind::Boss if enemy.dash > 0.0 => speed *= 3.2,
                _ => {}
            }
            enemy.x = (enemy.x + mx * speed * DT).clamp(enemy.radius, ARENA_W - enemy.radius);
            enemy.y = (enemy.y + my * speed * DT).clamp(enemy.radius, ARENA_H - enemy.radius);
        }
        self.enemy_actions();
    }

    fn enemy_actions(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        for index in 0..self.enemies.len() {
            if self.enemies[index].dead {
                continue;
            }
            let kind = self.enemies[index].kind;
            let (x, y) = (self.enemies[index].x, self.enemies[index].y);
            let dx = px - x;
            let dy = py - y;
            let distance = dx.hypot(dy).max(1.0);
            match kind {
                EnemyKind::Molten => {
                    if self.enemies[index].shoot_cd <= 0.0 && distance < 520.0 {
                        let damage = self.enemies[index].touch * 0.8;
                        self.enemies[index].shoot_cd = 2.4;
                        self.enemies[index].lunge = LUNGE_TIME;
                        self.enemy_bullets.push(EnemyBullet {
                            x,
                            y,
                            vx: dx / distance * ENEMY_BULLET_SPEED,
                            vy: dy / distance * ENEMY_BULLET_SPEED,
                            radius: 7.0,
                            damage,
                            life: 4.5,
                        });
                        self.events.push(Event::EnemyShot { x, y });
                    }
                }
                EnemyKind::Ember => {
                    if self.enemies[index].heal_cd <= 0.0 {
                        self.enemies[index].heal_cd = 0.5;
                        for other in &mut self.enemies {
                            if other.dead || other.kind == EnemyKind::Boss {
                                continue;
                            }
                            if (other.x - x).hypot(other.y - y) < 130.0 {
                                other.hp = (other.hp + other.max_hp * 0.03).min(other.max_hp);
                            }
                        }
                    }
                }
                EnemyKind::Boss => self.boss_actions(index, x, y),
                _ => {}
            }
        }
    }

    fn boss_actions(&mut self, index: usize, x: f32, y: f32) {
        let hp_fraction = self.enemies[index].hp / self.enemies[index].max_hp;
        let phase = if hp_fraction > 0.66 {
            0
        } else if hp_fraction > 0.33 {
            1
        } else {
            2
        };
        if phase != self.enemies[index].phase {
            self.enemies[index].phase = phase;
            self.enemies[index].shoot_cd = 1.0;
            self.enemies[index].dash_cd = 2.0;
            self.events.push(Event::BossPhase(phase));
            let adds: &[EnemyKind] = if phase == 1 {
                &[EnemyKind::Slag; 4]
            } else {
                &[EnemyKind::Spark; 6]
            };
            for (n, kind) in adds.iter().enumerate() {
                let angle = TAU * n as f32 / adds.len() as f32;
                let ax = (x + angle.cos() * 90.0).clamp(40.0, ARENA_W - 40.0);
                let ay = (y + angle.sin() * 90.0).clamp(40.0, ARENA_H - 40.0);
                self.spawn_enemy_at(*kind, ax, ay);
            }
        }

        if self.enemies[index].shoot_cd <= 0.0 {
            let (count, gap) = match phase {
                0 => (14, 5.0),
                1 => (18, 4.0),
                _ => (22, 3.0),
            };
            self.enemies[index].shoot_cd = gap;
            let offset = self.rng.unit() * TAU;
            let damage = self.enemies[index].touch * 0.6;
            for n in 0..count {
                let angle = offset + TAU * n as f32 / count as f32;
                self.enemy_bullets.push(EnemyBullet {
                    x,
                    y,
                    vx: angle.cos() * 150.0,
                    vy: angle.sin() * 150.0,
                    radius: 7.0,
                    damage,
                    life: 6.0,
                });
            }
            self.events.push(Event::EnemyShot { x, y });
        }

        let distance = (self.player.x - x).hypot(self.player.y - y);
        if phase >= 1 && self.enemies[index].dash_cd <= 0.0 && distance > 120.0 {
            self.enemies[index].dash_cd = if phase == 1 { 7.0 } else { 5.0 };
            self.enemies[index].dash = 0.7;
            self.enemies[index].lunge = LUNGE_TIME;
        }
    }

    fn separate(&mut self) {
        self.grid.rebuild(&self.enemies);
        let grid = &self.grid;
        let enemies = &mut self.enemies;
        for i in 0..enemies.len() {
            if enemies[i].dead {
                continue;
            }
            let (gx, gy) = Grid::cell_of(enemies[i].x, enemies[i].y);
            for cy in gy.saturating_sub(1)..=(gy + 1).min(GRID_H - 1) {
                for cx in gx.saturating_sub(1)..=(gx + 1).min(GRID_W - 1) {
                    for &j in &grid.cells[cy * GRID_W + cx] {
                        if j <= i || enemies[j].dead {
                            continue;
                        }
                        let dx = enemies[j].x - enemies[i].x;
                        let dy = enemies[j].y - enemies[i].y;
                        let min = enemies[i].radius + enemies[j].radius;
                        let d2 = dx * dx + dy * dy;
                        if d2 >= min * min {
                            continue;
                        }
                        let d = d2.sqrt().max(0.01);
                        let push = min - d;
                        let (ux, uy) = (dx / d, dy / d);
                        let share_i = enemies[j].radius / min;
                        let share_j = 1.0 - share_i;
                        enemies[i].x -= ux * push * share_i;
                        enemies[i].y -= uy * push * share_i;
                        enemies[j].x += ux * push * share_j;
                        enemies[j].y += uy * push * share_j;
                    }
                }
            }
        }
        for enemy in enemies.iter_mut() {
            enemy.x = enemy.x.clamp(enemy.radius, ARENA_W - enemy.radius);
            enemy.y = enemy.y.clamp(enemy.radius, ARENA_H - enemy.radius);
        }
    }

    fn vent(&mut self) {
        if !self.player.heat.can_vent() {
            return;
        }
        let power = self.vent_mult();
        let released = self.player.heat.vent(power);
        self.player.vent_anim = VENT_ANIM_TIME;
        if self.character == Character::Welder {
            self.player.heat.overdrive *= 2.0;
        }
        let radius = (90.0 + 1.6 * released) * power.sqrt();
        let damage = (15.0 + 0.9 * released) * power;
        let (px, py) = (self.player.x, self.player.y);
        if self.character == Character::Mender {
            let healed = (2.0 + released * 0.06).min(self.player.max_hp - self.player.hp);
            if healed > 0.0 {
                self.player.hp += healed;
                self.events.push(Event::Healed { x: px, y: py - 16.0, amount: healed });
            }
        }
        self.player.hurt_cd = self.player.hurt_cd.max(0.4);

        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.clear();
        for (index, enemy) in self.enemies.iter().enumerate() {
            if !enemy.dead && (enemy.x - px).hypot(enemy.y - py) < radius + enemy.radius {
                scratch.push(index);
            }
        }
        for index in scratch.iter().copied() {
            let dx = self.enemies[index].x - px;
            let dy = self.enemies[index].y - py;
            let distance = dx.hypot(dy).max(1.0);
            let crit = self.rng.chance(self.crit_chance());
            self.hit_enemy(index, damage, crit, dx / distance * 34.0, dy / distance * 34.0);
            // The blast of steam also leaves the survivors shivering.
            self.chill_enemy(index, CHILL_TIME * 0.75);
        }
        scratch.clear();
        self.scratch = scratch;

        self.enemy_bullets
            .retain(|bullet| (bullet.x - px).hypot(bullet.y - py) > radius);
        self.events.push(Event::Vent {
            heat: released,
            radius,
        });
    }

    fn fire_weapons(&mut self) {
        let overheat_speed = if self.player.heat.is_overheated() {
            OVERHEAT_SPEED
        } else {
            1.0
        };
        let rate =
            self.attack_speed() * self.player.heat.overdrive_speed() * overheat_speed;
        let jammed = self.player.heat.is_jammed();
        for index in 0..self.player.weapons.len() {
            let id = {
                let weapon = &mut self.player.weapons[index];
                weapon.cd -= DT * rate;
                weapon.id
            };
            if id == WeaponId::Saw {
                continue;
            }
            if jammed || self.player.weapons[index].cd > 0.0 {
                continue;
            }
            let fired = self.fire(index);
            let weapon = &mut self.player.weapons[index];
            weapon.cd = if fired {
                weapon.id.def().cooldown
            } else {
                weapon.cd.min(0.0)
            };
        }
    }

    fn fire(&mut self, slot: usize) -> bool {
        let Some(weapon) = self.player.weapons.get(slot).copied() else {
            return false;
        };
        let (id, level) = (weapon.id, weapon.level);
        let def = id.def();
        let (px, py) = (self.player.x, self.player.y);
        // Every shot leaves the hovering weapon itself, not the robot's middle.
        let (ox, oy) = crate::ring::hover(self, slot, true)
            .map_or((px, py), |hover| (hover.x, hover.y));
        // How far the weapon floats from the robot; reach stays counted from
        // the robot so a muzzle ahead of the body never shortens a shot.
        let reach = (ox - px).hypot(oy - py);
        let effect = self.effect();
        let tag = (1.0 + tag_bonus(&effect, def.tag)).max(0.1);
        let damage = id.damage_at(level)
            * self.damage_mult()
            * tag
            * self.player.heat.overdrive_damage();
        let crit_chance = self.crit_chance();

        match id {
            WeaponId::Hammer | WeaponId::Grinder => {
                let radius = id.reach_at(level);
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if !enemy.dead && (enemy.x - px).hypot(enemy.y - py) < radius + enemy.radius {
                        targets.push(index);
                    }
                }
                if targets.is_empty() {
                    self.scratch = targets;
                    return false;
                }
                self.events.push(Event::Slam {
                    x: px,
                    y: py,
                    radius,
                    weapon: id,
                });
                for index in targets.iter().copied() {
                    let dx = self.enemies[index].x - px;
                    let dy = self.enemies[index].y - py;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.hit_enemy(index, damage, crit, dx / distance * 22.0, dy / distance * 22.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
            WeaponId::Rivet | WeaponId::Cryo => {
                let targets = self.nearest_targets(px, py, def.range, id.count_at(level));
                if targets.is_empty() {
                    return false;
                }
                for (n, &index) in targets.iter().enumerate() {
                    let mut dx = self.enemies[index].x - ox;
                    let mut dy = self.enemies[index].y - oy;
                    if n > 0 {
                        let spread = 0.14 * (n as f32 + 1.0) / 2.0 * if n % 2 == 0 { 1.0 } else { -1.0 };
                        let (sin, cos) = spread.sin_cos();
                        (dx, dy) = (dx * cos - dy * sin, dx * sin + dy * cos);
                    }
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.bullets.push(Bullet {
                        x: ox,
                        y: oy,
                        vx: dx / distance * BULLET_SPEED,
                        vy: dy / distance * BULLET_SPEED,
                        radius: 5.0,
                        damage,
                        crit,
                        life: (def.range + reach) / BULLET_SPEED,
                        weapon: id,
                        pierce: 0,
                        skip_id: 0,
                    });
                    self.add_heat(def.heat);
                }
                self.events.push(Event::Shoot { x: ox, y: oy, weapon: id });
                true
            }
            WeaponId::Torch => {
                let Some(index) = self.nearest_target(px, py, def.range) else {
                    return false;
                };
                let dx = self.enemies[index].x - ox;
                let dy = self.enemies[index].y - oy;
                let distance = dx.hypot(dy).max(1.0);
                let (ux, uy) = (dx / distance, dy / distance);
                let length = id.reach_at(level) + reach;
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if enemy.dead {
                        continue;
                    }
                    let along = (enemy.x - ox) * ux + (enemy.y - oy) * uy;
                    let across = ((enemy.x - ox) * uy - (enemy.y - oy) * ux).abs();
                    if along > -enemy.radius
                        && along < length + enemy.radius
                        && across < 14.0 + enemy.radius
                    {
                        targets.push(index);
                    }
                }
                self.events.push(Event::Beam {
                    x0: ox,
                    y0: oy,
                    x1: ox + ux * length,
                    y1: oy + uy * length,
                    width: 14.0,
                    weapon: id,
                });
                for index in targets.iter().copied() {
                    let crit = self.rng.chance(crit_chance);
                    self.ignite(index, burn_power(id, damage));
                    self.hit_enemy(index, damage, crit, ux * 2.0, uy * 2.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
            WeaponId::Flamer => {
                let reach_at = id.reach_at(level);
                let range = reach_at + reach;
                let facing = self.player.facing;
                let (ux, uy) = match self.nearest_target(px, py, reach_at * 1.4) {
                    Some(index) => {
                        let dx = self.enemies[index].x - ox;
                        let dy = self.enemies[index].y - oy;
                        let distance = dx.hypot(dy).max(1.0);
                        (dx / distance, dy / distance)
                    }
                    None => facing,
                };
                let half = 0.44;
                let angle = uy.atan2(ux);
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if enemy.dead {
                        continue;
                    }
                    let dx = enemy.x - ox;
                    let dy = enemy.y - oy;
                    let distance = dx.hypot(dy);
                    if distance > range + enemy.radius {
                        continue;
                    }
                    let mut delta = dy.atan2(dx) - angle;
                    while delta > std::f32::consts::PI {
                        delta -= TAU;
                    }
                    while delta < -std::f32::consts::PI {
                        delta += TAU;
                    }
                    let touching = (enemy.x - px).hypot(enemy.y - py) < enemy.radius + PLAYER_RADIUS;
                    if delta.abs() < half + 0.15 || touching {
                        targets.push(index);
                    }
                }
                if targets.is_empty() {
                    self.scratch = targets;
                    return false;
                }
                self.events.push(Event::Flame {
                    x: ox,
                    y: oy,
                    angle,
                    half,
                    range,
                    weapon: id,
                });
                for index in targets.iter().copied() {
                    let crit = self.rng.chance(crit_chance);
                    self.ignite(index, burn_power(id, damage));
                    self.hit_enemy(index, damage, crit, ux * 3.0, uy * 3.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
            WeaponId::Rail | WeaponId::Pulse => {
                let targets = self.nearest_targets(px, py, def.range, id.count_at(level));
                if targets.is_empty() {
                    return false;
                }
                for &index in &targets {
                    let dx = self.enemies[index].x - ox;
                    let dy = self.enemies[index].y - oy;
                    let distance = dx.hypot(dy).max(1.0);
                    let (ux, uy) = (dx / distance, dy / distance);
                    let length = id.reach_at(level) + reach;
                    let mut hits = std::mem::take(&mut self.scratch);
                    hits.clear();
                    for (index, enemy) in self.enemies.iter().enumerate() {
                        if enemy.dead {
                            continue;
                        }
                        let along = (enemy.x - ox) * ux + (enemy.y - oy) * uy;
                        let across = ((enemy.x - ox) * uy - (enemy.y - oy) * ux).abs();
                        if along > 0.0 && along < length + enemy.radius && across < 18.0 + enemy.radius {
                            hits.push(index);
                        }
                    }
                    self.events.push(Event::Beam {
                        x0: ox,
                        y0: oy,
                        x1: ox + ux * length,
                        y1: oy + uy * length,
                        width: 18.0,
                        weapon: id,
                    });
                    for index in hits.iter().copied() {
                        let crit = self.rng.chance(crit_chance);
                        self.hit_enemy(index, damage, crit, ux * 16.0, uy * 16.0);
                    }
                    hits.clear();
                    self.scratch = hits;
                    self.add_heat(def.heat);
                }
                true
            }
            WeaponId::Saw => false,
            WeaponId::Wrench => {
                let range = id.reach_at(level);
                let (ux, uy) = match self.nearest_target(px, py, range * 1.3) {
                    Some(index) => {
                        let dx = self.enemies[index].x - px;
                        let dy = self.enemies[index].y - py;
                        let distance = dx.hypot(dy).max(1.0);
                        (dx / distance, dy / distance)
                    }
                    None => self.player.facing,
                };
                let half = 1.0;
                let angle = uy.atan2(ux);
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if enemy.dead {
                        continue;
                    }
                    let dx = enemy.x - px;
                    let dy = enemy.y - py;
                    let distance = dx.hypot(dy);
                    if distance > range + enemy.radius {
                        continue;
                    }
                    let mut delta = dy.atan2(dx) - angle;
                    while delta > PI {
                        delta -= TAU;
                    }
                    while delta < -PI {
                        delta += TAU;
                    }
                    if delta.abs() < half + 0.12 || distance < enemy.radius + PLAYER_RADIUS {
                        targets.push(index);
                    }
                }
                if targets.is_empty() {
                    self.scratch = targets;
                    return false;
                }
                self.events.push(Event::Swing {
                    x: px,
                    y: py,
                    angle,
                    half,
                    range,
                    weapon: id,
                });
                for index in targets.iter().copied() {
                    let dx = self.enemies[index].x - px;
                    let dy = self.enemies[index].y - py;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.hit_enemy(index, damage, crit, dx / distance * 26.0, dy / distance * 26.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
            WeaponId::Nailgun | WeaponId::Tesla => {
                let Some(index) = self.nearest_target(px, py, def.range) else {
                    return false;
                };
                let dx = self.enemies[index].x - ox;
                let dy = self.enemies[index].y - oy;
                let distance = dx.hypot(dy).max(1.0);
                let base = (dy / distance).atan2(dx / distance);
                let count = id.count_at(level);
                let fan = 0.7;
                let speed = 600.0;
                for n in 0..count {
                    let spread = if count > 1 {
                        (n as f32 / (count - 1) as f32 - 0.5) * fan
                    } else {
                        0.0
                    };
                    let angle = base + spread;
                    let crit = self.rng.chance(crit_chance);
                    self.bullets.push(Bullet {
                        x: ox,
                        y: oy,
                        vx: angle.cos() * speed,
                        vy: angle.sin() * speed,
                        radius: 4.0,
                        damage,
                        crit,
                        life: (def.range + reach) / speed,
                        weapon: id,
                        pierce: 0,
                        skip_id: 0,
                    });
                    self.add_heat(def.heat);
                }
                self.events.push(Event::Shoot { x: ox, y: oy, weapon: id });
                true
            }
            WeaponId::Harpoon => {
                let targets = self.nearest_targets(px, py, def.range, id.count_at(level));
                if targets.is_empty() {
                    return false;
                }
                let speed = 540.0;
                let pierce = 1 + level.saturating_sub(1) / 2;
                for &index in &targets {
                    let dx = self.enemies[index].x - ox;
                    let dy = self.enemies[index].y - oy;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.bullets.push(Bullet {
                        x: ox,
                        y: oy,
                        vx: dx / distance * speed,
                        vy: dy / distance * speed,
                        radius: 7.0,
                        damage,
                        crit,
                        life: (def.range + reach) / speed,
                        weapon: id,
                        pierce,
                        skip_id: 0,
                    });
                    self.add_heat(def.heat);
                }
                self.events.push(Event::Shoot { x: ox, y: oy, weapon: id });
                true
            }
            WeaponId::Drill => {
                let radius = id.reach_at(level);
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if !enemy.dead && (enemy.x - px).hypot(enemy.y - py) < radius + enemy.radius {
                        targets.push(index);
                    }
                }
                if targets.is_empty() {
                    self.scratch = targets;
                    return false;
                }
                self.events.push(Event::Pulse {
                    x: px,
                    y: py,
                    radius,
                    weapon: id,
                });
                for index in targets.iter().copied() {
                    let dx = self.enemies[index].x - px;
                    let dy = self.enemies[index].y - py;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.hit_enemy(index, damage, crit, dx / distance * 8.0, dy / distance * 8.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
            WeaponId::Molotov | WeaponId::Beacon => {
                let targets = self.nearest_targets(px, py, def.range, id.count_at(level));
                if targets.is_empty() {
                    return false;
                }
                for &index in &targets {
                    let (tx, ty) = (self.enemies[index].x, self.enemies[index].y);
                    self.lobs.push(Lob {
                        x0: ox,
                        y0: oy,
                        x1: tx,
                        y1: ty,
                        t: 0.0,
                        dur: 0.4,
                        radius: 85.0,
                        damage,
                        crit_chance,
                        weapon: id,
                    });
                    self.add_heat(def.heat);
                }
                true
            }
            WeaponId::Anvil => {
                let Some(index) = self.nearest_target(px, py, def.range) else {
                    return false;
                };
                let (tx, ty) = (self.enemies[index].x, self.enemies[index].y);
                self.lobs.push(Lob {
                    x0: ox,
                    y0: oy,
                    x1: tx,
                    y1: ty,
                    t: 0.0,
                    dur: 0.7,
                    radius: 140.0,
                    damage,
                    crit_chance,
                    weapon: id,
                });
                self.add_heat(def.heat);
                true
            }
            WeaponId::ArcWelder => {
                let Some(first) = self.nearest_target(px, py, def.range) else {
                    return false;
                };
                let jumps = id.count_at(level);
                let mut chain: Vec<(usize, f32, f32)> = Vec::with_capacity(jumps as usize);
                let mut hit: Vec<usize> = Vec::with_capacity(jumps as usize);
                let mut last = first;
                hit.push(first);
                chain.push((first, ox, oy));
                while (hit.len() as u8) < jumps {
                    let (lx, ly) = (self.enemies[last].x, self.enemies[last].y);
                    let mut next: Option<(f32, usize)> = None;
                    for (index, enemy) in self.enemies.iter().enumerate() {
                        if enemy.dead || hit.contains(&index) {
                            continue;
                        }
                        let d = (enemy.x - lx).hypot(enemy.y - ly);
                        if d < 170.0 + enemy.radius && next.map_or(true, |(best, _)| d < best) {
                            next = Some((d, index));
                        }
                    }
                    match next {
                        Some((_, index)) => {
                            hit.push(index);
                            chain.push((index, lx, ly));
                            last = index;
                        }
                        None => break,
                    }
                }
                for &(index, from_x, from_y) in &chain {
                    let (x, y) = (self.enemies[index].x, self.enemies[index].y);
                    self.events.push(Event::Arc {
                        x0: from_x,
                        y0: from_y,
                        x1: x,
                        y1: y,
                    });
                    let dx = x - from_x;
                    let dy = y - from_y;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.hit_enemy(index, damage, crit, dx / distance * 4.0, dy / distance * 4.0);
                    self.add_heat(def.heat);
                }
                true
            }
            WeaponId::SteamCannon => {
                let reach_at = id.reach_at(level);
                let range = reach_at + reach;
                let facing = self.player.facing;
                let (ux, uy) = match self.nearest_target(px, py, reach_at * 1.4) {
                    Some(index) => {
                        let dx = self.enemies[index].x - ox;
                        let dy = self.enemies[index].y - oy;
                        let distance = dx.hypot(dy).max(1.0);
                        (dx / distance, dy / distance)
                    }
                    None => facing,
                };
                let half = 0.8;
                let angle = uy.atan2(ux);
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if enemy.dead {
                        continue;
                    }
                    let dx = enemy.x - ox;
                    let dy = enemy.y - oy;
                    let distance = dx.hypot(dy);
                    if distance > range + enemy.radius {
                        continue;
                    }
                    let mut delta = dy.atan2(dx) - angle;
                    while delta > PI {
                        delta -= TAU;
                    }
                    while delta < -PI {
                        delta += TAU;
                    }
                    let touching = (enemy.x - px).hypot(enemy.y - py) < enemy.radius + PLAYER_RADIUS;
                    if delta.abs() < half + 0.15 || touching {
                        targets.push(index);
                    }
                }
                if targets.is_empty() {
                    self.scratch = targets;
                    return false;
                }
                self.events.push(Event::Flame {
                    x: ox,
                    y: oy,
                    angle,
                    half,
                    range,
                    weapon: id,
                });
                for index in targets.iter().copied() {
                    let dx = self.enemies[index].x - ox;
                    let dy = self.enemies[index].y - oy;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.ignite(index, burn_power(id, damage));
                    self.hit_enemy(index, damage, crit, dx / distance * 30.0, dy / distance * 30.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
        }
    }

    fn update_saws(&mut self) {
        let Some(weapon) = self
            .player
            .weapons
            .iter()
            .find(|weapon| weapon.id == WeaponId::Saw)
            .copied()
        else {
            return;
        };
        if self.player.heat.is_jammed() {
            return;
        }
        let def = weapon.id.def();
        let damage = weapon.id.damage_at(weapon.level)
            * self.damage_mult()
            * (1.0 + tag_bonus(&self.effect(), def.tag)).max(0.1)
            * self.player.heat.overdrive_damage();
        let count = weapon.id.count_at(weapon.level);
        let reach = weapon.id.reach_at(weapon.level);
        let (px, py) = (self.player.x, self.player.y);
        let crit_chance = self.crit_chance();
        let mut hits = std::mem::take(&mut self.scratch);
        for n in 0..count {
            let angle = self.orbit + TAU * n as f32 / count as f32;
            let (bx, by) = (px + angle.cos() * reach, py + angle.sin() * reach);
            hits.clear();
            for (index, enemy) in self.enemies.iter().enumerate() {
                if !enemy.dead
                    && enemy.saw_cd <= 0.0
                    && (enemy.x - bx).hypot(enemy.y - by) < 16.0 + enemy.radius
                {
                    hits.push(index);
                }
            }
            for index in hits.iter().copied() {
                self.enemies[index].saw_cd = def.cooldown;
                let crit = self.rng.chance(crit_chance);
                self.hit_enemy(index, damage, crit, angle.cos() * 8.0, angle.sin() * 8.0);
                self.add_heat(def.heat);
            }
        }
        hits.clear();
        self.scratch = hits;
    }

    fn nearest_target(&self, x: f32, y: f32, range: f32) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (index, enemy) in self.enemies.iter().enumerate() {
            if enemy.dead {
                continue;
            }
            let d2 = (enemy.x - x).powi(2) + (enemy.y - y).powi(2);
            if d2 > range * range {
                continue;
            }
            if best.map(|(best_d2, _)| d2 < best_d2).unwrap_or(true) {
                best = Some((d2, index));
            }
        }
        best.map(|(_, index)| index)
    }

    fn nearest_targets(&self, x: f32, y: f32, range: f32, count: u8) -> Vec<usize> {
        let mut found: Vec<(f32, usize)> = self
            .enemies
            .iter()
            .enumerate()
            .filter(|(_, enemy)| !enemy.dead)
            .map(|(index, enemy)| ((enemy.x - x).powi(2) + (enemy.y - y).powi(2), index))
            .filter(|(d2, _)| *d2 <= range * range)
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
            .into_iter()
            .take(count as usize)
            .map(|(_, index)| index)
            .collect()
    }

    fn add_heat(&mut self, amount: f32) {
        let gain = amount * self.heat_gain_mult();
        let filled = if self.character == Character::Stoker {
            self.player.heat.add_banked(gain)
        } else {
            self.player.heat.add(gain)
        };
        if filled {
            self.events.push(Event::Overheat);
        }
    }

    fn nearest_target_other(&self, x: f32, y: f32, range: f32, skip: usize) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (index, enemy) in self.enemies.iter().enumerate() {
            if index == skip || enemy.dead {
                continue;
            }
            let d2 = (enemy.x - x).powi(2) + (enemy.y - y).powi(2);
            if d2 > range * range {
                continue;
            }
            if best.map_or(true, |(best_d2, _)| d2 < best_d2) {
                best = Some((d2, index));
            }
        }
        best.map(|(_, index)| index)
    }

    fn hit_enemy(&mut self, index: usize, raw: f32, crit: bool, kx: f32, ky: f32) {
        if self.enemies[index].dead {
            return;
        }
        let damage = if crit { raw * 2.0 } else { raw };
        let dealt = (damage - self.enemies[index].armor).max(damage * 0.25);
        let (x, y) = (self.enemies[index].x, self.enemies[index].y);
        let weight = 13.0 / self.enemies[index].radius;
        let enemy = &mut self.enemies[index];
        enemy.hp -= dealt;
        enemy.flash = 0.12;
        enemy.x = (enemy.x + kx * weight).clamp(enemy.radius, ARENA_W - enemy.radius);
        enemy.y = (enemy.y + ky * weight).clamp(enemy.radius, ARENA_H - enemy.radius);
        let killed = enemy.hp <= 0.0;
        self.events.push(Event::Hit {
            x,
            y,
            crit,
            killed,
        });
        if crit && self.character == Character::Sparky {
            if let Some(other) = self.nearest_target_other(x, y, ARC_CRIT_RANGE, index) {
                let (ox, oy) = (self.enemies[other].x, self.enemies[other].y);
                self.events.push(Event::ArcCrit {
                    x0: x,
                    y0: y,
                    x1: ox,
                    y1: oy,
                });
                let dx = ox - x;
                let dy = oy - y;
                let distance = dx.hypot(dy).max(1.0);
                self.hit_enemy(other, raw * 0.5, false, dx / distance * 10.0, dy / distance * 10.0);
            }
        }
        if self.player.hp <= self.player.max_hp
            && self.rng.chance(self.lifesteal_chance())
        {
            self.player.hp = (self.player.hp + 1.0).min(self.player.max_hp);
            self.events.push(Event::Leech {
                x: self.player.x,
                y: self.player.y - 16.0,
            });
        }
        if killed {
            let sapper = self.character == Character::Sapper;
            let (sx, sy) = (x, y);
            self.kill_enemy(index);
            if sapper {
                let radius = 78.0;
                self.events.push(Event::Blast { x: sx, y: sy, radius, weapon: None });
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (i, enemy) in self.enemies.iter().enumerate() {
                    if !enemy.dead && (enemy.x - sx).hypot(enemy.y - sy) < radius + enemy.radius {
                        targets.push(i);
                    }
                }
                for i in targets.iter().copied() {
                    let dx = self.enemies[i].x - sx;
                    let dy = self.enemies[i].y - sy;
                    let distance = dx.hypot(dy).max(1.0);
                    self.hit_enemy(i, 11.0, false, dx / distance * 12.0, dy / distance * 12.0);
                }
                targets.clear();
                self.scratch = targets;
            }
        }
    }

    fn push_pickup(&mut self, x: f32, y: f32, value: i32, kind: PickupKind) {
        let angle = self.rng.unit() * TAU;
        let speed = match kind {
            PickupKind::Scrap => 90.0,
            PickupKind::Heart | PickupKind::Crate => 36.0,
        };
        self.pickups.push(Pickup {
            x,
            y,
            vx: angle.cos() * speed,
            vy: angle.sin() * speed,
            value,
            kind,
            taken: false,
        });
    }

    fn kill_enemy(&mut self, index: usize) {
        let (kind, x, y, elite, burning) = {
            let enemy = &mut self.enemies[index];
            enemy.dead = true;
            (enemy.kind, enemy.x, enemy.y, enemy.elite, enemy.burn > 0.0)
        };
        // Tinder: a slag creature that dies while burning erupts and sets
        // its neighbours alight, so fire can run through a crowd.
        if burning && self.effect().kindle > 0.0 {
            let power = self.enemies[index].burn_power.max(4.0);
            let radius = 74.0;
            self.events.push(Event::Blast {
                x,
                y,
                radius,
                weapon: None,
            });
            let mut spread = std::mem::take(&mut self.scratch);
            spread.clear();
            for (i, enemy) in self.enemies.iter().enumerate() {
                if !enemy.dead && (enemy.x - x).hypot(enemy.y - y) < radius + enemy.radius {
                    spread.push(i);
                }
            }
            for i in spread.iter().copied() {
                self.ignite(i, power * 0.7);
            }
            spread.clear();
            self.scratch = spread;
        }
        self.kills += 1;
        self.events.push(Event::EnemyDied { x, y, kind });
        let drops = kind.def().drop as f32 * if elite { 6.0 } else { 1.0 };
        let value = (drops
            * self.scale.drop
            * self.material_mult()
            * self.luck_mult())
        .round();
        if value >= 1.0 {
            self.push_pickup(x, y, value as i32, PickupKind::Scrap);
        }
        match kind {
            EnemyKind::Splitter => {
                for n in 0..2 {
                    let offset = if n == 0 { -12.0 } else { 12.0 };
                    self.spawn_enemy_at(EnemyKind::Spark, x + offset, y);
                }
            }
            EnemyKind::Boss => {
                self.push_pickup(x - 16.0, y, 0, PickupKind::Crate);
                self.push_pickup(x + 16.0, y, 0, PickupKind::Crate);
                self.state = RunState::Victory;
                self.events.push(Event::Victory);
            }
            _ if elite => self.push_pickup(x, y, 0, PickupKind::Crate),
            _ if self.rng.chance(HEART_DROP_CHANCE) => {
                self.push_pickup(x, y, 0, PickupKind::Heart)
            }
            _ => {}
        }
    }

    /// Treasure waves start with a couple of crates and a weld-heart on the floor.
    fn scatter_treasure(&mut self) {
        for n in 0..TREASURE_CRATES + TREASURE_HEARTS {
            let kind = if n < TREASURE_CRATES {
                PickupKind::Crate
            } else {
                PickupKind::Heart
            };
            let mut point = (ARENA_W / 2.0 + 220.0, ARENA_H / 2.0);
            for _ in 0..16 {
                let x = self.rng.range(140.0, ARENA_W - 140.0);
                let y = self.rng.range(140.0, ARENA_H - 140.0);
                if (x - self.player.x).hypot(y - self.player.y) > 200.0 {
                    point = (x, y);
                    break;
                }
            }
            self.push_pickup(point.0, point.1, 0, kind);
        }
    }

    fn heal_player(&mut self, x: f32, y: f32, fraction: f32) {
        let before = self.player.hp;
        let amount = (self.player.max_hp * fraction).max(1.0);
        self.player.hp = (self.player.hp + amount).min(self.player.max_hp);
        let healed = self.player.hp - before;
        if healed > 0.0 {
            self.events.push(Event::Healed {
                x,
                y,
                amount: healed,
            });
        }
    }

    /// Bolts a new item on: health items change the ceiling and take the
    /// robot's current health along for the ride.
    fn acquire_item(&mut self, item: ItemId) {
        let old_max = self.player.max_hp;
        self.items.push(item);
        self.effect = item_totals(&self.items);
        let new_max = items::max_hp(&self.build, &self.items, self.character.def().hp);
        let delta = new_max - old_max;
        if delta > 0.0 {
            self.player.hp += delta;
        }
        self.player.max_hp = new_max;
        self.player.hp = self.player.hp.clamp(1.0, new_max);
    }

    fn open_crate(&mut self, x: f32, y: f32) {
        let fresh: Vec<ItemId> = ITEMS
            .iter()
            .copied()
            .filter(|id| !self.items.contains(id))
            .collect();
        if fresh.is_empty() {
            self.player.materials += CRATE_OVERFLOW_SCRAP;
            self.events.push(Event::Pickup(CRATE_OVERFLOW_SCRAP));
            return;
        }
        let pick = self.rng.below(fresh.len() as u32) as usize;
        let item = fresh[pick.min(fresh.len() - 1)];
        self.acquire_item(item);
        self.events.push(Event::ItemFound {
            x,
            y,
            item,
        });
    }

    fn update_bullets(&mut self) {
        for bullet in &mut self.bullets {
            bullet.x += bullet.vx * DT;
            bullet.y += bullet.vy * DT;
            bullet.life -= DT;
        }
        for n in 0..self.bullets.len() {
            let bullet = self.bullets[n];
            if bullet.life <= 0.0 {
                continue;
            }
            let target = self.enemies.iter().position(|enemy| {
                !enemy.dead
                    && enemy.id != bullet.skip_id
                    && (enemy.x - bullet.x).hypot(enemy.y - bullet.y) < enemy.radius + bullet.radius
            });
            if let Some(index) = target {
                let speed = bullet.vx.hypot(bullet.vy).max(1.0);
                let (kx, ky) = (bullet.vx / speed * 6.0, bullet.vy / speed * 6.0);
                let id = self.enemies[index].id;
                if self.bullets[n].pierce == 0 {
                    self.bullets[n].life = 0.0;
                } else {
                    self.bullets[n].pierce -= 1;
                }
                self.bullets[n].skip_id = id;
                self.hit_enemy(index, bullet.damage, bullet.crit, kx, ky);
                self.events.push(Event::Impact {
                    x: bullet.x,
                    y: bullet.y,
                    weapon: bullet.weapon,
                });
                if bullet.weapon == WeaponId::Cryo {
                    self.chill_enemy(index, CHILL_TIME);
                }
            }
        }
        self.bullets.retain(|bullet| {
            bullet.life > 0.0
                && bullet.x > 0.0
                && bullet.x < ARENA_W
                && bullet.y > 0.0
                && bullet.y < ARENA_H
        });
    }

    fn update_lobs(&mut self) {
        for lob in &mut self.lobs {
            lob.t += DT;
        }
        for index in 0..self.lobs.len() {
            let lob = self.lobs[index];
            if lob.t < lob.dur {
                continue;
            }
            let (x, y, radius) = (lob.x1, lob.y1, lob.radius);
            self.events.push(Event::Blast { x, y, radius, weapon: Some(lob.weapon) });
            let mut targets = std::mem::take(&mut self.scratch);
            targets.clear();
            for (i, enemy) in self.enemies.iter().enumerate() {
                if !enemy.dead && (enemy.x - x).hypot(enemy.y - y) < radius + enemy.radius {
                    targets.push(i);
                }
            }
            for i in targets.iter().copied() {
                let dx = self.enemies[i].x - x;
                let dy = self.enemies[i].y - y;
                let distance = dx.hypot(dy).max(1.0);
                let crit = self.rng.chance(lob.crit_chance);
                self.hit_enemy(i, lob.damage, crit, dx / distance * 30.0, dy / distance * 30.0);
                self.ignite(i, burn_power(lob.weapon, lob.damage));
            }
            targets.clear();
            self.scratch = targets;
        }
        self.lobs.retain(|lob| lob.t < lob.dur);
    }

    fn touch_player(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        for index in 0..self.enemies.len() {
            let enemy = &mut self.enemies[index];
            if enemy.dead || enemy.touch_cd > 0.0 {
                continue;
            }
            if (enemy.x - px).hypot(enemy.y - py) < enemy.radius + PLAYER_RADIUS {
                enemy.touch_cd = TOUCH_COOLDOWN;
                enemy.lunge = LUNGE_TIME;
                let touch = enemy.touch;
                self.hurt_player(touch);
            }
        }
    }

    fn hurt_player(&mut self, damage: f32) {
        if self.player.hurt_cd > 0.0 || self.state != RunState::Running {
            return;
        }
        if self.rng.chance(self.dodge_chance()) {
            self.events.push(Event::Dodged {
                x: self.player.x,
                y: self.player.y,
            });
            return;
        }
        let taken = (damage - self.armor()).max(damage * 0.25);
        self.player.hp -= taken;
        self.player.hurt_cd = HURT_GRACE;
        self.player.hurt_anim = HURT_ANIM_TIME;
        self.events.push(Event::PlayerHurt(taken));
        if self.player.hp <= 0.0 {
            self.player.hp = 0.0;
            self.state = RunState::Defeat;
            self.events.push(Event::Defeat);
        }
    }

    fn update_enemy_bullets(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let mut damage = None;
        for bullet in &mut self.enemy_bullets {
            bullet.x += bullet.vx * DT;
            bullet.y += bullet.vy * DT;
            bullet.life -= DT;
            if (bullet.x - px).hypot(bullet.y - py) < bullet.radius + PLAYER_RADIUS {
                bullet.life = 0.0;
                damage = Some(damage.map_or(bullet.damage, |d: f32| d.max(bullet.damage)));
            }
        }
        self.enemy_bullets.retain(|bullet| {
            bullet.life > 0.0
                && bullet.x > -20.0
                && bullet.x < ARENA_W + 20.0
                && bullet.y > -20.0
                && bullet.y < ARENA_H + 20.0
        });
        if let Some(damage) = damage {
            self.hurt_player(damage);
        }
    }

    fn update_pickups(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        let range = self.pickup_range();
        for pickup in &mut self.pickups {
            if pickup.taken {
                continue;
            }
            let dx = px - pickup.x;
            let dy = py - pickup.y;
            let distance = dx.hypot(dy).max(0.01);
            if distance < range {
                let speed = if pickup.kind == PickupKind::Scrap {
                    PICKUP_SPEED
                } else {
                    PICKUP_SPEED * 0.8
                };
                pickup.vx = dx / distance * speed;
                pickup.vy = dy / distance * speed;
            } else {
                pickup.vx *= 0.9;
                pickup.vy *= 0.9;
            }
            pickup.x = (pickup.x + pickup.vx * DT).clamp(8.0, ARENA_W - 8.0);
            pickup.y = (pickup.y + pickup.vy * DT).clamp(8.0, ARENA_H - 8.0);
        }
        let mut gathered = 0;
        for index in 0..self.pickups.len() {
            if self.pickups[index].taken {
                continue;
            }
            let (x, y) = (self.pickups[index].x, self.pickups[index].y);
            if (px - x).hypot(py - y) >= 18.0 {
                continue;
            }
            let kind = self.pickups[index].kind;
            let value = self.pickups[index].value;
            self.pickups[index].taken = true;
            match kind {
                PickupKind::Scrap => gathered += value,
                PickupKind::Heart => self.heal_player(x, y, HEART_HEAL),
                PickupKind::Crate => self.open_crate(x, y),
            }
        }
        self.pickups.retain(|pickup| !pickup.taken);
        if gathered > 0 {
            self.player.materials += gathered;
            self.events.push(Event::Pickup(gathered));
        }
    }

    fn sweep(&mut self) {
        if self.state == RunState::Victory {
            for enemy in &mut self.enemies {
                enemy.dead = true;
            }
            self.collect_pickups();
        } else if self.state == RunState::Running && self.def.timed && self.time_left <= 0.0 {
            self.time_left = 0.0;
            for enemy in &mut self.enemies {
                enemy.dead = true;
            }
            self.collect_pickups();
            self.state = RunState::Cleared;
            self.events.push(Event::WaveCleared(self.wave));
        }
        self.enemies.retain(|enemy| !enemy.dead);
        self.bullets.retain(|bullet| bullet.life > 0.0);
    }

    fn collect_pickups(&mut self) {
        let pickups = std::mem::take(&mut self.pickups);
        let mut gathered = 0;
        let (px, py) = (self.player.x, self.player.y);
        for pickup in pickups {
            if pickup.taken {
                continue;
            }
            match pickup.kind {
                PickupKind::Scrap => gathered += pickup.value,
                PickupKind::Heart => self.heal_player(px, py, HEART_HEAL),
                PickupKind::Crate => self.open_crate(pickup.x, pickup.y),
            }
        }
        if gathered > 0 {
            self.player.materials += gathered;
            self.events.push(Event::Pickup(gathered));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Stat;
    use crate::heat::OVERHEAT_TIME;

    fn carry_with(character: Character, weapons: Vec<WeaponId>) -> Carry {
        let build = Build::default();
        Carry {
            hp: items::max_hp(&build, &[], character.def().hp),
            materials: 0,
            build,
            weapons: weapons.into_iter().map(|id| WeaponInst::new(id, 1)).collect(),
            items: Vec::new(),
            danger: 0,
        }
    }

    #[test]
    fn items_set_the_health_ceiling_and_crates_hand_out_missing_ones() {
        let mut carry = carry_with(Character::Apprentice, vec![WeaponId::Rivet]);
        carry.items = vec![ItemId::Apron];
        // The apron lifts the ceiling by 30%; carried hp is not silently healed.
        carry.hp = items::max_hp(&carry.build, &carry.items, Character::Apprentice.def().hp);
        let run = Run::new(5, 1, Character::Apprentice, carry);
        assert!((run.player.max_hp - 52.0).abs() < 0.01);
        assert!((run.player.hp - 52.0).abs() < 0.01);

        // Own everything but the gloves: the crate has only one thing to give.
        let almost_all: Vec<ItemId> = ITEMS
            .iter()
            .copied()
            .filter(|id| *id != ItemId::Gloves)
            .collect();
        let mut carry = carry_with(Character::Apprentice, vec![WeaponId::Rivet]);
        carry.items = almost_all;
        let mut run = Run::new(5, 1, Character::Apprentice, carry);
        run.enemies.clear();
        let (px, py) = (run.player.x, run.player.y);
        run.pickups.push(Pickup {
            x: px,
            y: py,
            vx: 0.0,
            vy: 0.0,
            value: 0,
            kind: PickupKind::Crate,
            taken: false,
        });
        let events = run.step(WaveInput::default());
        assert!(run.items.contains(&ItemId::Gloves));
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::ItemFound { item: ItemId::Gloves, .. })));
        assert_eq!(run.items.len(), ITEMS.len());
    }

    #[test]
    fn a_heart_heals_a_slice_of_the_ceiling() {
        let mut run = Run::new(6, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Rivet]));
        run.enemies.clear();
        run.player.hp = 5.0;
        let max_hp = run.player.max_hp;
        let (px, py) = (run.player.x, run.player.y);
        run.pickups.push(Pickup {
            x: px,
            y: py,
            vx: 0.0,
            vy: 0.0,
            value: 0,
            kind: PickupKind::Heart,
            taken: false,
        });
        let events = run.step(WaveInput::default());
        let expected = (5.0 + max_hp * 0.15).min(max_hp);
        assert!((run.player.hp - expected).abs() < 0.01, "hp {}", run.player.hp);
        assert!(events.iter().any(|event| matches!(event, Event::Healed { .. })));
        assert!(run.pickups.is_empty());
    }

    #[test]
    fn a_treasure_wave_starts_with_crates_and_hearts_on_the_floor() {
        let run = Run::new(8, 10, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Rivet]));
        assert_eq!(run.def.kind, WaveKind::Treasure);
        assert_eq!(run.def.budget, waves::wave_def(10).budget);
        let crates = run.pickups.iter().filter(|p| p.kind == PickupKind::Crate).count();
        let hearts = run.pickups.iter().filter(|p| p.kind == PickupKind::Heart).count();
        assert_eq!((crates, hearts), (2, 1));
        // And a swarm wave is not a treasure wave.
        let swarm = Run::new(8, 5, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Rivet]));
        assert_eq!(swarm.def.kind, WaveKind::Swarm);
        assert!(swarm.pickups.is_empty());
    }

    #[test]
    fn elites_drop_a_crate_and_plain_slag_sometimes_drops_a_heart() {
        let mut run = Run::new(9, 4, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Rivet]));
        run.enemies.clear();
        run.pickups.clear();
        let elite = run.spawn_enemy_at(EnemyKind::Brute, 300.0, 300.0);
        run.enemies[0].elite = true;
        let index = run.enemies.iter().position(|enemy| enemy.id == elite).unwrap();
        run.kill_enemy(index);
        assert!(run.pickups.iter().any(|p| p.kind == PickupKind::Crate));

        // Feed plain kills until at least one heart falls (2% each).
        run.pickups.clear();
        let mut hearts = 0;
        for _ in 0..600 {
            let id = run.spawn_enemy_at(EnemyKind::Slag, 100.0, 100.0);
            let index = run.enemies.iter().position(|enemy| enemy.id == id).unwrap();
            run.kill_enemy(index);
            hearts += run.pickups.iter().filter(|p| p.kind == PickupKind::Heart).count();
            run.pickups.retain(|p| p.kind != PickupKind::Heart);
        }
        assert!(hearts > 0, "plain slag should drop a heart now and then");
    }

    #[test]
    fn danger_and_endless_raise_the_slag_and_the_boss() {
        let mut carry = carry_with(Character::Apprentice, vec![WeaponId::Rivet]);
        carry.danger = 3;
        let hard = Run::new(3, 5, Character::Apprentice, carry);
        assert_eq!(hard.danger, 3);
        assert!((hard.scale.hp / waves::scale(5, 0).hp - 1.75).abs() < 1e-4);

        // An endless boss comes back tougher than the first furnace heart.
        let mut carry = carry_with(Character::Apprentice, vec![WeaponId::Rivet]);
        carry.hp = 1000.0;
        let mut run = Run::new(3, 30, Character::Apprentice, carry);
        assert!(run.def.boss);
        run.step(WaveInput::default());
        let boss = run.boss().expect("the endless boss walks in");
        let expected = EnemyKind::Boss.def().hp * waves::endless_boss_hp(30);
        assert!((boss.max_hp - expected).abs() < 0.5, "{} vs {expected}", boss.max_hp);
        assert!(boss.max_hp > EnemyKind::Boss.def().hp * 2.0);
    }

    #[test]
    fn item_damage_bonus_follows_the_weapon_tag() {
        let mut melee = carry_with(Character::Apprentice, vec![WeaponId::Hammer]);
        melee.items = vec![ItemId::Gloves];
        let mut with = Run::new(1, 1, Character::Apprentice, melee);
        with.enemies.clear();
        with.spawn_enemy_at(EnemyKind::Brute, with.player.x + 40.0, with.player.y);
        let id = run_hit_once(&mut with, WeaponId::Hammer);
        assert!(id > 30.0, "gloves boost a melee hit: {id}");

        let mut without = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Hammer]));
        without.enemies.clear();
        without.spawn_enemy_at(EnemyKind::Brute, without.player.x + 40.0, without.player.y);
        let base = run_hit_once(&mut without, WeaponId::Hammer);
        assert!((id / base - 1.35).abs() < 0.03, "{id} vs {base}");
    }

    /// Fires a weapon once and reports how much damage the one brute took.
    fn run_hit_once(run: &mut Run, id: WeaponId) -> f32 {
        run.player.weapons = vec![WeaponInst::new(id, 1)];
        let before = run.enemies[0].hp;
        run.fire_weapons();
        run.update_saws();
        before - run.enemies[0].hp
    }

    #[test]
    fn rigger_doubles_every_point_of_armor() {
        let mut build = Build::default();
        build.add(Stat::Armor, 3);
        let mut dna = carry_with(Character::Rigger, vec![WeaponId::Wrench]);
        dna.build = build;
        dna.items = vec![ItemId::Iron];
        let rigger = Run::new(1, 1, Character::Rigger, dna);
        assert_eq!(rigger.armor(), (3.0 + 2.0 + 3.0) * 2.0);

        let mut plain = carry_with(Character::Apprentice, vec![WeaponId::Wrench]);
        plain.build = build;
        plain.items = vec![ItemId::Iron];
        let apprentice = Run::new(1, 1, Character::Apprentice, plain);
        assert_eq!(apprentice.armor(), 3.0 + 3.0);
    }

    #[test]
    fn sparky_crits_arc_to_a_second_slag_at_half_damage() {
        let mut carry = carry_with(Character::Sparky, vec![WeaponId::ArcWelder]);
        carry.weapons.push(WeaponInst::new(WeaponId::ArcWelder, 1));
        // Remove the starting weapon list duplication: one welder is enough.
        carry.weapons.truncate(1);
        let mut run = Run::new(1, 1, Character::Sparky, carry);
        run.enemies.clear();
        run.spawn_enemy_at(EnemyKind::Brute, 400.0, 400.0);
        run.spawn_enemy_at(EnemyKind::Brute, 460.0, 400.0);
        let hp_b = run.enemies[1].hp;
        run.hit_enemy(0, 10.0, true, 0.0, 0.0);
        assert!((run.enemies[1].hp - (hp_b - 5.0)).abs() < 0.01, "arc hit {}", hp_b - run.enemies[1].hp);
        assert!(run.events.iter().any(|event| matches!(event, Event::ArcCrit { .. })));

        // The Apprentice gets no such arc.
        let mut carry = carry_with(Character::Apprentice, vec![WeaponId::Rivet]);
        carry.weapons.truncate(1);
        let mut run = Run::new(1, 1, Character::Apprentice, carry);
        run.enemies.clear();
        run.spawn_enemy_at(EnemyKind::Brute, 400.0, 400.0);
        run.spawn_enemy_at(EnemyKind::Brute, 460.0, 400.0);
        let hp_b = run.enemies[1].hp;
        run.hit_enemy(0, 10.0, true, 0.0, 0.0);
        assert_eq!(run.enemies[1].hp, hp_b);
    }

    #[test]
    fn welder_doubles_the_overdrive_after_a_vent() {
        let mut welder = carry_with(Character::Welder, vec![WeaponId::Torch]);
        welder.weapons = Vec::new();
        let mut welder = Run::new(1, 1, Character::Welder, welder);
        let mut apprentice = carry_with(Character::Apprentice, vec![WeaponId::Torch]);
        apprentice.weapons = Vec::new();
        let mut apprentice = Run::new(1, 1, Character::Apprentice, apprentice);
        for run in [&mut welder, &mut apprentice] {
            run.player.heat.value = 50.0;
            run.vent();
        }
        assert!(apprentice.player.heat.is_overdriven());
        assert!(
            (welder.player.heat.overdrive / apprentice.player.heat.overdrive - 2.0).abs() < 1e-4,
            "{} vs {}",
            welder.player.heat.overdrive,
            apprentice.player.heat.overdrive
        );
    }

    #[test]
    fn stoker_banks_overheat_and_keeps_firing() {
        let mut carry = carry_with(Character::Stoker, vec![WeaponId::Rivet]);
        carry.weapons.truncate(1);
        let mut run = Run::new(1, 1, Character::Stoker, carry);
        run.enemies.clear();
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 200.0, py);
        run.add_heat(1000.0);
        assert!(run.player.heat.is_overheated());
        assert!(!run.player.heat.is_jammed(), "the guns never jam");
        assert!(!run.player.heat.can_vent(), "no venting while overheated");
        // Still fires while overheated.
        run.fire_weapons();
        run.update_bullets();
        let shots = run
            .bullets
            .iter()
            .filter(|bullet| bullet.weapon == WeaponId::Rivet)
            .count();
        assert!(shots > 0, "a banked furnace keeps firing");
        // And drains back to normal on its own.
        for _ in 0..(OVERHEAT_TIME / DT) as usize + 4 {
            run.enemies.clear();
            run.step(WaveInput::default());
        }
        assert!(!run.player.heat.is_overheated());
        assert!(run.player.heat.value < 1.0);
    }

    #[test]
    fn shots_leave_from_the_hovering_weapon_not_the_body() {
        let mut run = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Rivet]));
        run.enemies.clear();
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 200.0, py);
        let weapon = crate::ring::hover(&run, 0, true).expect("the rivet hovers");
        assert!(
            (weapon.x - px).hypot(weapon.y - py) > 20.0,
            "the weapon floats clear of the body"
        );
        run.fire_weapons();
        let bullet = run
            .bullets
            .iter()
            .find(|bullet| bullet.weapon == WeaponId::Rivet)
            .expect("a rivet flew");
        assert!(
            (bullet.x - weapon.x).abs() < 0.01 && (bullet.y - weapon.y).abs() < 0.01,
            "rivet left at ({}, {}), weapon floats at ({}, {})",
            bullet.x,
            bullet.y,
            weapon.x,
            weapon.y
        );
        assert!(
            run.events.iter().any(|event| matches!(event, Event::Shoot { x, y, .. }
                if (x - weapon.x).abs() < 0.01 && (y - weapon.y).abs() < 0.01)),
            "the muzzle flash is reported at the weapon"
        );
        for _ in 0..30 {
            run.update_bullets();
        }
        assert!(run.enemies[0].hp < run.enemies[0].max_hp, "the shot from the floating gun still hits");
    }

    #[test]
    fn a_weapon_opposite_the_target_still_reaches_the_full_range() {
        // The rivet hovers to the robot's right at t = 0, so a brute on the
        // far left at the very edge of the rivet's reach is the worst case.
        let def = WeaponId::Rivet.def();
        let mut run = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Rivet]));
        run.enemies.clear();
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px - (def.range - 20.0), py);
        let weapon = crate::ring::hover(&run, 0, true).unwrap();
        assert!(weapon.x > px + 20.0, "the rivet starts on the right of the robot");
        run.fire_weapons();
        assert_eq!(run.bullets.len(), 1, "the edge brute is still in range from the robot");
        for _ in 0..60 {
            run.update_bullets();
        }
        assert!(
            run.enemies[0].hp < run.enemies[0].max_hp,
            "a gun on the far side does not cut the robot's reach short"
        );
    }

    #[test]
    fn beams_and_flasks_also_leave_the_weapon() {
        // Torch beam.
        let mut run = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Torch]));
        run.enemies.clear();
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 150.0, py);
        let weapon = crate::ring::hover(&run, 0, true).unwrap();
        run.fire_weapons();
        let (x0, y0) = run
            .events
            .iter()
            .find_map(|event| match *event {
                Event::Beam { x0, y0, .. } => Some((x0, y0)),
                _ => None,
            })
            .expect("the torch beam fired");
        assert!((x0 - weapon.x).abs() < 0.01 && (y0 - weapon.y).abs() < 0.01, "beam starts at the torch");
        assert!(run.enemies[0].hp < run.enemies[0].max_hp, "and still burns the brute");

        // Molotov flask.
        let mut run = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![WeaponId::Molotov]));
        run.enemies.clear();
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 260.0, py);
        let weapon = crate::ring::hover(&run, 0, true).unwrap();
        run.fire_weapons();
        let lob = run.lobs.first().expect("a flask was thrown");
        assert!((lob.x0 - weapon.x).abs() < 0.01 && (lob.y0 - weapon.y).abs() < 0.01, "flask leaves the weapon");
    }


    #[test]
    fn the_mender_heals_on_vent_and_the_vulcan_speeds_up_with_heat() {
        let mut carry = carry_with(Character::Mender, vec![WeaponId::Drill]);
        carry.hp = 10.0;
        let mut mender = Run::new(1, 1, Character::Mender, carry);
        mender.player.heat.value = 60.0;
        let events = mender.step(WaveInput { vent: true, ..WaveInput::default() });
        assert!(mender.player.hp > 10.0, "venting repairs the mender");
        assert!(events.iter().any(|e| matches!(e, Event::Healed { .. })));

        let mut vulcan = Run::new(1, 1, Character::Vulcan,
            carry_with(Character::Vulcan, vec![WeaponId::Nailgun]));
        let cold = vulcan.attack_speed();
        vulcan.player.heat.value = 90.0;
        assert!(vulcan.attack_speed() > cold * 1.3, "a hot vulcan fires much faster");
    }

    #[test]
    fn a_sapper_kill_blasts_the_nearby_crowd() {
        let mut run = Run::new(1, 1, Character::Sapper,
            carry_with(Character::Sapper, vec![WeaponId::Molotov]));
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Slag, px + 60.0, py);
        run.spawn_enemy_at(EnemyKind::Slag, px + 100.0, py);
        let first = run.enemies[0].hp;
        run.hit_enemy(0, 500.0, false, 0.0, 0.0);
        assert!(run.events.iter().any(|e| matches!(e, Event::Blast { .. })));
        assert!(run.enemies[1].hp < first, "the second slag took splash damage");
    }

    #[test]
    fn lab_weapons_shoot_from_the_hovering_weapon() {
        for id in [WeaponId::Pulse, WeaponId::Cryo, WeaponId::Tesla, WeaponId::Beacon] {
            let mut run = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![id]));
            let (px, py) = (run.player.x, run.player.y);
            run.spawn_enemy_at(EnemyKind::Brute, px - 260.0, py);
            let hover = crate::ring::hover(&run, 0, true).unwrap();
            run.fire_weapons();
            let from_bullet = run.bullets.first().map(|b| (b.x, b.y));
            let from_lob = run.lobs.first().map(|b| (b.x0, b.y0));
            let origin = from_bullet.or(from_lob).unwrap_or((hover.x, hover.y));
            assert!((origin.0 - hover.x).abs() < 0.01 && (origin.1 - hover.y).abs() < 0.01,
                "{id:?} starts at the weapon");
        }
        let run = Run::new(1, 1, Character::Apprentice,
            carry_with(Character::Apprentice, vec![WeaponId::Pulse, WeaponId::Cryo,
                WeaponId::Tesla, WeaponId::Grinder, WeaponId::Beacon, WeaponId::Rivet]));
        assert_eq!(crate::content::set_counts(&run.player.weapons), [1, 0, 0, 5]);
        assert!(run.bonus.crit > 0.0, "six lab weapons grant the top crit bonus");
    }

    #[test]
    fn fire_weapons_ignite_and_burn_ticks_damage() {
        // Torch sets its target alight; the burn then ticks damage each step.
        let mut run = Run::new(1, 1, Character::Apprentice,
            carry_with(Character::Apprentice, vec![WeaponId::Torch]));
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 70.0, py);
        run.fire_weapons();
        assert!(run.enemies[0].burn > 0.0, "torch ignites its target");
        assert!(run.enemies[0].burn_power > 0.0);
        let before = run.enemies[0].hp;
        // put the torch out of range so only the burn hurts from here on
        run.player.weapons.clear();
        for _ in 0..30 {
            let events = run.step(WaveInput::default());
            assert!(!events.iter().any(|e| matches!(e, Event::PlayerHurt(_))));
            if run.enemies.is_empty() {
                break;
            }
        }
        match run.enemies.first() {
            Some(enemy) => assert!(enemy.hp < before, "the burn ticked damage"),
            None => {} // the brute burned to death, which is even better
        }
    }

    #[test]
    fn cryo_chills_and_a_chilled_slag_moves_slower() {
        let mut run = Run::new(1, 1, Character::Apprentice,
            carry_with(Character::Apprentice, vec![WeaponId::Cryo]));
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 140.0, py);
        for _ in 0..80 {
            run.fire_weapons();
            run.update_bullets();
            if !run.enemies.is_empty() && run.enemies[0].chill > 0.0 {
                break;
            }
        }
        assert!(run.enemies[0].chill > 0.0, "a cryo bolt chills its target");

        // Measure travel with and without a chill on identical runs.
        let travel = |chilled: bool| {
            let mut r = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![]));
            let (px, py) = (r.player.x, r.player.y);
            r.spawn_enemy_at(EnemyKind::Slag, px + 240.0, py);
            if chilled {
                r.enemies[0].chill = 5.0;
            }
            let x0 = r.enemies[0].x;
            for _ in 0..20 {
                r.step(WaveInput::default());
            }
            x0 - r.enemies[0].x
        };
        let warm = travel(false);
        let cold = travel(true);
        assert!(cold < warm * 0.75, "chilled {cold} vs warm {warm}");
    }

    #[test]
    fn lava_ignites_and_coolant_chills_slag_on_the_floor() {
        // Hazards are deterministic from the seed: find a run with a lava pool
        // and a coolant spill, then park a slag creature on each.
        let mut checked_lava = false;
        let mut checked_coolant = false;
        for seed in 1..80u64 {
            let hazards = hazards::layout(seed, 3);
            let lava = hazards.iter().find(|h| h.kind == HazardKind::Lava && h.r > 40.0);
            let cool = hazards.iter().find(|h| h.kind == HazardKind::Coolant && h.r > 40.0);
            if lava.is_none() && cool.is_none() {
                continue;
            }
            let mut run = Run::new(seed, 3, Character::Apprentice, carry_with(Character::Apprentice, vec![]));
            if let Some(lava) = lava {
                run.enemies.clear();
                run.spawn_enemy_at(EnemyKind::Brute, lava.x, lava.y);
                run.step(WaveInput::default());
                if let Some(enemy) = run.enemies.first() {
                    assert!(enemy.burn > 0.0, "standing in lava burns");
                    checked_lava = true;
                }
            }
            if let Some(cool) = cool {
                run.enemies.clear();
                run.spawn_enemy_at(EnemyKind::Brute, cool.x, cool.y);
                run.step(WaveInput::default());
                if let Some(enemy) = run.enemies.first() {
                    assert!(enemy.chill > 0.0, "standing in coolant chills");
                    checked_coolant = true;
                }
            }
            if checked_lava && checked_coolant {
                break;
            }
        }
        assert!(checked_lava && checked_coolant, "found both hazard kinds");
    }

    #[test]
    fn venting_chills_the_survivors_and_tinder_spreads_the_fire() {
        // A vent blows cold steam over the slag it catches.
        let mut run = Run::new(1, 1, Character::Apprentice, carry_with(Character::Apprentice, vec![]));
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 60.0, py);
        run.player.heat.value = 32.0;
        run.vent();
        assert!(run.enemies.first().is_some_and(|e| e.chill > 0.0), "the vent chills survivors");
        assert!(run.player.vent_anim > 0.0, "the vent pose plays");

        // Tinder: a burning slag creature that dies sets its neighbours on fire.
        let mut tinder = Carry {
            hp: 40.0,
            materials: 0,
            build: Build::default(),
            weapons: vec![],
            items: vec![ItemId::Tinder],
            danger: 0,
        };
        tinder.items.push(ItemId::Tinder);
        let mut run = Run::new(1, 1, Character::Apprentice, tinder);
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Slag, px + 60.0, py);
        run.spawn_enemy_at(EnemyKind::Slag, px + 100.0, py);
        run.enemies[0].burn = 2.0;
        run.enemies[0].burn_power = 10.0;
        run.hit_enemy(0, 500.0, false, 0.0, 0.0);
        assert!(run.enemies[1].burn > 0.0, "the neighbour caught fire from tinder");
        assert!(run.events.iter().any(|e| matches!(e, Event::Blast { .. })), "the burning death erupted");
    }

    #[test]
    fn ember_sack_and_frost_coil_amplify_burn_and_chill() {
        let mut carry = carry_with(Character::Apprentice, vec![]);
        carry.items = vec![ItemId::EmberSack, ItemId::FrostCoil];
        let mut run = Run::new(1, 1, Character::Apprentice, carry);
        let (px, py) = (run.player.x, run.player.y);
        run.spawn_enemy_at(EnemyKind::Brute, px + 300.0, py);
        run.enemies[0].burn = 2.0;
        run.enemies[0].burn_power = 10.0;
        let before = run.enemies[0].hp;
        run.tick_statuses();
        let burned = before - run.enemies[0].hp;
        assert!((burned - 10.0 * 1.55 * DT).abs() < 0.01, "ember sack boosts burn: {burned}");

        let travel = |items: Vec<ItemId>| {
            let mut carry = carry_with(Character::Apprentice, vec![]);
            carry.items = items;
            let mut r = Run::new(1, 1, Character::Apprentice, carry);
            let (px, py) = (r.player.x, r.player.y);
            r.spawn_enemy_at(EnemyKind::Slag, px + 240.0, py);
            r.enemies[0].chill = 5.0;
            let x0 = r.enemies[0].x;
            for _ in 0..20 {
                r.step(WaveInput::default());
            }
            x0 - r.enemies[0].x
        };
        let plain = travel(vec![]);
        let coiled = travel(vec![ItemId::FrostCoil]);
        assert!(coiled < plain * 0.85, "frost coil slows more: {coiled} vs {plain}");
    }
}
