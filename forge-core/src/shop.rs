//! The supply room between waves: what is on the shelf, what it costs, and
//! what happens when the player buys, sells, swaps or locks it.

use crate::content::{
    Build, Rarity, Stat, WeaponId, WeaponInst, MAX_WEAPONS, MAX_WEAPON_LEVEL, STATS, WEAPONS,
};
use crate::items::{self, item_price, ItemId, ITEMS};
use crate::meta::Meta;
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OfferKind {
    Weapon(WeaponId, u8),
    Stat(Stat, Rarity),
    Item(ItemId),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Offer {
    pub kind: OfferKind,
    pub price: i32,
    pub sold: bool,
    /// One locked offer is kept across rerolls and carried to the next shop.
    pub locked: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BuyError {
    Sold,
    NotEnough,
    /// No free weapon slot (and, for `replace`, no such slot either).
    NoSlot,
    Repaired,
    Full,
    /// The weapon slots are full: the offer can only be bought by swapping one out.
    Replace,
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

/// What the junk dealer pays for a weapon: half of what it costs new.
pub fn resale(id: WeaponId, level: u8, wave: u32) -> i32 {
    (weapon_price(id, level, wave) / 2).max(1)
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

/// Chance the fourth shelf slot holds an item rather than a stat upgrade.
pub const ITEM_OFFER_CHANCE: f32 = 0.55;

pub fn roll_offers(
    rng: &mut Rng,
    wave: u32,
    meta: &Meta,
    build: &Build,
    weapons: &[WeaponInst],
    items: &[ItemId],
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
            locked: false,
        });
    }
    // The fourth slot is either a passive item (if any are still missing from
    // the robot's kit) or a stat upgrade.
    let fresh: Vec<ItemId> = ITEMS
        .iter()
        .copied()
        .filter(|id| !items.contains(id))
        .collect();
    if !fresh.is_empty() && rng.chance(ITEM_OFFER_CHANCE) {
        let item = rng.pick(&fresh).copied().unwrap_or(ItemId::Coil);
        offers.push(Offer {
            kind: OfferKind::Item(item),
            price: item_price(item, wave),
            sold: false,
            locked: false,
        });
        return offers;
    }
    let stat = rng.pick(&STATS).copied().unwrap_or(Stat::Damage);
    let rarity = roll_rarity(rng, wave, items::luck_levels(build, items));
    offers.push(Offer {
        kind: OfferKind::Stat(stat, rarity),
        price: stat_price(stat, rarity, build, wave),
        sold: false,
        locked: false,
    });
    offers
}

impl ShopState {
    /// Builds the shelf for a wave: a locked offer carried over from the last
    /// shop takes the first slot, and the rest is rolled fresh.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rng: &mut Rng,
        wave: u32,
        meta: &Meta,
        build: &Build,
        weapons: &[WeaponInst],
        items: &[ItemId],
        prev_locked: &[Offer],
    ) -> ShopState {
        let mut offers: Vec<Offer> = prev_locked
            .iter()
            .filter(|offer| offer.locked && !offer.sold)
            .take(1)
            .copied()
            .collect();
        let fresh = roll_offers(rng, wave, meta, build, weapons, items);
        offers.extend(fresh.into_iter().take(4 - offers.len()));
        ShopState {
            offers,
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
                    Err(BuyError::Replace)
                } else {
                    Ok(BuyOutcome::Bought)
                }
            }
            OfferKind::Stat(..) | OfferKind::Item(_) => Ok(BuyOutcome::Bought),
        }
    }

    pub fn can_buy(
        &self,
        index: usize,
        weapons: &[WeaponInst],
        materials: i32,
    ) -> Result<BuyOutcome, BuyError> {
        let offer = self.offers.get(index).ok_or(BuyError::Sold)?;
        if offer.sold {
            return Err(BuyError::Sold);
        }
        let outcome = self.plan(index, weapons);
        if offer.price > materials {
            return Err(BuyError::NotEnough);
        }
        outcome
    }

    pub fn buy(
        &mut self,
        index: usize,
        materials: &mut i32,
        build: &mut Build,
        weapons: &mut Vec<WeaponInst>,
        items: &mut Vec<ItemId>,
    ) -> Result<BuyOutcome, BuyError> {
        let outcome = self.can_buy(index, weapons, *materials)?;
        let offer = &mut self.offers[index];
        *materials -= offer.price;
        offer.sold = true;
        offer.locked = false;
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
            OfferKind::Item(id) => {
                if !items.contains(&id) {
                    items.push(id);
                }
            }
        }
        Ok(outcome)
    }

    /// Swaps a carried weapon for this shelf's weapon offer. The old weapon
    /// is resold at half price and comes off the bill.
    pub fn replace(
        &mut self,
        index: usize,
        slot: usize,
        wave: u32,
        materials: &mut i32,
        weapons: &mut [WeaponInst],
    ) -> Result<i32, BuyError> {
        let offer = *self.offers.get(index).ok_or(BuyError::Sold)?;
        if offer.sold {
            return Err(BuyError::Sold);
        }
        let OfferKind::Weapon(id, level) = offer.kind else {
            return Err(BuyError::Sold);
        };
        let old = *weapons.get(slot).ok_or(BuyError::NoSlot)?;
        let refund = resale(old.id, old.level, wave);
        if *materials + refund < offer.price {
            return Err(BuyError::NotEnough);
        }
        *materials = *materials + refund - offer.price;
        weapons[slot] = WeaponInst::new(id, level);
        let offer = &mut self.offers[index];
        offer.sold = true;
        offer.locked = false;
        Ok(refund)
    }

    /// Recycles a carried weapon for half its shelf price.
    pub fn sell(
        &mut self,
        slot: usize,
        wave: u32,
        materials: &mut i32,
        weapons: &mut Vec<WeaponInst>,
    ) -> Result<i32, BuyError> {
        if slot >= weapons.len() {
            return Err(BuyError::NoSlot);
        }
        let old = weapons.remove(slot);
        let refund = resale(old.id, old.level, wave);
        *materials += refund;
        Ok(refund)
    }

    /// Toggles the lock on an offer. Only one offer can be locked at a time;
    /// locking a different one releases the old lock.
    pub fn lock(&mut self, index: usize) -> bool {
        let Some(offer) = self.offers.get(index) else {
            return false;
        };
        if offer.sold {
            return false;
        }
        if offer.locked {
            self.offers[index].locked = false;
            return true;
        }
        for (i, slot) in self.offers.iter_mut().enumerate() {
            slot.locked = i == index;
        }
        true
    }

    pub fn locked(&self) -> Option<Offer> {
        self.offers
            .iter()
            .find(|offer| offer.locked && !offer.sold)
            .copied()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reroll(
        &mut self,
        rng: &mut Rng,
        wave: u32,
        meta: &Meta,
        build: &Build,
        weapons: &[WeaponInst],
        items: &[ItemId],
        materials: &mut i32,
    ) -> bool {
        let cost = self.reroll_price(wave);
        if *materials < cost {
            return false;
        }
        *materials -= cost;
        self.rerolls += 1;
        let locked: Vec<Offer> = self.locked().into_iter().collect();
        let fresh = roll_offers(rng, wave, meta, build, weapons, items);
        if locked.is_empty() {
            self.offers = fresh;
        } else {
            let mut offers = locked;
            offers.extend(fresh.into_iter().take(4 - offers.len()));
            self.offers = offers;
        }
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
    use crate::content::STATS;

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
            locked: false,
        }
    }

    fn item_offer(id: ItemId, price: i32) -> Offer {
        Offer {
            kind: OfferKind::Item(id),
            price,
            sold: false,
            locked: false,
        }
    }

    #[test]
    fn a_shelf_holds_three_weapons_and_one_upgrade_or_item() {
        let mut rng = Rng::new(11);
        let meta = Meta::default();
        let mut items_seen = 0;
        for wave in 1..=20 {
            let offers = roll_offers(&mut rng, wave, &meta, &Build::default(), &[], &[]);
            assert_eq!(offers.len(), 4);
            assert_eq!(
                offers.iter().filter(|o| matches!(o.kind, OfferKind::Weapon(..))).count(),
                3
            );
            let fourth = offers[3];
            match fourth.kind {
                OfferKind::Item(_) => items_seen += 1,
                OfferKind::Stat(stat, _) => assert!(STATS.contains(&stat)),
                OfferKind::Weapon(..) => panic!("the fourth slot is never a weapon"),
            }
            for offer in &offers {
                assert!(offer.price > 0);
                assert!(!offer.locked && !offer.sold);
                if let OfferKind::Weapon(id, level) = offer.kind {
                    assert!(meta.weapon_available(id), "{id:?} is locked");
                    assert!((1..=4).contains(&level));
                }
            }
        }
        assert!(items_seen > 0, "items should show up on the shelf");
    }

    #[test]
    fn the_shelf_never_stocks_an_item_the_robot_already_wears() {
        let mut rng = Rng::new(17);
        let meta = Meta::default();
        let owned = [ItemId::Coil, ItemId::Apron, ItemId::Boots];
        let mut item_offers = 0;
        for wave in 1..=20 {
            for offer in roll_offers(&mut rng, wave, &meta, &Build::default(), &[], &owned) {
                if let OfferKind::Item(id) = offer.kind {
                    assert!(!owned.contains(&id), "{id:?} is already owned");
                    item_offers += 1;
                }
            }
        }
        assert!(item_offers > 0);
        let all: Vec<ItemId> = ITEMS.to_vec();
        for wave in 1..=20 {
            let offers = roll_offers(&mut rng, wave, &meta, &Build::default(), &[], &all);
            assert!(
                matches!(offers[3].kind, OfferKind::Stat(..)),
                "with every item owned the fourth slot falls back to a stat"
            );
        }
    }

    #[test]
    fn locked_weapons_stay_off_the_shelf() {
        let mut rng = Rng::new(5);
        let meta = Meta::default();
        for wave in 1..=20 {
            for offer in roll_offers(&mut rng, wave, &meta, &Build::default(), &[], &[]) {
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
        let mut items = Vec::new();
        let mut weapons = vec![WeaponInst::new(WeaponId::Hammer, 1)];
        assert_eq!(shop.plan(0, &weapons), Ok(BuyOutcome::Bought));
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons, &mut items),
            Ok(BuyOutcome::Bought)
        );
        assert_eq!(materials, 26);
        assert_eq!(weapons.len(), 2);

        let mut shop = shop_with(vec![weapon_offer(WeaponId::Rivet, 1, 14)]);
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons, &mut items),
            Ok(BuyOutcome::Merged)
        );
        assert_eq!(materials, 12);
        assert_eq!(weapons.len(), 2, "a merge takes no new slot");
        assert_eq!(weapons[1].level, 2);
        assert!(shop.offers[0].sold);
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons, &mut items),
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
    fn a_full_robot_buys_only_merges_and_must_swap_for_the_rest() {
        let weapons: Vec<WeaponInst> = WEAPONS.iter().map(|id| WeaponInst::new(*id, 1)).collect();
        let shop = shop_with(vec![
            weapon_offer(WeaponId::Hammer, 1, 18),
            weapon_offer(WeaponId::Hammer, 2, 30),
        ]);
        assert_eq!(shop.plan(0, &weapons), Ok(BuyOutcome::Merged));
        assert_eq!(shop.plan(1, &weapons), Err(BuyError::Replace));
        assert_eq!(
            shop.can_buy(1, &weapons, 5),
            Err(BuyError::NotEnough),
            "affordability is checked before the full-slot complaint"
        );
    }

    #[test]
    fn scrap_has_to_cover_the_price() {
        let mut shop = shop_with(vec![weapon_offer(WeaponId::Rail, 1, 26)]);
        let mut materials = 20;
        let mut build = Build::default();
        let mut items = Vec::new();
        let mut weapons = Vec::new();
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons, &mut items),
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
            locked: false,
        }]);
        let mut materials = 50;
        let mut build = Build::default();
        let mut items = Vec::new();
        let mut weapons = Vec::new();
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons, &mut items),
            Ok(BuyOutcome::Bought)
        );
        assert_eq!(build.level(Stat::Damage), Rarity::Rare.levels());
        assert_eq!(materials, 30);
    }

    #[test]
    fn an_item_offer_bolts_the_item_into_the_kit() {
        let mut shop = shop_with(vec![item_offer(ItemId::Gloves, 20)]);
        let mut materials = 50;
        let mut build = Build::default();
        let mut items = Vec::new();
        let mut weapons = Vec::new();
        assert_eq!(shop.plan(0, &weapons), Ok(BuyOutcome::Bought));
        assert_eq!(
            shop.buy(0, &mut materials, &mut build, &mut weapons, &mut items),
            Ok(BuyOutcome::Bought)
        );
        assert_eq!(items, vec![ItemId::Gloves]);
        assert_eq!(materials, 30);
        assert!(shop.offers[0].sold);
    }

    #[test]
    fn selling_a_weapon_recycles_it_for_half_price() {
        let mut shop = shop_with(Vec::new());
        let mut weapons = vec![
            WeaponInst::new(WeaponId::Hammer, 1),
            WeaponInst::new(WeaponId::Torch, 2),
        ];
        let mut materials = 10;
        let expected = resale(WeaponId::Torch, 2, 3);
        assert_eq!(expected, weapon_price(WeaponId::Torch, 2, 3) / 2);
        assert_eq!(shop.sell(1, 3, &mut materials, &mut weapons), Ok(expected));
        assert_eq!(materials, 10 + expected);
        assert_eq!(weapons.len(), 1);
        assert_eq!(weapons[0].id, WeaponId::Hammer);
        assert_eq!(
            shop.sell(5, 3, &mut materials, &mut weapons),
            Err(BuyError::NoSlot)
        );
    }

    #[test]
    fn swapping_a_weapon_on_a_full_robot_bills_the_difference() {
        let mut shop = shop_with(vec![weapon_offer(WeaponId::Rail, 1, 30)]);
        let mut weapons: Vec<WeaponInst> = WEAPONS
            .iter()
            .take(MAX_WEAPONS)
            .map(|id| WeaponInst::new(*id, 1))
            .collect();
        let old = weapons[2];
        let refund = resale(old.id, old.level, 5);
        let mut materials = 30 - refund + 5;
        assert_eq!(
            shop.replace(0, 2, 5, &mut materials, &mut weapons),
            Ok(refund)
        );
        assert_eq!(materials, 5);
        assert_eq!(weapons.len(), MAX_WEAPONS, "a swap never changes the slot count");
        assert_eq!(weapons[2].id, WeaponId::Rail);
        assert!(shop.offers[0].sold);

        // Not enough scrap even with the trade-in.
        let mut shop = shop_with(vec![weapon_offer(WeaponId::Anvil, 1, 60)]);
        let old0 = weapons[0];
        let refund0 = resale(old0.id, old0.level, 5);
        let mut materials = 60 - refund0 - 1;
        assert_eq!(
            shop.replace(0, 0, 5, &mut materials, &mut weapons),
            Err(BuyError::NotEnough)
        );
        assert_eq!(materials, 60 - refund0 - 1);
        assert_eq!(
            shop.replace(0, 99, 5, &mut materials, &mut weapons),
            Err(BuyError::NoSlot)
        );
    }

    #[test]
    fn only_one_offer_can_be_locked_and_it_survives_a_reroll() {
        let mut rng = Rng::new(9);
        let meta = Meta::default();
        let build = Build::default();
        let mut shop = ShopState::new(&mut rng, 3, &meta, &build, &[], &[], &[]);
        let first = shop.offers[1];
        let mut materials = 100;
        assert!(shop.lock(1));
        let locked = shop.offers[1];
        assert!(locked.locked && locked.kind == first.kind && locked.price == first.price);
        assert!(shop.reroll(&mut rng, 3, &meta, &build, &[], &[], &mut materials));
        assert_eq!(shop.offers[0], locked, "the locked offer stays at the front");
        assert_eq!(shop.offers.len(), 4);
        assert_eq!(shop.offers.iter().filter(|o| o.locked).count(), 1);
        assert!(shop.offers[1..].iter().all(|o| !o.locked));

        // Locking another offer releases the first.
        assert!(shop.lock(2));
        assert!(!shop.offers[0].locked);
        assert!(shop.offers[2].locked);
        // Unlocking leaves nothing locked.
        assert!(shop.lock(2));
        assert!(shop.locked().is_none());

        // A sold offer cannot be locked.
        shop.offers[0].sold = true;
        assert!(!shop.lock(0));

        // Locked offers carry into the next shop through prev_locked.
        let kept = shop.offers[1];
        shop.offers[2].locked = true;
        let carry = shop.locked().unwrap();
        let _ = kept;
        let next = ShopState::new(&mut rng, 4, &meta, &build, &[], &[], &[carry]);
        assert_eq!(next.offers[0], carry);
        assert_eq!(next.offers.len(), 4);
        assert_eq!(next.offers[0].price, carry.price, "the locked offer keeps its price");
    }

    #[test]
    fn rerolling_costs_more_each_time() {
        let mut rng = Rng::new(9);
        let meta = Meta::default();
        let build = Build::default();
        let mut shop = ShopState::new(&mut rng, 3, &meta, &build, &[], &[], &[]);
        let mut materials = 100;
        let first = shop.reroll_price(3);
        let before = shop.offers.clone();
        assert!(shop.reroll(&mut rng, 3, &meta, &build, &[], &[], &mut materials));
        assert_eq!(materials, 100 - first);
        assert!(shop.reroll_price(3) > first);
        assert_ne!(shop.offers, before);
        materials = 0;
        assert!(!shop.reroll(&mut rng, 3, &meta, &build, &[], &[], &mut materials));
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
            for offer in roll_offers(&mut rng, wave, &meta, &build, &weapons, &[]) {
                if let OfferKind::Weapon(id, level) = offer.kind {
                    if id == WeaponId::Hammer && level == 2 {
                        copies += 1;
                    }
                }
            }
        }
        assert!(copies > 0, "the shelf should stock copies sometimes");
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
