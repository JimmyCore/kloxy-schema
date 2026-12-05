//! Rows of copies: pasted terminals get the next free numbers of their strip.

mod common;
use common::*;
use msformat::project::rec_index;
use msformat::session::Session;

/// First page with a numbered terminal: (page, object index of its Symb, sym id).
fn find_terminal(s: &mut Session) -> Option<(i64, usize, i64)> {
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    for n in pages {
        s.ensure_loaded(n).ok()?;
        let doc = s.doc(n)?;
        let p = s.project()?;
        for (i, o) in doc.objects.iter().enumerate() {
            if o.raw_kind() != "Symb" {
                continue;
            }
            let Some(id) = o.raw_int("sym").filter(|x| *x > 0) else { continue };
            let Some(r) = p.sym(id) else { continue };
            let numbered = r.get_all("ans").next().map(|l| l.value_str().trim().parse::<i64>().is_ok()).unwrap_or(false);
            if r.get_str("kind").unwrap_or_default().ends_with("Kle_X") && numbered && r.get_str("ken").is_some() {
                return Some((n, i, id));
            }
        }
    }
    None
}

fn strip_max(s: &Session, ken: i64) -> i64 {
    s.project()
        .unwrap()
        .symbols()
        .filter(|r| r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) == Some(ken))
        .flat_map(|r| r.get_all("ans").map(|l| l.value_str().trim().parse::<i64>().unwrap_or(0)).collect::<Vec<_>>())
        .max()
        .unwrap_or(0)
}

#[test]
fn pasted_terminals_count_on() {
    let Some((_b, dir)) = setup("array1") else { return };
    let mut s = Session::open(&dir).unwrap();
    let (page, idx, id) = find_terminal(&mut s).expect("a numbered terminal in the sample");
    let ken: i64 = s.project().unwrap().sym(id).unwrap().get_str("ken").unwrap().trim().parse().unwrap();
    let max = strip_max(&s, ken);
    let clip = s.copy(page, &[eid(&s, page, idx)]).unwrap();
    // three copies in a row, each numbered right after pasting
    let mut names = Vec::new();
    for k in 1..=3 {
        let r = s.paste(page, &clip, 0.0, -40.0 * k as f64).unwrap();
        assert_eq!(s.number_pasted_terminals(page, r.clone()), 1);
        let doc = s.doc(page).unwrap();
        let new_id = doc.objects[r.clone()].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).unwrap();
        let on_page = doc.objects[r].iter().find(|o| o.raw_kind() == "sAns").and_then(|o| o.text()).unwrap();
        let in_main = s.project().unwrap().symbols().find(|r| rec_index(r) == new_id).and_then(|r| r.get_all("ans").next().map(|l| l.value_str().trim().to_string())).unwrap();
        assert_eq!(on_page.trim(), in_main, "page and main.ewm agree");
        names.push(in_main);
    }
    assert_eq!(names, vec![(max + 1).to_string(), (max + 2).to_string(), (max + 3).to_string()]);
    s.save().unwrap();
    verify(&dir, 0);
}

/// Kennung des Objekts an Platz `i` (die Tests zählen Plätze).
fn eid(s: &msformat::session::Session, page: i64, i: usize) -> kxmodel::ElementId {
    kxmodel::ElementId::from_u32(s.doc(page).unwrap().ids()[i])
}
