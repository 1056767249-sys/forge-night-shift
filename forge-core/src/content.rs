//! The numbers of the game: weapons, enemies, upgrades, characters, unlocks.

use crate::text::Key;

pub const DT: f32 = 1.0 / 60.0;
pub const ARENA_W: f32 = 1280.0;
pub const ARENA_H: f32 = 960.0;
pub const MAX_WEAPONS: usize = 6;
pub const MAX_ENEMIES: usize = 140;
pub const MAX_WEAPON_LEVEL: u8 = 5;
pub const LAST_WAVE: u32 = 20;
pub const PLAYER_RADIUS: f32 = 13.0;
pub const BASE_SPEED: f32 = 185.0;
pub const BASE_PICKUP_RANGE: f32 = 64.0;
pub const SPARE_PARTS_SCRAP: i32 = 25;
pub const LEVEL_CHOICES: usize = 4;

/// The highest danger level a run can be started on.
pub const MAX_DANGER: u8 = 3;

fn danger(danger: u8) -> f32 {
    danger.min(MAX_DANGER) as f32
}

/// Enemy health added per danger level: +25% each.
pub fn danger_hp_mult(danger_level: u8) -> f32 {
    1.0 + 0.25 * danger(danger_level)
}

/// Enemy touch damage added per danger level: +12% each.
pub fn danger_touch_mult(danger_level: u8) -> f32 {
    1.0 + 0.12 * danger(danger_level)
}

/// Wave budget added per danger level: +12% each.
pub fn danger_budget_mult(danger_level: u8) -> f32 {
    1.0 + 0.12 * danger(danger_level)
}

/// Cores earned from a run: +50% per danger level.
pub fn danger_core_mult(danger_level: u8) -> f32 {
    1.0 + 0.5 * danger(danger_level)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum UnlockId {
    Rail,
    Saw,
    Welder,
    Parts,
    Stoker,
}

pub const UNLOCKS: [UnlockId; 5] = [
    UnlockId::Rail,
    UnlockId::Saw,
    UnlockId::Welder,
    UnlockId::Parts,
    UnlockId::Stoker,
];

pub struct UnlockDef {
    pub name: Key,
    pub desc: Key,
    pub cost: i32,
}

impl UnlockId {
    pub fn def(self) -> UnlockDef {
        match self {
            UnlockId::Rail => UnlockDef {
                name: Key::UnlockRail,
                desc: Key::UnlockRailDesc,
                cost: 12,
            },
            UnlockId::Saw => UnlockDef {
                name: Key::UnlockSaw,
                desc: Key::UnlockSawDesc,
                cost: 12,
            },
            UnlockId::Welder => UnlockDef {
                name: Key::UnlockWelder,
                desc: Key::UnlockWelderDesc,
                cost: 20,
            },
            UnlockId::Parts => UnlockDef {
                name: Key::UnlockParts,
                desc: Key::UnlockPartsDesc,
                cost: 8,
            },
            UnlockId::Stoker => UnlockDef {
                name: Key::UnlockStoker,
                desc: Key::UnlockStokerDesc,
                cost: 16,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum WeaponId {
    Hammer,
    Rivet,
    Torch,
    Flamer,
    Rail,
    Saw,
    Wrench,
    Nailgun,
    Harpoon,
    Drill,
    Molotov,
    ArcWelder,
    Anvil,
    SteamCannon,
    Pulse,
    Cryo,
    Tesla,
    Grinder,
    Beacon,
}

pub const WEAPONS: [WeaponId; 19] = [
    WeaponId::Hammer,
    WeaponId::Rivet,
    WeaponId::Torch,
    WeaponId::Flamer,
    WeaponId::Rail,
    WeaponId::Saw,
    WeaponId::Wrench,
    WeaponId::Nailgun,
    WeaponId::Harpoon,
    WeaponId::Drill,
    WeaponId::Molotov,
    WeaponId::ArcWelder,
    WeaponId::Anvil,
    WeaponId::SteamCannon,
    WeaponId::Pulse,
    WeaponId::Cryo,
    WeaponId::Tesla,
    WeaponId::Grinder,
    WeaponId::Beacon,
];

/// How a weapon delivers its damage; items can favour one way of fighting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeaponTag {
    Melee,
    Ranged,
    Thrown,
}

pub struct WeaponDef {
    pub name: Key,
    pub desc: Key,
    pub tag: WeaponTag,
    pub damage: f32,
    pub cooldown: f32,
    pub range: f32,
    pub heat: f32,
    pub price: i32,
    pub unlock: Option<UnlockId>,
}

impl WeaponId {
    pub fn def(self) -> WeaponDef {
        match self {
            WeaponId::Hammer => WeaponDef {
                name: Key::WpnHammer,
                desc: Key::WpnHammerDesc,
                damage: 26.0,
                cooldown: 1.5,
                range: 92.0,
                heat: 3.6,
                price: 18,
                tag: WeaponTag::Melee,
                unlock: None,
            },
            WeaponId::Rivet => WeaponDef {
                name: Key::WpnRivet,
                desc: Key::WpnRivetDesc,
                damage: 9.0,
                cooldown: 0.38,
                range: 420.0,
                heat: 0.9,
                price: 14,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Torch => WeaponDef {
                name: Key::WpnTorch,
                desc: Key::WpnTorchDesc,
                damage: 4.5,
                cooldown: 0.1,
                range: 190.0,
                heat: 0.24,
                price: 16,
                tag: WeaponTag::Melee,
                unlock: None,
            },
            WeaponId::Flamer => WeaponDef {
                name: Key::WpnFlamer,
                desc: Key::WpnFlamerDesc,
                damage: 3.2,
                cooldown: 0.1,
                range: 170.0,
                heat: 0.24,
                price: 16,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Rail => WeaponDef {
                name: Key::WpnRail,
                desc: Key::WpnRailDesc,
                damage: 60.0,
                cooldown: 2.6,
                range: 640.0,
                heat: 6.2,
                price: 26,
                tag: WeaponTag::Ranged,
                unlock: Some(UnlockId::Rail),
            },
            WeaponId::Saw => WeaponDef {
                name: Key::WpnSaw,
                desc: Key::WpnSawDesc,
                damage: 8.0,
                cooldown: 0.35,
                range: 78.0,
                heat: 0.42,
                price: 22,
                tag: WeaponTag::Melee,
                unlock: Some(UnlockId::Saw),
            },
            WeaponId::Wrench => WeaponDef {
                name: Key::WpnWrench,
                desc: Key::WpnWrenchDesc,
                damage: 20.0,
                cooldown: 0.9,
                range: 100.0,
                heat: 2.2,
                price: 15,
                tag: WeaponTag::Melee,
                unlock: None,
            },
            WeaponId::Nailgun => WeaponDef {
                name: Key::WpnNailgun,
                desc: Key::WpnNailgunDesc,
                damage: 5.5,
                cooldown: 0.55,
                range: 250.0,
                heat: 1.0,
                price: 15,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Harpoon => WeaponDef {
                name: Key::WpnHarpoon,
                desc: Key::WpnHarpoonDesc,
                damage: 34.0,
                cooldown: 1.25,
                range: 480.0,
                heat: 2.2,
                price: 21,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Drill => WeaponDef {
                name: Key::WpnDrill,
                desc: Key::WpnDrillDesc,
                damage: 6.0,
                cooldown: 0.2,
                range: 66.0,
                heat: 0.35,
                price: 16,
                tag: WeaponTag::Melee,
                unlock: None,
            },
            WeaponId::Molotov => WeaponDef {
                name: Key::WpnMolotov,
                desc: Key::WpnMolotovDesc,
                damage: 18.0,
                cooldown: 1.3,
                range: 340.0,
                heat: 2.4,
                price: 19,
                tag: WeaponTag::Thrown,
                unlock: None,
            },
            WeaponId::ArcWelder => WeaponDef {
                name: Key::WpnArcWelder,
                desc: Key::WpnArcWelderDesc,
                damage: 11.0,
                cooldown: 0.65,
                range: 300.0,
                heat: 1.4,
                price: 22,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Anvil => WeaponDef {
                name: Key::WpnAnvil,
                desc: Key::WpnAnvilDesc,
                damage: 85.0,
                cooldown: 3.2,
                range: 520.0,
                heat: 5.5,
                price: 28,
                tag: WeaponTag::Thrown,
                unlock: None,
            },
            WeaponId::SteamCannon => WeaponDef {
                name: Key::WpnSteamCannon,
                desc: Key::WpnSteamCannonDesc,
                damage: 6.0,
                cooldown: 0.5,
                range: 150.0,
                heat: 0.9,
                price: 17,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Pulse => WeaponDef {
                name: Key::WpnPulse,
                desc: Key::WpnPulseDesc,
                damage: 6.2,
                cooldown: 0.5,
                range: 260.0,
                heat: 0.8,
                price: 17,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Cryo => WeaponDef {
                name: Key::WpnCryo,
                desc: Key::WpnCryoDesc,
                damage: 11.0,
                cooldown: 0.42,
                range: 340.0,
                heat: 0.2,
                price: 20,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Tesla => WeaponDef {
                name: Key::WpnTesla,
                desc: Key::WpnTeslaDesc,
                damage: 13.0,
                cooldown: 0.7,
                range: 300.0,
                heat: 1.2,
                price: 23,
                tag: WeaponTag::Ranged,
                unlock: None,
            },
            WeaponId::Grinder => WeaponDef {
                name: Key::WpnGrinder,
                desc: Key::WpnGrinderDesc,
                damage: 7.0,
                cooldown: 0.24,
                range: 70.0,
                heat: 0.4,
                price: 18,
                tag: WeaponTag::Melee,
                unlock: None,
            },
            WeaponId::Beacon => WeaponDef {
                name: Key::WpnBeacon,
                desc: Key::WpnBeaconDesc,
                damage: 26.0,
                cooldown: 1.5,
                range: 360.0,
                heat: 2.6,
                price: 22,
                tag: WeaponTag::Thrown,
                unlock: None,
            },
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            WeaponId::Hammer => "hammer",
            WeaponId::Rivet => "rivet",
            WeaponId::Torch => "torch",
            WeaponId::Flamer => "flamer",
            WeaponId::Rail => "rail",
            WeaponId::Saw => "saw",
            WeaponId::Wrench => "wrench",
            WeaponId::Nailgun => "nailgun",
            WeaponId::Harpoon => "harpoon",
            WeaponId::Drill => "drill",
            WeaponId::Molotov => "molotov",
            WeaponId::ArcWelder => "arcwelder",
            WeaponId::Anvil => "anvil",
            WeaponId::SteamCannon => "steamcannon",
            WeaponId::Pulse => "pulse",
            WeaponId::Cryo => "cryo",
            WeaponId::Tesla => "tesla",
            WeaponId::Grinder => "grinder",
            WeaponId::Beacon => "beacon",
        }
    }

    pub fn from_code(code: &str) -> Option<WeaponId> {
        WEAPONS.into_iter().find(|id| id.code() == code)
    }

    /// Damage of one hit at a weapon level.
    pub fn damage_at(self, level: u8) -> f32 {
        const LEVEL_DAMAGE: [f32; 5] = [1.0, 1.35, 1.8, 2.4, 3.2];
        let index = (level.clamp(1, MAX_WEAPON_LEVEL) - 1) as usize;
        self.def().damage * LEVEL_DAMAGE[index]
    }

    /// How many things the weapon puts out at a level: rivets, rails, blades,
    /// nails, chain jumps.
    pub fn count_at(self, level: u8) -> u8 {
        const LEVEL_COUNT: [u8; 5] = [1, 2, 2, 3, 3];
        const LEVEL_VALUE: [u8; 5] = [0, 1, 2, 3, 4];
        let index = (level.clamp(1, MAX_WEAPON_LEVEL) - 1) as usize;
        match self {
            WeaponId::Hammer | WeaponId::Torch | WeaponId::Flamer | WeaponId::Wrench => 1,
            WeaponId::Rivet | WeaponId::Rail => LEVEL_COUNT[index],
            WeaponId::Saw => 2 + LEVEL_COUNT[index],
            WeaponId::Nailgun => 3 + LEVEL_VALUE[index],
            WeaponId::Harpoon => [1, 1, 2, 2, 2][index],
            WeaponId::Drill | WeaponId::SteamCannon | WeaponId::Anvil => 1,
            WeaponId::Molotov | WeaponId::Beacon => [1, 1, 2, 2, 2][index],
            WeaponId::ArcWelder | WeaponId::Tesla => 2 + LEVEL_VALUE[index],
            WeaponId::Pulse => LEVEL_COUNT[index],
            WeaponId::Cryo => 1,
            WeaponId::Grinder => 2 + LEVEL_VALUE[index],
        }
    }

    /// Reach of the weapon at a level, for the ones that grow outward.
    pub fn reach_at(self, level: u8) -> f32 {
        const LEVEL_REACH: [f32; 5] = [1.0, 1.08, 1.16, 1.25, 1.35];
        let index = (level.clamp(1, MAX_WEAPON_LEVEL) - 1) as usize;
        self.def().range * LEVEL_REACH[index]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct WeaponInst {
    pub id: WeaponId,
    pub level: u8,
    pub cd: f32,
}

impl WeaponInst {
    pub fn new(id: WeaponId, level: u8) -> WeaponInst {
        WeaponInst {
            id,
            level: level.clamp(1, MAX_WEAPON_LEVEL),
            cd: 0.0,
        }
    }
}

/// The three foundry sets. Gear from one set works better together, like a
/// toolbox, a smelter's fire and the heavy hitters.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeaponSet {
    Toolbox,
    Smelter,
    Heavy,
    Lab,
}

pub const WEAPON_SETS: [WeaponSet; 4] =
    [WeaponSet::Toolbox, WeaponSet::Smelter, WeaponSet::Heavy, WeaponSet::Lab];

impl WeaponSet {
    pub fn name(self) -> Key {
        match self {
            WeaponSet::Toolbox => Key::SetToolbox,
            WeaponSet::Smelter => Key::SetSmelter,
            WeaponSet::Heavy => Key::SetHeavy,
            WeaponSet::Lab => Key::SetLab,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

impl WeaponId {
    pub fn set(self) -> WeaponSet {
        match self {
            WeaponId::Wrench | WeaponId::Drill | WeaponId::Saw | WeaponId::Nailgun
            | WeaponId::Rivet => WeaponSet::Toolbox,
            WeaponId::Torch | WeaponId::Flamer | WeaponId::Molotov | WeaponId::ArcWelder
            | WeaponId::SteamCannon => WeaponSet::Smelter,
            WeaponId::Hammer | WeaponId::Anvil | WeaponId::Rail | WeaponId::Harpoon => {
                WeaponSet::Heavy
            }
            WeaponId::Pulse | WeaponId::Cryo | WeaponId::Tesla | WeaponId::Grinder
            | WeaponId::Beacon => WeaponSet::Lab,
        }
    }
}

/// The tier a set reaches with `count` weapons carried: 2, 4 and 6 pieces.
pub fn set_tier(count: u8) -> u8 {
    if count >= 6 {
        3
    } else if count >= 4 {
        2
    } else if count >= 2 {
        1
    } else {
        0
    }
}

/// How many carried weapons belong to each set, in `WEAPON_SETS` order.
pub fn set_counts(weapons: &[WeaponInst]) -> [u8; 4] {
    let mut counts = [0u8; 4];
    for weapon in weapons {
        counts[weapon.id.set().index()] += 1;
    }
    counts
}

/// What the carried weapons' sets do for the robot.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SetBonus {
    pub attack_speed: f32,
    pub damage: f32,
    pub heat_gain: f32,
    /// Extra flat critical chance from a lab set.
    pub crit: f32,
}

impl Default for SetBonus {
    fn default() -> SetBonus {
        SetBonus {
            attack_speed: 1.0,
            damage: 1.0,
            heat_gain: 1.0,
            crit: 0.0,
        }
    }
}

/// Set bonuses: a toolbox speeds every weapon up, the smelter set makes
/// firing run cooler, and the heavy set hits harder.
pub fn set_bonus(weapons: &[WeaponInst]) -> SetBonus {
    let counts = set_counts(weapons);
    let tier = |set: WeaponSet| set_tier(counts[set.index()]) as usize;
    let tool = tier(WeaponSet::Toolbox);
    let smelt = tier(WeaponSet::Smelter);
    let heavy = tier(WeaponSet::Heavy);
    let lab = tier(WeaponSet::Lab);
    SetBonus {
        attack_speed: 1.0 + [0.0, 0.08, 0.16, 0.26][tool],
        heat_gain: 1.0 - [0.0, 0.08, 0.15, 0.24][smelt],
        damage: 1.0 + [0.0, 0.10, 0.20, 0.34][heavy],
        crit: [0.0, 0.05, 0.10, 0.18][lab],
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EnemyKind {
    Slag,
    Cinder,
    Spark,
    Brute,
    Molten,
    Shield,
    Splitter,
    Ember,
    Boss,
}

pub const ENEMIES: [EnemyKind; 9] = [
    EnemyKind::Slag,
    EnemyKind::Cinder,
    EnemyKind::Spark,
    EnemyKind::Brute,
    EnemyKind::Molten,
    EnemyKind::Shield,
    EnemyKind::Splitter,
    EnemyKind::Ember,
    EnemyKind::Boss,
];

pub struct EnemyDef {
    pub name: Key,
    pub hp: f32,
    pub speed: f32,
    pub radius: f32,
    pub touch: f32,
    pub armor: f32,
    pub cost: f32,
    pub drop: i32,
}

impl EnemyKind {
    pub fn def(self) -> EnemyDef {
        match self {
            EnemyKind::Slag => EnemyDef {
                name: Key::EnemySlag,
                hp: 14.0,
                speed: 78.0,
                radius: 13.0,
                touch: 4.0,
                armor: 0.0,
                cost: 1.0,
                drop: 1,
            },
            EnemyKind::Cinder => EnemyDef {
                name: Key::EnemyCinder,
                hp: 9.0,
                speed: 124.0,
                radius: 10.0,
                touch: 3.0,
                armor: 0.0,
                cost: 1.2,
                drop: 1,
            },
            EnemyKind::Spark => EnemyDef {
                name: Key::EnemySpark,
                hp: 4.0,
                speed: 152.0,
                radius: 7.0,
                touch: 2.0,
                armor: 0.0,
                cost: 0.5,
                drop: 1,
            },
            EnemyKind::Brute => EnemyDef {
                name: Key::EnemyBrute,
                hp: 60.0,
                speed: 56.0,
                radius: 22.0,
                touch: 9.0,
                armor: 0.0,
                cost: 4.0,
                drop: 4,
            },
            EnemyKind::Molten => EnemyDef {
                name: Key::EnemyMolten,
                hp: 24.0,
                speed: 72.0,
                radius: 15.0,
                touch: 5.0,
                armor: 0.0,
                cost: 2.5,
                drop: 3,
            },
            EnemyKind::Shield => EnemyDef {
                name: Key::EnemyShield,
                hp: 40.0,
                speed: 68.0,
                radius: 16.0,
                touch: 6.0,
                armor: 4.0,
                cost: 3.5,
                drop: 4,
            },
            EnemyKind::Splitter => EnemyDef {
                name: Key::EnemySplitter,
                hp: 20.0,
                speed: 98.0,
                radius: 15.0,
                touch: 4.0,
                armor: 0.0,
                cost: 2.0,
                drop: 2,
            },
            EnemyKind::Ember => EnemyDef {
                name: Key::EnemyEmber,
                hp: 30.0,
                speed: 62.0,
                radius: 14.0,
                touch: 4.0,
                armor: 0.0,
                cost: 3.0,
                drop: 4,
            },
            EnemyKind::Boss => EnemyDef {
                name: Key::EnemyBoss,
                hp: 14000.0,
                speed: 58.0,
                radius: 52.0,
                touch: 14.0,
                armor: 0.0,
                cost: 0.0,
                drop: 0,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stat {
    MaxHp,
    Regen,
    Damage,
    AttackSpeed,
    Crit,
    Armor,
    MoveSpeed,
    PickupRange,
    Cooling,
    Insulation,
    VentPower,
    Material,
    Dodge,
    Lifesteal,
    Luck,
}

pub const STATS: [Stat; 15] = [
    Stat::MaxHp,
    Stat::Regen,
    Stat::Damage,
    Stat::AttackSpeed,
    Stat::Crit,
    Stat::Armor,
    Stat::MoveSpeed,
    Stat::PickupRange,
    Stat::Cooling,
    Stat::Insulation,
    Stat::VentPower,
    Stat::Material,
    Stat::Dodge,
    Stat::Lifesteal,
    Stat::Luck,
];

pub struct StatDef {
    pub name: Key,
    pub desc: Key,
    pub price: i32,
}

impl Stat {
    pub fn def(self) -> StatDef {
        match self {
            Stat::MaxHp => StatDef {
                name: Key::StatMaxHp,
                desc: Key::StatMaxHpDesc,
                price: 12,
            },
            Stat::Regen => StatDef {
                name: Key::StatRegen,
                desc: Key::StatRegenDesc,
                price: 14,
            },
            Stat::Damage => StatDef {
                name: Key::StatDamage,
                desc: Key::StatDamageDesc,
                price: 16,
            },
            Stat::AttackSpeed => StatDef {
                name: Key::StatAttackSpeed,
                desc: Key::StatAttackSpeedDesc,
                price: 16,
            },
            Stat::Crit => StatDef {
                name: Key::StatCrit,
                desc: Key::StatCritDesc,
                price: 14,
            },
            Stat::Armor => StatDef {
                name: Key::StatArmor,
                desc: Key::StatArmorDesc,
                price: 14,
            },
            Stat::MoveSpeed => StatDef {
                name: Key::StatMoveSpeed,
                desc: Key::StatMoveSpeedDesc,
                price: 12,
            },
            Stat::PickupRange => StatDef {
                name: Key::StatPickupRange,
                desc: Key::StatPickupRangeDesc,
                price: 10,
            },
            Stat::Cooling => StatDef {
                name: Key::StatCooling,
                desc: Key::StatCoolingDesc,
                price: 14,
            },
            Stat::Insulation => StatDef {
                name: Key::StatInsulation,
                desc: Key::StatInsulationDesc,
                price: 14,
            },
            Stat::VentPower => StatDef {
                name: Key::StatVentPower,
                desc: Key::StatVentPowerDesc,
                price: 12,
            },
            Stat::Material => StatDef {
                name: Key::StatMaterial,
                desc: Key::StatMaterialDesc,
                price: 12,
            },
            Stat::Dodge => StatDef {
                name: Key::StatDodge,
                desc: Key::StatDodgeDesc,
                price: 14,
            },
            Stat::Lifesteal => StatDef {
                name: Key::StatLifesteal,
                desc: Key::StatLifestealDesc,
                price: 16,
            },
            Stat::Luck => StatDef {
                name: Key::StatLuck,
                desc: Key::StatLuckDesc,
                price: 12,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
}

impl Rarity {
    pub fn levels(self) -> u8 {
        match self {
            Rarity::Common => 1,
            Rarity::Rare => 2,
            Rarity::Epic => 3,
        }
    }

    pub fn name(self) -> Key {
        match self {
            Rarity::Common => Key::RarityCommon,
            Rarity::Rare => Key::RarityRare,
            Rarity::Epic => Key::RarityEpic,
        }
    }

    pub fn price_mult(self) -> f32 {
        match self {
            Rarity::Common => 1.0,
            Rarity::Rare => 1.5,
            Rarity::Epic => 2.2,
        }
    }
}

/// How many levels of each stat the robot has. Every value the simulation
/// needs is derived from it, so a save only has to keep these numbers.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Build {
    pub levels: [u8; 15],
}

impl Build {
    pub fn level(&self, stat: Stat) -> u8 {
        self.levels[stat as usize]
    }

    pub fn add(&mut self, stat: Stat, amount: u8) {
        let slot = &mut self.levels[stat as usize];
        *slot = slot.saturating_add(amount);
    }

    pub fn max_hp(&self, base: f32) -> f32 {
        base + 6.0 * self.level(Stat::MaxHp) as f32
    }

    pub fn regen(&self) -> f32 {
        0.25 * self.level(Stat::Regen) as f32
    }

    pub fn damage_mult(&self) -> f32 {
        1.0 + 0.08 * self.level(Stat::Damage) as f32
    }

    pub fn attack_speed(&self) -> f32 {
        1.0 + 0.07 * self.level(Stat::AttackSpeed) as f32
    }

    pub fn crit_chance(&self) -> f32 {
        (0.05 + 0.05 * self.level(Stat::Crit) as f32).min(0.75)
    }

    pub fn armor(&self) -> f32 {
        self.level(Stat::Armor) as f32
    }

    pub fn speed_mult(&self) -> f32 {
        1.0 + 0.04 * self.level(Stat::MoveSpeed) as f32
    }

    pub fn pickup_range(&self) -> f32 {
        BASE_PICKUP_RANGE * (1.0 + 0.18 * self.level(Stat::PickupRange) as f32)
    }

    pub fn cooling_mult(&self) -> f32 {
        1.0 + 0.12 * self.level(Stat::Cooling) as f32
    }

    pub fn heat_gain_mult(&self) -> f32 {
        (1.0 - 0.06 * self.level(Stat::Insulation) as f32).max(0.4)
    }

    pub fn vent_mult(&self) -> f32 {
        1.0 + 0.15 * self.level(Stat::VentPower) as f32
    }

    pub fn material_mult(&self) -> f32 {
        1.0 + 0.10 * self.level(Stat::Material) as f32
    }

    /// Chance a hit is slipped entirely, capped at one in two.
    pub fn dodge_chance(&self) -> f32 {
        (0.06 * self.level(Stat::Dodge) as f32).min(0.5)
    }

    /// Chance a hit siphons a point of health back, capped at one in two.
    pub fn lifesteal_chance(&self) -> f32 {
        (0.05 * self.level(Stat::Lifesteal) as f32).min(0.5)
    }

    /// Luck, in levels: better odds of rare offers and a little more scrap.
    pub fn luck(&self) -> u32 {
        self.level(Stat::Luck) as u32
    }

    pub fn luck_mult(&self) -> f32 {
        1.0 + 0.04 * self.level(Stat::Luck) as f32
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Character {
    Apprentice,
    Rigger,
    Sparky,
    Welder,
    Stoker,
    Mender,
    Sapper,
    Vulcan,
}

pub const CHARACTERS: [Character; 8] = [
    Character::Apprentice,
    Character::Rigger,
    Character::Sparky,
    Character::Welder,
    Character::Stoker,
    Character::Mender,
    Character::Sapper,
    Character::Vulcan,
];

pub struct CharacterDef {
    pub name: Key,
    pub desc: Key,
    pub weapons: &'static [WeaponId],
    pub unlock: Option<UnlockId>,
    pub hp: f32,
    pub cooling: f32,
    pub damage_mult: f32,
    pub attack_speed: f32,
    pub speed_mult: f32,
    pub armor: f32,
    pub heat_mult: f32,
    pub crit: f32,
}

impl Character {
    pub fn def(self) -> CharacterDef {
        match self {
            Character::Apprentice => CharacterDef {
                name: Key::CharApprentice,
                desc: Key::CharApprenticeDesc,
                weapons: &[WeaponId::Rivet],
                unlock: None,
                hp: 40.0,
                cooling: 1.0,
                damage_mult: 1.0,
                attack_speed: 1.0,
                speed_mult: 1.0,
                armor: 0.0,
                heat_mult: 1.0,
                crit: 0.0,
            },
            Character::Rigger => CharacterDef {
                name: Key::CharRigger,
                desc: Key::CharRiggerDesc,
                weapons: &[WeaponId::Wrench],
                unlock: None,
                hp: 46.0,
                cooling: 1.0,
                damage_mult: 1.08,
                attack_speed: 1.0,
                speed_mult: 0.92,
                armor: 2.0,
                heat_mult: 1.0,
                crit: 0.0,
            },
            Character::Sparky => CharacterDef {
                name: Key::CharSparky,
                desc: Key::CharSparkyDesc,
                weapons: &[WeaponId::ArcWelder],
                unlock: None,
                hp: 34.0,
                cooling: 1.0,
                damage_mult: 0.9,
                attack_speed: 1.15,
                speed_mult: 1.0,
                armor: 0.0,
                heat_mult: 1.0,
                crit: 0.10,
            },
            Character::Welder => CharacterDef {
                name: Key::CharWelder,
                desc: Key::CharWelderDesc,
                weapons: &[WeaponId::Torch],
                unlock: Some(UnlockId::Welder),
                hp: 32.0,
                cooling: 1.25,
                damage_mult: 1.0,
                attack_speed: 1.0,
                speed_mult: 1.0,
                armor: 0.0,
                heat_mult: 1.0,
                crit: 0.0,
            },
            Character::Stoker => CharacterDef {
                name: Key::CharStoker,
                desc: Key::CharStokerDesc,
                weapons: &[WeaponId::SteamCannon],
                unlock: Some(UnlockId::Stoker),
                hp: 40.0,
                cooling: 1.15,
                damage_mult: 1.0,
                attack_speed: 1.0,
                speed_mult: 0.95,
                armor: 0.0,
                heat_mult: 0.72,
                crit: 0.0,
            },
            Character::Mender => CharacterDef {
                name: Key::CharMender,
                desc: Key::CharMenderDesc,
                weapons: &[WeaponId::Drill],
                unlock: None,
                hp: 36.0,
                cooling: 1.1,
                damage_mult: 0.92,
                attack_speed: 1.0,
                speed_mult: 1.0,
                armor: 0.0,
                heat_mult: 1.0,
                crit: 0.0,
            },
            Character::Sapper => CharacterDef {
                name: Key::CharSapper,
                desc: Key::CharSapperDesc,
                weapons: &[WeaponId::Molotov],
                unlock: None,
                hp: 38.0,
                cooling: 1.0,
                damage_mult: 1.0,
                attack_speed: 1.0,
                speed_mult: 1.02,
                armor: 0.0,
                heat_mult: 1.0,
                crit: 0.0,
            },
            Character::Vulcan => CharacterDef {
                name: Key::CharVulcan,
                desc: Key::CharVulcanDesc,
                weapons: &[WeaponId::Nailgun],
                unlock: None,
                hp: 34.0,
                cooling: 0.9,
                damage_mult: 0.95,
                attack_speed: 1.0,
                speed_mult: 1.0,
                armor: 0.0,
                heat_mult: 1.15,
                crit: 0.0,
            },
        }
    }

    /// The robot's own rule, the thing it does that the others do not.
    pub fn trait_name(self) -> Key {
        match self {
            Character::Apprentice => Key::TraitApprentice,
            Character::Rigger => Key::TraitRigger,
            Character::Sparky => Key::TraitSparky,
            Character::Welder => Key::TraitWelder,
            Character::Stoker => Key::TraitStoker,
            Character::Mender => Key::TraitMender,
            Character::Sapper => Key::TraitSapper,
            Character::Vulcan => Key::TraitVulcan,
        }
    }

    pub fn trait_desc(self) -> Key {
        match self {
            Character::Apprentice => Key::TraitApprenticeDesc,
            Character::Rigger => Key::TraitRiggerDesc,
            Character::Sparky => Key::TraitSparkyDesc,
            Character::Welder => Key::TraitWelderDesc,
            Character::Stoker => Key::TraitStokerDesc,
            Character::Mender => Key::TraitMenderDesc,
            Character::Sapper => Key::TraitSapperDesc,
            Character::Vulcan => Key::TraitVulcanDesc,
        }
    }

    /// How many free upgrade cards the wave-end bonus offers this robot.
    pub fn choice_count(self) -> usize {
        match self {
            Character::Apprentice => LEVEL_CHOICES + 1,
            _ => LEVEL_CHOICES,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Character::Apprentice => "apprentice",
            Character::Rigger => "rigger",
            Character::Sparky => "sparky",
            Character::Welder => "welder",
            Character::Stoker => "stoker",
            Character::Mender => "mender",
            Character::Sapper => "sapper",
            Character::Vulcan => "vulcan",
        }
    }

    pub fn from_code(code: &str) -> Option<Character> {
        CHARACTERS.into_iter().find(|c| c.code() == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gear(ids: &[WeaponId]) -> Vec<WeaponInst> {
        ids.iter().map(|id| WeaponInst::new(*id, 1)).collect()
    }

    #[test]
    fn every_weapon_belongs_to_exactly_one_set() {
        let mut counts = [0usize; 4];
        for id in WEAPONS {
            counts[id.set().index()] += 1;
        }
        assert_eq!(counts, [5, 5, 4, 5], "toolbox, smelter, heavy and lab weapons");
    }

    #[test]
    fn sets_pay_off_at_two_four_and_six_pieces() {
        assert_eq!(
            set_bonus(&gear(&[WeaponId::Rivet])),
            SetBonus::default(),
            "one piece is not a set"
        );
        let two = set_bonus(&gear(&[WeaponId::Rivet, WeaponId::Nailgun]));
        assert!(two.attack_speed > 1.0 && two.damage == 1.0 && two.heat_gain == 1.0);
        let four = set_bonus(&gear(&[
            WeaponId::Torch,
            WeaponId::Flamer,
            WeaponId::Molotov,
            WeaponId::ArcWelder,
        ]));
        assert!(four.heat_gain < 0.95, "four smelter weapons run cooler");
        let six = set_bonus(&gear(&[
            WeaponId::Hammer,
            WeaponId::Anvil,
            WeaponId::Rail,
            WeaponId::Harpoon,
            WeaponId::Hammer,
            WeaponId::Anvil,
        ]));
        assert!(six.damage > 1.3, "six heavy weapons hit much harder");
        assert_eq!(set_counts(&gear(&[WeaponId::Saw, WeaponId::Drill, WeaponId::Rail])), [2, 0, 1, 0]);
        assert_eq!((set_tier(0), set_tier(1), set_tier(2), set_tier(3), set_tier(4), set_tier(6)), (0, 0, 1, 1, 2, 3));
    }

    #[test]
    fn the_new_stats_are_capped_and_scale_sanely() {
        let mut build = Build::default();
        assert_eq!(build.dodge_chance(), 0.0);
        assert_eq!(build.lifesteal_chance(), 0.0);
        assert_eq!(build.luck(), 0);
        build.add(Stat::Dodge, 30);
        build.add(Stat::Lifesteal, 30);
        build.add(Stat::Luck, 4);
        assert_eq!(build.dodge_chance(), 0.5);
        assert_eq!(build.lifesteal_chance(), 0.5);
        assert_eq!(build.luck(), 4);
        assert!((build.luck_mult() - 1.16).abs() < 1e-5);
    }

    #[test]
    fn the_roster_has_six_free_robots_and_two_to_unlock() {
        let mut codes: Vec<&str> = CHARACTERS.iter().map(|c| c.code()).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), CHARACTERS.len());
        let free: Vec<Character> = CHARACTERS
            .iter()
            .copied()
            .filter(|c| c.def().unlock.is_none())
            .collect();
        assert_eq!(free.len(), 6);
        for character in CHARACTERS {
            let def = character.def();
            assert!(!def.weapons.is_empty());
            assert!(def.hp > 0.0 && def.cooling > 0.0 && def.damage_mult > 0.0);
            assert_eq!(Character::from_code(character.code()), Some(character));
            if let Some(unlock) = def.unlock {
                assert!(UNLOCKS.contains(&unlock));
            }
        }
    }
}
