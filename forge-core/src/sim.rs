//! One run of the game: the arena, the robot, the slag, and every rule that
//! plays out between them. No drawing and no input devices in here.

use crate::content::{
    set_bonus, Build, Character, EnemyKind, SetBonus, WeaponId, WeaponInst, ARENA_H, ARENA_W,
    BASE_SPEED, DT, MAX_ENEMIES, PLAYER_RADIUS,
};
use crate::heat::{Heat, BASE_COOLING};
use crate::rng::Rng;
use crate::waves::{self, Scale, WaveDef};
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RunState {
    Running,
    Cleared,
    Defeat,
    Victory,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Shoot(WeaponId),
    Slam { x: f32, y: f32, radius: f32 },
    Swing { x: f32, y: f32, angle: f32, half: f32, range: f32 },
    Blast { x: f32, y: f32, radius: f32 },
    Arc { x0: f32, y0: f32, x1: f32, y1: f32 },
    Pulse { x: f32, y: f32, radius: f32 },
    Beam { x0: f32, y0: f32, x1: f32, y1: f32, width: f32 },
    Flame { x: f32, y: f32, angle: f32, half: f32, range: f32 },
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
}

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub facing: (f32, f32),
    pub hp: f32,
    pub max_hp: f32,
    pub materials: i32,
    pub weapons: Vec<WeaponInst>,
    pub heat: Heat,
    pub hurt_cd: f32,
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

#[derive(Clone, Copy, Debug)]
pub struct Pickup {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub value: i32,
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
    pub kills: u32,
    pub boss_id: Option<u32>,
    bonus: SetBonus,
    mix: Vec<(EnemyKind, f32)>,
    spent: f32,
    spawn_timer: f32,
    next_id: u32,
    rng: Rng,
    grid: Grid,
    events: Vec<Event>,
    scratch: Vec<usize>,
}

impl Run {
    pub fn new(seed: u64, wave: u32, character: Character, carry: Carry) -> Run {
        let def = waves::wave_def(wave);
        let scale = waves::scale(wave);
        let max_hp = carry.build.max_hp(character.def().hp);
        let bonus = set_bonus(&carry.weapons);
        let mut run = Run {
            wave,
            character,
            build: carry.build,
            def,
            scale,
            state: RunState::Running,
            time_left: def.duration,
            elapsed: 0.0,
            player: Player {
                x: ARENA_W / 2.0,
                y: ARENA_H / 2.0,
                facing: (1.0, 0.0),
                hp: carry.hp.clamp(1.0, max_hp),
                max_hp,
                materials: carry.materials,
                weapons: carry.weapons,
                heat: Heat::default(),
                hurt_cd: 0.0,
            },
            enemies: Vec::new(),
            bullets: Vec::new(),
            lobs: Vec::new(),
            enemy_bullets: Vec::new(),
            pickups: Vec::new(),
            orbit: 0.0,
            kills: 0,
            boss_id: None,
            bonus,
            mix: waves::mix(wave),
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
        run
    }

    /// A carried gear set changes what every weapon does.
    fn damage_mult(&self) -> f32 {
        self.build.damage_mult() * self.character.def().damage_mult * self.bonus.damage
    }

    fn attack_speed(&self) -> f32 {
        self.build.attack_speed() * self.character.def().attack_speed * self.bonus.attack_speed
    }

    fn heat_gain_mult(&self) -> f32 {
        self.build.heat_gain_mult() * self.character.def().heat_mult * self.bonus.heat_gain
    }

    fn speed_mult(&self) -> f32 {
        self.build.speed_mult() * self.character.def().speed_mult
    }

    fn armor(&self) -> f32 {
        self.build.armor() + self.character.def().armor
    }

    fn crit_chance(&self) -> f32 {
        (self.build.crit_chance() + self.character.def().crit).min(0.85)
    }

    pub fn carry(&self) -> Carry {
        Carry {
            hp: self.player.hp,
            materials: self.player.materials,
            build: self.build,
            weapons: self.player.weapons.clone(),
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
                * self.character.def().cooling;
            if self.player.heat.tick(DT, cooling) {
                self.events.push(Event::JamCleared);
            }
            self.player.hurt_cd = (self.player.hurt_cd - DT).max(0.0);
            self.orbit += DT * SAWS_SPIN;

            self.move_player(input);
            let regen = self.build.regen() * DT;
            self.player.hp = (self.player.hp + regen).min(self.player.max_hp);

            self.spawn();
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

    fn move_player(&mut self, input: WaveInput) {
        let (mut mx, mut my) = (input.move_x, input.move_y);
        let length = mx.hypot(my);
        if length > 1.0 {
            mx /= length;
            my /= length;
        }
        if length > 0.05 {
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
            || self.spent >= self.def.budget
            || self.enemies.len() >= MAX_ENEMIES
        {
            return;
        }
        self.spawn_timer += self.def.interval;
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
            def.hp
        } else {
            def.hp * self.scale.hp * if elite { 6.0 } else { 1.0 }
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
            touch: def.touch * self.scale.touch * if elite { 1.5 } else { 1.0 },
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
        });
        id
    }

    fn move_enemies(&mut self) {
        let (px, py) = (self.player.x, self.player.y);
        for enemy in &mut self.enemies {
            if enemy.dead {
                continue;
            }
            enemy.touch_cd = (enemy.touch_cd - DT).max(0.0);
            enemy.saw_cd = (enemy.saw_cd - DT).max(0.0);
            enemy.flash = (enemy.flash - DT).max(0.0);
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
        let power = self.build.vent_mult();
        let released = self.player.heat.vent(power);
        let radius = (90.0 + 1.6 * released) * power.sqrt();
        let damage = (15.0 + 0.9 * released) * power;
        let (px, py) = (self.player.x, self.player.y);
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
        let rate = self.attack_speed() * self.player.heat.overdrive_speed();
        let jammed = self.player.heat.is_jammed();
        for index in 0..self.player.weapons.len() {
            let (id, level) = {
                let weapon = &mut self.player.weapons[index];
                weapon.cd -= DT * rate;
                (weapon.id, weapon.level)
            };
            if id == WeaponId::Saw {
                continue;
            }
            if jammed || self.player.weapons[index].cd > 0.0 {
                continue;
            }
            let fired = self.fire(id, level);
            let weapon = &mut self.player.weapons[index];
            weapon.cd = if fired {
                weapon.id.def().cooldown
            } else {
                weapon.cd.min(0.0)
            };
        }
    }

    fn fire(&mut self, id: WeaponId, level: u8) -> bool {
        let def = id.def();
        let (px, py) = (self.player.x, self.player.y);
        let damage = id.damage_at(level) * self.damage_mult() * self.player.heat.overdrive_damage();
        let crit_chance = self.crit_chance();

        match id {
            WeaponId::Hammer => {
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
            WeaponId::Rivet => {
                let targets = self.nearest_targets(px, py, def.range, id.count_at(level));
                if targets.is_empty() {
                    return false;
                }
                for (n, &index) in targets.iter().enumerate() {
                    let mut dx = self.enemies[index].x - px;
                    let mut dy = self.enemies[index].y - py;
                    if n > 0 {
                        let spread = 0.14 * (n as f32 + 1.0) / 2.0 * if n % 2 == 0 { 1.0 } else { -1.0 };
                        let (sin, cos) = spread.sin_cos();
                        (dx, dy) = (dx * cos - dy * sin, dx * sin + dy * cos);
                    }
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.bullets.push(Bullet {
                        x: px,
                        y: py,
                        vx: dx / distance * BULLET_SPEED,
                        vy: dy / distance * BULLET_SPEED,
                        radius: 5.0,
                        damage,
                        crit,
                        life: def.range / BULLET_SPEED,
                        weapon: id,
                        pierce: 0,
                        skip_id: 0,
                    });
                    self.add_heat(def.heat);
                }
                self.events.push(Event::Shoot(id));
                true
            }
            WeaponId::Torch => {
                let Some(index) = self.nearest_target(px, py, def.range) else {
                    return false;
                };
                let dx = self.enemies[index].x - px;
                let dy = self.enemies[index].y - py;
                let distance = dx.hypot(dy).max(1.0);
                let (ux, uy) = (dx / distance, dy / distance);
                let length = id.reach_at(level);
                let mut targets = std::mem::take(&mut self.scratch);
                targets.clear();
                for (index, enemy) in self.enemies.iter().enumerate() {
                    if enemy.dead {
                        continue;
                    }
                    let along = (enemy.x - px) * ux + (enemy.y - py) * uy;
                    let across = ((enemy.x - px) * uy - (enemy.y - py) * ux).abs();
                    if along > -enemy.radius
                        && along < length + enemy.radius
                        && across < 14.0 + enemy.radius
                    {
                        targets.push(index);
                    }
                }
                self.events.push(Event::Beam {
                    x0: px,
                    y0: py,
                    x1: px + ux * length,
                    y1: py + uy * length,
                    width: 14.0,
                });
                for index in targets.iter().copied() {
                    let crit = self.rng.chance(crit_chance);
                    self.hit_enemy(index, damage, crit, ux * 2.0, uy * 2.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
            WeaponId::Flamer => {
                let range = id.reach_at(level);
                let facing = self.player.facing;
                let (ux, uy) = match self.nearest_target(px, py, range * 1.4) {
                    Some(index) => {
                        let dx = self.enemies[index].x - px;
                        let dy = self.enemies[index].y - py;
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
                    let dx = enemy.x - px;
                    let dy = enemy.y - py;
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
                    if delta.abs() < half + 0.15 || distance < enemy.radius + PLAYER_RADIUS {
                        targets.push(index);
                    }
                }
                if targets.is_empty() {
                    self.scratch = targets;
                    return false;
                }
                self.events.push(Event::Flame {
                    x: px,
                    y: py,
                    angle,
                    half,
                    range,
                });
                for index in targets.iter().copied() {
                    let crit = self.rng.chance(crit_chance);
                    self.hit_enemy(index, damage, crit, ux * 3.0, uy * 3.0);
                }
                targets.clear();
                self.scratch = targets;
                self.add_heat(def.heat);
                true
            }
            WeaponId::Rail => {
                let targets = self.nearest_targets(px, py, def.range, id.count_at(level));
                if targets.is_empty() {
                    return false;
                }
                for &index in &targets {
                    let dx = self.enemies[index].x - px;
                    let dy = self.enemies[index].y - py;
                    let distance = dx.hypot(dy).max(1.0);
                    let (ux, uy) = (dx / distance, dy / distance);
                    let length = id.reach_at(level);
                    let mut hits = std::mem::take(&mut self.scratch);
                    hits.clear();
                    for (index, enemy) in self.enemies.iter().enumerate() {
                        if enemy.dead {
                            continue;
                        }
                        let along = (enemy.x - px) * ux + (enemy.y - py) * uy;
                        let across = ((enemy.x - px) * uy - (enemy.y - py) * ux).abs();
                        if along > 0.0 && along < length + enemy.radius && across < 18.0 + enemy.radius {
                            hits.push(index);
                        }
                    }
                    self.events.push(Event::Beam {
                        x0: px,
                        y0: py,
                        x1: px + ux * length,
                        y1: py + uy * length,
                        width: 18.0,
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
            WeaponId::Nailgun => {
                let Some(index) = self.nearest_target(px, py, def.range) else {
                    return false;
                };
                let dx = self.enemies[index].x - px;
                let dy = self.enemies[index].y - py;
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
                        x: px,
                        y: py,
                        vx: angle.cos() * speed,
                        vy: angle.sin() * speed,
                        radius: 4.0,
                        damage,
                        crit,
                        life: def.range / speed,
                        weapon: id,
                        pierce: 0,
                        skip_id: 0,
                    });
                    self.add_heat(def.heat);
                }
                self.events.push(Event::Shoot(id));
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
                    let dx = self.enemies[index].x - px;
                    let dy = self.enemies[index].y - py;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
                    self.bullets.push(Bullet {
                        x: px,
                        y: py,
                        vx: dx / distance * speed,
                        vy: dy / distance * speed,
                        radius: 7.0,
                        damage,
                        crit,
                        life: def.range / speed,
                        weapon: id,
                        pierce,
                        skip_id: 0,
                    });
                    self.add_heat(def.heat);
                }
                self.events.push(Event::Shoot(id));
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
            WeaponId::Molotov => {
                let targets = self.nearest_targets(px, py, def.range, id.count_at(level));
                if targets.is_empty() {
                    return false;
                }
                for &index in &targets {
                    let (tx, ty) = (self.enemies[index].x, self.enemies[index].y);
                    self.lobs.push(Lob {
                        x0: px,
                        y0: py,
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
                    x0: px,
                    y0: py,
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
                chain.push((first, px, py));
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
                let range = id.reach_at(level);
                let facing = self.player.facing;
                let (ux, uy) = match self.nearest_target(px, py, range * 1.4) {
                    Some(index) => {
                        let dx = self.enemies[index].x - px;
                        let dy = self.enemies[index].y - py;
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
                    if delta.abs() < half + 0.15 || distance < enemy.radius + PLAYER_RADIUS {
                        targets.push(index);
                    }
                }
                if targets.is_empty() {
                    self.scratch = targets;
                    return false;
                }
                self.events.push(Event::Flame {
                    x: px,
                    y: py,
                    angle,
                    half,
                    range,
                });
                for index in targets.iter().copied() {
                    let dx = self.enemies[index].x - px;
                    let dy = self.enemies[index].y - py;
                    let distance = dx.hypot(dy).max(1.0);
                    let crit = self.rng.chance(crit_chance);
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
        if self.player.heat.add(gain) {
            self.events.push(Event::Overheat);
        }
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
        if self.player.hp < self.player.max_hp
            && self.rng.chance(self.build.lifesteal_chance())
        {
            self.player.hp = (self.player.hp + 1.0).min(self.player.max_hp);
            self.events.push(Event::Leech {
                x: self.player.x,
                y: self.player.y - 16.0,
            });
        }
        if killed {
            self.kill_enemy(index);
        }
    }

    fn kill_enemy(&mut self, index: usize) {
        let (kind, x, y, elite) = {
            let enemy = &mut self.enemies[index];
            enemy.dead = true;
            (enemy.kind, enemy.x, enemy.y, enemy.elite)
        };
        self.kills += 1;
        self.events.push(Event::EnemyDied { x, y, kind });
        let drops = kind.def().drop as f32 * if elite { 6.0 } else { 1.0 };
        let value = (drops
            * self.scale.drop
            * self.build.material_mult()
            * self.build.luck_mult())
        .round();
        if value >= 1.0 {
            let angle = self.rng.unit() * TAU;
            self.pickups.push(Pickup {
                x,
                y,
                vx: angle.cos() * 90.0,
                vy: angle.sin() * 90.0,
                value: value as i32,
            });
        }
        match kind {
            EnemyKind::Splitter => {
                for n in 0..2 {
                    let offset = if n == 0 { -12.0 } else { 12.0 };
                    self.spawn_enemy_at(EnemyKind::Spark, x + offset, y);
                }
            }
            EnemyKind::Boss => {
                self.state = RunState::Victory;
                self.events.push(Event::Victory);
            }
            _ => {}
        }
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
            self.events.push(Event::Blast { x, y, radius });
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
                let touch = enemy.touch;
                self.hurt_player(touch);
            }
        }
    }

    fn hurt_player(&mut self, damage: f32) {
        if self.player.hurt_cd > 0.0 || self.state != RunState::Running {
            return;
        }
        if self.rng.chance(self.build.dodge_chance()) {
            self.events.push(Event::Dodged {
                x: self.player.x,
                y: self.player.y,
            });
            return;
        }
        let taken = (damage - self.armor()).max(damage * 0.25);
        self.player.hp -= taken;
        self.player.hurt_cd = HURT_GRACE;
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
        let range = self.build.pickup_range();
        let mut gathered = 0;
        for pickup in &mut self.pickups {
            let dx = px - pickup.x;
            let dy = py - pickup.y;
            let distance = dx.hypot(dy).max(0.01);
            if distance < range {
                pickup.vx = dx / distance * PICKUP_SPEED;
                pickup.vy = dy / distance * PICKUP_SPEED;
            } else {
                pickup.vx *= 0.9;
                pickup.vy *= 0.9;
            }
            pickup.x = (pickup.x + pickup.vx * DT).clamp(8.0, ARENA_W - 8.0);
            pickup.y = (pickup.y + pickup.vy * DT).clamp(8.0, ARENA_H - 8.0);
            if distance < 18.0 {
                gathered += pickup.value;
                pickup.value = 0;
            }
        }
        self.pickups.retain(|pickup| pickup.value > 0);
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
        let gathered: i32 = self.pickups.iter().map(|pickup| pickup.value).sum();
        self.pickups.clear();
        if gathered > 0 {
            self.player.materials += gathered;
            self.events.push(Event::Pickup(gathered));
        }
    }
}
