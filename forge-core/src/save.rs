//! The save file: cores, unlocks and a run that is paused between waves.
//! Plain `key=value` lines, so a broken save can be read by a person.

use crate::content::{Build, Character, Rarity, WeaponInst, LAST_WAVE, MAX_WEAPON_LEVEL, STATS};
use crate::meta::Meta;
use crate::shop::{Offer, OfferKind};
use std::collections::HashMap;
use std::fmt::Display;
use std::str::FromStr;

/// Version 2 added the three new stats and the Stoker unlock. Version 1 saves
/// still load: the missing stat levels start at zero and the new unlock at
/// locked.
pub const SAVE_VERSION: u32 = 2;
const HEADER: &str = "forge-night-shift";

#[derive(Clone, Debug, PartialEq)]
pub struct RunSave {
    pub seed: u64,
    pub next_wave: u32,
    pub character: Character,
    pub hp: f32,
    pub materials: i32,
    pub build: Build,
    pub weapons: Vec<WeaponInst>,
    pub offers: Vec<Offer>,
    pub rerolls: u32,
    pub repaired: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SaveData {
    pub meta: Meta,
    pub run: Option<RunSave>,
}

pub fn encode(data: &SaveData) -> String {
    let mut out = String::new();
    out.push_str(&format!("{HEADER}={SAVE_VERSION}\n"));
    out.push_str(&format!("cores={}\n", data.meta.cores));
    out.push_str(&format!("unlocked={}\n", flags(&data.meta.unlocked)));
    out.push_str(&format!("best_wave={}\n", data.meta.best_wave));
    out.push_str(&format!("runs={}\n", data.meta.runs));
    out.push_str(&format!("wins={}\n", data.meta.wins));
    if let Some(run) = &data.run {
        out.push_str("run=1\n");
        out.push_str(&format!("run.seed={}\n", run.seed));
        out.push_str(&format!("run.next_wave={}\n", run.next_wave));
        out.push_str(&format!("run.character={}\n", run.character.code()));
        out.push_str(&format!("run.hp={}\n", run.hp));
        out.push_str(&format!("run.materials={}\n", run.materials));
        out.push_str(&format!("run.build={}\n", numbers(&run.build.levels)));
        out.push_str(&format!(
            "run.weapons={}\n",
            run.weapons
                .iter()
                .map(|weapon| format!("{}:{}", weapon.id.code(), weapon.level))
                .collect::<Vec<_>>()
                .join(",")
        ));
        out.push_str(&format!("run.offers={}\n", encode_offers(&run.offers)));
        out.push_str(&format!("run.rerolls={}\n", run.rerolls));
        out.push_str(&format!("run.repaired={}\n", if run.repaired { 1 } else { 0 }));
    }
    out
}

pub fn decode(text: &str) -> Result<SaveData, String> {
    let mut fields = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("broken line: {line}"));
        };
        fields.insert(key, value);
    }
    let version: u32 = field(&fields, HEADER)?;
    if version == 0 || version > SAVE_VERSION {
        return Err(format!("save version {version} is not supported"));
    }
    let unlocked = flags_to_array(raw(&fields, "unlocked")?, version)?;
    let meta = Meta {
        cores: field(&fields, "cores")?,
        unlocked,
        best_wave: field(&fields, "best_wave")?,
        runs: field(&fields, "runs")?,
        wins: field(&fields, "wins")?,
    };
    let run = match fields.get("run") {
        None => None,
        Some(_) => Some(decode_run(&fields, version)?),
    };
    Ok(SaveData { meta, run })
}

fn decode_run(fields: &HashMap<&str, &str>, version: u32) -> Result<RunSave, String> {
    let next_wave: u32 = field(fields, "run.next_wave")?;
    if next_wave == 0 || next_wave > LAST_WAVE {
        return Err(format!("run.next_wave {next_wave} is out of range"));
    }
    let character_code = raw(fields, "run.character")?;
    let character = Character::from_code(character_code)
        .ok_or_else(|| format!("unknown character {character_code}"))?;
    let levels: Vec<u8> = numbers_to_vec(raw(fields, "run.build")?)?;
    // Version 1 knew twelve stats; the three added later start at zero.
    let expected = if version <= 1 { 12 } else { STATS.len() };
    if levels.len() != expected {
        return Err(format!("run.build needs {expected} levels"));
    }
    let mut build = Build::default();
    for (slot, level) in build.levels.iter_mut().zip(levels) {
        *slot = level;
    }
    let mut weapons = Vec::new();
    for entry in raw(fields, "run.weapons")?.split(',').filter(|e| !e.is_empty()) {
        let (code, level) = entry
            .split_once(':')
            .ok_or_else(|| format!("broken weapon {entry}"))?;
        let id = crate::content::WeaponId::from_code(code)
            .ok_or_else(|| format!("unknown weapon {code}"))?;
        let level: u8 = level.parse().map_err(|_| format!("broken level {level}"))?;
        if level == 0 || level > MAX_WEAPON_LEVEL {
            return Err(format!("weapon level {level} is out of range"));
        }
        weapons.push(WeaponInst::new(id, level));
    }
    Ok(RunSave {
        seed: field(fields, "run.seed")?,
        next_wave,
        character,
        hp: field(fields, "run.hp")?,
        materials: field(fields, "run.materials")?,
        build,
        weapons,
        offers: decode_offers(raw(fields, "run.offers")?)?,
        rerolls: field(fields, "run.rerolls")?,
        repaired: field::<u32>(fields, "run.repaired")? != 0,
    })
}

fn encode_offers(offers: &[Offer]) -> String {
    offers
        .iter()
        .map(|offer| {
            let sold = if offer.sold { 1 } else { 0 };
            match offer.kind {
                OfferKind::Weapon(id, level) => {
                    format!("w:{}:{}:{}:{}", id.code(), level, offer.price, sold)
                }
                OfferKind::Stat(stat, rarity) => format!(
                    "s:{}:{}:{}:{}",
                    stat as usize,
                    rarity as usize,
                    offer.price,
                    sold
                ),
            }
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn decode_offers(text: &str) -> Result<Vec<Offer>, String> {
    let mut offers = Vec::new();
    for entry in text.split(';').filter(|entry| !entry.is_empty()) {
        let parts: Vec<&str> = entry.split(':').collect();
        if parts.len() != 5 {
            return Err(format!("broken offer {entry}"));
        }
        let kind = match parts[0] {
            "w" => {
                let id = crate::content::WeaponId::from_code(parts[1])
                    .ok_or_else(|| format!("unknown weapon {}", parts[1]))?;
                let level: u8 = parts[2].parse().map_err(|_| format!("broken level {}", parts[2]))?;
                if level == 0 || level > MAX_WEAPON_LEVEL {
                    return Err(format!("offer level {level} is out of range"));
                }
                OfferKind::Weapon(id, level)
            }
            "s" => {
                let stat_index: usize = parts[1].parse().map_err(|_| format!("broken stat {}", parts[1]))?;
                let stat = *STATS
                    .get(stat_index)
                    .ok_or_else(|| format!("unknown stat {stat_index}"))?;
                let rarity = match parts[2] {
                    "0" => Rarity::Common,
                    "1" => Rarity::Rare,
                    "2" => Rarity::Epic,
                    other => return Err(format!("unknown rarity {other}")),
                };
                OfferKind::Stat(stat, rarity)
            }
            other => return Err(format!("unknown offer kind {other}")),
        };
        offers.push(Offer {
            kind,
            price: parts[3].parse().map_err(|_| format!("broken price {}", parts[3]))?,
            sold: parts[4] == "1",
        });
    }
    Ok(offers)
}

fn flags(unlocked: &[bool]) -> String {
    unlocked.iter().map(|flag| if *flag { '1' } else { '0' }).collect()
}

fn flags_to_array(text: &str, version: u32) -> Result<[bool; crate::content::UNLOCKS.len()], String> {
    // Version 1 knew four unlocks; the Stoker starts locked.
    let expected = if version <= 1 { 4 } else { crate::content::UNLOCKS.len() };
    if text.len() != expected || !text.chars().all(|c| c == '0' || c == '1') {
        return Err(format!("broken unlocked flags {text}"));
    }
    let mut unlocked = [false; crate::content::UNLOCKS.len()];
    for (slot, flag) in unlocked.iter_mut().zip(text.chars()) {
        *slot = flag == '1';
    }
    Ok(unlocked)
}

fn numbers(levels: &[u8]) -> String {
    levels.iter().map(|level| level.to_string()).collect::<Vec<_>>().join(",")
}

fn numbers_to_vec(text: &str) -> Result<Vec<u8>, String> {
    text.split(',')
        .map(|number| number.parse::<u8>().map_err(|_| format!("broken number {number}")))
        .collect()
}

fn field<T>(fields: &HashMap<&str, &str>, key: &str) -> Result<T, String>
where
    T: FromStr,
    T::Err: Display,
{
    raw(fields, key)?
        .parse::<T>()
        .map_err(|error| format!("broken {key}: {error}"))
}

fn raw<'a>(fields: &HashMap<&'a str, &'a str>, key: &str) -> Result<&'a str, String> {
    fields
        .get(key)
        .map(|value| *value)
        .ok_or_else(|| format!("missing {key}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{Stat, UnlockId, WeaponId};

    fn sample() -> SaveData {
        let mut meta = Meta {
            cores: 31,
            best_wave: 12,
            runs: 4,
            wins: 1,
            ..Meta::default()
        };
        meta.unlocked[UnlockId::Rail as usize] = true;
        meta.unlocked[UnlockId::Parts as usize] = true;
        let mut build = Build::default();
        build.add(Stat::Damage, 3);
        build.add(Stat::Cooling, 1);
        SaveData {
            meta,
            run: Some(RunSave {
                seed: 123456789,
                next_wave: 9,
                character: Character::Welder,
                hp: 27.5,
                materials: 88,
                build,
                weapons: vec![
                    WeaponInst::new(WeaponId::Torch, 3),
                    WeaponInst::new(WeaponId::Hammer, 1),
                ],
                offers: vec![
                    Offer {
                        kind: OfferKind::Weapon(WeaponId::Rail, 2),
                        price: 44,
                        sold: false,
                    },
                    Offer {
                        kind: OfferKind::Stat(Stat::Armor, Rarity::Epic),
                        price: 52,
                        sold: true,
                    },
                ],
                rerolls: 2,
                repaired: true,
            }),
        }
    }

    #[test]
    fn a_save_survives_a_round_trip() {
        let data = sample();
        let text = encode(&data);
        assert_eq!(decode(&text).unwrap(), data);
        assert_eq!(encode(&decode(&text).unwrap()), text);
    }

    #[test]
    fn a_fresh_save_round_trips_too() {
        let data = SaveData::default();
        assert_eq!(decode(&encode(&data)).unwrap(), data);
    }

    #[test]
    fn garbage_is_refused() {
        assert!(decode("").is_err());
        assert!(decode("hello").is_err());
        assert!(decode("forge-night-shift=1\ncores=oops\n").is_err());
        assert!(decode("forge-night-shift=2\n").is_err());
        let text = encode(&sample());
        let broken = text.replace("run.next_wave=9", "run.next_wave=99");
        assert!(decode(&broken).is_err());
        let broken = text.replace("unlocked=10010", "unlocked=10");
        assert!(decode(&broken).is_err());
        let broken = text.replace("hammer:1", "hammer:9");
        assert!(decode(&broken).is_err());
    }

    #[test]
    fn a_version_one_save_still_loads_with_the_new_columns_empty() {
        let old = "forge-night-shift=1\ncores=17\nunlocked=1010\nbest_wave=9\nruns=3\nwins=0\n\
                   run=1\nrun.seed=42\nrun.next_wave=5\nrun.character=welder\nrun.hp=20\n\
                   run.materials=33\nrun.build=1,2,3,4,5,6,7,8,9,10,11,12\n\
                   run.weapons=torch:2,hammer:1\nrun.offers=\nrun.rerolls=0\nrun.repaired=0\n";
        let data = decode(old).expect("a version 1 save loads");
        assert_eq!(data.meta.cores, 17);
        assert_eq!(data.meta.unlocked, [true, false, true, false, false]);
        let run = data.run.clone().expect("the run comes along");
        assert_eq!(run.character, Character::Welder);
        assert_eq!(run.build.level(Stat::Material), 12);
        assert_eq!(run.build.level(Stat::Dodge), 0);
        assert_eq!(run.build.level(Stat::Lifesteal), 0);
        assert_eq!(run.build.level(Stat::Luck), 0);
        assert_eq!(run.weapons.len(), 2);
        // Saving it again writes the current version and keeps the same run.
        let round = decode(&encode(&data)).unwrap();
        assert_eq!(round, data);
    }

    #[test]
    fn a_broken_save_falls_back_to_the_line_that_is_missing() {
        let text = encode(&sample()).replace("run.hp=27.5\n", "");
        let error = decode(&text).unwrap_err();
        assert!(error.contains("run.hp"), "{error}");
    }
}
