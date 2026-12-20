//! What stays between runs: cores, permanent unlocks and the records kept
//! at each danger level.

use crate::content::{danger_core_mult, Character, UnlockId, WeaponId, MAX_DANGER};
use crate::daily::Day;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Meta {
    pub cores: i32,
    pub unlocked: [bool; 5],
    pub best_wave: u32,
    pub runs: u32,
    pub wins: u32,
    /// The danger level last chosen on the robot screen.
    pub danger: u8,
    /// Best wave reached at each danger level, D0 through D3.
    pub best_by_danger: [u32; 4],
    /// The day whose `daily_best` belongs to. A different day starts at zero.
    pub daily_day: Day,
    /// Best wave reached in the daily seed challenge.
    pub daily_best: u32,
}

impl Meta {
    pub fn is_unlocked(&self, id: UnlockId) -> bool {
        self.unlocked[id as usize]
    }

    pub fn can_buy(&self, id: UnlockId) -> bool {
        !self.is_unlocked(id) && self.cores >= id.def().cost
    }

    pub fn buy(&mut self, id: UnlockId) -> bool {
        if !self.can_buy(id) {
            return false;
        }
        self.cores -= id.def().cost;
        self.unlocked[id as usize] = true;
        true
    }

    pub fn weapon_available(&self, id: WeaponId) -> bool {
        id.def().unlock.map_or(true, |unlock| self.is_unlocked(unlock))
    }

    pub fn character_available(&self, character: Character) -> bool {
        character
            .def()
            .unlock
            .map_or(true, |unlock| self.is_unlocked(unlock))
    }

    /// Best wave reached at a danger level.
    pub fn best_at(&self, danger: u8) -> u32 {
        self.best_by_danger[danger.min(MAX_DANGER) as usize]
    }

    /// Books a finished run and returns the cores it earned. Higher danger
    /// pays more cores for the same waves.
    pub fn record_run(&mut self, waves_cleared: u32, won: bool, danger: u8) -> i32 {
        let danger = danger.min(MAX_DANGER);
        let base = waves_cleared as f32 + if won { 10.0 } else { 0.0 };
        let earned = (base * danger_core_mult(danger)).round() as i32;
        self.cores += earned;
        self.runs += 1;
        if won {
            self.wins += 1;
        }
        self.best_wave = self.best_wave.max(waves_cleared);
        let slot = &mut self.best_by_danger[danger as usize];
        *slot = (*slot).max(waves_cleared);
        earned
    }

    /// Best wave on a given day. A record from another day does not carry over.
    pub fn daily_best(&self, day: Day) -> u32 {
        if self.daily_day == day { self.daily_best } else { 0 }
    }

    /// Books a daily challenge run. Returns true when it beat the old record.
    pub fn record_daily(&mut self, day: Day, waves: u32) -> bool {
        let best = self.daily_best(day);
        let improved = waves > best;
        if improved {
            self.daily_day = day;
            self.daily_best = waves;
        }
        improved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::UNLOCKS;

    #[test]
    fn cores_buy_an_unlock_once() {
        let mut meta = Meta {
            cores: 30,
            ..Meta::default()
        };
        assert!(meta.can_buy(UnlockId::Parts));
        assert!(meta.buy(UnlockId::Parts));
        assert_eq!(meta.cores, 30 - UnlockId::Parts.def().cost);
        assert!(meta.is_unlocked(UnlockId::Parts));
        assert!(!meta.can_buy(UnlockId::Parts));
        assert!(!meta.buy(UnlockId::Parts), "already owned");
        assert_eq!(meta.cores, 30 - UnlockId::Parts.def().cost);
    }

    #[test]
    fn a_broke_player_cannot_buy() {
        let mut meta = Meta {
            cores: 3,
            ..Meta::default()
        };
        assert!(!meta.buy(UnlockId::Welder));
        assert!(!meta.is_unlocked(UnlockId::Welder));
        assert_eq!(meta.cores, 3);
    }

    #[test]
    fn every_unlock_can_be_bought_and_opens_something() {
        let mut rich = Meta {
            cores: 1000,
            ..Meta::default()
        };
        for id in UNLOCKS {
            assert!(rich.buy(id));
        }
        assert!(rich.weapon_available(WeaponId::Rail));
        assert!(rich.weapon_available(WeaponId::Saw));
        assert!(rich.character_available(Character::Welder));
        assert!(rich.is_unlocked(UnlockId::Parts));
    }

    #[test]
    fn locked_content_is_hidden_until_bought() {
        let meta = Meta::default();
        assert!(!meta.weapon_available(WeaponId::Rail));
        assert!(!meta.character_available(Character::Welder));
        assert!(meta.weapon_available(WeaponId::Hammer));
        assert!(meta.character_available(Character::Apprentice));
    }

    #[test]
    fn a_run_pays_cores_for_the_waves_it_cleared() {
        let mut meta = Meta::default();
        assert_eq!(meta.record_run(6, false, 0), 6);
        assert_eq!(meta.cores, 6);
        assert_eq!(meta.best_wave, 6);
        assert_eq!(meta.best_at(0), 6);
        assert_eq!(meta.record_run(20, true, 0), 30);
        assert_eq!(meta.cores, 36);
        assert_eq!(meta.best_wave, 20);
        assert_eq!(meta.runs, 2);
        assert_eq!(meta.wins, 1);
    }

    #[test]
    fn the_daily_record_is_per_day() {
        let mut meta = Meta::default();
        assert!(meta.record_daily(20_261_220, 7));
        assert!(!meta.record_daily(20_261_220, 5), "a worse run does not count");
        assert_eq!(meta.daily_best(20_261_220), 7);
        assert_eq!(meta.daily_best(20_261_221), 0, "a new day starts fresh");
        assert!(meta.record_daily(20_261_221, 9));
        assert_eq!(meta.daily_best(20_261_221), 9, "the new day keeps its record");
        assert_eq!(meta.daily_best(20_261_220), 0, "only the latest day is kept");
    }

    #[test]
    fn danger_pays_more_cores_and_keeps_its_own_record() {
        let mut meta = Meta::default();
        assert_eq!(meta.record_run(10, false, 1), 15, "D1 pays 1.5x");
        assert_eq!(meta.best_at(0), 0);
        assert_eq!(meta.best_at(1), 10);
        assert_eq!(meta.record_run(10, true, 3), 50, "D3 pays 2.5x of 20");
        assert_eq!(meta.cores, 65);
        assert_eq!(meta.best_at(3), 10);
        assert_eq!(meta.best_at(1), 10, "other ladders keep their records");
        assert_eq!(meta.best_wave, 10);
    }
}
