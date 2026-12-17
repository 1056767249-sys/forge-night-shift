//! How much eye-candy the handheld can afford.
//!
//! Two CPUs ship in the Gizlet OS handhelds this game targets:
//!
//! - Rockchip RK3326 (R36S): four in-order Cortex-A35 cores. The weakest
//!   chip we run on, so it gets the lighter effects budget: fewer sparks,
//!   fewer embers, a smaller glow footprint and four-point text outlines.
//! - Allwinner H700 (R36MAX2): four Cortex-A53 cores, roughly twice the CPU
//!   per clock, and keeps the full effect set.
//!
//! Everything else (a desktop, an unknown board) uses the full set. The tier
//! is read once from `/proc/cpuinfo` and the device tree, and can be forced
//! for testing with `FORGE_QUALITY=low` or `FORGE_QUALITY=high`.

use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    /// RK3326-class: trim effects that cost fill rate and CPU time.
    Low,
    /// H700-class and desktops: the complete look.
    High,
}

static TIER: OnceLock<Tier> = OnceLock::new();

/// The tier this process runs at.
pub fn tier() -> Tier {
    *TIER.get_or_init(detect)
}

/// Whether effects should be trimmed for an RK3326-class CPU.
pub fn is_low() -> bool {
    tier() == Tier::Low
}

/// The high-tier value on an H700-class chip, the low-tier one on an RK3326.
pub fn pick<T>(high: T, low: T) -> T {
    if is_low() {
        low
    } else {
        high
    }
}

fn detect() -> Tier {
    if let Ok(forced) = std::env::var("FORGE_QUALITY") {
        match forced.trim().to_ascii_lowercase().as_str() {
            "low" | "0" | "3326" | "rk3326" => return Tier::Low,
            "high" | "1" | "h700" | "full" => return Tier::High,
            _ => {}
        }
    }
    if !cfg!(target_os = "linux") {
        return Tier::High;
    }
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let compatible = std::fs::read("/proc/device-tree/compatible")
        .map(|bytes| String::from_utf8_lossy(&bytes).replace('\0', " "))
        .unwrap_or_default();
    let max_khz = std::fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq")
        .ok()
        .and_then(|text| text.trim().parse::<u32>().ok());
    classify(&cpuinfo, &compatible, max_khz)
}

/// Decides the tier from what the kernel reports. Split out so the decision
/// can be tested on a desktop without the hardware.
fn classify(cpuinfo: &str, compatible: &str, max_khz: Option<u32>) -> Tier {
    let text = format!("{cpuinfo}\n{compatible}").to_ascii_lowercase();
    // Cortex-A35 (CPU part 0xd04) is the RK3326's core; the board's device
    // tree names the SoC too.
    if text.contains("0xd04")
        || text.contains("cortex-a35")
        || text.contains("rk3326")
        || text.contains("rockchip,rk3326")
    {
        return Tier::Low;
    }
    // Cortex-A53 (0xd03), A55 (0xd05), A76 (0xd0d) and the H700's device
    // tree string are all comfortably above the RK3326.
    if text.contains("0xd03")
        || text.contains("0xd05")
        || text.contains("0xd0d")
        || text.contains("cortex-a53")
        || text.contains("allwinner,h700")
        || text.contains("sun50i-h700")
    {
        return Tier::High;
    }
    // Last resort: the RK3326 caps out around 1.3 GHz, the H700 at 1.5 GHz+.
    match max_khz {
        Some(khz) if khz <= 1_400_000 => Tier::Low,
        _ => Tier::High,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_two_handhelds_apart() {
        let rk3326 = "processor\t: 0\nCPU implementer\t: 0x41\nCPU part\t: 0xd04\n";
        let h700 = "processor\t: 0\nCPU implementer\t: 0x41\nCPU part\t: 0xd03\n";
        assert_eq!(classify(rk3326, "rockchip,rk3326-r36s", Some(1_296_000)), Tier::Low);
        assert_eq!(classify(h700, "allwinner,h700", Some(1_512_000)), Tier::High);
    }

    #[test]
    fn falls_back_to_board_name_and_clock() {
        assert_eq!(classify("", "rockchip,rk3326\0", Some(1_500_000)), Tier::Low);
        assert_eq!(classify("", "allwinner,h700\0", Some(1_000_000)), Tier::High);
        assert_eq!(classify("unknown cpu", "", Some(1_296_000)), Tier::Low);
        assert_eq!(classify("unknown cpu", "", Some(2_000_000)), Tier::High);
        assert_eq!(classify("", "", None), Tier::High);
    }
}
