//! The supply room between waves: what is on the shelf, what it costs, and
//! what happens when the player buys it.

use crate::content::{
    Build, Rarity, Stat, WeaponId, WeaponInst, MAX_WEAPONS, MAX_WEAPON_LEVEL, STATS, WEAPONS,
};
use crate::meta::Meta;
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OfferKind {
    Weapon(WeaponId, u8),
    Stat(Stat, Rarity),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Offer {
    pub kind: OfferKind,
    pub price: i32,
    pub sold: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuyError {
    Sold,
    NotEnough,
    NoSlot,
    Repaired,
    Full,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuyOutcome {
    Bought,
    Merged,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShopState {
    pub offers: Vec<Offer>,
    pub rerolls: u32,
    pub repaired: bool,
}

pub fn weapon_price(id: WeaponId, level: u8, wave: u32) -> i32 {
    let base = id.def().price as f32;
    let level_mult = 1.0 + 0.6 * (level as f32 - 1.0);
    let wave_mult = 1.0 + 0.06 * (wave as f32 - 1.0);
    (base * level_mult * wave_mult).round().max(1.0) as i32
}

pub fn stat_price(stat: Stat, rarity: Rarity, build: &Build, wave: u32) -> i32 {
    let base = stat.def().price as f32 + 3.0 * build.level(stat) as f32;
    let wave_mult = 1.0 + 0.05 * (wave as f32 - 1.0);
    (base * rarity.price_mult() * wave_mult).round().max(1.0) as i32
}

pub fn reroll_cost(wave: u32, rerolls: u32) -> i32 {
    2 + 2 * rerolls as i32 + (wave / 5) as i32
}

pub fn repair_cost(wave: u32) -> i32 {
    5 + (wave / 2) as i32
}

pub fn repair_amount(max_hp: f32) -> f32 {
    max_hp * 0.3
}

pub fn roll_rarity(rng: &mut Rng, wave: u32, luck: u32) -> Rarity {
    let epic = (0.02 + 0.012 * wave as f32 + 0.03 * luck as f32).min(0.32);
    let rare = (0.12 + 0.02 * wave as f32 + 0.04 * luck as f32).min(0.52);
    let roll = rng.unit();
    if roll < epic {
        Rarity::Epic
    } else if roll < epic + rare {
        Rarity::Rare
    } else {
        Rarity::Common
    }
}

pub fn roll_offers(
    rng: &mut Rng,
    wave: u32,
    meta: &Meta,
    build: &Build,
    weapons: &[WeaponInst],
) -> Vec<Offer> {
    let pool: Vec<WeaponId> = WEAPONS
        .into_iter()
        .filter(|id| meta.weapon_available(*id))
        .collect();
    let top_level = (1 + wave / 6).min(4);
    let mut offers = Vec::with_capacity(4);
    for _ in 0..3 {
        // Often stock a copy of something the robot already carries, at the
        // exact level it holds, so the shelf keeps feeding merges.
        let mergeable: Vec<WeaponInst> = weapons
            .iter()
            .copied()
            .filter(|owned| owned.level < MAX_WEAPON_LEVEL && meta.weapon_available(owned.id))
            .collect();
        let owned = if !mergeable.is_empty() && rng.chance(0.45) {
            rng.pick(&mergeable).copied()
        } else {
            None
        };
        let (id, level) = match owned {
            Some(owned) => (owned.id, owned.level),
            None => {
                let id = rng.pick(&pool).copied().unwrap_or(WeaponId::Hammer);
                (id, 1 + rng.below(top_level) as u8)
            }
        };
        offers.push(Offer {
            kind: OfferKind::Weapon(id, level),
            price: weapon_price(id, level, wave),
            sold: false,
        });
    }
    let stat = rng.pick(&STATS).copied().unwrap_or(Stat::Damage);
    let rarity = roll_rarity(rng, wave, build.luck());
    offers.push(Offer {
        kind: OfferKind::Stat(stat, rarity),
        price: stat_price(stat, rarity, build, wave),
        sold: false,
    });
    offers
}

impl ShopState {
    pub fn new(
        rng: &mut Rng,
        wave: u32,
        meta: &Meta,
        build: &Build,
        weapons: &[WeaponInst],
    ) -> ShopState {
        ShopState {
            offers: roll_offers(rng, wave, meta, build, weapons),
            rerolls: 0,
            repaired: false,
        }
    }

    pub fn reroll_price(&self, wave: u32) -> i32 {
        reroll_cost(wave, self.rerolls)
    }

    /// What a purchase would do, before looking at the player's scrap.
    pub fn plan(&self, index: usize, weapons: &[WeaponInst]) -> Result<BuyOutcome, BuyError> {
        let offer = self.offers.get(index).ok_or(BuyError::Sold)?;
        if offer.sold {
            return Err(BuyError::Sold);
        }
        match offer.kind {
            OfferKind::Weapon(id, level) => {
                let merges = weapons
                    .iter()
                    .any(|owned| owned.id == id && owned.level == level && level < MAX_WEAPON_LEVEL);
                if merges {
                    Ok(BuyOutcome::Merged)
                } else if weapons.len() >= MAX_WEAPONS {
                    Err(BuyError::NoSlot)
                } else {
                    Ok(BuyOutcome::Bought)
                }
            }
            OfferKind::Stat(..) => Ok(BuyOutcome::Bought),
        }
    }

    pub fn can_buy(
        &self,
        index: usize,
        weapons: &[WeaponInst],
        materials: i32,
    ) -> Result<BuyOutcome, BuyError> {
        let outcome = self.plan(index, weapons)?;
        if self.offers[index].price > materials {
            return Err(BuyError::NotEnough);
        }
        Ok(outcome)
    }

    pub fn buy(
        &mut self,
        index: usize,
        materials: &mut i32,
        build: &mut Build,
        weapons: &mut Vec<WeaponInst>,
    ) -> Result<BuyOutcome, BuyError> {
        let outcome = self.can_buy(index, weapons, *materials)?;
        let offer = &mut self.offers[index];
        *materials -= offer.price;
        offer.sold = true;
        match offer.kind {
            OfferKind::Weapon(id, level) => match outcome {
                BuyOutcome::Merged => {
                    if let Some(owned) = weapons
                        .iter_mut()
                        .find(|owned| owned.id == id && owned.level == level)
                    {
                        owned.level += 1;
                    }
                }
                BuyOutcome::Bought => weapons.push(WeaponInst::new(id, level)),
            },
            OfferKind::Stat(stat, rarity) => build.add(stat, rarity.levels()),
        }
        Ok(outcome)
    }

    pub fn reroll(
        &mut self,
        rng: &mut Rng,
        wave: u32,
        meta: &Meta,
        build: &Build,
        weapons: &[WeaponInst],
        materials: &mut i32,
    ) -> bool {
        let cost = self.reroll_price(wave);
        if *materials < cost {
            return false;
        }
        *materials -= cost;
        self.rerolls += 1;
        self.offers = roll_offers(rng, wave, meta, build, weapons);
        true
    }

    pub fn repair(
        &mut self,
        wave: u32,
        materials: &mut i32,
        hp: &mut f32,
        max_hp: f32,
    ) -> Result<(), BuyError> {
        if self.repaired {
            return Err(BuyError::Repaired);
        }
        if *hp >= max_hp {
            return Err(BuyError::Full);
        }
        let cost = repair_cost(wave);
        if *materials < cost {
            return Err(BuyError::NotEnough);
        }
        *materials -= cost;
        *hp = (*hp + repair_amount(max_hp)).min(max_hp);
        self.repaired = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop_with(offers: Vec<Offer>) -> ShopState {
        ShopState {
            offers,
            rerolls: 0,
            repaired: false,
        }
    }

    fn weapon_offer(id: WeaponId, level: u8, price: i32) -> Offer {
        Offer {
            kind: OfferKind::Weapon(id, level),
            price,
            sold: false,
        }
    }

    #[test]
    fn a_shelf_holds_three_weapons_and_one_upgrade() {
        let mut rng = Rng::new(11);
        let meta = Meta::default();
        for wave in 1..=20 {
            let offers = roll_offers(&mut rng, wave, &meta, &Build::default(), &[]);
            assert_eq!(offers.len(), 4);
            assert_eq!(
                offers.iter().filter(|o| matches!(o.kind, OfferKind::Weapon(..))).count(),
                3
            );
            assert_eq!(
                offers.iter().filter(|o| matches!(o.kind, OfferKind::Stat(..))).count(),
                1
            );
            for offer in &offers {
                assert!(offer.price > 0);
                if let OfferKind::Weapon(id, level) = offer.kind {
                    assert!(meta.weapon_available(id), "{id:?} is locked");
                    assert!((1..=4).contains(&level));
                }
            }
        }
    }

    #[test]
    fn locked_weapons_stay_off_the_shelf() {
        let mut rng = Rng::new(5);
        let meta = Meta::default();
        for wave in 1..=20 {
            for offer in roll_offers(&mut rng, wave, &meta, &Build::default(), &[]) {
                if let OfferKind::Weapon(id, _) = offer.kind {
                    assert!(id != WeaponId::Rail && id != WeaponId::Saw);
                }
            }
        }
    }

    #[test]
    fn buying_a_matching_weapon_merges_it() {
        let mut shop = shop_with(vec![weapon_offer(WeaponId::Rivet, 1, 14)]);
        let mut materials = 40;
        let mut build = Build::default();
        let mut weapons = vec![WeaponInst::new(WeaponId::Hammer, 1)];
        assert_eq!(shop.plan(0, &weapons), Ok(BuyOutcome::Bought));
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons),
            Ok(BuyOutcome::Bought)
        );
        assert_eq!(materials, 26);
        assert_eq!(weapons.len(), 2);

        let mut shop = shop_with(vec![weapon_offer(WeaponId::Rivet, 1, 14)]);
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons),
            Ok(BuyOutcome::Merged)
        );
        assert_eq!(materials, 12);
        assert_eq!(weapons.len(), 2, "a merge takes no new slot");
        assert_eq!(weapons[1].level, 2);
        assert!(shop.offers[0].sold);
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons),
            Err(BuyError::Sold)
        );
    }

    #[test]
    fn different_levels_do_not_merge() {
        let shop = shop_with(vec![weapon_offer(WeaponId::Rivet, 2, 20)]);
        let weapons = vec![WeaponInst::new(WeaponId::Rivet, 1)];
        assert_eq!(shop.plan(0, &weapons), Ok(BuyOutcome::Bought));
    }

    #[test]
    fn a_top_level_weapon_cannot_merge_further() {
        let shop = shop_with(vec![weapon_offer(WeaponId::Rivet, MAX_WEAPON_LEVEL, 20)]);
        let weapons = vec![WeaponInst::new(WeaponId::Rivet, MAX_WEAPON_LEVEL)];
        assert_eq!(shop.plan(0, &weapons), Ok(BuyOutcome::Bought));
    }

    #[test]
    fn a_full_robot_buys_only_merges() {
        let weapons: Vec<WeaponInst> = WEAPONS.iter().map(|id| WeaponInst::new(*id, 1)).collect();
        let shop = shop_with(vec![
            weapon_offer(WeaponId::Hammer, 1, 18),
            weapon_offer(WeaponId::Hammer, 2, 30),
        ]);
        assert_eq!(shop.plan(0, &weapons), Ok(BuyOutcome::Merged));
        assert_eq!(shop.plan(1, &weapons), Err(BuyError::NoSlot));
    }

    #[test]
    fn scrap_has_to_cover_the_price() {
        let mut shop = shop_with(vec![weapon_offer(WeaponId::Rail, 1, 26)]);
        let mut materials = 20;
        let mut build = Build::default();
        let mut weapons = Vec::new();
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons),
            Err(BuyError::NotEnough)
        );
        assert_eq!(materials, 20);
        assert!(weapons.is_empty());
        assert!(!shop.offers[0].sold);
    }

    #[test]
    fn an_upgrade_offer_adds_levels_to_the_stat() {
        let mut shop = shop_with(vec![Offer {
            kind: OfferKind::Stat(Stat::Damage, Rarity::Rare),
            price: 20,
            sold: false,
        }]);
        let mut materials = 50;
        let mut build = Build::default();
        let mut weapons = Vec::new();
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons),
            Ok(BuyOutcome::Bought)
        );
        assert_eq!(build.level(Stat::Damage), Rarity::Rare.levels());
        assert_eq!(materials, 30);
    }

    #[test]
    fn rerolling_costs_more_each_time() {
        let mut rng = Rng::new(9);
        let meta = Meta::default();
        let build = Build::default();
        let mut shop = ShopState::new(&mut rng, 3, &meta, &build, &[]);
        let mut materials = 100;
        let first = shop.reroll_price(3);
        let before = shop.offers.clone();
        assert!(shop.reroll(&mut rng, 3, &meta, &build, &[], &mut materials));
        assert_eq!(materials, 100 - first);
        assert!(shop.reroll_price(3) > first);
        assert_ne!(shop.offers, before);
        materials = 0;
        assert!(!shop.reroll(&mut rng, 3, &meta, &build, &[], &mut materials));
        assert_eq!(materials, 0);
    }

    #[test]
    fn the_shelf_stocks_copies_to_merge() {
        let mut rng = Rng::new(21);
        let meta = Meta::default();
        let build = Build::default();
        let weapons = vec![WeaponInst::new(WeaponId::Hammer, 2)];
        let mut copies = 0;
        for wave in 1..=20 {
            for offer in roll_offers(&mut rng, wave, &meta, &build, &weapons) {
                if let OfferKind::Weapon(id, level) = offer.kind {
                    if id == WeaponId::Hammer && level == 2 {
                        copies += 1;
                    }
                }
            }
        }
        assert!(copies > 0, "the shelf should stock merge copies sometimes");
    }

    #[test]
    fn patching_up_heals_once_per_visit() {
        let mut shop = shop_with(Vec::new());
        let mut materials = 100;
        let mut hp = 10.0;
        assert_eq!(shop.repair(4, &mut materials, &mut hp, 40.0), Ok(()));
        assert_eq!(hp, 10.0 + repair_amount(40.0));
        assert_eq!(materials, 100 - repair_cost(4));
        assert_eq!(
            shop.repair(4, &mut materials, &mut hp, 40.0),
            Err(BuyError::Repaired)
        );
        let mut full = 40.0;
        let mut fresh = shop_with(Vec::new());
        assert_eq!(
            fresh.repair(4, &mut materials, &mut full, 40.0),
            Err(BuyError::Full)
        );
    }

    #[test]
    fn prices_rise_with_level_and_wave() {
        assert!(weapon_price(WeaponId::Hammer, 3, 1) > weapon_price(WeaponId::Hammer, 1, 1));
        assert!(weapon_price(WeaponId::Hammer, 1, 12) > weapon_price(WeaponId::Hammer, 1, 1));
        let build = Build::default();
        let mut rich = Build::default();
        rich.add(Stat::Damage, 5);
        assert!(
            stat_price(Stat::Damage, Rarity::Common, &rich, 1)
                > stat_price(Stat::Damage, Rarity::Common, &build, 1)
        );
    }
}
