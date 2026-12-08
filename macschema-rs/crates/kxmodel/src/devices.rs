//! Geräte des Projekts und ihre Darstellungen (Regel M3, `docs/kloxy-engine-plan.md` 3.6).
//!
//! Ein Gerät (`Device`) ist ein Kennzeichen im Projekt: `-K1` mit Ort und Anlage. Es erscheint in Darstellungen
//! (`PlacementInfo`) auf einem oder mehreren Blättern: die Spule im Stromlaufplan, ihre Kontakte als Teilsymbole, der
//! Kasten im Prinzipschema, die Klemmen einer Leiste. Querverweise folgen daraus: Wer zu einem Kontakt die Spule sucht,
//! fragt `master`; wer zu einem Gerät alle Blätter sucht, fragt `placements_of`. Was eine Darstellung auf ihrem Blatt
//! genau zeigt (Symbol, Texte, Anschlüsse mit Lage), steht im Modell des Blatts (`crate::Placement`).

use crate::{Class, DeviceId, PlacementId, Role};
use std::collections::HashMap;

/// Ein Gerät des Projekts.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: DeviceId,
    /// Kennzeichen ohne Vorzeichen und ohne Anlage und Ort (`101Q1`, `K1`)
    pub tag: String,
    pub class: Class,
    /// Anlage (`=`), leer wenn keine
    pub plant: String,
    /// Ort (`+`), leer wenn keiner
    pub place: String,
    /// alle Darstellungen, nach Kennung
    pub placements: Vec<PlacementId>,
}

/// Eine Darstellung, wie das Projekt sie kennt, ohne das Blatt zu laden.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacementInfo {
    pub id: PlacementId,
    /// das Gerät, das sie zeigt; keines bei Verweisen, Grafik und Teilen ohne Kennzeichen (z. B. Klemmen einer Leiste
    /// ausser der ersten, die das Gerät über ihr Hauptsymbol finden)
    pub device: Option<DeviceId>,
    /// Blattnummer
    pub page: i64,
    /// Blatt und Pfad, wie gedruckt (`101.3`)
    pub location: String,
    pub class: Class,
    pub role: Role,
    /// Kennbuchstabe der Art (`K`, `M`, `B`, `X`), leer wenn keiner
    pub letter: String,
    /// Kennung des Symbols in der Bibliothek (`ETK003`), leer wenn keine
    pub symbol: String,
    /// Name des Symbols
    pub name: String,
    /// Artikel (Typ), leer wenn keiner
    pub article: String,
    /// Bezeichnungen der Anschlüsse, in der Reihenfolge des Symbols
    pub pins: Vec<String>,
    /// Hauptsymbol eines Teilsymbols (Kontakt → Spule), Ziel eines Verweises, Darstellung im Stromlaufplan eines
    /// Prinzipsymbols
    pub master: Option<PlacementId>,
    /// Gegenstück eines Seitenverweises (Abbruch → Fortsetzung)
    pub partner: Option<PlacementId>,
    /// Plätze für Teilsymbole am Hauptsymbol (Kontaktspiegel, Kanäle): Art und die Darstellung, die ihn belegt
    pub slots: Vec<(String, Option<PlacementId>)>,
    /// freie Texte des Symbols, nach Nummer (`1` = erster), leer wenn keiner
    pub texts: Vec<(u8, String)>,
    /// Karte einer SPS-Kanalzeile (die Zeile gehört zu ihrer Kartenübersicht)
    pub card: Option<PlacementId>,
}

impl PlacementInfo {
    /// Freier Text Nummer `n` (ab 1), leer wenn keiner.
    pub fn text(&self, n: u8) -> &str {
        self.texts.iter().find(|t| t.0 == n).map(|t| t.1.as_str()).unwrap_or("")
    }
}

/// Alle Geräte und Darstellungen eines Projekts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    devices: Vec<Device>,
    placements: Vec<PlacementInfo>,
    device_index: HashMap<DeviceId, usize>,
    placement_index: HashMap<PlacementId, usize>,
    /// Darstellungen je Hauptsymbol, die darauf verweisen
    parts: HashMap<PlacementId, Vec<PlacementId>>,
}

impl Devices {
    /// Aus Geräten und Darstellungen; ordnet beide nach Kennung und füllt `Device::placements`.
    pub fn new(mut devices: Vec<Device>, mut placements: Vec<PlacementInfo>) -> Devices {
        devices.sort_by_key(|d| d.id);
        placements.sort_by_key(|p| p.id);
        let device_index: HashMap<DeviceId, usize> = devices.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
        let placement_index = placements.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        for d in devices.iter_mut() {
            d.placements.clear();
        }
        let mut parts: HashMap<PlacementId, Vec<PlacementId>> = HashMap::new();
        for p in &placements {
            if let Some(i) = p.device.and_then(|d| device_index.get(&d)) {
                devices[*i].placements.push(p.id);
            }
            if let Some(m) = p.master.filter(|m| *m != p.id) {
                parts.entry(m).or_default().push(p.id);
            }
        }
        Devices { devices, placements, device_index, placement_index, parts }
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn placements(&self) -> &[PlacementInfo] {
        &self.placements
    }

    pub fn device(&self, id: DeviceId) -> Option<&Device> {
        self.device_index.get(&id).map(|i| &self.devices[*i])
    }

    pub fn placement(&self, id: PlacementId) -> Option<&PlacementInfo> {
        self.placement_index.get(&id).map(|i| &self.placements[*i])
    }

    /// Das Gerät, das eine Darstellung zeigt; ohne eigenes Kennzeichen (weitere Klemmen einer Leiste, Kontakt) das
    /// ihres Hauptsymbols.
    pub fn device_of(&self, id: PlacementId) -> Option<&Device> {
        let p = self.placement(id)?;
        match p.device {
            Some(d) => self.device(d),
            None => p.master.filter(|m| *m != id).and_then(|m| self.placement(m)?.device).and_then(|d| self.device(d)),
        }
    }

    /// Die Darstellungen eines Geräts.
    pub fn placements_of(&self, id: DeviceId) -> impl Iterator<Item = &PlacementInfo> {
        self.device(id).into_iter().flat_map(|d| d.placements.iter()).filter_map(|p| self.placement(*p))
    }

    /// Die Darstellungen, deren Hauptsymbol `master` ist: Kontakte einer Spule, weitere Klemmen einer Leiste, Kasten im
    /// Prinzipschema; nach Kennung.
    pub fn parts_of(&self, master: PlacementId) -> impl Iterator<Item = &PlacementInfo> {
        self.parts.get(&master).into_iter().flatten().filter_map(|p| self.placement(*p))
    }

    /// Gerät nach Kennzeichen; Vorzeichen (`-`, `=`, `+`), Rand und Gross-/Kleinschreibung zählen nicht.
    pub fn by_tag(&self, tag: &str) -> Option<&Device> {
        let want = norm(tag);
        self.devices.iter().find(|d| norm(&d.tag) == want)
    }

    /// Die Darstellungen auf einem Blatt.
    pub fn on_page(&self, page: i64) -> impl Iterator<Item = &PlacementInfo> {
        self.placements.iter().filter(move |p| p.page == page)
    }
}

fn norm(tag: &str) -> String {
    tag.trim().trim_start_matches(['-', '=', '+']).to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pl(id: i64, device: Option<i64>, role: Role, master: Option<i64>, page: i64) -> PlacementInfo {
        PlacementInfo {
            id: PlacementId::from_i64(id),
            device: device.map(DeviceId::from_i64),
            page,
            location: format!("{page}.1"),
            class: Class::Coil,
            role,
            letter: "K".into(),
            symbol: String::new(),
            name: String::new(),
            article: String::new(),
            pins: vec![],
            master: master.map(PlacementId::from_i64),
            partner: None,
            slots: vec![],
            texts: vec![(3, "L01.TF01".into())],
            card: None,
        }
    }

    #[test]
    fn a_coil_with_its_contacts_and_a_box_in_the_principle_diagram() {
        let k1 = Device { id: DeviceId::from_i64(1), tag: "K1".into(), class: Class::Coil, plant: String::new(), place: String::new(), placements: vec![] };
        let p = PlacementId::from_i64;
        // Spule auf 101, Kontakt auf 102 (eigenes Kennzeichen), Kontakt auf 103 ohne, Prinzipsymbol auf 100
        let d = Devices::new(
            vec![k1],
            vec![pl(30, Some(1), Role::Linked, Some(10), 100), pl(12, None, Role::Part, Some(10), 103), pl(10, Some(1), Role::Main, None, 101), pl(11, Some(1), Role::Part, Some(10), 102)],
        );
        assert_eq!(d.device(DeviceId::from_i64(1)).map(|x| x.placements.clone()), Some(vec![p(10), p(11), p(30)]));
        assert_eq!(d.device_of(p(12)).map(|x| x.tag.as_str()), Some("K1"), "Teilsymbol ohne Kennzeichen über sein Hauptsymbol");
        assert_eq!(d.parts_of(p(10)).map(|x| x.id).collect::<Vec<_>>(), vec![p(11), p(12), p(30)]);
        assert_eq!(d.by_tag(" -k1").map(|x| x.id), Some(DeviceId::from_i64(1)));
        assert_eq!(d.placements_of(DeviceId::from_i64(1)).map(|x| x.page).collect::<Vec<_>>(), vec![101, 102, 100]);
        assert_eq!(d.on_page(103).count(), 1);
        assert_eq!((d.placement(p(30)).map(|x| x.text(3)), d.placement(p(30)).map(|x| x.text(1))), (Some("L01.TF01"), Some("")));
        assert!(d.device_of(p(99)).is_none() && d.by_tag("K2").is_none());
    }
}
