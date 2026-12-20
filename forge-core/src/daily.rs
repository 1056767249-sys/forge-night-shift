//! The daily seed challenge: one shared floor for every player on a given
//! day. The front-end owns the clock and hands the rules a plain `YYYYMMDD`
//! day code; this module turns that into a stable seed and keeps the local
//! best wave for that day. No wall-clock time lives in the rules layer.

/// A calendar day packed as `YYYYMMDD`, e.g. `2026_12_20`.
pub type Day = u32;

/// The daily challenge always runs at this danger, so a wave count means the
/// same thing on every device and on every day.
pub const DAILY_DANGER: u8 = 1;

/// The seed shared by everyone playing on `day`. SplitMix-style mixing gives
/// neighbouring days wildly different floors instead of drifting gently.
pub fn seed_for(day: Day) -> u64 {
    let mut x = day as u64 ^ 0x4441_59_00_0000_0000; // "DAY\0"
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// A short, human-readable label for a day code, `20261220` -> `"12/20"`.
/// Kept here so the front-end and the rules agree on what a day looks like.
pub fn label(day: Day) -> String {
    let year = day / 10_000;
    let month = (day / 100) % 100;
    let day_of_month = day % 100;
    if year == 0 {
        format!("{month:02}/{day_of_month:02}")
    } else {
        format!("{year:04}-{month:02}-{day_of_month:02}")
    }
}

/// A well-formed day code must have a real month and day. Used to reject a
/// bad value from the device clock rather than silently seeding from it.
pub fn valid(day: Day) -> bool {
    let year = day / 10_000;
    let month = (day / 100) % 100;
    let day_of_month = day % 100;
    if year < 2000 || year > 9999 || month < 1 || month > 12 || day_of_month < 1 {
        return false;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    day_of_month <= days[month as usize - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_day_gives_the_same_seed() {
        assert_eq!(seed_for(20_261_220), seed_for(20_261_220));
        assert_ne!(seed_for(20_261_220), seed_for(20_261_221));
        assert_ne!(seed_for(20_261_220), seed_for(20_271_220));
    }

    #[test]
    fn seeds_well_across_a_year() {
        let mut seen = std::collections::HashSet::new();
        for month in 1..=12 {
            for d in 1..=28 {
                assert!(seen.insert(seed_for(2026 * 10_000 + month * 100 + d)));
            }
        }
        assert_eq!(seen.len(), 12 * 28);
    }

    #[test]
    fn days_are_validated_and_labelled() {
        assert!(valid(20_261_220));
        assert!(valid(20_240_229), "leap day");
        assert!(!valid(20_230_229), "not a leap year");
        assert!(!valid(20_261_232), "December has 31 days");
        assert!(!valid(20_261_301), "month 13");
        assert!(!valid(19_991_231), "too old");
        assert_eq!(label(20_261_220), "2026-12-20");
    }
}
