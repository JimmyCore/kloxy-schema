//! Kennzeichnung „Nach Pfad“ und Verlinkung an einem echten Projekt (Referenz, nicht im Repo): läuft nur, wenn
//! `SG_REF_EWF` auf ein `.ewf` zeigt, das schon nach Pfad gekennzeichnet ist (Kopf `bmk bks…`). Gearbeitet wird in
//! einer Kopie unter `target/testlauf`. Prüft: die Regel ist beim Öffnen an und ändert am fertigen Projekt nichts;
//! ein verschobenes Gerät bekommt sein neues Kennzeichen, und alle verlinkten Symbole (Prinzip, Kontakte) zeigen es
//! samt Lage; Rückgängig stellt alles zurück; der Nachlauf bleibt schnell.

use kxcore::{exec_arg, Workspace};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

fn open(tag: &str) -> Option<Workspace> {
    let src = PathBuf::from(std::env::var("SG_REF_EWF").ok()?);
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/referenz-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Ref.ewf");
    copy_dir(&src, &dst);
    // needs the raw EWF objects and records of the customer reference project
    Some(super::ewf_store(&dst))
}

/// Texte der Art `kind` des Symbols `sym` auf Blatt `page`.
fn texts(w: &Workspace, page: i64, sym: i64, kind: &str) -> Vec<String> {
    let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    d.objects.iter().filter(|o| o.raw_kind() == kind && o.raw_int("sym") == Some(sym)).filter_map(|o| o.text()).map(|t| t.trim().to_string()).collect()
}

/// Hauptsymbol (Symboldatensatz) des Teilsymbols `sym`.
fn master_of(s: &kxewf::session::Session, sym: i64) -> Option<i64> {
    s.devices().placement(kxewf::devices::placement_id(sym)).and_then(|p| p.master).map(|m| m.as_i64())
}

fn ken_txt(w: &Workspace, sym: i64) -> String {
    let p = w.doc.session.as_ref().unwrap().project().unwrap();
    let k = p.sym(sym).and_then(|r| r.get_str("ken")).and_then(|k| k.trim().parse::<i64>().ok()).unwrap();
    p.ken(k).and_then(|r| r.get_str("txt")).unwrap_or_default().trim().to_string()
}

#[test]
fn reference_project_keeps_its_tags_and_links_follow() {
    let Some(mut w) = open("folgen") else { return };
    // Kopf bmk bks… = nach Blatt und Pfad: die Regel gilt ohne weiteres Zutun
    assert!(w.doc.tag_rule_on(), "Kopf {:?}: Regel sollte an sein", w.doc.session.as_ref().unwrap().project().unwrap().header("bmk"));
    let t = Instant::now();
    let f = w.follow_after();
    eprintln!("erster Nachlauf {:?}: {:?}", t.elapsed(), f.message);
    assert!(f.pages.is_empty(), "das fertige Projekt darf sich beim Öffnen nicht ändern: {:?}", f.message);

    // Fühler -262B1 (Sym 478, Blatt 262, Pfad 1), im Prinzip Blatt 40 als Sym 18
    assert_eq!(ken_txt(&w, 478), "262B1");
    assert_eq!(texts(&w, 40, 18, "sKen"), ["-262B1"]);
    assert_eq!(texts(&w, 40, 18, "sLge"), ["/262.1"]);
    if std::env::var_os("SG_PROFILE").is_some() {
        let t = Instant::now();
        let snap = w.doc.session.as_ref().unwrap().snapshot();
        eprintln!("Schnappschuss {:?}", t.elapsed());
        let t = Instant::now();
        drop(snap);
        eprintln!("Schnappschuss freigeben {:?}", t.elapsed());
        let t = Instant::now();
        let n = w.doc.session.as_mut().unwrap().refresh_cross_refs().unwrap() + w.doc.session.as_mut().unwrap().refresh_contact_mirror().unwrap();
        eprintln!("Verweise {:?} ({n})", t.elapsed());
    }
    let r = exec_arg(&mut w, "sel.set", Some("blatt=262;sym=478"));
    assert!(r.ok, "{}", r.message);
    let t = Instant::now();
    let r = exec_arg(&mut w, "edit.nudge", Some("dx=16"));
    let dt = t.elapsed();
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    eprintln!("Verschieben + Nachlauf {:?} / {:?}", dt, t.elapsed());
    assert_eq!(ken_txt(&w, 478), "262B2");
    assert_eq!(texts(&w, 262, 478, "sKen"), ["-262B2"]);
    assert_eq!(texts(&w, 40, 18, "sKen"), ["-262B2"], "Prinzip zeigt das neue Kennzeichen");
    assert_eq!(texts(&w, 40, 18, "sLge"), ["/262.2"], "Prinzip zeigt die neue Lage");
    assert!(w.undo());
    w.follow_pending();
    assert_eq!(ken_txt(&w, 478), "262B1");
    assert_eq!(texts(&w, 40, 18, "sKen"), ["-262B1"]);
    assert_eq!(texts(&w, 40, 18, "sLge"), ["/262.1"]);
}

/// Neues Gerät im fertigen Projekt: bekommt sofort sein Kennzeichen nach Blatt und Pfad; ein zweites gleiches im
/// selben Pfad den nächsten freien Index (wie EWF: `714W4`, `714W4.1`); bestehende bleiben unberührt.
#[test]
fn new_devices_get_path_tags() {
    let Some(mut w) = open("setzen") else { return };
    w.follow_after();
    let before: Vec<String> = {
        let mut v: Vec<String> = w.doc.session.as_ref().unwrap().project().unwrap().kens().filter_map(|r| r.get_str("txt")).map(|t| t.trim().to_string()).collect();
        v.sort();
        v
    };
    // ein Hauptgerät (Art M…), nicht ein Zusatzsymbol
    let hits = w.doc.book.search("motor", false, 40);
    let id = hits.into_iter().filter(|h| h.device && !h.principle).find_map(|h| {
        let info = w.doc.book.find(&h.id)?;
        let sym = w.doc.book.symbol(&info.path)?;
        sym.kind().starts_with('M').then_some(h.id)
    });
    let Some(id) = id else { panic!("kein Motor mit Kennzeichen in der Bibliothek") };
    let page = 262;
    let place = |w: &mut Workspace, x: f64, y: f64| -> Vec<String> {
        let r = exec_arg(w, "tool.place", Some(&id));
        assert!(r.ok, "{}", r.message);
        let ev = |k: &str| kxcore::InputEv { kind: k.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false };
        w.input(ev("move"));
        w.input(ev("down"));
        kxcore::exec(w, "tool.cancel");
        w.follow_pending();
        let p = w.doc.session.as_ref().unwrap().project().unwrap();
        let mut v: Vec<String> = p.kens().filter_map(|r| r.get_str("txt")).map(|t| t.trim().to_string()).collect();
        v.sort();
        v
    };
    // Pfad 7 von Blatt 262 (Pfade 160 pt breit ab x = 40)
    let t1 = place(&mut w, 40.0 + 7.5 * 160.0, 700.0);
    let new1: Vec<&String> = t1.iter().filter(|t| !before.contains(t)).collect();
    assert_eq!(new1.len(), 1, "{new1:?}");
    assert!(new1[0].starts_with("262") && new1[0].ends_with('7'), "neues Gerät: {new1:?}");
    let t2 = place(&mut w, 40.0 + 7.3 * 160.0, 900.0);
    let new2: Vec<&String> = t2.iter().filter(|t| !t1.contains(t)).collect();
    assert_eq!(new2.len(), 1, "{new2:?}");
    assert_eq!(*new2[0], format!("{}.1", new1[0]), "zweites im selben Pfad");
    assert!(t2.contains(new1[0]), "das erste behält sein Kennzeichen");
    for t in &before {
        assert!(t2.contains(t), "{t} verschwunden");
    }
}

/// Alle Symbole, die auf das Hauptsymbol `master` zeigen (Kontakte, Prinzip, SPS-Boxen), mit Blatt.
fn linked(w: &Workspace, master: i64) -> Vec<(i64, i64)> {
    let s = w.doc.session.as_ref().unwrap();
    let p = s.project().unwrap();
    let pages: std::collections::HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
    p.symbols()
        .filter(|r| r.get_str("sym").and_then(|v| v.trim().parse::<i64>().ok()) == Some(master))
        .map(|r| (pages[&r.get_str("pge").unwrap().trim().parse::<i64>().unwrap()], kxewf::project::rec_index(r)))
        .collect()
}

/// Spulen mit Kontakten auf anderen Blättern und ein Fühler im Prinzip: nach dem Verschieben um einen Pfad zeigen alle
/// verlinkten Symbole das neue Kennzeichen, und ihre Lagetexte (sofern sie einen haben) zeigen auf den neuen Pfad.
#[test]
fn every_linked_symbol_follows() {
    let Some(mut w) = open("verlinkt") else { return };
    w.follow_after();
    // (Hauptsymbol, Blatt, Kennzeichen davor, danach); 210K7 gibt es schon, also der nächste freie Index
    for (page, old, new) in [(280, "280K2", "280K3"), (210, "210K6", "210K7.1"), (250, "250B3", "250B4")] {
        let master = {
            let p = w.doc.session.as_ref().unwrap().project().unwrap();
            p.symbols()
                .find(|r| {
                    r.get_str("kind").is_some_and(|k| k.trim().starts_with('M'))
                        && r.get_str("ken").and_then(|k| p.ken(k.trim().parse().unwrap())).and_then(|k| k.get_str("txt")).is_some_and(|t| t.trim() == old)
                })
                .map(kxewf::project::rec_index)
                .unwrap()
        };
        let subs = linked(&w, master);
        assert!(subs.iter().any(|(p, _)| *p != page), "{old}: verlinkt auf anderen Blättern {subs:?}");
        let r = exec_arg(&mut w, "sel.set", Some(&format!("blatt={page};sym={master}")));
        assert!(r.ok, "{}", r.message);
        // nur das Hauptsymbol (Spule, Karte) verschieben
        let r = exec_arg(&mut w, "edit.nudge", Some("dx=16"));
        assert!(r.ok, "{}", r.message);
        w.follow_pending();
        assert_eq!(ken_txt(&w, master), new, "{old}");
        let lage = w.doc.session.as_ref().unwrap().project().unwrap().sym(master).and_then(|r| r.get_str("lage")).unwrap().trim().to_string();
        for (p, sub) in &subs {
            for t in texts(&w, *p, *sub, "sKen") {
                assert!(t.ends_with(&format!("-{new}")), "{old} → {new}: Blatt {p} Sym {sub} zeigt {t}");
            }
            for t in texts(&w, *p, *sub, "sLge") {
                assert_eq!(t, format!("/{lage}"), "{old}: Lage auf Blatt {p} Sym {sub}");
            }
        }
    }
}

/// Sprung Prinzip → Gerät und zurück über die native Verlinkung des Projekts (Prinzip-Symbol trägt `sym` des Geräts).
#[test]
fn jump_from_principle_to_device_and_back() {
    let Some(mut w) = open("sprung") else { return };
    let r = exec_arg(&mut w, "sel.set", Some("blatt=40;sym=18"));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "xlink.follow", None);
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.view.sel_page(), 262, "{}", r.message);
    let r = exec_arg(&mut w, "nav.back", None);
    assert!(r.ok, "{}", r.message);
    assert_eq!(w.view.sel_page(), 40);
    // vom Gerät ins Prinzip
    let r = exec_arg(&mut w, "sel.set", Some("blatt=262;sym=478"));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "xlink.follow", None);
    assert!(r.ok && w.view.sel_page() == 40, "Gerät → Blatt {}: {}", w.view.sel_page(), r.message);
}

fn labels(items: &[kxcore::context::MenuItem]) -> Vec<String> {
    items.iter().flat_map(|i| std::iter::once(i.label.clone()).chain(labels(&i.items))).collect()
}

fn group_len(w: &Workspace, page: i64, sym: i64) -> usize {
    let d = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    d.objects.iter().filter(|o| o.raw_int("sym") == Some(sym)).count()
}

/// P1: Prinzip-Symbole sind Teilsymbole des Geräts wie in EWF. Ein schon verknüpftes zeigt das im Menü; ein
/// freies `LGer` wird mit „Verknüpfen“ zum Teilsymbol (Felder Kennzeichen, Lage, Typ, AKS füllen sich, keine freien
/// Texte); am Gerät steht der Verweis ins Prinzip; Rückgängig stellt das Projekt wieder her.
#[test]
fn principle_symbol_links_natively() {
    let Some(mut w) = open("prinzip") else { return };
    w.follow_after();
    // Sym 41 auf Blatt 40 ist Teilsymbol von -260B1
    let menu = w.context_items(40, [280.0, 760.0], 3.0);
    assert_eq!(menu.target, "principle");
    let l = labels(&menu.items);
    assert!(l.iter().any(|x| x == "Verknüpft mit -260B1") && l.iter().any(|x| x == "Verknüpfung lösen"), "{l:?}");
    assert!(l.iter().any(|x| x == "Aggregat L01.TF11"), "AKS aus dem Feld: {l:?}");

    // freies LGer „Rechenwerk“ (Sym 1975) mit -220M2 verknüpfen: die vorhandenen Felder füllen sich
    let before = group_len(&w, 40, 1975);
    let r = exec_arg(&mut w, "sel.set", Some("blatt=40;sym=1975"));
    assert!(r.ok, "{}", r.message);
    let r = exec_arg(&mut w, "pr.link", Some("bmk=-220M2"));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    {
        let s = w.doc.session.as_ref().unwrap();
        assert_eq!(master_of(s, 1975), Some(3161));
        let rec = s.project().unwrap().sym(1975).unwrap();
        assert_eq!(rec.get_str("ken").unwrap().trim(), "728");
        assert_eq!(rec.get_str("tx3").unwrap().trim(), "L01.KL11");
    }
    assert_eq!(texts(&w, 40, 1975, "sKen"), ["-220M2"]);
    assert_eq!(texts(&w, 40, 1975, "sLge"), ["/220.2"]);
    assert_eq!(texts(&w, 40, 1975, "sTyp"), ["SF24A-MOD"]);
    assert_eq!(texts(&w, 40, 1975, "sTx3"), ["L01.KL11"]);
    assert_eq!(group_len(&w, 40, 1975), before, "die Felder des Symbols reichen, nichts Neues");
    let on_dev = |w: &Workspace| w.doc.session.as_ref().unwrap().doc(220).unwrap().objects.iter().filter(|o| o.raw_kind() == "Text" && o.text().is_some_and(|t| t.trim() == "/40.3")).count();
    assert_eq!(on_dev(&w), 1, "Verweis am Gerät ins Prinzip");

    // Rückgängig: wie vorher
    assert!(w.undo());
    w.follow_pending();
    assert_eq!(master_of(w.doc.session.as_ref().unwrap(), 1975), None);
    assert!(texts(&w, 40, 1975, "sKen").is_empty());
    assert_eq!(on_dev(&w), 0);
}

/// P2: Kette aus einem freien Prinzip-Symbol in einen freien Pfad von Blatt 260. Das neue Gerät bekommt das Kennzeichen
/// nach Blatt und Pfad, die Anlage der anderen Geräte von L01, die AKS; das Prinzip-Symbol zeigt Kennzeichen und Lage.
#[test]
fn chain_into_reference_sheet_follows_path_rule() {
    let Some(mut w) = open("kette") else { return };
    w.follow_after();
    if w.doc.field_devices().is_empty() {
        return;
    }
    // die SPS-Box kommt aus der Bibliothek „Firma SPS“ im Firmenordner: hier ein eigener, nicht der des Nutzers
    let firm = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/referenz-firma-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    std::fs::create_dir_all(&firm).unwrap();
    let _firma = kxcore::projdata::CompanyDirHere::enter(firm);
    let free: Vec<(String, String, String)> = {
        let nat = w.doc.session.as_ref().unwrap().native_plc();
        nat.cards.iter().flat_map(|c| c.channels.iter().filter(|x| x.boxed.is_none()).map(move |x| (c.tag.clone(), x.address.clone(), x.dp.clone()))).collect()
    };
    eprintln!("freie Kanäle: {} {:?}", free.len(), free.iter().filter(|f| f.1.contains("AI")).take(8).collect::<Vec<_>>());
    let r = exec_arg(&mut w, "pr.chain", Some("prinzip=40:1975;aks=L01.TF51;geraet=Fühler;blatt=260;x=1190;y=434"));
    assert!(r.ok, "{}", r.message);
    w.follow_pending();
    let s = w.doc.session.as_ref().unwrap();
    let dev = master_of(s, 1975).expect("Teilsymbol des neuen Fühlers");
    let tag = ken_txt(&w, dev);
    assert!(tag.starts_with("260B"), "Kennzeichen nach Blatt und Pfad: {tag}");
    let rec = s.project().unwrap().sym(dev).unwrap();
    assert_eq!(rec.get_str("tx1").unwrap().trim(), "Lüftung Sporthalle");
    assert_eq!(rec.get_str("tx3").unwrap().trim(), "L01.TF51");
    let lage = rec.get_str("lage").unwrap().trim().to_string();
    assert_eq!(texts(&w, 40, 1975, "sKen"), [format!("-{tag}")]);
    assert_eq!(texts(&w, 40, 1975, "sLge"), [format!("/{lage}")]);
    assert_eq!(texts(&w, 40, 1975, "sTx3"), ["L01.TF51"]);
    eprintln!("Kette im Referenzprojekt: {} -> -{tag} /{lage}", r.message);
    // eine eigene Leiste und ein Kabel nach Pfad, Klemmen ab 1 (wie -260X1 1 2 3 im Projekt)
    let path = &tag["260B".len()..];
    {
        let s = w.doc.session.as_ref().unwrap();
        let p = s.project().unwrap();
        let mut terms: Vec<(String, String)> = Vec::new();
        for o in s.doc(260).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb" && o.raw_nums("pt").is_some_and(|v| v[0] >= 1150.0 && v[0] < 1500.0)) {
            let y = o.raw_int("sym").unwrap();
            let r = p.sym(y).unwrap();
            if r.get_str("kind").unwrap_or_default().trim().ends_with("Kle_X") {
                terms.push((ken_txt(&w, y), r.get_str("ans").unwrap_or_default().trim().to_string()));
            }
        }
        assert_eq!(terms, [(format!("260X{path}"), "1".to_string()), (format!("260X{path}"), "2".to_string())]);
    }
    assert!(r.message.contains("Kette L01.TF51"), "{}", r.message);
    // SPS-Box wie die Spalten daneben: 140 über der obersten Schiene (674 → 814), an der Station AS2 dieses Blatts,
    // mit Kennzeichen der Karte, Adresse und Anlage; die Signalader reicht bis an ihre Klemme 0
    let (bx, bpt) = {
        let s = w.doc.session.as_ref().unwrap();
        let p = s.project().unwrap();
        let o = s
            .doc(260)
            .unwrap()
            .objects
            .iter()
            .find(|o| {
                o.raw_kind() == "Symb"
                    && o.raw_nums("pt").is_some_and(|v| v[0] >= 1150.0 && v[0] < 1500.0)
                    && o.raw_int("sym").and_then(|y| p.sym(y)).is_some_and(|r| r.get_str("kind").unwrap_or_default().trim().starts_with("LAbb_"))
            })
            .expect("SPS-Box über dem Abgang");
        (o.raw_int("sym").unwrap(), o.raw_nums("pt").unwrap())
    };
    assert_eq!(bpt[1], 814.0, "Höhe wie die Boxen daneben");
    let addr = texts(&w, 260, bx, "sBez");
    assert!(addr.len() == 1 && addr[0].starts_with("AS2.") && addr[0].contains(".AI"), "AI-Kanal der Station AS2: {addr:?}");
    assert!(texts(&w, 260, bx, "sKen")[0].ends_with("D2"), "Kennzeichen der Karte: {:?}", texts(&w, 260, bx, "sKen"));
    assert_eq!(texts(&w, 260, bx, "sTx2"), ["Lüftung Sporthalle"]);
    let row: i64 = w.doc.session.as_ref().unwrap().project().unwrap().sym(bx).unwrap().get_str("sym").unwrap().trim().parse().unwrap();
    let pin0 = bpt[0] - 10.0;
    let up = w
        .doc
        .session
        .as_ref()
        .unwrap()
        .doc(260)
        .unwrap()
        .objects
        .iter()
        .filter(|o| o.raw_kind() == "Line")
        .filter_map(|o| o.raw_nums("line"))
        .any(|l| (l[0] - pin0).abs() < 0.01 && (l[2] - pin0).abs() < 0.01 && (l[1].max(l[3]) - 814.0).abs() < 0.01);
    assert!(up, "Signalader bis an die Box");
    eprintln!("SPS-Box: {} {addr:?}", texts(&w, 260, bx, "sKen")[0]);
    assert!(w.undo());
    w.follow_pending();
    assert_eq!(master_of(w.doc.session.as_ref().unwrap(), 1975), None);
    assert!(texts(&w, 40, 1975, "sKen").is_empty());
    let p = w.doc.session.as_ref().unwrap().project().unwrap();
    assert!(p.sym(bx).is_none(), "Box weg");
    assert!(p.sym(row).unwrap().get_str("sym").is_none(), "Kanalzeile wieder frei");
}

/// Speiseadern: ein aktiver Fühler der Firmenbibliothek (G, G0, U) in die Spalte rechts auf Blatt 260. G geht an
/// die Schiene „+“ (674), G0 an „−“ (594), beide mit Punkt; das Potential steht nur an den Verweisen am Schienenende
/// (`55F5/4/+`, `55F5/-`). U geht an die SPS-Box (814). Ein Rückgängig-Schritt nimmt alles zurück.
#[test]
fn chain_feeds_active_sensor_from_the_rails() {
    let Some(mut w) = open("speise") else { return };
    w.follow_after();
    let firm = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/referenz-firma-speise-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&firm);
    std::fs::create_dir_all(&firm).unwrap();
    let _firma = kxcore::projdata::CompanyDirHere::enter(&firm);
    kxcore::plc::ensure_symbols_now(&mut w);
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Symbols.ewl");
    if !vendor.exists() {
        return;
    }
    let old = kxewf::library::Library::open(&vendor);
    let kasten = kxsdk::library::boxes::build(&kxsdk::library::boxes::library_dir(&firm), &old).unwrap().root;
    w.doc.book = kxcore::symbols::SymbolBook::load(&[kasten, kxsdk::library::plc::library_root(&firm), vendor]);
    let n = w.doc.session.as_ref().unwrap().doc(260).unwrap().objects.len();
    let r = exec_arg(&mut w, "pr.chain", Some("prinzip=40:1975;aks=L01.TF51;geraet=Fühler 3-Leiter aktiv;blatt=260;x=1190;y=434"));
    assert!(r.ok, "{}", r.message);
    eprintln!("Speiseadern im Referenzprojekt: {}", r.message);
    assert!(r.message.contains("2 Speiseadern"), "{}", r.message);
    let (ups, dots) = {
        let d = w.doc.session.as_ref().unwrap().doc(260).unwrap();
        let ups: Vec<(f64, f64)> = d
            .objects
            .iter()
            .filter(|o| o.raw_kind() == "Line")
            .filter_map(|o| o.raw_nums("line"))
            .filter(|l| l[0] == l[2] && l[0] >= 1150.0 && l[0] < 1500.0 && l[1].min(l[3]) == 454.0)
            .map(|l| (l[0], l[1].max(l[3])))
            .collect();
        let dots: Vec<(f64, f64)> = d.objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt")).map(|p| (p[0], p[1])).collect();
        (ups, dots)
    };
    let mut tops: Vec<f64> = ups.iter().map(|u| u.1).collect();
    tops.sort_by(f64::total_cmp);
    assert_eq!(tops, [594.0, 674.0, 814.0], "G0 an −, G an +, U an die Box: {ups:?}");
    let x_of = |y: f64| ups.iter().find(|u| u.1 == y).unwrap().0;
    let (xg, xg0, xu) = (x_of(674.0), x_of(594.0), x_of(814.0));
    assert!(xg < xg0 && xg0 < xu, "Reihenfolge G, G0, U: {ups:?}");
    assert!(dots.contains(&(xg, 674.0)) && dots.contains(&(xg0, 594.0)), "Verbindungspunkte an den Schienen");
    assert!(!dots.contains(&(xu, 594.0)) && !dots.contains(&(xu, 674.0)) && !dots.contains(&(xg, 594.0)), "Kreuzungen ohne Punkt");
    assert!(w.undo());
    assert_eq!(w.doc.session.as_ref().unwrap().doc(260).unwrap().objects.len(), n);
}
