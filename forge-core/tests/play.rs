//! Plays the game with a simple robot at the controls, to prove the rules
//! hold together for a whole run: nothing panics, nothing leaves its range,
//! the phases follow each other, and a save can be picked up again.

use forge_core::content::{
    Build, Character, EnemyKind, Stat, WeaponId, WeaponInst, ARENA_H, ARENA_W, LAST_WAVE,
    MAX_ENEMIES, MAX_WEAPONS, MAX_WEAPON_LEVEL,
};
use forge_core::game::{Game, Intent, Phase, TitleItem};
use forge_core::heat::HEAT_MAX;
use forge_core::save;
use forge_core::sim::{Carry, Run, RunState, WaveInput};
use forge_core::text::Lang;

fn bot_wave_input(run: &Run) -> WaveInput {
    let (px, py) = (run.player.x, run.player.y);
    let (mut ax, mut ay) = (0.0, 0.0);
    let mut close = 0;
    for enemy in &run.enemies {
        let dx = px - enemy.x;
        let dy = py - enemy.y;
        let distance = dx.hypot(dy).max(1.0);
        if distance < 240.0 {
            close += 1;
            let weight = (240.0 - distance) / 240.0;
            ax += dx / distance * weight;
            ay += dy / distance * weight;
        }
    }
    let (cx, cy) = (ARENA_W / 2.0 - px, ARENA_H / 2.0 - py);
    let centre = cx.hypot(cy).max(1.0);
    if centre > 250.0 {
        ax += cx / centre * 0.6;
        ay += cy / centre * 0.6;
    }
    let length = ax.hypot(ay);
    let (move_x, move_y) = if length < 0.05 {
        (0.0, 0.0)
    } else {
        (ax / length, ay / length)
    };
    let heat = &run.player.heat;
    let vent = heat.can_vent() && (heat.value >= 60.0 || close >= 5);
    WaveInput {
        move_x,
        move_y,
        vent,
    }
}

fn bot_intent(game: &Game) -> Intent {
    let mut intent = Intent::default();
    match game.phase {
        Phase::Title | Phase::Character | Phase::LevelUp => intent.confirm = true,
        Phase::Results => {
            if game.results.is_some_and(|results| results.choice) {
                intent.back = true;
            } else {
                intent.confirm = true;
            }
        }
        Phase::Unlocks => intent.back = true,
        Phase::Wave => {
            if game.paused {
                intent.confirm = true;
            } else if let Some(run) = game.run.as_ref() {
                let input = bot_wave_input(run);
                intent.move_x = input.move_x;
                intent.move_y = input.move_y;
                intent.confirm = input.vent;
            }
        }
        Phase::Shop => {
            let (Some(shop), Some(carry)) = (game.shop.as_ref(), game.carry.as_ref()) else {
                return intent;
            };
            let offers = shop.offers.len();
            let max_hp = forge_core::items::max_hp(&carry.build, &carry.items, game.character.def().hp);
            let needs_repair = carry.hp < max_hp * 0.5
                && !shop.repaired
                && carry.materials >= forge_core::shop::repair_cost(game.next_wave);
            let target = if needs_repair {
                offers + 1
            } else {
                (0..offers)
                    .find(|index| {
                        shop.can_buy(*index, &carry.weapons, carry.materials).is_ok()
                    })
                    .unwrap_or(offers + 2)
            };
            let rows = offers + 3;
            if game.cursor == target {
                intent.confirm = true;
            } else if (target + rows - game.cursor) % rows <= (game.cursor + rows - target) % rows {
                intent.down = true;
            } else {
                intent.up = true;
            }
        }
    }
    intent
}

fn check_run_invariants(run: &Run) {
    let player = &run.player;
    assert!(player.x.is_finite() && player.y.is_finite());
    assert!(player.x >= 0.0 && player.x <= ARENA_W && player.y >= 0.0 && player.y <= ARENA_H);
    assert!(player.hp >= 0.0 && player.hp <= player.max_hp, "hp {}", player.hp);
    assert!(player.materials >= 0);
    assert!(player.heat.value >= 0.0 && player.heat.value <= HEAT_MAX);
    assert!(player.weapons.len() <= MAX_WEAPONS);
    for weapon in &player.weapons {
        assert!((1..=MAX_WEAPON_LEVEL).contains(&weapon.level));
    }
    assert!(run.enemies.len() <= MAX_ENEMIES + 8, "adds may overshoot the cap");
    for enemy in &run.enemies {
        assert!(enemy.x.is_finite() && enemy.y.is_finite());
        assert!(enemy.x >= 0.0 && enemy.x <= ARENA_W && enemy.y >= 0.0 && enemy.y <= ARENA_H);
        assert!(enemy.hp > 0.0 || run.state != RunState::Running);
    }
    for pickup in &run.pickups {
        assert!(!pickup.taken);
        assert_eq!(pickup.kind == forge_core::sim::PickupKind::Scrap, pickup.value > 0);
    }
}

#[test]
fn the_same_seed_and_the_same_hands_give_the_same_wave() {
    fn play(seed: u64) -> (f32, f32, u32, i32, usize) {
        let carry = Carry {
            hp: 40.0,
            materials: 0,
            build: Build::default(),
            weapons: vec![WeaponInst::new(WeaponId::Rivet, 1)],
            items: Vec::new(),
            danger: 0,
        };
        let mut run = Run::new(seed, 6, Character::Apprentice, carry);
        for tick in 0..2400 {
            let angle = tick as f32 * 0.01;
            run.step(WaveInput {
                move_x: angle.cos(),
                move_y: angle.sin(),
                vent: tick % 300 == 0,
            });
        }
        (
            run.player.x,
            run.player.y,
            run.kills,
            run.player.materials,
            run.enemies.len(),
        )
    }
    assert_eq!(play(42), play(42));
    assert_ne!(play(42), play(43));
}

#[test]
fn a_wave_ends_when_its_time_runs_out() {
    let carry = Carry {
        hp: 40.0,
        materials: 0,
        build: Build::default(),
        weapons: vec![WeaponInst::new(WeaponId::Hammer, 1)],
            items: Vec::new(),
            danger: 0,
        };
    let mut run = Run::new(7, 1, Character::Apprentice, carry);
    let mut ticks = 0;
    while run.state == RunState::Running {
        run.step(bot_wave_input(&run));
        ticks += 1;
        assert!(ticks < 60 * 120, "wave 1 should end within two minutes");
    }
    assert_eq!(run.state, RunState::Cleared);
    assert!(run.enemies.is_empty(), "the wave ends on an empty floor");
    assert!(run.pickups.is_empty(), "and every pickup is already collected");
}

#[test]
fn a_whole_run_plays_out_from_title_to_results() {
    let mut game = Game::new(Lang::En, 2026, None);
    assert_eq!(game.title_items(), vec![TitleItem::Start, TitleItem::Unlocks]);
    let mut ticks = 0;
    let mut phases = vec![game.phase];
    loop {
        let intent = bot_intent(&game);
        let events = game.update(&intent);
        if let Some(run) = game.run.as_ref() {
            if ticks % 20 == 0 {
                check_run_invariants(run);
            }
        }
        if game.phase != *phases.last().unwrap() {
            phases.push(game.phase);
        }
        assert!(events.len() < 400, "one tick cannot report that much");
        ticks += 1;
        if game.phase == Phase::Results
            && !game.results.is_some_and(|results| results.choice)
        {
            break;
        }
        assert!(ticks < 400_000, "a run should finish inside 400k ticks");
    }
    let results = game.results.expect("the run ends with results");
    assert_eq!(game.meta.runs, 1);
    assert_eq!(results.best, results.waves);
    assert!(results.cores >= results.waves as i32);
    assert!(phases.starts_with(&[
        Phase::Title,
        Phase::Character,
        Phase::Wave,
        Phase::LevelUp,
        Phase::Shop
    ]));
    assert!(results.waves >= 1, "the robot should survive wave one");
}

#[test]
fn a_run_saved_between_waves_can_be_picked_up_again() {
    let mut game = Game::new(Lang::Zh, 99, None);
    while game.phase != Phase::Shop {
        let intent = bot_intent(&game);
        game.update(&intent);
    }
    let text = game.save_text();
    let offers = game.shop.as_ref().unwrap().offers.clone();

    let mut resumed = Game::new(Lang::Zh, 1, save::decode(&text).ok());
    assert_eq!(resumed.title_items().len(), 3);
    resumed.update(&Intent {
        down: true,
        ..Intent::default()
    });
    resumed.update(&Intent {
        confirm: true,
        ..Intent::default()
    });
    assert_eq!(resumed.phase, Phase::Shop);
    assert_eq!(resumed.shop.as_ref().unwrap().offers, offers);

    while resumed.phase == Phase::Shop {
        let intent = bot_intent(&resumed);
        resumed.update(&intent);
    }
    assert_eq!(resumed.phase, Phase::Wave);
    assert_eq!(resumed.run.as_ref().unwrap().wave, 2);

    let text = resumed.save_text();
    let mut again = Game::new(Lang::Zh, 1, save::decode(&text).ok());
    again.update(&Intent {
        down: true,
        ..Intent::default()
    });
    again.update(&Intent {
        confirm: true,
        ..Intent::default()
    });
    assert_eq!(again.phase, Phase::Wave, "a run left mid-wave restarts that wave");
    assert_eq!(again.run.as_ref().unwrap().wave, 2);
}

#[test]
fn a_strong_robot_can_melt_the_furnace_heart() {
    let mut build = Build::default();
    for stat in [
        Stat::Damage,
        Stat::AttackSpeed,
        Stat::Crit,
        Stat::Armor,
        Stat::Cooling,
        Stat::Insulation,
        Stat::Regen,
        Stat::VentPower,
    ] {
        build.add(stat, 8);
    }
    let carry = Carry {
        hp: build.max_hp(40.0),
        materials: 0,
        build,
        weapons: [
            WeaponId::Hammer,
            WeaponId::Nailgun,
            WeaponId::Harpoon,
            WeaponId::Wrench,
            WeaponId::Molotov,
            WeaponId::ArcWelder,
        ]
        .into_iter()
        .map(|id| WeaponInst::new(id, 3))
        .collect(),
            items: Vec::new(),
            danger: 0,
        };
    let mut run = Run::new(31337, LAST_WAVE, Character::Apprentice, carry);
    let mut boss_seen = false;
    let mut ticks = 0;
    while run.state == RunState::Running {
        run.step(bot_wave_input(&run));
        if run.boss().is_some() {
            boss_seen = true;
        }
        if ticks % 20 == 0 {
            check_run_invariants(&run);
        }
        ticks += 1;
        assert!(ticks < 60 * 600, "the boss should fall inside ten minutes");
    }
    assert!(boss_seen);
    assert_eq!(run.state, RunState::Victory, "state {:?}", run.state);
    assert!(run.enemies.is_empty());
}

#[test]
fn every_weapon_can_fire_and_melt_slag() {
    for id in forge_core::content::WEAPONS {
        let mut build = Build::default();
        build.add(Stat::Damage, 4);
        let carry = Carry {
            hp: 1000.0,
            materials: 0,
            build,
            weapons: vec![WeaponInst::new(id, 2)],
            items: Vec::new(),
            danger: 0,
        };
        let mut run = Run::new(9, 4, Character::Apprentice, carry);
        for _ in 0..60 * 20 {
            run.step(bot_wave_input(&run));
        }
        assert!(run.kills > 0, "{id:?} never melted a single slag");
    }
}

#[test]
fn enemies_stay_out_of_each_other() {
    let carry = Carry {
        hp: 1000.0,
        materials: 0,
        build: Build::default(),
        weapons: Vec::new(),
            items: Vec::new(),
            danger: 0,
        };
    let mut run = Run::new(5, 12, Character::Apprentice, carry);
    for _ in 0..60 * 40 {
        run.step(WaveInput::default());
    }
    assert!(run.enemies.len() > 5, "wave 12 should have a crowd by now");
    let mut overlapping = 0;
    for (i, a) in run.enemies.iter().enumerate() {
        for b in run.enemies.iter().skip(i + 1) {
            let distance = (a.x - b.x).hypot(a.y - b.y);
            if distance < (a.radius + b.radius) * 0.5 {
                overlapping += 1;
            }
        }
    }
    assert!(
        overlapping * 20 < run.enemies.len() * run.enemies.len(),
        "{overlapping} deeply overlapping pairs out of {} enemies",
        run.enemies.len()
    );
}

#[test]
fn every_enemy_kind_can_appear_and_die() {
    let mut build = Build::default();
    build.add(Stat::Damage, 20);
    let carry = Carry {
        hp: 1000.0,
        materials: 0,
        build,
        weapons: vec![WeaponInst::new(WeaponId::Hammer, 5), WeaponInst::new(WeaponId::Rivet, 5)],
            items: Vec::new(),
            danger: 0,
        };
    let mut seen: Vec<EnemyKind> = Vec::new();
    for wave in [1, 3, 5, 6, 8, 11, 13, 15] {
        let mut run = Run::new(1000 + wave as u64, wave, Character::Apprentice, carry.clone());
        for _ in 0..60 * 30 {
            run.step(bot_wave_input(&run));
            for enemy in &run.enemies {
                if !seen.contains(&enemy.kind) {
                    seen.push(enemy.kind);
                }
            }
        }
    }
    for kind in [
        EnemyKind::Slag,
        EnemyKind::Cinder,
        EnemyKind::Spark,
        EnemyKind::Brute,
        EnemyKind::Molten,
        EnemyKind::Shield,
        EnemyKind::Splitter,
        EnemyKind::Ember,
    ] {
        assert!(seen.contains(&kind), "{kind:?} never showed up");
    }
}

#[test]
fn elites_turn_up_on_elite_waves_and_are_bigger_and_tougher() {
    let carry = Carry {
        hp: 1000.0,
        materials: 0,
        build: Build::default(),
        weapons: vec![WeaponInst::new(WeaponId::Rivet, 1)],
            items: Vec::new(),
            danger: 0,
        };
    let mut total = 0;
    for wave in 1..=7 {
        let run = Run::new(11, wave, Character::Apprentice, carry.clone());
        let elites: Vec<_> = run.enemies.iter().filter(|enemy| enemy.elite).collect();
        assert_eq!(
            elites.len() as u32,
            forge_core::waves::elite_count(wave),
            "wave {wave}"
        );
        for elite in elites {
            total += 1;
            let base = elite.kind.def();
            assert!(elite.radius > base.radius * 1.2, "an elite is bigger");
            assert!(
                elite.max_hp > base.hp * 8.0,
                "an elite is far tougher: {} hp",
                elite.max_hp
            );
        }
    }
    assert!(total >= 2, "waves 4 and 7 each bring an elite");
}

#[test]
fn every_robot_can_start_a_wave_with_its_own_weapon() {
    for character in forge_core::content::CHARACTERS {
        let def = character.def();
        let carry = Carry {
            hp: def.hp,
            materials: 0,
            build: Build::default(),
            weapons: def
                .weapons
                .iter()
                .map(|id| WeaponInst::new(*id, 1))
                .collect(),
            items: Vec::new(),
            danger: 0,
        };
        let mut run = Run::new(3, 1, character, carry);
        assert_eq!(run.player.weapons.len(), def.weapons.len());
        // Walk toward the closest slag, so a wrench robot gets to swing too.
        for _ in 0..60 * 15 {
            let (px, py) = (run.player.x, run.player.y);
            let nearest = run
                .enemies
                .iter()
                .filter(|enemy| !enemy.dead)
                .map(|enemy| (enemy.x - px).hypot(enemy.y - py).max(1.0))
                .fold(f32::INFINITY, f32::min);
            let (mut mx, mut my) = (0.0, 0.0);
            if nearest.is_finite() && nearest > 70.0 {
                if let Some(enemy) = run
                    .enemies
                    .iter()
                    .filter(|enemy| !enemy.dead)
                    .min_by(|a, b| {
                        (a.x - px)
                            .hypot(a.y - py)
                            .total_cmp(&(b.x - px).hypot(b.y - py))
                    })
                {
                    let (dx, dy) = (enemy.x - px, enemy.y - py);
                    let distance = dx.hypot(dy).max(1.0);
                    mx = dx / distance;
                    my = dy / distance;
                }
            }
            run.step(WaveInput {
                move_x: mx,
                move_y: my,
                vent: run.player.heat.can_vent(),
            });
            if run.kills > 0 {
                break;
            }
        }
        assert!(run.kills > 0, "{character:?} never melted slag");
    }
}

#[test]
fn the_daily_challenge_uses_one_shared_seed_and_tracks_todays_best() {
    use forge_core::daily::{self, DAILY_DANGER};

    let day = 20_261_220;
    let mut game = Game::new(Lang::En, 999, None);
    game.set_day(day);

    // The daily entry is present, and shares its seed with any other device.
    assert!(game.title_items().contains(&TitleItem::Daily));
    assert_eq!(game.daily_seed(), Some(daily::seed_for(day)));
    assert_eq!(game.daily_best(), 0);

    // Pick Daily, then confirm a character: seed and danger are forced.
    let daily_index = game.title_items().iter().position(|i| *i == TitleItem::Daily).unwrap();
    for _ in 0..daily_index {
        game.update(&Intent { down: true, ..Intent::default() });
    }
    game.update(&Intent { confirm: true, ..Intent::default() });
    assert_eq!(game.phase, Phase::Character);
    assert!(game.daily_active);
    game.danger = 3; // a daily run refuses to change danger
    game.update(&Intent { confirm: true, ..Intent::default() });
    assert_eq!(game.phase, Phase::Wave);
    assert_eq!(game.danger, DAILY_DANGER);
    assert_eq!(game.seed, daily::seed_for(day));
    assert!(game.run.as_ref().is_some_and(|run| run.hazards.len() >= 1));

    // Any other device starting the same day lands on the same floor.
    let mut twin = Game::new(Lang::En, 12345, None);
    twin.set_day(day);
    let twin_index = twin.title_items().iter().position(|i| *i == TitleItem::Daily).unwrap();
    for _ in 0..twin_index {
        twin.update(&Intent { down: true, ..Intent::default() });
    }
    twin.update(&Intent { confirm: true, ..Intent::default() });
    twin.update(&Intent { confirm: true, ..Intent::default() });
    assert_eq!(twin.seed, game.seed);
    assert_eq!(
        twin.run.as_ref().map(|run| run.enemies.iter().map(|e| (e.x, e.y)).collect::<Vec<_>>()),
        game.run.as_ref().map(|run| run.enemies.iter().map(|e| (e.x, e.y)).collect::<Vec<_>>()),
    );

    // A finished daily run is saved with its flag and books the daily best.
    let saved = game.save_data();
    assert!(saved.run.as_ref().is_some_and(|run| run.daily));
    let text = save::encode(&saved);
    let reloaded = save::decode(&text).unwrap();
    assert!(reloaded.run.as_ref().is_some_and(|run| run.daily));

    // Abandon the wave from the pause menu and check the record and results.
    game.update(&Intent { pause: true, ..Intent::default() });
    game.update(&Intent { down: true, ..Intent::default() });
    game.update(&Intent { confirm: true, ..Intent::default() });
    assert_eq!(game.phase, Phase::Results);
    let results = game.results.unwrap();
    assert!(results.daily);
    assert_eq!(game.daily_best(), results.waves);
    assert_eq!(results.best, results.waves);
}
