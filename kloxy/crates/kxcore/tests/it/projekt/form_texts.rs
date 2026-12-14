//! The fixed texts of the forms in translation, on a kloxy project and on its EWF original.

use kxcore::{exec, Workspace};

fn pair(tag: &str) -> (Workspace, Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    (ewf, k, p)
}

/// The fixed texts of the forms of every sheet.
fn fixed(w: &Workspace) -> Vec<(i64, Vec<String>)> {
    w.doc
        .page_nums()
        .into_iter()
        .map(|n| {
            let m = w.doc.model(n).unwrap();
            let mut t: Vec<String> = m.form_items.iter().filter(|f| f.kind == kxmodel::FormKind::Other).filter_map(|f| f.text.clone()).collect();
            t.sort();
            (n, t)
        })
        .collect()
}

/// The texts a sheet draws.
fn drawn(w: &mut Workspace, num: i64) -> Vec<String> {
    w.doc
        .page_items(num)
        .iter()
        .filter_map(|i| match &i.prim {
            kxmodel::draw::Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn fixed_form_texts_are_translated_and_drawn_on_a_kloxy_schematic_as_on_its_original() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, p) = pair("kxs-form-texts");
    let before = fixed(&k);
    assert_eq!(before, fixed(&ewf));
    let word = before.iter().flat_map(|b| b.1.iter()).find(|t| t.chars().count() > 3 && t.chars().all(char::is_alphabetic)).cloned().expect("a fixed form text");
    let table = p.dir().join("Texte_zz.txt");
    std::fs::write(&table, format!("Zweitsprache\n\n*{word}\n>Translated\n")).unwrap();
    let arg = format!("sprache={}", table.display());
    let num = k.doc.page_nums()[0];
    assert!(drawn(&mut k, num).contains(&word), "the form draws {word}");
    for w in [&mut ewf, &mut k] {
        let r = kxcore::exec_arg(w, "proj.translate", Some(&arg));
        assert!(r.ok && r.message.contains("übersetzt"), "{}", r.message);
    }
    let after = fixed(&k);
    assert_eq!(after, fixed(&ewf), "the same fixed texts on every sheet");
    assert!(after.iter().all(|a| a.1.contains(&"Translated".to_string()) && !a.1.contains(&word)));
    let shown = drawn(&mut k, num);
    assert!(shown.contains(&"Translated".to_string()) && !shown.contains(&word), "the form draws the translation");
    assert!(exec(&mut k, "edit.undo").ok);
    assert_eq!(fixed(&k), before);
    assert!(drawn(&mut k, num).contains(&word));
    assert!(!k.flags().can_undo, "one step");
    // kept by saving
    assert!(exec(&mut k, "edit.redo").ok);
    assert!(exec(&mut k, "file.save").ok);
    let mut again = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert_eq!(fixed(&again), after);
    assert!(drawn(&mut again, num).contains(&"Translated".to_string()));
}
