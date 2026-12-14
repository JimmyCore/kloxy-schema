//! Controllers and their channels, controller patterns, the plan of a channel assignment and the I/O table.

use kxewf::session::Session;
use kxplant::io as pio;
use kxsdk::project::sidecar::KProject;

/// Runs `f` with the wiring of the session.
fn with_wiring<T>(s: &mut Session, f: impl FnOnce(&pio::Wiring) -> T) -> T {
    let pot = s.potentials().unwrap();
    let devs = s.devices();
    let tag_of = |p: kxmodel::PlacementId, page: i64| s.tag_of(p, page);
    f(&pio::Wiring { pot: &pot, devs: &devs, tag_of: &tag_of })
}

fn open(tag: &str) -> (kxtest::Projekt, Session) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    (p, s)
}

#[test]
fn patterns_are_added_renamed_and_removed_case_blind() {
    let mut own: Vec<String> = Vec::new();
    assert!(pio::add_pattern(&mut own, " ").is_err());
    assert!(pio::add_pattern(&mut own, "-A1").unwrap());
    assert!(!pio::add_pattern(&mut own, "-a1").unwrap(), "twice is nothing to do");
    assert!(pio::rename_pattern(&mut own, "-A9", "-A2").unwrap_err().contains("Festgelegt: -A1"));
    pio::add_pattern(&mut own, "DDC").unwrap();
    assert!(pio::rename_pattern(&mut own, "-A1", "ddc").unwrap_err().contains("schon festgelegt"));
    pio::rename_pattern(&mut own, "-a1", "-A2").unwrap();
    assert_eq!(own, ["-A2", "DDC"]);
    pio::remove_pattern(&mut own, "ddc").unwrap();
    assert!(pio::remove_pattern(&mut own, "ddc").is_err());
    assert_eq!(own, ["-A2"]);
    // patterns of the project file, otherwise the defaults
    assert!(!pio::patterns(None).is_empty());
    let kp = KProject { controllers: own.clone(), ..Default::default() };
    assert_eq!(pio::patterns(Some(&kp)), own);
}

#[test]
fn a_pattern_matches_a_name_part_or_the_tag() {
    let pats = vec!["DDC".to_string(), "-A1".to_string()];
    assert!(pio::pattern_matches("DDC Regler", "-K9", &pats));
    assert!(pio::pattern_matches("Relais", "A1", &pats));
    assert!(!pio::pattern_matches("Relais", "-A11", &pats));
    assert!(!pio::pattern_matches("Relais", "-K1", &[String::new()]));
}

#[test]
fn controllers_of_the_sample_list_their_channels_in_natural_order() {
    let (_p, mut s) = open("kxplant-io-controllers");
    let pats = pio::patterns(None);
    let list = with_wiring(&mut s, |w| pio::controllers(w, &pats));
    for c in &list {
        let pins: Vec<&str> = c.channels.iter().map(|k| k.pin.as_str()).collect();
        let mut sorted = c.channels.clone();
        sorted.sort_by_key(|k| (k.pin.trim_end_matches(|ch: char| ch.is_ascii_digit()).to_string(), k.pin.trim_start_matches(|ch: char| !ch.is_ascii_digit()).parse::<u32>().unwrap_or(0)));
        assert_eq!(pins, sorted.iter().map(|k| k.pin.as_str()).collect::<Vec<_>>(), "{}", c.tag);
        assert!(c.counts.iter().all(|k| k.used <= k.total && k.total > 0));
        assert!(c.channels.iter().all(|k| pio::channel_kind(&k.pin) == k.kind));
    }
    let msg = pio::controllers_message(&[], &list);
    assert!(msg.starts_with("Keine eigenen Steuergeräte festgelegt"), "{msg}");
    assert!(pio::controllers_message(&["-A1".into()], &[]).contains("Kein Gerät mit Kanälen passt dazu."));
    assert_eq!(pio::channel_kind("AI3"), "AI");
    assert_eq!(pio::channel_kind("24V"), "");
}

#[test]
fn an_assignment_is_checked_before_anything_is_drawn() {
    let (_p, mut s) = open("kxplant-io-assign");
    let pats = pio::patterns(None);
    let plan = |s: &mut Session, c: &str, k: &str, d: &str| with_wiring(s, |w| pio::plan_assign(w, &pats, c, k, d, "").unwrap_err());
    assert!(plan(&mut s, "", "DI1", "-B1").starts_with("Kanal angeben"));
    assert!(plan(&mut s, "-A1", "DI1", "").starts_with("Gerät angeben"));
    assert!(plan(&mut s, "-A1", "24V", "-B1").contains("ist kein Kanal-Anschluss"));
    assert!(plan(&mut s, "-GIBTSNICHT", "DI1", "-B1").contains("gibt es nicht"));
    assert!(with_wiring(&mut s, |w| pio::find_syms(w, "-GIBTSNICHT", false)).is_empty());
}

#[test]
fn the_io_table_has_one_row_per_data_point() {
    let (_p, mut s) = open("kxplant-io-table");
    let pats = pio::patterns(None);
    let pts = pio::data_points(&mut s, &pats).unwrap();
    let t = pio::io_table(&pts, &KProject::default());
    assert_eq!(t.headers.len(), 7);
    assert_eq!(t.widths.len(), 7);
    assert_eq!(t.rows.len(), pts.len());
    assert!(t.rows.iter().all(|r| r.len() == 7));
}
