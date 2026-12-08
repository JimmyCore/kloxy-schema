//! Texts shown on PLC symbols.

use kxplc::layout::layout;
use kxplc::{Catalog, ModuleType, Station};

/// Texts of a channel: signal and setting (as marked on the module), address, data point, function text.
pub fn channel_texts(cat: &Catalog, st: &Station, slot: u16, ch: &kxplc::Channel) -> [String; 4] {
    let l = layout(cat, st);
    let u = st.uses_of(slot, &ch.name).into_iter().next();
    let setting = st.config_of(slot, &ch.name, l.rio).map(str::to_string);
    let mut sig = match (u.and_then(|u| u.signal), &setting) {
        (Some(s), _) => s.label().to_string(),
        (None, Some(k)) => ch.option(k).map(|o| o.signals.iter().map(|x| x.label()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
        (None, None) if ch.signals.len() == 1 => ch.signals[0].label().to_string(),
        _ => String::new(),
    };
    if let Some(k) = &setting {
        let how = match ch.config {
            kxplc::ConfigKind::Jumper => format!("Brücke {k}"),
            kxplc::ConfigKind::Dip => ch.option(k).map(|o| o.detail.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| format!("DIP {k}")),
            _ => k.clone(),
        };
        sig = if sig.is_empty() { how } else { format!("{sig}, {how}") };
    }
    let addr = kxplc::layout::address(&l, slot, ch.index).map(|a| format!("Adr {a}")).unwrap_or_default();
    [sig, addr, u.map(|u| u.dp.clone()).unwrap_or_default(), u.map(|u| u.text.clone()).unwrap_or_default()]
}

/// Header of a card: slot and address range (RIO: bus address); footer: jumpers and settings.
pub fn card_texts(cat: &Catalog, st: &Station, slot: u16, m: &ModuleType) -> (String, String) {
    let l = layout(cat, st);
    let head = if l.rio {
        st.bus_addr.map(|a| format!("Bus {a}")).unwrap_or_default()
    } else {
        let lo = m.channels.iter().filter_map(|c| kxplc::layout::address(&l, slot, c.index)).min();
        let hi = m.channels.iter().filter_map(|c| kxplc::layout::address(&l, slot, c.index)).max();
        match (lo, hi) {
            (Some(a), Some(b)) => format!("Stpl. {slot}, Adr {a}–{b}"),
            _ => format!("Stpl. {slot}"),
        }
    };
    let mut parts: Vec<String> = Vec::new();
    let set: Vec<String> = m.channels.iter().filter_map(|c| st.config_of(slot, &c.name, l.rio).map(|k| format!("{} {k}", c.name))).collect();
    if !set.is_empty() {
        parts.push(format!("Stellungen: {}", set.join(", ")));
    }
    if let Some(map) = st.settings_of(slot, l.rio) {
        for (k, v) in map {
            let label = m.settings.iter().find(|s| &s.key == k).map(|s| s.label.clone()).unwrap_or_else(|| k.clone());
            parts.push(format!("{label}: {v}"));
        }
    }
    (head, parts.join("; "))
}
