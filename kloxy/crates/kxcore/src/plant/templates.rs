//! Blattvorlagen der Firma: `<Firmenordner>/Vorlagen/<Ordner>/<Name>.ewd`, in Ordnern geordnet (z.B. „SPS“, „Leistung“,
//! „Feldgeräte“). Ein Blatt wird mit `tpl.save` zur Vorlage; „Neues Blatt“ setzt eine Vorlage mit ihren Geräten ein
//! (`Workspace::page_insert` mit der `.ewd`-Datei, die Geräte werden wie beim Einfügen neu registriert).

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Ordner der Firmenvorlagen.
pub fn templates_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Vorlagen")
}

/// Ein Ordner oder eine Vorlage im Baum.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TemplateNode {
    pub name: String,
    /// Pfad relativ zum Vorlagenordner, mit `/`
    pub rel: String,
    pub path: String,
    pub folder: bool,
    pub children: Vec<TemplateNode>,
}

/// Alle Vorlagen als Baum (Ordner zuerst, nach Namen). Ein fehlender Ordner ergibt einen leeren Baum.
pub fn tree() -> Vec<TemplateNode> {
    tree_of(&templates_dir())
}

pub fn tree_of(root: &Path) -> Vec<TemplateNode> {
    fn walk(root: &Path, dir: &Path) -> Vec<TemplateNode> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut v: Vec<TemplateNode> = rd
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let rel = p.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
                if p.is_dir() {
                    let children = walk(root, &p);
                    Some(TemplateNode { name: e.file_name().to_string_lossy().into(), rel, path: p.display().to_string(), folder: true, children })
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ewd")) {
                    Some(TemplateNode { name: p.file_stem()?.to_string_lossy().into(), rel, path: p.display().to_string(), folder: false, children: Vec::new() })
                } else {
                    None
                }
            })
            .collect();
        v.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        v
    }
    walk(root, root)
}

/// Name für Datei oder Ordner: keine Pfadzeichen, nicht leer.
fn clean(part: &str) -> Result<String, String> {
    let p = part.trim();
    if p.is_empty() || p == "." || p == ".." || p.contains(['\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(format!("„{part}“ ist als Name nicht möglich."));
    }
    Ok(p.to_string())
}

/// `tpl.save`: Blatt als Vorlage in den Firmenordner sichern: `blatt=12;ordner=SPS/Saia;name=Karte W340` (`ersetzen=ja`
/// überschreibt eine bestehende Vorlage). Ändert das Schema nicht.
pub fn save(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let r = (|| {
        let num = match get(&args, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()) {
            Some(n) => n,
            None => w.view.page(),
        };
        let name = clean(get(&args, &["name"]).ok_or("Name angeben.")?)?;
        let mut dir = templates_dir();
        for part in get(&args, &["ordner", "folder"]).unwrap_or("").split(['/', '\\']).filter(|p| !p.trim().is_empty()) {
            dir.push(clean(part)?);
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("Ordner {} konnte nicht angelegt werden: {e}", dir.display()))?;
        let file = dir.join(format!("{name}.ewd"));
        if file.exists() && !get(&args, &["ersetzen"]).is_some_and(yes) {
            return Err(format!("Die Vorlage „{name}“ gibt es schon. Mit ersetzen=ja überschreiben."));
        }
        if file.exists() {
            std::fs::remove_file(&file).map_err(|e| e.to_string())?;
        }
        let p = w.doc.save_template(num, &file)?;
        Ok((num, p))
    })();
    match r {
        Ok((num, p)) => out(w, true, format!("Blatt {num} als Vorlage gespeichert: {}", p.display()), vec![]),
        Err(e) => out(w, false, e, vec![]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_lists_folders_first_and_only_templates() {
        let d = std::env::temp_dir().join(format!("kxcore-tpl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("SPS/Saia")).unwrap();
        std::fs::write(d.join("SPS/Saia/Karte W340.ewd"), b"x").unwrap();
        std::fs::write(d.join("Leer.ewd"), b"x").unwrap();
        std::fs::write(d.join("notiz.txt"), b"x").unwrap();
        let t = tree_of(&d);
        assert_eq!(t.len(), 2);
        assert!(t[0].folder && t[0].name == "SPS");
        assert_eq!(t[0].children[0].children[0].rel, "SPS/Saia/Karte W340.ewd");
        assert_eq!(t[1].name, "Leer");
        assert!(clean("..").is_err() && clean("a/b").is_ok() && clean("x:y").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// Firmenvorlagen Einspeisung, SPS-Station und Feldabgang bauen (von Hand gestartet, schreibt in den Firmenordner):
/// `VORLAGEN_FIRMA=<Firmenordner> VORLAGEN_FORMULAR=<.ewp> VORLAGEN_PROJEKT=<Ordner für die Sichtprüfung>
///  [VORLAGEN_NUR=901,902] cargo test -p kxcore --lib firm_templates -- --ignored --nocapture`
/// Alle drei bestehen nur aus eigenen Symbolen (Firma Elektro, Firma SPS), gewählt über die Rollen des Firmenstandards.
#[cfg(test)]
mod firm_templates {
    use crate::workspace::Workspace;
    use kxewf::session::default_line_style;
    use std::path::{Path, PathBuf};

    type P = [f64; 2];
    type Pins = Vec<(String, P, usize)>;

    struct Sheet<'a> {
        w: &'a mut Workspace,
        page: i64,
    }

    fn at(pins: &Pins, name: &str) -> P {
        pins.iter().find(|p| p.0 == name).map(|p| p.1).unwrap_or_else(|| panic!("Anschluss {name} fehlt in {pins:?}"))
    }

    impl Sheet<'_> {
        /// Bibliothekssymbol setzen, nach Id oder Rolle (`klemme.erste`); gibt die Anschlüsse im Blatt zurück (Text,
        /// Punkt, Objekt).
        fn sym(&mut self, id: &str, p: P, tag: Option<&str>) -> Pins {
            let info = if kxsdk::symbols::roles::def(id).is_some() { self.w.doc.book.role(id) } else { self.w.doc.book.find(id) };
            let path = info.unwrap_or_else(|| panic!("Symbol {id} fehlt")).path;
            let f = self.w.doc.book.symbol(&path).unwrap();
            let s = self.w.doc.session.as_mut().unwrap();
            let r = s.place_symbol(self.page, &f, p, tag).unwrap_or_else(|| panic!("{id} nicht gesetzt"));
            let d = s.doc(self.page).unwrap();
            r.iter()
                .filter_map(|i| d.slot_of(i.as_u32()))
                .filter(|i| d.objects[*i].raw_kind() == "sAns")
                .map(|i| (d.objects[i].text().unwrap_or_default().trim().to_string(), d.objects[i].raw_nums("pt").map(|v| [v[0], v[1]]).unwrap(), i))
                .collect()
        }
        /// Klemme mit Nummer (Leiste `tag`, die erste mit Kennzeichen)
        fn terminal(&mut self, id: &str, p: P, tag: &str, number: &str) -> P {
            let pins = self.sym(id, p, Some(tag));
            let (_, pt, i) = pins[0].clone();
            self.w.doc.session.as_mut().unwrap().set_object_text_slots(self.page, i, number);
            pt
        }
        /// Leitung über die Punkte (rechtwinklig angeben)
        fn wire(&mut self, pts: &[P]) {
            let st = default_line_style();
            for w in pts.windows(2) {
                self.w.doc.session.as_mut().unwrap().add_wire(self.page, w[0], w[1], &st);
            }
        }
        /// SPS-Box (ohne Kanal) mit Beschreibung; beim Verknüpfen nimmt eine leere Kanalzeile sie an.
        fn box_with(&mut self, id: &str, p: P, what: &str) -> Pins {
            let pins = self.sym(id, p, None);
            let s = self.w.doc.session.as_mut().unwrap();
            let d = s.doc(self.page).unwrap();
            let pin = pins[0].2;
            let (a, z) = d.group_of(pin).unwrap();
            let f = (a..=z).find(|i| d.objects[*i].raw_kind() == "sTx3").expect("Feld Beschreibung");
            s.set_object_text_slots(self.page, f, what);
            pins
        }
        fn text(&mut self, p: P, t: &str, size: f64) {
            self.w.doc.session.as_mut().unwrap().add_text(self.page, p, t, size);
        }
        /// Schiene: Leitung, rechts (und links) eine Unterbrechungsstelle mit dem Potential
        fn rail(&mut self, name: &str, y: f64, x0: f64, x1: f64, left: bool) {
            let (sp, sn) = self.w.doc.break_symbols().expect("Unterbrechungsstellen in der Bibliothek");
            let page = self.page;
            let s = self.w.doc.session.as_mut().unwrap();
            s.add_line(page, [x0, y], [x1, y], &default_line_style());
            let mut ends = vec![(sn, x1, true)];
            if left {
                ends.push((sp, x0, false));
            }
            for (sym, x, next) in ends {
                let tag = s.break_tag_for(page, name, next);
                if let Some(range) = s.place_symbol(page, &sym, [x, y], tag.as_deref()) {
                    let pin = s.doc(page).and_then(|d| range.iter().copied().find(|i| d.obj(*i).is_some_and(|o| o.raw_kind() == "sAns" || o.raw_kind() == "Text")));
                    if let Some(i) = pin {
                        s.set_object_text(page, i, name);
                    }
                }
            }
        }
        fn finish(&mut self) {
            let s = self.w.doc.session.as_mut().unwrap();
            let _ = s.reassign_breaks();
            let _ = s.refresh_cross_refs();
            let _ = s.refresh_contact_mirror();
            self.w.doc.touch_all();
        }
    }

    /// Einspeisung: Zuleitung -X0, Hauptschalter -Q1, Schienen L1 L2 L3 N PE nach rechts, Steuerspannung 24 V DC
    /// (-F1, Netzgerät -T1) auf die Schienen L+ / M.
    fn einspeisung(b: &mut Sheet) {
        b.text([220.0, 1104.0], "Netz 3x400/230 V, 50 Hz", 10.0);
        // eigene Symbole (Firma Elektro): Klemmen, Trennschalter, LS 1LN
        let x = [
            b.terminal("klemme.erste", [100.0, 1110.0], "-X0", "L1"),
            b.terminal("klemme.folgende", [120.0, 1110.0], "-X0", "L2"),
            b.terminal("klemme.folgende", [140.0, 1110.0], "-X0", "L3"),
            b.terminal("klemme.n", [160.0, 1110.0], "-X0", "N"),
            b.terminal("klemme.pe", [180.0, 1110.0], "-X0", "PE"),
        ];
        let q = b.sym("FEQ002", [120.0, 1080.0], Some("-Q1"));
        for (k, (i, o)) in [("1", "2"), ("3", "4"), ("5", "6")].iter().enumerate() {
            b.wire(&[x[k], at(&q, i)]);
            let rail_y = 1000.0 - 20.0 * k as f64;
            b.wire(&[at(&q, o), [at(&q, o)[0], rail_y]]);
        }
        b.wire(&[x[3], [160.0, 940.0]]);
        b.wire(&[x[4], [180.0, 920.0]]);
        for (k, (n, x0)) in [("L1", 100.0), ("L2", 120.0), ("L3", 140.0), ("N", 160.0), ("PE", 180.0)].iter().enumerate() {
            b.rail(n, 1000.0 - 20.0 * k as f64, *x0, 1560.0, false);
        }
        // Steuerspannung 24 V DC: LS 1LN -F1 (unter den Schienen), Netzgerät 230 V AC / 24 V DC -T1
        let f = b.sym("FEF003", [360.0, 880.0], Some("-F1"));
        b.wire(&[[360.0, 1000.0], at(&f, "1")]);
        b.wire(&[[380.0, 940.0], at(&f, "3")]);
        let t = b.sym(kxsdk::library::plc::SUPPLY, [340.0, 820.0], Some("-T1"));
        b.wire(&[at(&f, "2"), at(&t, "L")]);
        b.wire(&[at(&f, "4"), at(&t, "N")]);
        let pe = at(&t, "PE");
        b.wire(&[pe, [pe[0], 920.0]]);
        // Ausgänge: + (rechts) auf L+, − auf M darunter, ohne Kreuzung
        let (plus, minus) = (at(&t, "+"), at(&t, "-"));
        b.wire(&[plus, [plus[0], 700.0]]);
        b.wire(&[minus, [minus[0], 680.0]]);
        b.rail("L+", 700.0, plus[0], 1560.0, false);
        b.rail("M", 680.0, minus[0], 1560.0, false);
        let plus = [plus[0], 700.0];
        b.text([500.0, plus[1] + 6.0], "24 V DC", 10.0);
        b.finish();
    }

    /// SPS-Station: Schienen L+ / M und die CPU (Gerät mit Steckplätzen, `MMod_K`), Speisung „+“ an L+, „−“ an M. Die Karten bekommen je ein eigenes Kartenblatt (`plc.sheet`), ihr Verweis steht im Steckplatz.
    fn sps_station(b: &mut Sheet, lib: &Path) {
        b.rail("L+", 1054.0, 100.0, 1560.0, true);
        b.rail("M", 1034.0, 100.0, 1560.0, true);
        let typ = "PCD2.M4560";
        let id = kxsdk::library::plc::native_id(lib, typ).unwrap_or_else(|| panic!("Symbol für {typ}"));
        let cpu = b.sym(&id, [300.0, 990.0], Some("-A1"));
        let m = crate::plant::plc::module_detail(typ).unwrap();
        let label = |name: &str| m.terminal(name).map(|t| t.label.trim().to_string()).unwrap_or_default();
        // je Gruppe eine Klemme (die anderen sind am Gerät gebrückt): „+“ und das „−“ gleich darüber, wie im Anwenderschema
        let plus = cpu.iter().filter(|p| label(&p.0) == "+").max_by(|a, b| a.1[1].total_cmp(&b.1[1])).map(|p| p.1);
        let minus = plus.and_then(|pp| cpu.iter().filter(|p| label(&p.0) == "-" && p.1[1] > pp[1]).min_by(|a, b| a.1[1].total_cmp(&b.1[1])).map(|p| p.1));
        match (plus, minus) {
            (Some(pp), Some(mm)) => {
                // links am Kennzeichen vorbei hinauf, „+“ weiter aussen (kreuzt die Leitung von „−“ nicht)
                b.wire(&[pp, [pp[0] - 110.0, pp[1]], [pp[0] - 110.0, 1054.0]]);
                b.wire(&[mm, [mm[0] - 80.0, mm[1]], [mm[0] - 80.0, 1034.0]]);
            }
            _ => println!("{typ}: keine Speiseklemmen im Katalog"),
        }
        b.finish();
    }

    /// Feldabgang Motor 3~: Motorschutzschalter -Q1, Schütz -K1, Klemmen -X1, Motor -M1; Steuerung 24 V DC mit
    /// SPS-Kanal-Boxen: Freigabe (Relais-Ausgang auf die Schützspule), Betrieb (Hilfskontakt -K1), Störung (-Q1).
    fn feldabgang(b: &mut Sheet) {
        for (k, n) in ["L1", "L2", "L3", "N", "PE"].iter().enumerate() {
            b.rail(n, 1054.0 - 20.0 * k as f64, 120.0, 1560.0, true);
        }
        b.rail("L+", 934.0, 640.0, 1560.0, true);
        b.rail("M", 914.0, 640.0, 1560.0, true);
        // Spule zuerst: Hauptkontakt und Schliesser belegen ihre Plätze im Kontaktspiegel nur, wenn es sie schon gibt
        let coil = b.sym("schuetz", [840.0, 780.0], Some("-K1"));
        // Leistung
        let q = b.sym("motorschutz", [200.0, 890.0], Some("-Q1"));
        for (k, i) in ["1", "3", "5"].iter().enumerate() {
            let p = at(&q, i);
            b.wire(&[[p[0], 1054.0 - 20.0 * k as f64], p]);
        }
        // Hauptkontakt 3-polig (wie in den Leistungsblättern der Firma)
        let km = b.sym("hauptkontakt", [200.0, 790.0], Some("-K1"));
        for (o, i) in [("2", "1"), ("4", "3"), ("6", "5")] {
            b.wire(&[at(&q, o), at(&km, i)]);
        }
        let xs = [
            b.terminal("klemme.erste", [180.0, 700.0], "-X1", "1"),
            b.terminal("klemme.folgende", [200.0, 700.0], "-X1", "2"),
            b.terminal("klemme.folgende", [220.0, 700.0], "-X1", "3"),
            b.terminal("klemme.pe", [240.0, 700.0], "-X1", "PE"),
        ];
        for (k, o) in ["2", "4", "6"].iter().enumerate() {
            b.wire(&[at(&km, o), xs[k]]);
        }
        b.wire(&[[240.0, 974.0], xs[3]]);
        let m = b.sym("motor.3ph", [200.0, 620.0], Some("-M1"));
        for (k, n) in ["U1", "V1", "W1", "PE"].iter().enumerate() {
            b.wire(&[xs[k], at(&m, n)]);
        }
        // Steuerung: Freigabe über einen Relais-Ausgang der SPS (Box oben, 2 Klemmen) auf die Schützspule
        let r = b.box_with(kxsdk::library::plc::BOX_UP_TWO, [720.0, 880.0], "Freigabe");
        b.wire(&[[at(&r, "0")[0], 934.0], at(&r, "0")]);
        let (no, a1) = (at(&r, "1"), at(&coil, "A1"));
        b.wire(&[no, [no[0], 904.0], [a1[0], 904.0], a1]);
        let a2 = at(&coil, "A2");
        b.wire(&[a2, [a2[0] + 50.0, a2[1]], [a2[0] + 50.0, 914.0]]);
        // Rückmeldungen: Betrieb (Schliesser -K1), Störung (Schliesser -Q1) auf je einen Eingang (Box oben)
        for (x, id, tag, what) in [(1020.0, "schliesser", "-K1", "Betrieb"), (1220.0, "hilfskontakt.ueberstrom", "-Q1", "Störung")] {
            let c = b.sym(id, [x, 880.0], Some(tag));
            b.wire(&[[x, 934.0], c[0].1]);
            let di = b.box_with(kxsdk::library::plc::BOX_UP, [x, 800.0], what);
            b.wire(&[c[1].1, at(&di, "0")]);
        }
        b.finish();
    }

    #[test]
    #[ignore]
    fn build() {
        let firm = PathBuf::from(std::env::var("VORLAGEN_FIRMA").expect("VORLAGEN_FIRMA"));
        let form = std::env::var("VORLAGEN_FORMULAR").expect("VORLAGEN_FORMULAR");
        let out = PathBuf::from(std::env::var("VORLAGEN_PROJEKT").expect("VORLAGEN_PROJEKT"));
        crate::docs::projdata::set_company_dir(Some(firm.clone()));
        // die eigene Elektro-Bibliothek muss vor dem Öffnen da sein (Bibliotheksliste)
        kxsdk::library::electrical::create_electro_library(&firm).unwrap();
        let nur: Option<Vec<i64>> = std::env::var("VORLAGEN_NUR").ok().map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect());
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        let _ = std::fs::remove_dir_all(&out);
        fn copy(src: &Path, dst: &Path) {
            std::fs::create_dir_all(dst).unwrap();
            for e in std::fs::read_dir(src).unwrap().flatten() {
                let to = dst.join(e.file_name());
                if e.path().is_dir() {
                    copy(&e.path(), &to);
                } else {
                    std::fs::copy(e.path(), to).unwrap();
                }
            }
        }
        let proj = out.join("Vorlagen.ewf");
        copy(&src, &proj);
        let mut w = Workspace::open(&proj);
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        crate::plant::plcdraw::ensure_symbols_now(&mut w);
        let lib = crate::base::settings::company_dir();
        let jobs: [(i64, &str, &str); 3] = [(901, "Leistung", "Einspeisung 3x400 V"), (902, "SPS", "SPS-Station PCD2"), (903, "Feldgeräte", "Feldabgang Motor 3~")];
        for (num, folder, name) in jobs {
            if nur.as_ref().is_some_and(|n| !n.contains(&num)) {
                continue;
            }
            w.page_new(num, name, &form).unwrap();
            let _ = w.doc.session.as_mut().unwrap().ensure_loaded(num);
            let mut b = Sheet { w: &mut w, page: num };
            match num {
                901 => einspeisung(&mut b),
                902 => sps_station(&mut b, &lib),
                _ => feldabgang(&mut b),
            }
            let dir = super::templates_dir().join(folder);
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join(format!("{name}.ewd"));
            let _ = std::fs::remove_file(&file);
            let p = w.doc.save_template(num, &file).unwrap();
            println!("Vorlage {}", p.display());
            w.export_pdf(&out.join(format!("{num}.pdf")), Some(num)).unwrap();
        }
        w.save().unwrap();
        println!("Projekt zur Sichtprüfung {}", proj.display());
    }

    /// Die Vorlagen in ein anderes Projekt einsetzen (wie „Neues Blatt“): Schriftfeld, SPS-Übernahme, Verweise.
    /// `VORLAGEN_FIRMA`, `VORLAGEN_ZIEL=<Projekt.ewf>` (wird kopiert), `VORLAGEN_PROJEKT=<Ausgabeordner>`.
    #[test]
    #[ignore]
    fn insert_check() {
        let firm = PathBuf::from(std::env::var("VORLAGEN_FIRMA").expect("VORLAGEN_FIRMA"));
        let target = PathBuf::from(std::env::var("VORLAGEN_ZIEL").expect("VORLAGEN_ZIEL"));
        let out = PathBuf::from(std::env::var("VORLAGEN_PROJEKT").expect("VORLAGEN_PROJEKT")).join("einsetzen");
        crate::docs::projdata::set_company_dir(Some(firm));
        let _ = std::fs::remove_dir_all(&out);
        let proj = out.join("Ziel.ewf");
        fn copy(src: &Path, dst: &Path) {
            std::fs::create_dir_all(dst).unwrap();
            for e in std::fs::read_dir(src).unwrap().flatten() {
                let to = dst.join(e.file_name());
                if e.path().is_dir() {
                    copy(&e.path(), &to);
                } else {
                    std::fs::copy(e.path(), to).unwrap();
                }
            }
        }
        copy(&target, &proj);
        let side = target.with_extension("schemagpt.json");
        if side.exists() {
            std::fs::copy(&side, proj.with_extension("schemagpt.json")).unwrap();
        }
        let mut w = Workspace::open(&proj);
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        crate::plant::plcdraw::on_open(&mut w);
        let root = super::templates_dir();
        for (num, rel) in [(801, "Leistung/Einspeisung 3x400 V.ewd"), (802, "SPS/SPS-Station PCD2.ewd"), (803, "Feldgeräte/Feldabgang Motor 3~.ewd")] {
            let r = w.page_insert(num, &root.join(rel).display().to_string(), 0, "");
            println!("{num}: {:?}", r.map(|o| o.message));
            w.export_pdf(&out.join(format!("{num}.pdf")), Some(num)).unwrap();
        }
        let ov = crate::plant::plc::overview(&w);
        for st in &ov.stations {
            println!(
                "SPS {} {} /{} Karten {:?}",
                st.tag,
                st.head.typ,
                st.drawn,
                st.slots.iter().filter_map(|s| s.module.as_ref()).map(|m| format!("{} {} /{}", m.tag, m.info.typ, m.drawn)).collect::<Vec<_>>()
            );
        }
        println!("ohne Kanal {:?}", ov.loose.iter().map(|b| format!("/{}", b.lage)).collect::<Vec<_>>());
    }
}
