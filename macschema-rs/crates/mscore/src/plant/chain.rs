//! Aggregat-Kette (Plan `docs/bmk-verlinkung-referenz.md`, P2): aus einem Aggregat im Prinzipschema in einem Schritt den
//! Strang im Stromlaufplan zeichnen, so wie im Referenzprojekt pro Fühler eine Spalte:
//!
//! ```text
//!   Klemmen  -260X1 1 2 3        (Feldabgang: Klemmenlinie, Kabel, Feldgerät, Leitungen)
//!   Kabel    -260W1
//!   Gerät    -260B1  tx1 Anlage „Lüftung Sporthalle“, tx2 Funktion „AUL Temperatur“, tx3 AKS „L01.TF11“
//!   Prinzip  Symbol auf dem Prinzipblatt wird Teilsymbol von -260B1 (Kennzeichen, Lage, Typ, AKS in seinen Feldern)
//! ```
//!
//! Bedienung: Prinzip-Symbol wählen (oder ein offenes Aggregat in „Zu platzieren“), `pr.chain` startet das
//! Feldabgang-Werkzeug mit dem passenden Feldgerät (Kennbuchstabe des Prinzip-Symbols, `geraet=` wählt ein anderes);
//! der Klick auf dem Elektroblatt setzt alles als einen Rückgängig-Schritt. Die Kennzeichen vergibt danach die Regel
//! des Projekts (nach Pfad: `-12B3`), das Prinzip-Symbol zeigt sie mit.
//!
//! Mit `blatt=;x=;y=` setzt `pr.chain` die Kette sofort (KI, Tests).
//!
//! SPS-Box: hat das Schema SPS-Karten in EWF eigener Darstellung (`MMod_D` mit Kanalzeilen), setzt die Kette
//! über dem Abgang eine Box (`LAbb_inp`) und verknüpft sie mit einer freien Kanalzeile passender Art (Fühler AI,
//! Stellantrieb AO, Motor DO). Wie im Referenzprojekt (Blatt 260) geht die Signalader ohne Umweg senkrecht hoch zur
//! Box-Klemme 0; liegen Speiseschienen über den Klemmen, steht die Box 140 pt über der obersten. Die Kanalzeile
//! bekommt Anlage und Beschreibung des Geräts, wenn sie noch keine hat. `kanal=AS2.Slot02.AI04` wählt den Kanal,
//! `sps=nein` lässt die Box weg.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use msformat::draw::P;
use msproject::princlabel;

/// Woher die Kette kommt: das Prinzip-Symbol und was das Gerät tragen soll.
#[derive(Clone, Debug, PartialEq)]
pub struct ChainSrc {
    pub page: i64,
    pub sym: i64,
    pub aks: String,
    /// `tx1` Anlage, `tx2` Funktion, `tx3` AKS
    pub texts: [String; 3],
    /// Name des Feldgeräts in der Bibliothek
    pub device: String,
    /// SPS-Box mitsetzen (`sps=nein` schaltet ab)
    pub plc: bool,
    /// gewünschter Kanal (Adresse), sonst der erste freie passende
    pub channel: Option<String>,
}

/// Abstand der SPS-Box über der obersten Speiseschiene (Referenz: Schiene 674, Box 814) bzw. über der Klemmenlinie.
pub const BOX_ABOVE: f64 = 140.0;

/// Kanalart der SPS zum Kennbuchstaben des Geräts: Fühler AI, Stellantrieb AO, Motor DO.
pub fn channel_kind(letter: char) -> &'static str {
    match letter {
        'Y' => "AO",
        'M' => "DO",
        _ => "AI",
    }
}

/// Speiseanschluss eines Feldgeräts (UB+, 24V, GND, 0V, PE, N, L …), kein Signal.
#[cfg(test)]
pub fn is_supply(pin: &str) -> bool {
    supply_of(pin).is_some()
}

/// Potential einer Speiseschiene oder eines Speiseanschlusses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Supply {
    /// +24 V (UB+, 24V, G, L+, „+“)
    Plus,
    /// Bezug (GND, 0V, G0, M, „-“)
    Minus,
    L,
    N,
    PE,
}

/// Potential eines Namens. Schienen tragen es am Verweis am Ende („55F5/4/+“, „55F5/-“, „L1“), Geräte am Anschluss
/// („UB+“, „GND“, Belimo „G“/„G0“). Bei zusammengesetzten Namen zählt der letzte Teil.
pub fn supply_of(name: &str) -> Option<Supply> {
    let one = |t: &str| -> Option<Supply> {
        let u = t.trim().to_ascii_uppercase().replace(' ', "");
        Some(match u.as_str() {
            "+" | "L+" | "UB+" | "UB" | "U+" | "V+" | "G" | "24V" | "+24V" | "24V+" | "24VDC" | "24VAC" | "AC24V" | "DC24V" => Supply::Plus,
            "-" | "L-" | "UB-" | "M" | "0V" | "GND" | "G0" | "-24V" => Supply::Minus,
            "L" | "L1" | "L2" | "L3" => Supply::L,
            "N" => Supply::N,
            "PE" => Supply::PE,
            _ if u.starts_with("GND") => Supply::Minus,
            _ if u.starts_with("UB+") || u.starts_with("24V") => Supply::Plus,
            _ => return None,
        })
    };
    one(name).or_else(|| name.rsplit(['/', ':']).next().and_then(one))
}

/// Hat das Gerät eine eigene Speisung (UB+, 24V, G, L)? Dann gehört sein GND an die Schiene (3-Leiter-Fühler der
/// Referenz: UB+ und GND an die Schienen, AOU1 an die Box); sonst ist `M`/GND der Bezug des Signals (passiver Fühler
/// `B`/`M`) und geht mit ihm an die Box.
fn has_feed(names: &[String]) -> bool {
    names.iter().any(|n| matches!(supply_of(n), Some(Supply::Plus | Supply::L)))
}

/// Leistungsanschluss eines Motors (U1, V2, W1 …): geht über das Schütz, nie an eine SPS-Box.
fn is_power(name: &str) -> bool {
    let u = name.trim().to_ascii_uppercase();
    let mut c = u.chars();
    matches!(c.next(), Some('U' | 'V' | 'W')) && c.next().is_some_and(|d| d.is_ascii_digit())
}

/// Adern an die Speiseschienen: Index und Potential.
pub fn rail_cores(names: &[String]) -> Vec<(usize, Supply)> {
    let feed = has_feed(names);
    names.iter().enumerate().filter_map(|(i, n)| supply_of(n).filter(|s| *s != Supply::Minus || feed).map(|s| (i, s))).collect()
}

/// x-Lagen der Adern, die an die Box gehen, in der Reihenfolge der Box-Klemmen: die letzte Signalader an Klemme 0; zwei
/// Signaladern (2-Leiter-Fühler, `B`/`M`) an einer Box mit zwei Klemmen: das Signal an 0, der Bezug an 1. Leer, wenn das
/// Gerät keine Signalader hat (Motor).
pub fn signal_cores(names: &[String], xs: &[f64], box_pins: usize) -> Vec<f64> {
    let feed = has_feed(names);
    let name = |i: usize| names.get(i).map(String::as_str).unwrap_or("");
    let sig: Vec<usize> = (0..xs.len())
        .filter(|i| {
            !is_power(name(*i))
                && match supply_of(name(*i)) {
                    None => true,
                    Some(Supply::Minus) => !feed,
                    _ => false,
                }
        })
        .collect();
    let main = sig.iter().rev().find(|i| supply_of(name(**i)) != Some(Supply::Minus)).or(sig.last()).copied();
    match main {
        // zwei Signaladern an einer Box mit zwei Klemmen: das Signal an Klemme 0, der Bezug (oder die zweite Ader) an 1
        Some(m) if box_pins >= 2 && sig.len() == 2 => {
            let other = if sig[0] == m { sig[1] } else { sig[0] };
            // zwei gleichwertige Adern (1, 2): von links nach rechts, so kreuzt keine die andere
            if supply_of(name(other)) == Some(Supply::Minus) {
                vec![xs[m], xs[other]]
            } else {
                vec![xs[sig[0]], xs[sig[1]]]
            }
        }
        Some(m) => vec![xs[m]],
        None => vec![],
    }
}

/// Freie Kanalzeile für die Box: zuerst eine mit dem Datenpunkt der AKS (`L01.TF11.…`), dann die erste freie ohne
/// Belegung der passenden Art, dabei Karten und Stationen zuerst, die schon Boxen auf diesem Blatt oder für diese
/// Anlage haben (`page`, `plant`). `want`: Adresse eines bestimmten Kanals.
pub fn pick_channel(
    nat: &msformat::session::plcnative::NativePlc,
    kind: &str,
    aks: &str,
    page: i64,
    plant: &str,
    want: Option<&str>,
) -> Result<Option<msformat::session::plcnative::NatChannel>, String> {
    use msformat::session::plcnative::parse_address;
    let station = |a: &str| parse_address(a).map(|x| x.0);
    let near = |c: &msformat::session::plcnative::NatChannel| c.boxed.as_ref().is_some_and(|b| b.page == page) || (!plant.trim().is_empty() && c.plant.trim().eq_ignore_ascii_case(plant.trim()));
    let cards: Vec<i64> = nat.cards.iter().filter(|c| c.channels.iter().any(near)).map(|c| c.sym).collect();
    let stations: Vec<u32> = nat.cards.iter().flat_map(|c| c.channels.iter()).filter(|c| near(c)).filter_map(|c| station(&c.address)).collect();
    let rank = |card: i64, addr: &str| {
        if cards.contains(&card) {
            0
        } else if station(addr).is_some_and(|s| stations.contains(&s)) {
            1
        } else {
            2
        }
    };
    let mut ordered: Vec<(usize, &msformat::session::plcnative::NatChannel)> =
        nat.cards.iter().flat_map(|c| c.channels.iter().map(move |x| (c.sym, x))).map(|(card, x)| (rank(card, &x.address), x)).collect();
    ordered.sort_by_key(|x| x.0);
    let chans = || ordered.iter().map(|x| x.1);
    if let Some(w) = want.map(str::trim).filter(|w| !w.is_empty()) {
        let c = chans().find(|c| c.address.eq_ignore_ascii_case(w)).ok_or_else(|| format!("Kanal {w} gibt es nicht."))?;
        if let Some(b) = &c.boxed {
            return Err(format!("Kanal {w} ist schon gezeichnet (/{}).", b.lage));
        }
        return Ok(Some(c.clone()));
    }
    let free = || chans().filter(|c| c.boxed.is_none());
    let of_kind = |c: &&msformat::session::plcnative::NatChannel| parse_address(&c.address).is_some_and(|a| a.2 == kind);
    let pre = format!("{}.", aks.trim().to_uppercase());
    if !aks.trim().is_empty() {
        if let Some(c) = free().filter(of_kind).find(|c| c.dp.to_uppercase().starts_with(&pre)).or_else(|| free().find(|c| c.dp.to_uppercase().starts_with(&pre))) {
            return Ok(Some(c.clone()));
        }
    }
    Ok(free().filter(of_kind).find(|c| c.dp.is_empty() && c.text.is_empty()).cloned())
}

/// Kennbuchstabe des Geräts zu einem Prinzip-Symbol: aus dem Zeichen der Bibliothek (`KTB002`, `S3Y016`: dritte Stelle),
/// sonst aus dem Namen (Fühler, Klappe, Pumpe …).
pub fn device_letter(sign: &str, name: &str) -> Option<char> {
    let c = sign.trim().chars().nth(2).filter(|c| c.is_ascii_uppercase());
    if let Some(c) = c.filter(|c| matches!(c, 'B' | 'M' | 'Y')) {
        return Some(c);
    }
    let n = name.to_lowercase();
    let any = |w: &[&str]| w.iter().any(|x| n.contains(x));
    if any(&["fühler", "fuehler", "sensor", "temp", "druck", "feuchte", "thermostat", "wächter", "messung"]) {
        Some('B')
    } else if any(&["klappe", "ventil", "antrieb", "stell"]) {
        Some('Y')
    } else if any(&["pumpe", "ventilator", "motor", "lüfter", "verdichter"]) {
        Some('M')
    } else {
        c
    }
}

fn trimmed(r: &msformat::raw::Record, key: &str) -> String {
    r.get_str(key).map(|v| v.trim().to_string()).unwrap_or_default()
}

impl Workspace {
    /// Das Prinzip-Symbol der Kette: `prinzip=Blatt:Sym`, `aks=` (Symbol mit dieser AKS auf einem Prinzipblatt), sonst die
    /// Auswahl.
    fn chain_symbol(&mut self, args: &[(String, String)]) -> Result<(i64, i64), String> {
        if let Some(v) = get(args, &["prinzip", "symbol"]) {
            let (a, b) = v.split_once(':').ok_or("prinzip=Blatt:Symbol (z.B. prinzip=40:41).")?;
            return Ok((a.trim().parse().map_err(|_| "Blattnummer fehlt.")?, b.trim().parse().map_err(|_| "Symbolnummer fehlt.")?));
        }
        if let Some(aks) = get(args, &["aks"]).map(str::trim).filter(|a| !a.is_empty()) {
            let s = self.session.as_ref().ok_or("Kein Schema geöffnet.")?;
            if let Some(l) = self.kp.as_ref().and_then(|k| k.plant.princ_labels.iter().find(|l| !l.native && l.aks.eq_ignore_ascii_case(aks))) {
                return Ok((l.page, l.sym));
            }
            let p = s.project().ok_or("Das braucht ein Projekt mit Blättern.")?;
            for r in p.symbols() {
                if trimmed(r, "tx3").eq_ignore_ascii_case(aks) {
                    let sym = msformat::project::rec_index(r);
                    let pg = princlabel::page_of_sym_pub(s, sym);
                    if pg != 0 && s.is_principle_sheet(pg) {
                        return Ok((pg, sym));
                    }
                }
            }
            return Err(format!("Kein Prinzip-Symbol mit der AKS {aks}."));
        }
        let d = self.device_detail().ok_or("Erst ein Symbol im Prinzipschema wählen.")?;
        Ok((d.page, d.sym))
    }

    /// Kette vorbereiten: Prinzip-Symbol, AKS, Texte und Feldgerät bestimmen und das Feldabgang-Werkzeug starten. Liefert
    /// Meldung und Symbol-Id des Schattenbilds.
    pub fn start_chain(&mut self, arg: Option<&str>) -> Result<(String, String), String> {
        let args = parse_args(arg);
        crate::plant::io::ensure_kp(self);
        let (page, sym) = self.chain_symbol(&args)?;
        let s = self.session.as_ref().ok_or("Kein Schema geöffnet.")?;
        if !s.is_principle_sheet(page) {
            return Err("Das Symbol steht nicht auf einem Prinzipblatt.".into());
        }
        if let Some(m) = s.master_sym(sym) {
            let tag = s.tag_of_sym(m, princlabel::page_of_sym_pub(s, m));
            return Err(format!("Das Symbol gehört schon zu {tag}."));
        }
        let p = s.project().ok_or("Das braucht ein Projekt mit Blättern.")?;
        let r = p.sym(sym).ok_or("Symbol nicht gefunden.")?;
        if trimmed(r, "kind").starts_with('M') {
            return Err("Das ist ein Gerät, kein Prinzip-Symbol.".into());
        }
        let plant = self.kp.as_ref().map(|k| k.plant.clone()).unwrap_or_default();
        let label = plant.princ_labels.iter().find(|l| l.page == page && l.sym == sym && !l.native);
        let aks = get(&args, &["aks"])
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .or_else(|| label.map(|l| l.aks.trim().to_string()).filter(|a| !a.is_empty()))
            .unwrap_or_else(|| trimmed(r, "tx3"));
        // Anlage: vom Symbol, sonst von einem Gerät derselben Anlage (gleicher AKS-Anfang), sonst der Name der Anlage im
        // Projekt („Neue Anlage“: L01 = Lüftung Halle), sonst der Titel des Prinzipblatts
        let anl = aks.split('.').next().unwrap_or("").to_string();
        let tx1 = Some(trimmed(r, "tx1"))
            .filter(|t| !t.is_empty())
            .or_else(|| {
                (!anl.is_empty())
                    .then(|| p.symbols().filter(|x| trimmed(x, "tx3").to_uppercase().starts_with(&format!("{}.", anl.to_uppercase()))).map(|x| trimmed(x, "tx1")).find(|t| !t.is_empty()))
                    .flatten()
            })
            .or_else(|| {
                let k = self.kp.as_ref()?;
                k.anlagen.iter().find(|(a, _)| !anl.is_empty() && a.trim().trim_start_matches('=').eq_ignore_ascii_case(&anl)).map(|(_, n)| n.trim().to_string()).filter(|n| !n.is_empty())
            })
            .or_else(|| s.page_list().into_iter().find(|x| x.0 == page).map(|x| x.1.trim().to_string()).filter(|t| !t.is_empty()))
            .unwrap_or_default();
        let tx2 = Some(trimmed(r, "tx2")).filter(|t| !t.is_empty()).or_else(|| princlabel::aggregate_for(&plant, &aks).map(|a| a.name.trim().to_string())).unwrap_or_default();
        // Feldgerät
        let idx = self.book.index();
        let devs = msproject::feldabgang::field_devices(&idx);
        if devs.is_empty() {
            return Err("Keine Feldgeräte in den Bibliotheken.".into());
        }
        let device = match get(&args, &["geraet", "gerät", "device"]).map(str::trim).filter(|d| !d.is_empty()) {
            Some(d) => d.to_string(),
            None => {
                let letter = device_letter(&trimmed(r, "sign"), &trimmed(r, "name"));
                let pick = letter.and_then(|c| devs.iter().find(|d| d.kind.trim().ends_with(&format!("_{c}"))));
                pick.or(devs.first()).map(|d| d.name.trim().to_string()).unwrap_or_default()
            }
        };
        let what = if aks.is_empty() { trimmed(r, "name") } else { aks.clone() };
        let (_, ghost) = self.start_feeder(&device)?;
        let device = self.tool.feeder.clone().unwrap_or(device);
        let plc = !get(&args, &["sps", "plc"]).is_some_and(|v| matches!(v.trim().to_lowercase().as_str(), "nein" | "no" | "0" | "aus" | "false"));
        let channel = get(&args, &["kanal", "channel"]).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        self.tool.chain = Some(ChainSrc { page, sym, aks: aks.clone(), texts: [tx1, tx2, aks], device: device.clone(), plc, channel });
        Ok((format!("KETTE {what}: {device}, auf dem Elektroblatt die Klemmenlinie wählen und klicken (Esc beendet)"), ghost))
    }

    /// Setzt die vorbereitete Kette an `at` auf Blatt `page`: Feldabgang, Texte am Gerät, Prinzip-Symbol als Teilsymbol des
    /// Geräts. Ein Rückgängig-Schritt; danach ist wieder das Auswahlwerkzeug aktiv.
    pub(crate) fn place_chain(&mut self, page: i64, at: P) -> Result<String, String> {
        let src = self.tool.chain.clone().ok_or("Keine Kette vorbereitet.")?;
        if self.session.as_ref().is_some_and(|s| s.is_principle_sheet(page)) {
            return Err("Auf einem Blatt des Stromlaufplans klicken, nicht im Prinzipschema.".into());
        }
        // Lage prüfen, bevor es einen Rückgängig-Schritt gibt
        self.feeder_layout(page, &src.device, at)?;
        if !crate::plant::io::ensure_kp(self) {
            return Err("Das braucht ein geöffnetes Schema.".into());
        }
        // SPS-Symbole (Box) vor dem Rückgängig-Schritt bereitstellen: das lädt die Bibliotheken neu
        if src.plc && self.session.as_ref().is_some_and(|s| !s.native_plc().cards.is_empty()) {
            if let Err(e) = crate::plant::plcdraw::ensure_symbols(self) {
                self.set_message(e);
            }
        }
        let before = self.kp.as_ref().map(|k| k.plant.clone());
        self.checkpoint();
        self.mark_side();
        let res = self.chain_steps(page, at, &src);
        match res {
            Ok(msg) => {
                self.tool.chain = None;
                self.tool.feeder = None;
                self.tool.feeder_paths = None;
                self.tool.tool = crate::draw::tools::Tool::Select;
                if let Err(e) = crate::plant::io::save_kp(self) {
                    self.set_message(e);
                }
                crate::plant::io::invalidate(self);
                self.touch_all();
                Ok(msg)
            }
            Err(e) => {
                if let (Some(k), Some(b)) = (self.kp.as_mut(), before) {
                    k.plant = b;
                }
                self.rollback();
                Err(e)
            }
        }
    }

    fn chain_steps(&mut self, page: i64, at: P, src: &ChainSrc) -> Result<String, String> {
        // Adern des Abgangs mit ihren Anschlussnamen (dieselbe Lage wie `place_feeder`)
        let lay = self.feeder_layout(page, &src.device, at)?;
        let cores: Vec<(f64, String)> =
            lay.plan.xs.iter().map(|px| (*px, lay.paths.pins.iter().find(|q| ((lay.plan.device[0] + q.1[0]) - px).abs() < 0.01).map(|q| q.0.trim().to_string()).unwrap_or_default())).collect();
        let k = lay.plan.k;
        let (_, placed) = self.place_feeder(page, &src.device, at, false)?;
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        let dev = {
            let d = s.doc(page).ok_or("Blatt nicht geladen.")?;
            let p = s.project().ok_or("Kein Projekt.")?;
            placed
                .range
                .clone()
                .filter_map(|i| d.objects.get(i).filter(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")))
                .find(|y| p.sym(*y).is_some_and(|r| trimmed(r, "kind").starts_with("MGer")))
                .ok_or("Das Feldgerät fehlt im Abgang.")?
        };
        // Texte am Gerät: Anlage, Funktion, AKS; fehlende Felder unter die vorhandenen Texte
        for (i, t) in src.texts.iter().enumerate() {
            s.set_sym_text(dev, &format!("tx{}", i + 1), t);
        }
        let fields = device_text_fields(s, page, dev, src);
        s.add_sub_fields(dev, &fields);
        // Prinzip-Symbol als Teilsymbol des Geräts
        let kp = self.kp.as_mut().ok_or("Kein Anlagenmodell.")?;
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        crate::plant::context::link_native(s, &mut kp.plant, src.page, src.sym, dev)?;
        let what = if src.aks.is_empty() { String::new() } else { format!("{} ", src.aks) };
        let supply = self.chain_supply(page, k, &cores);
        let plc = if src.plc { self.chain_box(page, k, &cores, dev, src)? } else { String::new() };
        Ok(format!(
            "Kette {what}gesetzt: Gerät {}, Kabel {}, Klemmen {} {}; mit dem Prinzip-Symbol (Blatt {}) verknüpft{supply}{plc}",
            placed.device_tag,
            placed.cable_tag,
            placed.strip_tag,
            placed.terminals.join(" "),
            src.page
        ))
    }

    /// Speiseadern (UB+, GND, L, N, PE) von über den Klemmen hoch an die Schiene ihres Potentials, mit Verbindungspunkt.
    /// Schienen sind waagrechte Leitungen über den Klemmen, die die Ader kreuzen; ihr Potential steht am Verweis an ihrem
    /// Ende (Referenz: `55F5/4/+` oben, `55F5/-` unten). Von mehreren passenden die nächste. Liefert den Teil der Meldung.
    fn chain_supply(&mut self, page: i64, k: f64, cores: &[(f64, String)]) -> String {
        use msproject::feldabgang::STUB;
        let Some(s) = self.session.as_mut() else { return String::new() };
        let Some(d) = s.doc(page) else { return String::new() };
        let Some(p) = s.project() else { return String::new() };
        let g = msformat::session::nets::page_graph(d);
        // Schienen: (y, x von, x bis, Potential)
        let mut rails: Vec<(f64, f64, f64, Option<Supply>)> = Vec::new();
        for (i, o) in d.objects.iter().enumerate() {
            if !msformat::session::nets::is_wire(o) {
                continue;
            }
            let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4 && (v[1] - v[3]).abs() < 0.01 && v[1] > k + STUB + 0.5) else { continue };
            let pot = g
                .net_of_obj
                .get(&i)
                .and_then(|n| g.nets.get(*n))
                .and_then(|net| net.pins.iter().filter(|pin| p.sym(pin.sym).is_some_and(|r| trimmed(r, "kind").starts_with("lAbb"))).find_map(|pin| supply_of(&pin.name)));
            rails.push((v[1], v[0].min(v[2]), v[0].max(v[2]), pot));
        }
        let mut new = Vec::new();
        let mut missing = Vec::new();
        let style = msformat::session::default_line_style();
        let names: Vec<String> = cores.iter().map(|c| c.1.clone()).collect();
        for (i, want) in rail_cores(&names) {
            let (x, name) = (&cores[i].0, &cores[i].1);
            let crossing = rails.iter().filter(|r| r.1 <= *x && r.2 >= *x);
            match crossing.clone().filter(|r| r.3 == Some(want)).map(|r| r.0).min_by(f64::total_cmp) {
                Some(y) => new.extend(s.add_line(page, [*x, k + STUB], [*x, y], &style)),
                None if crossing.count() > 0 => missing.push(name.clone()),
                None => {}
            }
        }
        if !new.is_empty() {
            s.auto_junctions(page, &new);
        }
        let mut msg = String::new();
        if !new.is_empty() {
            msg.push_str(&format!("; {} Speiseader{} an die Schienen", new.len(), if new.len() == 1 { "" } else { "n" }));
        }
        if !missing.is_empty() {
            msg.push_str(&format!("; keine Schiene für {} gefunden (Potential am Verweis fehlt)", missing.join(", ")));
        }
        msg
    }

    /// SPS-Box über dem Abgang setzen, mit einer freien Kanalzeile verknüpfen und die Signalader hochziehen. Ohne
    /// SPS-Karten im Schema nichts; ohne freien Kanal oder Platz eine Meldung statt der Box (die Kette bleibt).
    /// Liefert den Teil der Meldung.
    fn chain_box(&mut self, page: i64, k: f64, cores: &[(f64, String)], dev: i64, src: &ChainSrc) -> Result<String, String> {
        use msproject::feldabgang::STUB;
        use msproject::plcsymbols as ps;
        let s = self.session.as_ref().ok_or("Kein Schema geöffnet.")?;
        let nat = s.native_plc();
        if nat.cards.is_empty() {
            return Ok(String::new());
        }
        let p = s.project().ok_or("Kein Projekt.")?;
        let kind = p.sym(dev).map(|r| trimmed(r, "kind")).unwrap_or_default();
        let letter = kind.strip_prefix("MGer_").and_then(|r| r.chars().next()).unwrap_or('B');
        let ckind = channel_kind(letter);
        let Some(ch) = pick_channel(&nat, ckind, &src.aks, page, &src.texts[0], src.channel.as_deref())? else {
            return Ok(format!("; keine freie SPS-Kanalzeile {ckind}, Box nicht gesetzt"));
        };
        let pins = p.sym(ch.row).map(|r| r.get_all("ans").count()).unwrap_or(1).max(1);
        let id = if pins >= 2 { ps::BOX_DOWN_TWO } else { ps::BOX_DOWN };
        let info = self.book.find(id).ok_or("SPS-Box fehlt in den Bibliotheken.")?;
        let file = self.book.symbol(&info.path).ok_or("SPS-Box nicht lesbar.")?;
        let bpins = file.pins();
        let p0 = bpins.iter().find(|q| q.0.trim() == "0").or(bpins.first()).map(|q| q.1).unwrap_or([0.0, 0.0]);
        let names: Vec<String> = cores.iter().map(|c| c.1.clone()).collect();
        let xs: Vec<f64> = cores.iter().map(|c| c.0).collect();
        let up = signal_cores(&names, &xs, bpins.len());
        let Some(&sx) = up.first() else { return Ok("; das Gerät hat keine Signalader für die SPS (Motor über Schütz), Box nicht gesetzt".into()) };
        // Höhe: über der obersten Speiseschiene, die die Signalader kreuzt, sonst über der Klemmenlinie
        let s = self.session.as_ref().ok_or("Kein Schema geöffnet.")?;
        let d = s.doc(page).ok_or("Blatt nicht geladen.")?;
        let paper = d.header().paper;
        let rail = d
            .objects
            .iter()
            .filter(|o| o.raw_kind() == "Line")
            .filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4))
            .filter(|v| (v[1] - v[3]).abs() < 0.01 && v[1] > k + STUB + 0.5 && v[0].min(v[2]) <= sx && v[0].max(v[2]) >= sx)
            .map(|v| v[1])
            .fold(f64::NEG_INFINITY, f64::max);
        let by = if rail.is_finite() { rail } else { k } + BOX_ABOVE;
        let at = [sx - p0[0], by - p0[1]];
        let fr = file.frame();
        let rect = [at[0] + fr[0], at[1] + fr[1], fr[2], fr[3]];
        if rect[1] + rect[3] > paper[1] + paper[3] - 10.0 {
            return Ok("; kein Platz für die SPS-Box über dem Abgang (Blatt zu niedrig)".into());
        }
        let hit = |r: &[f64]| r.len() >= 4 && r[0] < rect[0] + rect[2] && rect[0] < r[0] + r[2] && r[1] < rect[1] + rect[3] && rect[1] < r[1] + r[3];
        if d.objects.iter().any(|o| o.raw_kind() == "Symb" && o.raw_nums("rect").is_some_and(|r| hit(&r))) {
            return Ok("; über dem Abgang ist kein Platz für die SPS-Box".into());
        }
        // Kanalzeile: Anlage und Beschreibung vom Gerät, wenn sie keine hat (die Box übernimmt sie beim Verknüpfen)
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        if ch.plant.is_empty() && !src.texts[0].is_empty() {
            s.plc_set_text(ch.row, "tx2", &src.texts[0]);
        }
        if ch.text.is_empty() && !src.texts[1].is_empty() {
            s.plc_set_text(ch.row, "tx3", &src.texts[1]);
        }
        let r = s.place_symbol(page, &file, at, None).ok_or("SPS-Box konnte nicht gesetzt werden.")?;
        let bx = {
            let d = s.doc(page).ok_or("Blatt nicht geladen.")?;
            r.clone().find_map(|i| (d.objects[i].raw_kind() == "Symb").then(|| d.objects[i].raw_int("sym")).flatten()).ok_or("SPS-Box ohne Symbolnummer.")?
        };
        s.plc_link(bx, ch.row)?;
        // Signalader(n) von über den Klemmen bis an die Box-Klemmen
        let style = msformat::session::default_line_style();
        // (Klemme 1 nicht genau über ihrer Ader: hoch bis 20 pt unter die Box, waagrecht hinüber, hoch an die Klemme)
        for (n, x) in up.iter().enumerate() {
            let pin = bpins.iter().find(|q| q.0.trim() == n.to_string()).or(bpins.get(n)).map(|q| [at[0] + q.1[0], at[1] + q.1[1]]).unwrap_or([*x, by]);
            if (pin[0] - x).abs() < 0.01 {
                s.add_line(page, [*x, k + STUB], [*x, pin[1]], &style);
            } else {
                let knee = pin[1] - 20.0;
                s.add_line(page, [*x, k + STUB], [*x, knee], &style);
                s.add_line(page, [*x, knee], [pin[0], knee], &style);
                s.add_line(page, [pin[0], knee], pin, &style);
            }
        }
        let card = nat.cards.iter().find(|c| c.channels.iter().any(|x| x.row == ch.row)).map(|c| c.tag.clone()).unwrap_or_default();
        Ok(format!("; SPS-Box {card} {} verknüpft", ch.address))
    }
}

/// Neue Textfelder des Geräts für Anlage, Funktion und AKS, die es nicht hat (nur mit Text): untereinander unter dem
/// untersten vorhandenen Text, bündig mit dem Kennzeichen, Schrift wie das vorhandene Textfeld.
fn device_text_fields(s: &msformat::session::Session, page: i64, dev: i64, src: &ChainSrc) -> Vec<(&'static str, [f64; 2], f64)> {
    let Some(d) = s.doc(page) else { return vec![] };
    let own: Vec<&msformat::doc::Obj> = d.objects.iter().filter(|o| o.raw_int("sym") == Some(dev) && o.raw_kind().starts_with('s') && o.raw_kind() != "sAns").collect();
    let missing: Vec<&'static str> = ["sTx1", "sTx2", "sTx3"].into_iter().enumerate().filter(|(i, k)| !src.texts[*i].is_empty() && !own.iter().any(|o| o.raw_kind() == *k)).map(|(_, k)| k).collect();
    if missing.is_empty() {
        return vec![];
    }
    let rects: Vec<(String, Vec<f64>)> = own.iter().filter_map(|o| o.raw_nums("rect").filter(|r| r.len() >= 4).map(|r| (o.raw_kind(), r))).collect();
    let size = own.iter().find(|o| o.raw_kind().starts_with("sTx")).map(|o| o.style.tsize()).filter(|v| *v > 0.0).unwrap_or(9.0);
    let x = rects.iter().find(|r| r.0 == "sKen").or(rects.first()).map(|r| r.1[0]);
    let low = rects.iter().map(|r| r.1[1]).fold(f64::INFINITY, f64::min);
    let (x, low) = match (x, low.is_finite()) {
        (Some(x), true) => (x, low),
        _ => {
            let Some((origin, rect)) = princlabel_geometry(s, page, dev) else { return vec![] };
            (rect[0] + rect[2] + 4.0, origin[1])
        }
    };
    let step = size.max(9.0) + 3.0;
    missing.into_iter().enumerate().map(|(i, k)| (k, [x, low - step * (i as f64 + 1.0)], size)).collect()
}

fn princlabel_geometry(s: &msformat::session::Session, page: i64, sym: i64) -> Option<([f64; 2], [f64; 4])> {
    let doc = s.doc(page)?;
    let o = doc.objects.iter().find(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(sym))?;
    let p = o.raw_nums("pt").filter(|v| v.len() >= 2)?;
    let r = o.raw_nums("rect").filter(|v| v.len() >= 4)?;
    Some(([p[0], p[1]], [r[0], r[1], r[2], r[3]]))
}

/// `pr.chain`: Kette vorbereiten (Werkzeug mit Schattenbild) oder mit `blatt=;x=;y=` gleich setzen.
pub fn command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let (msg, ghost) = match w.start_chain(arg) {
        Ok(v) => v,
        Err(e) => return out(w, false, e, vec![]),
    };
    let num = |k: &str| get(&args, &[k]).and_then(|v| v.trim().replace(',', ".").parse::<f64>().ok());
    let page = get(&args, &["blatt", "seite"]).and_then(|v| v.trim().parse::<i64>().ok());
    if let (Some(page), Some(x), Some(y)) = (page, num("x"), num("y")) {
        return match w.place_chain(page, [x, y]) {
            Ok(m) => out(w, true, m, vec![page]),
            Err(e) => {
                w.tool.chain = None;
                w.tool.feeder = None;
                w.tool.tool = crate::draw::tools::Tool::Select;
                out(w, false, e, vec![])
            }
        };
    }
    let mut r = out(w, true, msg, vec![]);
    r.ghost = Some(ghost);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_from_sign_and_name() {
        assert_eq!(device_letter("KTB002", ""), Some('B'));
        assert_eq!(device_letter("S3Y016", "Luftklappe oben"), Some('Y'));
        assert_eq!(device_letter("S3M016", "Ventilator rechts"), Some('M'));
        assert_eq!(device_letter("FHP006", "Umwälzpumpe"), Some('M'));
        assert_eq!(device_letter("", "Temp oben"), Some('B'));
        assert_eq!(device_letter("", "Rechenwerk"), None);
    }

    #[test]
    fn signal_core_goes_to_the_box() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // 3-Leiter-Fühler wie im Referenzprojekt: nur AOU1 an die Box, UB+ und GND an die Schienen
        assert_eq!(signal_cores(&n(&["UB+", "GND", "AOU1"]), &[230.0, 250.0, 270.0], 2), vec![270.0]);
        assert_eq!(rail_cores(&n(&["UB+", "GND", "AOU1"])), vec![(0, Supply::Plus), (1, Supply::Minus)]);
        // 2-Leiter-Fühler an einer Box mit zwei Klemmen: beide Adern, keine an die Schiene
        assert_eq!(signal_cores(&n(&["1", "2"]), &[100.0, 120.0], 2), vec![100.0, 120.0]);
        assert_eq!(signal_cores(&n(&["1", "2"]), &[100.0, 120.0], 1), vec![120.0]);
        // Bibliotheks-Fühler: B und M 40 pt auseinander, M dennoch an Klemme 1; Signal immer an Klemme 0
        assert_eq!(signal_cores(&n(&["B", "M"]), &[100.0, 140.0], 2), vec![100.0, 140.0]);
        assert_eq!(signal_cores(&n(&["M", "B"]), &[100.0, 120.0], 2), vec![120.0, 100.0]);
        // passiver Fühler B/M: M ist der Bezug des Signals
        assert_eq!(signal_cores(&n(&["B", "M"]), &[100.0, 120.0], 2), vec![100.0, 120.0]);
        assert_eq!(signal_cores(&n(&["B", "M"]), &[100.0, 120.0], 1), vec![100.0]);
        assert!(rail_cores(&n(&["B", "M"])).is_empty());
        // Stellantrieb 24 V (Belimo G, G0, Y): Signal Y, G und G0 an die Schienen
        assert_eq!(signal_cores(&n(&["G", "G0", "Y"]), &[0.0, 20.0, 40.0], 1), vec![40.0]);
        assert_eq!(rail_cores(&n(&["G", "G0", "Y"])), vec![(0, Supply::Plus), (1, Supply::Minus)]);
        // Stellantrieb 0–10 V der Firmenbibliothek (G0, G, Y)
        assert_eq!(signal_cores(&n(&["G0", "G", "Y"]), &[0.0, 20.0, 40.0], 1), vec![40.0]);
        assert_eq!(rail_cores(&n(&["G0", "G", "Y"])), vec![(0, Supply::Minus), (1, Supply::Plus)]);
        // Motor: keine Signalader, PE an die Schiene
        assert!(signal_cores(&n(&["U1", "V1", "W1", "PE"]), &[0.0, 20.0, 40.0, 60.0], 1).is_empty());
        assert_eq!(rail_cores(&n(&["U1", "V1", "W1", "PE"])), vec![(3, Supply::PE)]);
        assert!(is_supply("UB+") && is_supply("gnd") && is_supply("PE") && !is_supply("AOU1") && !is_supply("Y"));
        // Potential der Schienen am Verweis
        assert_eq!(supply_of("55F5/4/+"), Some(Supply::Plus));
        assert_eq!(supply_of("55F5/-"), Some(Supply::Minus));
        assert_eq!(supply_of("-X0:L1"), Some(Supply::L));
        assert_eq!(supply_of("1/0"), None);
        assert_eq!((channel_kind('B'), channel_kind('Y'), channel_kind('M')), ("AI", "AO", "DO"));
    }
}
