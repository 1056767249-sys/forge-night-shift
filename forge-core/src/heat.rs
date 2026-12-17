//! The heat gauge: the one thing the player decides during a wave.

pub const HEAT_MAX: f32 = 100.0;
pub const VENT_MIN: f32 = 25.0;
pub const VENT_COOLDOWN: f32 = 5.0;
pub const JAM_TIME: f32 = 2.5;
/// How long a banked furnace stays overheated before the gauge is empty again.
pub const OVERHEAT_TIME: f32 = 4.0;
/// The firing speed loss while a banked furnace is overheated.
pub const OVERHEAT_SPEED: f32 = 0.6;
pub const BASE_COOLING: f32 = 1.5;
pub const OVERDRIVE_SPEED: f32 = 1.6;
pub const OVERDRIVE_DAMAGE: f32 = 1.25;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Heat {
    pub value: f32,
    pub jam: f32,
    pub vent_cd: f32,
    pub overdrive: f32,
    /// Stoker's banked furnace: overheated but still firing. Drains like a
    /// jam timer, only the guns keep going, slower, and venting waits.
    pub bank: f32,
}

impl Default for Heat {
    fn default() -> Heat {
        Heat {
            value: 0.0,
            jam: 0.0,
            vent_cd: 0.0,
            overdrive: 0.0,
            bank: 0.0,
        }
    }
}

impl Heat {
    pub fn is_jammed(&self) -> bool {
        self.jam > 0.0
    }

    pub fn is_overheated(&self) -> bool {
        self.bank > 0.0
    }

    pub fn is_overdriven(&self) -> bool {
        self.overdrive > 0.0
    }

    /// Adds heat from firing. Returns true when the gauge just filled up.
    pub fn add(&mut self, amount: f32) -> bool {
        if self.is_jammed() || self.is_overheated() || amount <= 0.0 {
            return false;
        }
        self.value += amount;
        if self.value >= HEAT_MAX {
            self.value = HEAT_MAX;
            self.jam = JAM_TIME;
            self.overdrive = 0.0;
            return true;
        }
        false
    }

    /// Adds heat for the Stoker: a full gauge never jams the guns, it just
    /// overheats them for a while (draining from full to empty) while they
    /// keep firing at reduced speed.
    pub fn add_banked(&mut self, amount: f32) -> bool {
        if self.is_jammed() || self.is_overheated() || amount <= 0.0 {
            return false;
        }
        self.value += amount;
        if self.value >= HEAT_MAX {
            self.value = HEAT_MAX;
            self.bank = OVERHEAT_TIME;
            self.overdrive = 0.0;
            return true;
        }
        false
    }

    pub fn can_vent(&self) -> bool {
        !self.is_jammed()
            && !self.is_overheated()
            && self.vent_cd <= 0.0
            && self.value >= VENT_MIN
    }

    /// Vents everything. Returns the heat that was released; the caller turns
    /// it into a shockwave and an overdrive.
    pub fn vent(&mut self, power: f32) -> f32 {
        let released = self.value;
        self.value = 0.0;
        self.vent_cd = VENT_COOLDOWN;
        self.overdrive = (2.0 + released / 40.0) * power;
        released
    }

    pub fn overdrive_speed(&self) -> f32 {
        if self.is_overdriven() {
            OVERDRIVE_SPEED
        } else {
            1.0
        }
    }

    pub fn overdrive_damage(&self) -> f32 {
        if self.is_overdriven() {
            OVERDRIVE_DAMAGE
        } else {
            1.0
        }
    }

    /// Runs the timers. Returns true on the tick a jam ends.
    pub fn tick(&mut self, dt: f32, cooling: f32) -> bool {
        self.vent_cd = (self.vent_cd - dt).max(0.0);
        self.overdrive = (self.overdrive - dt).max(0.0);
        if self.jam > 0.0 {
            self.jam -= dt;
            if self.jam <= 0.0 {
                self.jam = 0.0;
                self.value = 0.0;
                return true;
            }
            self.value = HEAT_MAX * self.jam / JAM_TIME;
        } else if self.bank > 0.0 {
            self.bank -= dt;
            if self.bank <= 0.0 {
                self.bank = 0.0;
                self.value = 0.0;
                return true;
            }
            self.value = HEAT_MAX * self.bank / OVERHEAT_TIME;
        } else {
            self.value = (self.value - cooling * dt).max(0.0);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::DT;

    #[test]
    fn firing_heats_up_without_jamming() {
        let mut heat = Heat::default();
        assert!(!heat.add(40.0));
        assert_eq!(heat.value, 40.0);
        assert!(!heat.is_jammed());
    }

    #[test]
    fn a_full_gauge_jams_the_weapons() {
        let mut heat = Heat::default();
        assert!(heat.add(100.0));
        assert!(heat.is_jammed());
        assert_eq!(heat.value, HEAT_MAX);
        assert!(!heat.can_vent());
        assert!(!heat.add(10.0), "a jammed robot cannot heat up further");
    }

    #[test]
    fn a_jam_drains_the_gauge_and_ends_on_its_own() {
        let mut heat = Heat::default();
        heat.add(100.0);
        let mut ended = false;
        for _ in 0..(JAM_TIME / DT) as usize + 2 {
            ended |= heat.tick(DT, BASE_COOLING);
        }
        assert!(ended);
        assert!(!heat.is_jammed());
        assert_eq!(heat.value, 0.0);
    }

    #[test]
    fn venting_needs_heat_and_a_ready_valve() {
        let mut heat = Heat::default();
        heat.add(VENT_MIN - 1.0);
        assert!(!heat.can_vent(), "too cold to vent");
        heat.add(1.0);
        assert!(heat.can_vent());
        let released = heat.vent(1.0);
        assert_eq!(released, VENT_MIN);
        assert_eq!(heat.value, 0.0);
        assert!(heat.is_overdriven());
        assert!(!heat.can_vent(), "the valve needs to cool down");
        for _ in 0..(VENT_COOLDOWN / DT) as usize + 2 {
            heat.tick(DT, BASE_COOLING);
        }
        heat.add(VENT_MIN);
        assert!(heat.can_vent());
    }

    #[test]
    fn a_hotter_vent_overdrives_longer() {
        let mut cool = Heat::default();
        cool.add(30.0);
        cool.vent(1.0);
        let mut hot = Heat::default();
        hot.add(90.0);
        hot.vent(1.0);
        assert!(hot.overdrive > cool.overdrive);
        assert_eq!(hot.overdrive_speed(), OVERDRIVE_SPEED);
    }

    #[test]
    fn cooling_lowers_the_gauge() {
        let mut heat = Heat::default();
        heat.add(50.0);
        for _ in 0..120 {
            heat.tick(DT, BASE_COOLING);
        }
        assert!(heat.value < 50.0 && heat.value > 40.0);
    }

    #[test]
    fn a_banked_furnace_overheats_without_jamming_and_cannot_vent() {
        let mut heat = Heat::default();
        assert!(heat.add_banked(HEAT_MAX + 5.0));
        assert!(!heat.is_jammed(), "the guns never jam");
        assert!(heat.is_overheated());
        assert_eq!(heat.value, HEAT_MAX);
        assert!(!heat.can_vent(), "no venting until the gauge drains");
        assert!(!heat.add_banked(10.0));
        let mut ended = false;
        for _ in 0..(OVERHEAT_TIME / DT) as usize + 2 {
            ended |= heat.tick(DT, BASE_COOLING);
        }
        assert!(ended);
        assert!(!heat.is_overheated());
        assert_eq!(heat.value, 0.0);
        heat.add_banked(VENT_MIN);
        assert!(heat.can_vent(), "once drained the valve answers again");
    }

    #[test]
    fn a_plain_robot_never_banks() {
        let mut heat = Heat::default();
        heat.add(HEAT_MAX);
        assert!(heat.is_jammed() && !heat.is_overheated());
        let mut banked = Heat::default();
        banked.add_banked(10.0);
        assert!(banked.add(HEAT_MAX), "add still jams normally when under the limit");
        assert!(banked.is_jammed());
    }
}
