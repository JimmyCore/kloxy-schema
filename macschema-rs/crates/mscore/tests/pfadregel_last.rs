//! Belastung der Kennzeichnung „Nach Pfad“ (Etappe 3): mit eingeschalteter Regel viele Symbole setzen, verschieben,
//! löschen, rückgängig und wiederholen. Nichts darf abstürzen (ein Absturz im Kern lässt danach jedes Setzen hängen),
//! jedes Setzen muss ein Gerät ergeben, und die Kennzeichen bleiben eindeutig.

use mscore::{exec, exec_arg, InputEv, Workspace};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const PAGE: i64 = 12;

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
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
    if !src.exists() {
        return None;
    }
    // nicht im Temp-Ordner: dort sperrt auf manchen Rechnern ein Scanner das Umbenennen
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/testlauf/pfadregel-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let dst = dir.join("Schema_A3.ewf");
    copy_dir(&src, &dst);
    Some(Workspace::open(&dst))
}

fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page: PAGE, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

fn symbs(w: &Workspace) -> usize {
    w.session.as_ref().unwrap().doc(PAGE).unwrap().objects.iter().filter(|o| o.raw_kind() == "Symb").count()
}

/// Kennzeichen-Datensätze mit gleichem Text, Anlage und Ort wären für das Format dasselbe Gerät.
fn duplicate_tags(w: &Workspace) -> Vec<String> {
    let p = w.session.as_ref().unwrap().project().unwrap();
    let mut seen: HashMap<(String, String, String), usize> = HashMap::new();
    // Abbruchstellen tragen das Kennzeichen ihres Herkunftsgeräts in eigenen Datensätzen: das ist so gewollt
    for r in p.kens().filter(|r| !r.get_str("kind").is_some_and(|k| k.contains("Abb"))) {
        let k = (r.get_str("txt").unwrap_or_default().trim().to_string(), r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default());
        *seen.entry(k).or_default() += 1;
    }
    seen.into_iter().filter(|(k, n)| *n > 1 && !k.0.is_empty()).map(|(k, n)| format!("{} ×{n}", k.0)).collect()
}

#[test]
fn many_symbols_with_path_rule_never_break_placing() {
    let Some(mut w) = open("setzen") else { return };
    let r = exec_arg(&mut w, "proj.tagrule", Some("pfad"));
    assert!(r.ok, "{}", r.message);
    let names = ["schliesser", "öffner", "motor", "spule", "sicherung", "klemme", "lampe", "taster", "schütz", "relais"];
    let mut placed = 0;
    let mut tried = Vec::new();
    for (k, name) in names.iter().cycle().take(30).enumerate() {
        let Some(id) = w.book.search(name, false, 5).first().map(|h| h.id.clone()) else { continue };
        let r = exec_arg(&mut w, "tool.place", Some(&id));
        assert!(r.ok, "{name}: {}", r.message);
        // über das Blatt verteilt, auch in dieselben Pfade (Index .1/.2) und an Pfadgrenzen
        let x = 120.0 + (k as f64 * 137.0) % 1400.0;
        let y = 300.0 + (k as f64 * 53.0) % 600.0;
        let before = symbs(&w);
        w.input(ev("move", x, y));
        let out = w.input(ev("down", x, y));
        let _ = out;
        let after = symbs(&w);
        tried.push(format!("{name} @ {x:.0},{y:.0}: {} → {}", before, after));
        assert!(after > before, "Symbol {name} ({id}) wurde nicht gesetzt: {}\n{}", out.message, tried.join("\n"));
        placed += 1;
        exec(&mut w, "tool.cancel");
        assert!(duplicate_tags(&w).is_empty(), "doppelte Kennzeichen nach {name}: {:?}", duplicate_tags(&w));
        // jedes dritte: zurück und wieder vor
        if k % 3 == 2 {
            assert!(w.undo());
            assert!(w.redo());
            w.follow_pending();
        }
    }
    assert!(placed >= 20, "zu wenige Symbole gefunden: {placed}");
    // das zuletzt gesetzte Gerät löschen, dann alles rückgängig
    let r = exec(&mut w, "mod.delete");
    assert!(r.ok || !r.message.is_empty());
    while w.undo() {}
    w.follow_pending();
    assert!(duplicate_tags(&w).is_empty(), "{:?}", duplicate_tags(&w));
}
