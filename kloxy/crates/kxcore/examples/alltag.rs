//! Alltagsprobe: ein typischer Ablauf mit den Befehlen der Oberfläche an einer Kopie der Mehrzweckhalle. Nach jedem
//! Schritt: gelungen?, Meldung, neue Befunde des Prüf-Tors. Am Ende speichern, neu öffnen und vergleichen.
//!
//! `cargo run -p kxcore --example alltag`

use kxcore::tools::InputEv;
use kxcore::{exec, exec_arg, Workspace};
use std::collections::BTreeSet;

fn findings(w: &mut Workspace) -> BTreeSet<String> {
    let libs = w.doc.book.libraries().to_vec();
    let Some(s) = w.doc.session.as_mut() else { return BTreeSet::new() };
    kxsdk::tools::gate_snapshot(s, None, &libs).0.into_iter().collect()
}

struct Probe {
    w: Workspace,
    seen: BTreeSet<String>,
    bad: usize,
}

impl Probe {
    fn step(&mut self, name: &str, ok: bool, msg: &str) {
        let now = findings(&mut self.w);
        let new: Vec<&String> = now.difference(&self.seen).collect();
        let gone = self.seen.difference(&now).count();
        let mark = if ok && new.is_empty() { "ok " } else { "!! " };
        if !(ok && new.is_empty()) {
            self.bad += 1;
        }
        println!("{mark}{name}: {}{}", if ok { "" } else { "FEHLGESCHLAGEN " }, msg.replace('\n', " "));
        for f in new.iter().take(8) {
            println!("     + {f}");
        }
        if new.len() > 8 {
            println!("     + … {} weitere", new.len() - 8);
        }
        if gone > 0 {
            println!("     - {gone} Befunde weg");
        }
        self.seen = now;
    }

    fn cmd(&mut self, id: &str, arg: Option<&str>) -> bool {
        let r = exec_arg(&mut self.w, id, arg);
        self.step(&format!("{id} {}", arg.unwrap_or("")), r.ok, &r.message);
        r.ok
    }

    fn click(&mut self, name: &str, page: i64, x: f64, y: f64) {
        let ev = |kind: &str| InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false };
        self.w.input(ev("move"));
        let out = self.w.input(ev("down"));
        self.w.input(ev("up"));
        self.w.input(ev("cancel"));
        self.step(name, out.committed.is_some(), &out.message);
    }
}

fn main() {
    // wie beim Programmstart: die eigene Elektro-Bibliothek im Firmenordner (des Prüfprofils) anlegen
    kxcore::symbols::ensure_own_libraries();
    let p = kxtest::Projekt::mehrzweckhalle("alltag");
    let mut w = Workspace::open(p.path());
    assert!(w.info().error.is_none(), "{:?}", w.info().error);
    let seen = findings(&mut w);
    println!("Ausgang: {} Blätter, {} Befunde", w.info().pages.len(), seen.len());
    for f in seen.iter().take(10) {
        println!("     = {f}");
    }
    let start = (seen.clone(), w.info().pages.len());
    let mut pr = Probe { w, seen, bad: 0 };

    // 1 neue Anlage mit dem Standardformular, wie im Fenster «Neue Anlage»
    println!("     Standardformular: {:?}", pr.w.doc.structure_info().default_form);
    let before: BTreeSet<i64> = pr.w.info().pages.iter().map(|p| p.num).collect();
    pr.cmd("proj.plant.new", Some("anl=L03;ort=SGK02;name=Lüftung Ost;gewerk=L;erstes=300"));
    let new: Vec<(i64, String)> = pr.w.info().pages.iter().filter(|p| !before.contains(&p.num)).map(|p| (p.num, p.title.clone())).collect();
    println!("     neue Blätter: {new:?}");
    let Some(page) = new.get(1).or(new.first()).map(|p| p.0) else {
        println!("keine neuen Blätter, Abbruch");
        return;
    };
    let paper = pr.w.info().pages.iter().find(|p| p.num == page).map(|p| p.paper).unwrap();
    println!("     arbeite auf Blatt {page}, Papier {paper:?}");
    pr.w.set_view_page(page);
    pr.w.view.set_sel_page(page);

    // 2 Netzschienen, Motorabgang, Abgang 1~
    let out = std::env::var("ALLTAG_PDF").ok().map(std::path::PathBuf::from);
    let pdf = |w: &mut Workspace, n: &str| {
        if let Some(o) = &out {
            if let Err(e) = w.export_pdf(&o.join(format!("{n}.pdf")), Some(page)) {
                println!("     PDF {n}: {e}");
            }
        }
    };
    pdf(&mut pr.w, "0-neu");
    pr.cmd("insert.net", None);
    pdf(&mut pr.w, "1-netz");
    let x0 = paper[0] + paper[2] * 0.15;
    pr.cmd("insert.kit", Some(&format!("Motorabgang 3~@{x0}")));
    pdf(&mut pr.w, "2-motor");
    pr.cmd("insert.kit", Some(&format!("Abgang 1~@{}", paper[0] + paper[2] * 0.45)));
    pdf(&mut pr.w, "3-abgang");

    // 3 Feldabgang mit Fühler per Klick
    let devs = pr.w.doc.field_devices();
    println!("     Feldgeräte: {}", devs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>().join(", "));
    if let Some(d) = devs.iter().find(|d| d.name.contains("PT100")).or(devs.first()) {
        let name = d.name.clone();
        if pr.cmd("tool.feeder", Some(&name)) {
            pr.click(&format!("Feldabgang {name} setzen"), page, paper[0] + paper[2] * 0.7, paper[1] + paper[3] * 0.5);
        }
    }
    // Sicherheitskette: Rauchmelder als Feldabgang, Not-Halt aus der Suche
    if pr.cmd("tool.feeder", Some("Rauchmelder")) {
        pr.click("Feldabgang Rauchmelder setzen", page, paper[0] + paper[2] * 0.82, paper[1] + paper[3] * 0.5);
    }
    let stop = pr.w.doc.book.find_symbols("Not-Halt", Some(false), 1).first().map(|h| h.id.clone());
    println!("     Not-Halt: {stop:?}");
    if let Some(id) = stop {
        if pr.cmd("tool.place", Some(&id)) {
            pr.click("Not-Halt setzen", page, paper[0] + paper[2] * 0.68, paper[1] + paper[3] * 0.75);
        }
        exec(&mut pr.w, "tool.select");
    }
    pdf(&mut pr.w, "4-feld");

    // 3b Handarbeit: Schütz setzen, Spule an L1 und N ziehen, verschieben, kopieren, löschen
    let ev = |kind: &str, x: f64, y: f64| InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false };
    let contactor = pr.w.doc.book.search("Schütz", false, 5).first().map(|s| s.id.clone());
    println!("     Schütz: {contactor:?}");
    if let Some(id) = contactor {
        if pr.cmd("tool.place", Some(&id)) {
            pr.click("Schütz setzen", page, paper[0] + paper[2] * 0.55, paper[1] + paper[3] * 0.55);
        }
        let m = pr.w.doc.session.as_ref().unwrap().model(page).unwrap();
        let k = m.devices.iter().filter(|d| d.tag().contains('K')).max_by_key(|d| d.id).cloned();
        if let Some(k) = k {
            println!("     gesetzt: {} Anschlüsse {:?}", k.tag(), k.pins.iter().map(|p| (p.name.clone(), p.at)).collect::<Vec<_>>());
            // Leitung von A1 senkrecht nach oben bis zur Schiene L1
            let a1 = k.pins.iter().find(|p| p.name.trim() == "A1").map(|p| p.at);
            let rails = pr.w.doc.session.as_ref().and_then(|s| s.doc(page)).map(kxsdk::wiring::kits::rails_of).unwrap_or_default();
            if let (Some(a1), Some(l1)) = (a1, rails.iter().find(|r| r.name == "L1")) {
                exec(&mut pr.w, "tool.line");
                for (kind, x, y) in [("move", a1[0], a1[1]), ("down", a1[0], a1[1]), ("up", a1[0], a1[1]), ("move", a1[0], l1.y), ("down", a1[0], l1.y), ("up", a1[0], l1.y)] {
                    pr.w.input(ev(kind, x, y));
                }
                pr.w.input(ev("cancel", 0.0, 0.0));
                exec(&mut pr.w, "tool.select");
                let conn = pr.w.doc.session.as_ref().unwrap().model(page).unwrap();
                let joined = conn.net_of(k.pins.iter().find(|p| p.name.trim() == "A1").map(|p| p.id).unwrap_or(k.id)).is_some_and(|n| conn.nets[n].pins.len() > 1);
                pr.step("Leitung A1 → L1 gezogen", joined, if joined { "" } else { "A1 hängt nicht an L1" });
            }
            // verschieben: am Symbol greifen und 40 pt nach rechts ziehen
            let fr = k.frame.unwrap_or([k.at[0], k.at[1], k.at[0], k.at[1]]);
            // die Spule zwischen den ersten beiden Anschlüssen (der Rahmen fasst auch gezeichnete Kontakte)
            let c = match (k.pins.first(), k.pins.get(1)) {
                (Some(a), Some(b)) => [(a.at[0] + b.at[0]) / 2.0, (a.at[1] + b.at[1]) / 2.0],
                _ => [(fr[0] + fr[2]) / 2.0, (fr[1] + fr[3]) / 2.0],
            };
            println!("     Rahmen {:?}, Einfügepunkt {:?}, greife bei {c:?}", k.frame, k.at);
            if std::env::var("ALLTAG_PRIMS").is_ok() {
                for it in pr.w.doc.page_items(page).iter().filter(|it| it.obj.is_some_and(|o| k.members.contains(&o))) {
                    let b = kxsdk::geom::prim_bbox(&it.prim);
                    if b[0] - 30.0 <= c[0] && c[0] <= b[2] + 30.0 && b[1] - 30.0 <= c[1] && c[1] <= b[3] + 30.0 {
                        println!("       {:?}", it.prim);
                    }
                }
            }
            let mut outs = Vec::new();
            for (kind, x, y) in [("move", c[0], c[1]), ("down", c[0], c[1]), ("move", c[0] + 20.0, c[1]), ("move", c[0] + 40.0, c[1]), ("up", c[0] + 40.0, c[1])] {
                let o = pr.w.input(ev(kind, x, y));
                outs.push(format!("{kind}: {} {:?} Werkzeug {:?} Auswahl {} Ziehen {}", o.message, o.committed.is_some(), pr.w.tool(), pr.w.sel_ids().len(), o.drag.is_some()));
            }
            let moved = pr.w.doc.session.as_ref().unwrap().model(page).unwrap().devices.iter().find(|d| d.id == k.id).map(|d| d.at[0] - k.at[0]).unwrap_or(0.0);
            pr.step(&format!("Schütz 40 pt verschoben (ist {moved})"), (moved - 40.0).abs() < 0.5, &outs.join(" | "));
            // kopieren und einfügen: die Kopie steht zwei Rasterschritte versetzt
            pr.w.select_ids(page, k.members.iter().copied());
            let ok_copy = exec(&mut pr.w, "edit.copy").ok;
            let r = exec(&mut pr.w, "edit.paste");
            pr.step("kopieren und einfügen", ok_copy && r.ok, &r.message);
            // löschen
            pr.w.select_ids(page, k.members.iter().copied());
            pr.cmd("mod.delete", None);
        }
    }

    // Einzelheiten der Befunde auf dem Arbeitsblatt
    if let Some(s) = pr.w.doc.session.as_mut() {
        for f in s.check_connections().unwrap_or_default().into_iter().filter(|f| f.page == page) {
            let m = s.model(page).unwrap();
            let what: Vec<String> = f.objs.iter().map(|id| format!("{:?}", m.what(*id))).collect();
            println!("     {page}: {} bei {:?}: {}", f.text, f.at, what.join(" | "));
        }
    }

    // 4 Nummerieren und aktualisieren
    pr.cmd("term.number", Some(&format!("leiste=-{page}X2")));
    pr.cmd("cable.number", None);
    pr.cmd("cable.cable", None);
    pr.cmd("sheet.refresh", None);
    if let Some(m) = pr.w.doc.session.as_ref().and_then(|s| s.model(page)) {
        let tags: Vec<String> = m.devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect();
        println!("     Kennzeichen auf {page}: {}", tags.join(", "));
    }
    pr.cmd("check.connections", None);

    // 5 Rückgängig bis zum Anfang und wieder vor
    // (verglichen mit dem Ausgang und dem Stand davor, nicht mit dem letzten Schritt)
    let worked = (pr.seen.clone(), pr.w.info().pages.len());
    let mut undos = 0;
    while exec(&mut pr.w, "edit.undo").ok && undos < 50 {
        undos += 1;
    }
    let back = (findings(&mut pr.w), pr.w.info().pages.len());
    let same = back == start;
    pr.seen = back.0;
    pr.step(&format!("{undos}× Rückgängig"), same, if same { "wie am Anfang" } else { "nicht wie am Anfang" });
    let mut redos = 0;
    while exec(&mut pr.w, "edit.redo").ok && redos < 50 {
        redos += 1;
    }
    let again = (findings(&mut pr.w), pr.w.info().pages.len());
    let same = undos == redos && again == worked;
    pr.seen = again.0;
    pr.step(&format!("{redos}× Wiederholen"), same, if same { "wie vor dem Rückgängig" } else { "nicht wie vor dem Rückgängig" });

    // 6 speichern, neu öffnen, vergleichen
    let counts = |w: &mut Workspace| -> Vec<(i64, usize)> {
        let nums: Vec<i64> = w.info().pages.iter().map(|p| p.num).collect();
        let s = w.doc.session.as_mut().unwrap();
        nums.into_iter()
            .map(|n| {
                let _ = s.ensure_loaded(n);
                (n, s.model(n).map(|m| m.order.len()).unwrap_or(0))
            })
            .collect()
    };
    let c0 = counts(&mut pr.w);
    let f0 = findings(&mut pr.w);
    let r = pr.w.save();
    pr.step("speichern", r.is_ok(), &format!("{r:?}"));
    let mut w2 = Workspace::open(p.path());
    let c1 = counts(&mut w2);
    let f1 = findings(&mut w2);
    let diff: Vec<_> = c0.iter().zip(&c1).filter(|(a, b)| a != b).collect();
    println!("{} neu geöffnet: Blätter {} → {}, Objekte anders auf {:?}", if diff.is_empty() && c0.len() == c1.len() { "ok " } else { "!! " }, c0.len(), c1.len(), diff);
    let fd: Vec<&String> = f1.symmetric_difference(&f0).collect();
    println!("{} Befunde nach dem Öffnen gleich: {}", if fd.is_empty() { "ok " } else { "!! " }, if fd.is_empty() { "ja".to_string() } else { format!("{fd:?}") });
    println!("\n{} Schritte mit Fehler oder neuen Befunden", pr.bad);
}
