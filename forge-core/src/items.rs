//! Workshop odds and ends: passive items that bend a run in a direction and
//! ask something back for it. They come from item offers in the supply room
//! and from crates dropped by elites and found on treasure waves.

use crate::content::{Build, WeaponTag};
use crate::text::Key;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ItemId {
    Coil,
    Apron,
    Boots,
    Flask,
    Sink,
    Magnet,
    Ledger,
    Charm,
    Gloves,
    Scope,
    Bandolier,
    Manual,
    Glass,
    Iron,
    Kit,
    Oil,
    Valve,
    Coolant,
    Knuckles,
    AnvilCharm,
    Medal,
    Trigger,
    Sack,
    Funnel,
    Brace,
    EmberSack,
    FrostCoil,
    Tinder,
}

pub const ITEMS: [ItemId; 28] = [
    ItemId::Coil,
    ItemId::Apron,
    ItemId::Boots,
    ItemId::Flask,
    ItemId::Sink,
    ItemId::Magnet,
    ItemId::Ledger,
    ItemId::Charm,
    ItemId::Gloves,
    ItemId::Scope,
    ItemId::Bandolier,
    ItemId::Manual,
    ItemId::Glass,
    ItemId::Iron,
    ItemId::Kit,
    ItemId::Oil,
    ItemId::Valve,
    ItemId::Coolant,
    ItemId::Knuckles,
    ItemId::AnvilCharm,
    ItemId::Medal,
    ItemId::Trigger,
    ItemId::Sack,
    ItemId::Funnel,
    ItemId::Brace,
    ItemId::EmberSack,
    ItemId::FrostCoil,
    ItemId::Tinder,
];

/// The shape the HUD and the shelf draw for an item.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemGlyph {
    Bolt,
    Heart,
    Boot,
    Flask,
    Shield,
    Gear,
    Magnet,
    Fan,
    Coin,
    Star,
    Wrench,
    Scope,
}

/// Everything an item (or the sum of all owned items) adds. Every field is
/// additive: `attack_speed: 0.2` means +20% fire rate, `max_hp: -0.1` means
/// −10% health. Zero is a plain robot.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct ItemEffect {
    pub damage: f32,
    pub melee: f32,
    pub ranged: f32,
    pub thrown: f32,
    pub attack_speed: f32,
    pub crit: f32,
    pub max_hp: f32,
    pub armor: f32,
    pub speed: f32,
    pub dodge: f32,
    pub lifesteal: f32,
    pub luck: i32,
    pub material: f32,
    pub pickup_range: f32,
    pub heat_gain: f32,
    pub cooling: f32,
    pub vent: f32,
    pub set_bonus: f32,
    pub regen: f32,
    /// Extra burn damage (additive fraction on top of a weapon's own burn).
    pub burn: f32,
    /// Extra slow on chilled slag (additive fraction on top of the base chill).
    pub chill: f32,
    /// When above zero, burning slag that dies erupts and ignites its neighbours.
    pub kindle: f32,
}

impl ItemEffect {
    pub const NONE: ItemEffect = ItemEffect {
        damage: 0.0,
        melee: 0.0,
        ranged: 0.0,
        thrown: 0.0,
        attack_speed: 0.0,
        crit: 0.0,
        max_hp: 0.0,
        armor: 0.0,
        speed: 0.0,
        dodge: 0.0,
        lifesteal: 0.0,
        luck: 0,
        material: 0.0,
        pickup_range: 0.0,
        heat_gain: 0.0,
        cooling: 0.0,
        vent: 0.0,
        set_bonus: 0.0,
        regen: 0.0,
        burn: 0.0,
        chill: 0.0,
        kindle: 0.0,
    };
}

pub struct ItemDef {
    pub name: Key,
    pub desc: Key,
    pub price: i32,
    pub glyph: ItemGlyph,
    pub effect: ItemEffect,
}

impl ItemId {
    pub fn def(self) -> ItemDef {
        match self {
            ItemId::Coil => ItemDef {
                name: Key::ItemCoil,
                desc: Key::ItemCoilDesc,
                price: 18,
                glyph: ItemGlyph::Bolt,
                effect: ItemEffect {
                    attack_speed: 0.25,
                    damage: -0.15,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Apron => ItemDef {
                name: Key::ItemApron,
                desc: Key::ItemApronDesc,
                price: 18,
                glyph: ItemGlyph::Shield,
                effect: ItemEffect {
                    max_hp: 0.30,
                    speed: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Boots => ItemDef {
                name: Key::ItemBoots,
                desc: Key::ItemBootsDesc,
                price: 18,
                glyph: ItemGlyph::Boot,
                effect: ItemEffect {
                    speed: 0.15,
                    dodge: 0.08,
                    max_hp: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Flask => ItemDef {
                name: Key::ItemFlask,
                desc: Key::ItemFlaskDesc,
                price: 16,
                glyph: ItemGlyph::Flask,
                effect: ItemEffect {
                    regen: 0.6,
                    heat_gain: 0.15,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Sink => ItemDef {
                name: Key::ItemSink,
                desc: Key::ItemSinkDesc,
                price: 18,
                glyph: ItemGlyph::Fan,
                effect: ItemEffect {
                    heat_gain: -0.20,
                    damage: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Magnet => ItemDef {
                name: Key::ItemMagnet,
                desc: Key::ItemMagnetDesc,
                price: 16,
                glyph: ItemGlyph::Magnet,
                effect: ItemEffect {
                    pickup_range: 0.60,
                    material: 0.20,
                    attack_speed: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Ledger => ItemDef {
                name: Key::ItemLedger,
                desc: Key::ItemLedgerDesc,
                price: 16,
                glyph: ItemGlyph::Coin,
                effect: ItemEffect {
                    material: 0.35,
                    damage: -0.12,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Charm => ItemDef {
                name: Key::ItemCharm,
                desc: Key::ItemCharmDesc,
                price: 18,
                glyph: ItemGlyph::Star,
                effect: ItemEffect {
                    luck: 2,
                    max_hp: -0.05,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Gloves => ItemDef {
                name: Key::ItemGloves,
                desc: Key::ItemGlovesDesc,
                price: 20,
                glyph: ItemGlyph::Wrench,
                effect: ItemEffect {
                    melee: 0.35,
                    ranged: -0.20,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Scope => ItemDef {
                name: Key::ItemScope,
                desc: Key::ItemScopeDesc,
                price: 20,
                glyph: ItemGlyph::Scope,
                effect: ItemEffect {
                    ranged: 0.35,
                    melee: -0.20,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Bandolier => ItemDef {
                name: Key::ItemBandolier,
                desc: Key::ItemBandolierDesc,
                price: 18,
                glyph: ItemGlyph::Flask,
                effect: ItemEffect {
                    thrown: 0.60,
                    damage: -0.15,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Manual => ItemDef {
                name: Key::ItemManual,
                desc: Key::ItemManualDesc,
                price: 22,
                glyph: ItemGlyph::Gear,
                effect: ItemEffect {
                    set_bonus: 0.50,
                    damage: -0.15,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Glass => ItemDef {
                name: Key::ItemGlass,
                desc: Key::ItemGlassDesc,
                price: 22,
                glyph: ItemGlyph::Heart,
                effect: ItemEffect {
                    damage: 0.35,
                    max_hp: -0.20,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Iron => ItemDef {
                name: Key::ItemIron,
                desc: Key::ItemIronDesc,
                price: 18,
                glyph: ItemGlyph::Shield,
                effect: ItemEffect {
                    armor: 3.0,
                    speed: -0.08,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Kit => ItemDef {
                name: Key::ItemKit,
                desc: Key::ItemKitDesc,
                price: 18,
                glyph: ItemGlyph::Flask,
                effect: ItemEffect {
                    regen: 0.4,
                    max_hp: 0.20,
                    attack_speed: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Oil => ItemDef {
                name: Key::ItemOil,
                desc: Key::ItemOilDesc,
                price: 16,
                glyph: ItemGlyph::Boot,
                effect: ItemEffect {
                    dodge: 0.10,
                    speed: 0.05,
                    material: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Valve => ItemDef {
                name: Key::ItemValve,
                desc: Key::ItemValveDesc,
                price: 18,
                glyph: ItemGlyph::Fan,
                effect: ItemEffect {
                    vent: 0.30,
                    cooling: -0.15,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Coolant => ItemDef {
                name: Key::ItemCoolant,
                desc: Key::ItemCoolantDesc,
                price: 16,
                glyph: ItemGlyph::Flask,
                effect: ItemEffect {
                    cooling: 0.25,
                    vent: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Knuckles => ItemDef {
                name: Key::ItemKnuckles,
                desc: Key::ItemKnucklesDesc,
                price: 16,
                glyph: ItemGlyph::Wrench,
                effect: ItemEffect {
                    crit: 0.10,
                    damage: -0.08,
                    ..ItemEffect::NONE
                },
            },
            ItemId::AnvilCharm => ItemDef {
                name: Key::ItemAnvilCharm,
                desc: Key::ItemAnvilCharmDesc,
                price: 20,
                glyph: ItemGlyph::Gear,
                effect: ItemEffect {
                    damage: 0.20,
                    attack_speed: -0.15,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Medal => ItemDef {
                name: Key::ItemMedal,
                desc: Key::ItemMedalDesc,
                price: 24,
                glyph: ItemGlyph::Star,
                effect: ItemEffect {
                    damage: 0.12,
                    attack_speed: 0.08,
                    heat_gain: 0.20,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Trigger => ItemDef {
                name: Key::ItemTrigger,
                desc: Key::ItemTriggerDesc,
                price: 16,
                glyph: ItemGlyph::Bolt,
                effect: ItemEffect {
                    attack_speed: 0.20,
                    heat_gain: 0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Sack => ItemDef {
                name: Key::ItemSack,
                desc: Key::ItemSackDesc,
                price: 16,
                glyph: ItemGlyph::Coin,
                effect: ItemEffect {
                    material: 0.25,
                    pickup_range: 0.30,
                    max_hp: -0.08,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Funnel => ItemDef {
                name: Key::ItemFunnel,
                desc: Key::ItemFunnelDesc,
                price: 14,
                glyph: ItemGlyph::Magnet,
                effect: ItemEffect {
                    pickup_range: 0.40,
                    luck: 1,
                    attack_speed: -0.08,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Brace => ItemDef {
                name: Key::ItemBrace,
                desc: Key::ItemBraceDesc,
                price: 20,
                glyph: ItemGlyph::Heart,
                effect: ItemEffect {
                    lifesteal: 0.06,
                    attack_speed: -0.10,
                    ..ItemEffect::NONE
                },
            },
            ItemId::EmberSack => ItemDef {
                name: Key::ItemEmberSack,
                desc: Key::ItemEmberSackDesc,
                price: 18,
                glyph: ItemGlyph::Flask,
                effect: ItemEffect {
                    burn: 0.55,
                    max_hp: -0.08,
                    ..ItemEffect::NONE
                },
            },
            ItemId::FrostCoil => ItemDef {
                name: Key::ItemFrostCoil,
                desc: Key::ItemFrostCoilDesc,
                price: 18,
                glyph: ItemGlyph::Fan,
                effect: ItemEffect {
                    chill: 0.45,
                    attack_speed: -0.06,
                    ..ItemEffect::NONE
                },
            },
            ItemId::Tinder => ItemDef {
                name: Key::ItemTinder,
                desc: Key::ItemTinderDesc,
                price: 20,
                glyph: ItemGlyph::Bolt,
                effect: ItemEffect {
                    kindle: 1.0,
                    max_hp: -0.06,
                    ..ItemEffect::NONE
                },
            },
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            ItemId::Coil => "coil",
            ItemId::Apron => "apron",
            ItemId::Boots => "boots",
            ItemId::Flask => "flask",
            ItemId::Sink => "sink",
            ItemId::Magnet => "magnet",
            ItemId::Ledger => "ledger",
            ItemId::Charm => "charm",
            ItemId::Gloves => "gloves",
            ItemId::Scope => "scope",
            ItemId::Bandolier => "bandolier",
            ItemId::Manual => "manual",
            ItemId::Glass => "glass",
            ItemId::Iron => "iron",
            ItemId::Kit => "kit",
            ItemId::Oil => "oil",
            ItemId::Valve => "valve",
            ItemId::Coolant => "coolant",
            ItemId::Knuckles => "knuckles",
            ItemId::AnvilCharm => "anvilcharm",
            ItemId::Medal => "medal",
            ItemId::Trigger => "trigger",
            ItemId::Sack => "sack",
            ItemId::Funnel => "funnel",
            ItemId::Brace => "brace",
            ItemId::EmberSack => "embersack",
            ItemId::FrostCoil => "frostcoil",
            ItemId::Tinder => "tinder",
        }
    }

    pub fn from_code(code: &str) -> Option<ItemId> {
        ITEMS.into_iter().find(|id| id.code() == code)
    }
}

/// The sum of every item the robot carries.
pub fn item_totals(items: &[ItemId]) -> ItemEffect {
    let mut total = ItemEffect::NONE;
    for id in items {
        let e = id.def().effect;
        total.damage += e.damage;
        total.melee += e.melee;
        total.ranged += e.ranged;
        total.thrown += e.thrown;
        total.attack_speed += e.attack_speed;
        total.crit += e.crit;
        total.max_hp += e.max_hp;
        total.armor += e.armor;
        total.speed += e.speed;
        total.dodge += e.dodge;
        total.lifesteal += e.lifesteal;
        total.luck += e.luck;
        total.material += e.material;
        total.pickup_range += e.pickup_range;
        total.heat_gain += e.heat_gain;
        total.cooling += e.cooling;
        total.vent += e.vent;
        total.set_bonus += e.set_bonus;
        total.regen += e.regen;
        total.burn += e.burn;
        total.chill += e.chill;
        total.kindle += e.kindle;
    }
    total
}

/// The item bonus that applies to a weapon of `tag`, as an additive fraction.
pub fn tag_bonus(totals: &ItemEffect, tag: WeaponTag) -> f32 {
    match tag {
        WeaponTag::Melee => totals.melee,
        WeaponTag::Ranged => totals.ranged,
        WeaponTag::Thrown => totals.thrown,
    }
}

/// What an item costs on the shelf in a given wave.
pub fn item_price(id: ItemId, wave: u32) -> i32 {
    let wave_mult = 1.0 + 0.05 * (wave.max(1) - 1) as f32;
    (id.def().price as f32 * wave_mult).round().max(1.0) as i32
}

/// The robot's health with stats and items taken into account.
pub fn max_hp(build: &Build, items: &[ItemId], base: f32) -> f32 {
    let mult = (1.0 + item_totals(items).max_hp).max(0.25);
    (build.max_hp(base) * mult).max(1.0)
}

/// Luck levels from the stat plus whatever the items add.
pub fn luck_levels(build: &Build, items: &[ItemId]) -> u32 {
    (build.luck() as i32 + item_totals(items).luck).max(0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{Build, Stat};

    #[test]
    fn every_item_has_a_unique_code_and_price_and_round_trips() {
        let mut codes: Vec<&str> = ITEMS.iter().map(|id| id.code()).collect();
        let before = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), before, "item codes must be unique");
        for id in ITEMS {
            assert_eq!(ItemId::from_code(id.code()), Some(id));
            let def = id.def();
            assert!(def.price >= 12 && def.price <= 30, "{id:?} costs {}", def.price);
            assert_ne!(def.name, def.desc);
        }
        assert_eq!(ItemId::from_code("nope"), None);
    }

    #[test]
    fn most_items_ask_something_back() {
        let mut tradeoffs = 0;
        for id in ITEMS {
            let e = id.def().effect;
            let good = e.damage.max(0.0) + e.attack_speed.max(0.0) + e.max_hp.max(0.0)
                + e.armor.max(0.0) + e.speed.max(0.0) + e.crit.max(0.0) + e.dodge.max(0.0)
                + e.lifesteal.max(0.0) + e.material.max(0.0) + e.pickup_range.max(0.0)
                + e.vent.max(0.0) + e.cooling.max(0.0) + e.regen.max(0.0) + e.melee.max(0.0)
                + e.ranged.max(0.0) + e.thrown.max(0.0) + e.set_bonus.max(0.0)
                + e.burn.max(0.0) + e.chill.max(0.0) + (e.kindle.max(0.0) * 0.05)
                + e.luck.max(0) as f32 + (-e.heat_gain).max(0.0);
            let bad = e.damage.min(0.0) + e.attack_speed.min(0.0) + e.max_hp.min(0.0)
                + e.speed.min(0.0) + e.material.min(0.0) + e.armor.min(0.0)
                + e.dodge.min(0.0) + e.lifesteal.min(0.0) + e.crit.min(0.0)
                + e.melee.min(0.0) + e.ranged.min(0.0) + e.thrown.min(0.0)
                + e.pickup_range.min(0.0) + e.vent.min(0.0) + e.cooling.min(0.0)
                + e.set_bonus.min(0.0) + e.luck.min(0) as f32 + e.heat_gain.max(0.0)
                + (-e.regen).min(0.0);
            assert!(good > 0.0, "{id:?} does nothing good");
            let cost = bad < -0.001 || e.heat_gain > 0.0 || e.vent < 0.0 || e.cooling < 0.0;
            if cost {
                tradeoffs += 1;
            }
        }
        assert!(tradeoffs >= ITEMS.len() - 1, "only {tradeoffs} items have a cost");
    }

    #[test]
    fn totals_add_up_and_weapon_tags_get_their_own_bonus() {
        assert_eq!(item_totals(&[]), ItemEffect::NONE);
        let one = item_totals(&[ItemId::Gloves]);
        assert_eq!(one.melee, 0.35);
        assert_eq!(one.ranged, -0.20);
        let two = item_totals(&[ItemId::Gloves, ItemId::Gloves]);
        assert!((two.melee - 0.70).abs() < 1e-5);
        assert_eq!(tag_bonus(&two, WeaponTag::Melee), 0.70);
        assert_eq!(tag_bonus(&two, WeaponTag::Thrown), 0.0);
        let mixed = item_totals(&[ItemId::Charm, ItemId::Funnel, ItemId::Medal]);
        assert_eq!(mixed.luck, 3);
        assert_eq!(mixed.heat_gain, 0.20);
    }

    #[test]
    fn max_health_items_change_the_ceiling_and_luck_adds_to_the_stat() {
        let build = Build::default();
        assert_eq!(max_hp(&build, &[], 40.0), 40.0);
        assert!((max_hp(&build, &[ItemId::Apron], 40.0) - 52.0).abs() < 1e-4);
        assert!((max_hp(&build, &[ItemId::Glass], 40.0) - 32.0).abs() < 1e-4);
        let mut trained = Build::default();
        trained.add(Stat::Luck, 3);
        assert_eq!(luck_levels(&trained, &[]), 3);
        assert_eq!(luck_levels(&trained, &[ItemId::Charm]), 5);
    }

    #[test]
    fn shelf_prices_rise_with_the_wave() {
        assert!(item_price(ItemId::Coil, 10) > item_price(ItemId::Coil, 1));
        assert!(item_price(ItemId::Medal, 1) > item_price(ItemId::Funnel, 1));
    }
}
