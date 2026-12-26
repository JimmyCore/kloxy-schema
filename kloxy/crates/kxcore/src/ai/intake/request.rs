//! Recognise planning scope in user messages. A family hint never grants write authority.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Heating,
    Ventilation,
    Cooling,
    Rooms,
    Mixed,
}

#[derive(Default)]
struct Request {
    family: Option<Family>,
    scope: bool,
    design: bool,
    need: bool,
    implement: bool,
    particle: bool,
}

impl Request {
    fn parse(text: &str) -> Self {
        let mut request = Self::default();
        for word in super::words(&text.to_lowercase()) {
            let family = match word {
                "heizung" | "heizgruppe" | "heizkreis" | "heizkreise" | "heizkreisen" | "heizungsanlage" | "heizungsschema" | "wärmeerzeugung" | "wärmepumpe" | "wärmepumpenanlage"
                | "waermepumpenanlage" => Some(Family::Heating),
                "lüftung" | "lüftungsanlage" | "lüftungsschema" | "lüftungszentrale" | "lueftung" | "lueftungsanlage" | "lueftungszentrale" => Some(Family::Ventilation),
                "kälte" | "kühlung" | "kälteanlage" | "kühlanlage" | "kaelteanlage" => Some(Family::Cooling),
                "raumautomation" | "raumregelung" => Some(Family::Rooms),
                _ => None,
            };
            if let Some(family) = family {
                request.family = Some(if request.family.is_some_and(|old| old != family) { Family::Mixed } else { family });
            }
            match word {
                "anlage" | "anlagen" | "schema" | "anlagenschema" | "anlagengruppe" | "schaltplan" | "verteilung" | "prinzipschema" | "elektroschema" => request.scope = true,
                "zeichn" | "zeichne" | "zeichnen" | "zeichnest" | "plan" | "plane" | "planen" | "planst" | "erstell" | "erstelle" | "erstellen" | "erstellt" | "erstellst" | "erzeuge" | "entwirf"
                | "mach" | "mache" | "bau" | "baue" | "bauen" | "konzipiere" | "generiere" | "generieren" | "projektiere" | "projektieren" | "umsetzen" => request.design = true,
                "benötige" | "benoetige" | "benötigen" | "brauche" | "brauchen" => request.need = true,
                "setze" | "setz" | "setzen" => request.implement = true,
                "um" => request.particle = true,
                _ => {}
            }
        }
        request
    }
}

pub(super) fn whole_plant(text: &str) -> bool {
    let r = Request::parse(text);
    (r.scope || r.family.is_some()) && (r.design || r.need || r.implement && r.particle)
}

/// Suggested wording only for a missing scope. Mixed briefs keep the general question.
pub fn scope_question(text: &str) -> Option<&'static str> {
    match Request::parse(text).family? {
        Family::Heating => Some("Was soll die Heizung versorgen? Geht es um Wärmeerzeugung, Heizkreise oder Raumregelung?"),
        Family::Ventilation => Some("Welche Bereiche soll die Lüftung versorgen?"),
        Family::Cooling => Some("Welche Verbraucher soll die Kälteanlage versorgen?"),
        Family::Rooms => Some("Welche Räume und Funktionen umfasst die Raumautomation?"),
        Family::Mixed => None,
    }
}
