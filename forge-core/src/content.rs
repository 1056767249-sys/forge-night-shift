//! The numbers of the game: weapons, enemies, upgrades, characters, unlocks.

use crate::text::Key;

pub const DT: f32 = 1.0 / 60.0;
pub const ARENA_W: f32 = 1600.0;
pub const ARENA_H: f32 = 1200.0;
pub const MAX_WEAPONS: usize = 6;
pub const MAX_ENEMIES: usize = 140;
pub const MAX_WEAPON_LEVEL: u8 = 5;
pub const LAST_WAVE: u32 = 20;
pub const PLAYER_RADIUS: f32 = 13.0;
pub const BASE_SPEED: f32 = 185.0;
pub const BASE_PICKUP_RANGE: f32 = 64.0;
pub const SPARE_PARTS_SCRAP: i32 = 25;
pub const LEVEL_CHOICES: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum UnlockId {
    Rail,
    Saw,
    Welder,
    Parts,
}

pub const UNLOCKS: [UnlockId; 4] = [
    UnlockId::Rail,
    UnlockId::Saw,
    UnlockId::Welder,
    UnlockId::Parts,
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
}

pub const WEAPONS: [WeaponId; 14] = [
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
];

pub struct WeaponDef {
    pub name: Key,
    pub desc: Key,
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
            WeaponId::Molotov => [1, 1, 2, 2, 2][index],
            WeaponId::ArcWelder => 2 + LEVEL_VALUE[index],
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
}

pub const STATS: [Stat; 12] = [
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
/// needs is derived from it, so a save only has to keep these twelve numbers.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Build {
    pub levels: [u8; 12],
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Character {
    Apprentice,
    Welder,
}

pub const CHARACTERS: [Character; 2] = [Character::Apprentice, Character::Welder];

pub struct CharacterDef {
    pub name: Key,
    pub desc: Key,
    pub weapons: &'static [WeaponId],
    pub unlock: Option<UnlockId>,
    pub hp: f32,
    pub cooling: f32,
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
            },
            Character::Welder => CharacterDef {
                name: Key::CharWelder,
                desc: Key::CharWelderDesc,
                weapons: &[WeaponId::Torch],
                unlock: Some(UnlockId::Welder),
                hp: 32.0,
                cooling: 1.25,
            },
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Character::Apprentice => "apprentice",
            Character::Welder => "welder",
        }
    }

    pub fn from_code(code: &str) -> Option<Character> {
        CHARACTERS.into_iter().find(|c| c.code() == code)
    }
}
