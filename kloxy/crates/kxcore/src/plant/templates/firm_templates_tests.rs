//! Builds the company templates feed-in, PLC station and field feeder (run by hand, writes into the company folder):
//! `VORLAGEN_FIRMA=<company folder> VORLAGEN_FORMULAR=<.ewp> VORLAGEN_PROJEKT=<folder for the visual check>
//!  [VORLAGEN_NUR=901,902] cargo test -p kxcore --lib firm_templates -- --ignored --nocapture`
//! All three consist of own symbols (Firma Elektro, Firma SPS), chosen through the roles of the company standard.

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
    pins.iter().find(|p| p.0 == name).map(|p| p.1).unwrap_or_else(|| panic!("pin {name} missing in {pins:?}"))
}

impl Sheet<'_> {
    /// Places a library symbol by id or role (`klemme.erste`); returns the pins in the sheet (text, point, object).
    fn sym(&mut self, id: &str, p: P, tag: Option<&str>) -> Pins {
        let info = if kxsdk::symbols::roles::def(id).is_some() { self.w.doc.book.role(id) } else { self.w.doc.book.find(id) };
        let path = info.unwrap_or_else(|| panic!("symbol {id} missing")).path;
        let f = self.w.doc.book.symbol(&path).unwrap();
        let s = self.w.doc.session.as_mut().unwrap();
        let r = s.place_symbol(self.page, &f, p, tag).unwrap_or_else(|| panic!("{id} not placed"));
        let d = s.doc(self.page).unwrap();
        r.iter()
            .filter_map(|i| d.slot_of(i.as_u32()))
            .filter(|i| d.objects[*i].raw_kind() == "sAns")
            .map(|i| (d.objects[i].text().unwrap_or_default().trim().to_string(), d.objects[i].raw_nums("pt").map(|v| [v[0], v[1]]).unwrap(), i))
            .collect()
    }
    /// Terminal with a number (strip `tag`, the first one carries the tag)
    fn terminal(&mut self, id: &str, p: P, tag: &str, number: &str) -> P {
        let pins = self.sym(id, p, Some(tag));
        let (_, pt, i) = pins[0].clone();
        self.w.doc.session.as_mut().unwrap().set_object_text_slots(self.page, i, number);
        pt
    }
    /// Wire through the points (give them at right angles)
    fn wire(&mut self, pts: &[P]) {
        let st = default_line_style();
        for w in pts.windows(2) {
            self.w.doc.session.as_mut().unwrap().add_wire(self.page, w[0], w[1], &st);
        }
    }
    /// PLC box (without channel) with `pins` terminals and a description, mirrored when it hangs below wires from
    /// above (`up`); when linking, an empty channel row takes the description.
    fn box_with(&mut self, pins: usize, p: P, up: bool, what: &str) -> Pins {
        let id = kxsdk::library::plc::box_for(pins);
        let path = self.w.doc.book.find(id).unwrap_or_else(|| panic!("symbol {id} missing")).path;
        let f = self.w.doc.book.symbol(&path).unwrap();
        let page = self.page;
        let s = self.w.doc.session.as_mut().unwrap();
        let r = kxsdk::ops::place(s, page, &f, p, None).expect("box placed");
        if up {
            let ids = r.clone();
            kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::Turn { sheet, ids, turn: kxmodel::edit::Turn::MirrorY }).expect("mirror");
        }
        let d = s.doc(page).unwrap();
        let slots: Vec<usize> = r.iter().filter_map(|i| d.slot_of(i.as_u32())).collect();
        let f = slots.iter().copied().find(|i| d.objects[*i].raw_kind() == "sTx3").expect("description field");
        s.set_object_text_slots(page, f, what);
        let d = s.doc(page).unwrap();
        slots
            .into_iter()
            .filter(|i| d.objects[*i].raw_kind() == "sAns")
            .map(|i| (d.objects[i].text().unwrap_or_default().trim().to_string(), d.objects[i].raw_nums("pt").map(|v| [v[0], v[1]]).unwrap(), i))
            .collect()
    }
    fn text(&mut self, p: P, t: &str, size: f64) {
        self.w.doc.session.as_mut().unwrap().add_text(self.page, p, t, size);
    }
    /// Rail: a wire with a break point carrying the potential on the right (and on the left)
    fn rail(&mut self, name: &str, y: f64, x0: f64, x1: f64, left: bool) {
        let (sp, sn) = self.w.doc.break_symbols().expect("break points in the library");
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

/// Feed-in: supply -X0, main switch -Q1, rails L1 L2 L3 N PE to the right, control voltage 24 V DC
/// (-F1, power supply -T1) onto the rails L+ / M.
fn einspeisung(b: &mut Sheet) {
    b.text([220.0, 1104.0], "Netz 3x400/230 V, 50 Hz", 10.0);
    // own symbols (Firma Elektro): terminals, isolator, breaker 1LN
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
    // control voltage 24 V DC: breaker 1LN -F1 (below the rails), power supply 230 V AC / 24 V DC -T1
    let f = b.sym("FEF003", [360.0, 880.0], Some("-F1"));
    b.wire(&[[360.0, 1000.0], at(&f, "1")]);
    b.wire(&[[380.0, 940.0], at(&f, "3")]);
    let t = b.sym(kxsdk::library::plc::SUPPLY, [340.0, 820.0], Some("-T1"));
    b.wire(&[at(&f, "2"), at(&t, "L")]);
    b.wire(&[at(&f, "4"), at(&t, "N")]);
    let pe = at(&t, "PE");
    b.wire(&[pe, [pe[0], 920.0]]);
    // outputs: + (right) to L+, - to M below it, without crossing
    let (plus, minus) = (at(&t, "+"), at(&t, "-"));
    b.wire(&[plus, [plus[0], 700.0]]);
    b.wire(&[minus, [minus[0], 680.0]]);
    b.rail("L+", 700.0, plus[0], 1560.0, false);
    b.rail("M", 680.0, minus[0], 1560.0, false);
    let plus = [plus[0], 700.0];
    b.text([500.0, plus[1] + 6.0], "24 V DC", 10.0);
    b.finish();
}

/// PLC station: rails L+ / M and the CPU (device with slots, `MMod_K`), supply "+" on L+, "-" on M. Each card gets its own card sheet (`plc.sheet`), its reference is in the slot.
fn sps_station(b: &mut Sheet, lib: &Path) {
    b.rail("L+", 1054.0, 100.0, 1560.0, true);
    b.rail("M", 1034.0, 100.0, 1560.0, true);
    let typ = "PCD2.M4560";
    let id = kxsdk::library::plc::native_id(lib, typ).unwrap_or_else(|| panic!("symbol for {typ}"));
    let cpu = b.sym(&id, [300.0, 990.0], Some("-A1"));
    let m = crate::plant::plc::module_detail(typ).unwrap();
    let label = |name: &str| m.terminal(name).map(|t| t.label.trim().to_string()).unwrap_or_default();
    // one terminal per group (the others are bridged in the device): "+" and the "-" right above it, as in the user schematic
    let plus = cpu.iter().filter(|p| label(&p.0) == "+").max_by(|a, b| a.1[1].total_cmp(&b.1[1])).map(|p| p.1);
    let minus = plus.and_then(|pp| cpu.iter().filter(|p| label(&p.0) == "-" && p.1[1] > pp[1]).min_by(|a, b| a.1[1].total_cmp(&b.1[1])).map(|p| p.1));
    match (plus, minus) {
        (Some(pp), Some(mm)) => {
            // up past the tag on the left, "+" further out (does not cross the wire of "-")
            b.wire(&[pp, [pp[0] - 110.0, pp[1]], [pp[0] - 110.0, 1054.0]]);
            b.wire(&[mm, [mm[0] - 80.0, mm[1]], [mm[0] - 80.0, 1034.0]]);
        }
        _ => println!("{typ}: no supply terminals in the catalog"),
    }
    b.finish();
}

/// Field feeder motor 3~: motor protection switch -Q1, contactor -K1, terminals -X1, motor -M1; control 24 V DC with
/// PLC channel boxes: enable (relay output onto the contactor coil), running (auxiliary contact -K1), fault (-Q1).
fn feldabgang(b: &mut Sheet) {
    for (k, n) in ["L1", "L2", "L3", "N", "PE"].iter().enumerate() {
        b.rail(n, 1054.0 - 20.0 * k as f64, 120.0, 1560.0, true);
    }
    b.rail("L+", 934.0, 640.0, 1560.0, true);
    b.rail("M", 914.0, 640.0, 1560.0, true);
    // coil first: main contact and make contact take their places in the contact mirror only if it exists
    let coil = b.sym("schuetz", [840.0, 780.0], Some("-K1"));
    // power
    let q = b.sym("motorschutz", [200.0, 890.0], Some("-Q1"));
    for (k, i) in ["1", "3", "5"].iter().enumerate() {
        let p = at(&q, i);
        b.wire(&[[p[0], 1054.0 - 20.0 * k as f64], p]);
    }
    // main contact, 3-pole (as in the power sheets of the company)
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
    // control: enable through a relay output of the PLC (box on top, 2 terminals) onto the contactor coil
    let r = b.box_with(2, [720.0, 880.0], true, "Freigabe");
    b.wire(&[[at(&r, "0")[0], 934.0], at(&r, "0")]);
    let (no, a1) = (at(&r, "1"), at(&coil, "A1"));
    b.wire(&[no, [no[0], 904.0], [a1[0], 904.0], a1]);
    let a2 = at(&coil, "A2");
    b.wire(&[a2, [a2[0] + 50.0, a2[1]], [a2[0] + 50.0, 914.0]]);
    // feedback: running (make contact -K1), fault (make contact -Q1) onto one input each (box on top)
    for (x, id, tag, what) in [(1020.0, "schliesser", "-K1", "Betrieb"), (1220.0, "hilfskontakt.ueberstrom", "-Q1", "Störung")] {
        let c = b.sym(id, [x, 880.0], Some(tag));
        b.wire(&[[x, 934.0], c[0].1]);
        let di = b.box_with(1, [x, 800.0], true, what);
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
    let _firma = crate::docs::projdata::CompanyDirHere::enter(firm.clone());
    // the own electrical library must exist before opening (library list)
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
    let mut w = Workspace::open_ewf(&proj); // needs raw EWF session objects: the template sheets are drawn from the Schema_A3 sheet slots and saved as .ewd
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
        println!("template {}", p.display());
        w.export_pdf(&out.join(format!("{num}.pdf")), Some(num)).unwrap();
    }
    w.save().unwrap();
    println!("project for the visual check {}", proj.display());
}

/// Inserts the templates into another project (as "new sheet" does): title block, PLC takeover, references.
/// `VORLAGEN_FIRMA`, `VORLAGEN_ZIEL=<Projekt.ewf>` (is copied), `VORLAGEN_PROJEKT=<output folder>`.
#[test]
#[ignore]
fn insert_check() {
    let firm = PathBuf::from(std::env::var("VORLAGEN_FIRMA").expect("VORLAGEN_FIRMA"));
    let target = PathBuf::from(std::env::var("VORLAGEN_ZIEL").expect("VORLAGEN_ZIEL"));
    let out = PathBuf::from(std::env::var("VORLAGEN_PROJEKT").expect("VORLAGEN_PROJEKT")).join("einsetzen");
    let _firma = crate::docs::projdata::CompanyDirHere::enter(firm);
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
    let side = target.with_extension("kx.json");
    if side.exists() {
        std::fs::copy(&side, proj.with_extension("kx.json")).unwrap();
    }
    let mut w = Workspace::open_ewf(&proj); // needs an EWF project as the target: it checks the insertion of .ewd templates into the EWF PLC takeover (`plcdraw::on_open`)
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
            "PLC {} {} /{} cards {:?}",
            st.tag,
            st.head.typ,
            st.drawn,
            st.slots.iter().filter_map(|s| s.module.as_ref()).map(|m| format!("{} {} /{}", m.tag, m.info.typ, m.drawn)).collect::<Vec<_>>()
        );
    }
    println!("without channel {:?}", ov.loose.iter().map(|b| format!("/{}", b.lage)).collect::<Vec<_>>());
}
