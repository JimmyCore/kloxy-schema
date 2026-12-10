//! Colours of wires and devices in the switching state.

/// Colour of a wire by the name of its potential (usual per IEC 60445 / EN 60204-1).
pub fn potential_color(name: &str, id: usize) -> String {
    let parts: Vec<String> = name.split('/').map(|s| s.trim().to_ascii_uppercase()).collect();
    let has = |f: &dyn Fn(&str) -> bool| parts.iter().any(|p| f(p));
    let c: (u8, u8, u8) = if has(&|p| p.starts_with("PE") || p == "PEN") {
        (40, 150, 60)
    } else if has(&|p| p == "N" || p.starts_with("N ")) {
        (30, 100, 220)
    } else if has(&|p| p == "L1") {
        (140, 80, 30)
    } else if has(&|p| p == "L2") {
        (25, 25, 25)
    } else if has(&|p| p == "L3") {
        (130, 130, 130)
    } else if has(&|p| p == "L+" || p.contains("24V") || p.contains("24 V") || p == "+") {
        (210, 40, 40)
    } else if has(&|p| p == "M" || p == "L-" || p == "0V" || p == "0 V" || p == "-") {
        (20, 50, 150)
    } else {
        // unnamed: a fixed colour per potential, away from the standard colours
        const PAL: [(u8, u8, u8); 8] = [(230, 120, 0), (160, 60, 190), (0, 150, 150), (200, 60, 120), (110, 140, 0), (0, 120, 200), (180, 110, 60), (90, 90, 200)];
        PAL[id % PAL.len()]
    };
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

pub(super) const DEAD: &str = "#bebebe";
pub(super) const ENERGIZED: &str = "#e8590c";
pub(super) const FORCED: &str = "#c800a0";
pub(super) const PRESSED: &str = "#006ee6";
pub(super) const TRIPPED: &str = "#d63031";
pub(super) const OFF: &str = "#a0a0a0";
pub(super) const FINE: &str = "#008c5a";
