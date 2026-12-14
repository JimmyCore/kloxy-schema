//! Plant model: which aggregates a project has (`=H12 PU001 Heizgruppenpumpe`).
//!
//! The model keeps only the **identity** of an aggregate: plant, AKS code, number, name, the link
//! to the catalog and its own parameter values. *Where* the aggregate appears in the schema is
//! never stored. It is looked up on demand from the column titles (`locations`), so Ctrl+Z, edits
//! in EWF or a moved sheet cannot make the model and the schema drift apart.
//! A number, once given, is never given again (the model remembers it, also for removed ones).
//!
//! A kloxy project keeps it in `plant.json`, an EWF project in its sidecar (`KProject::plant`), never in the `.ewf`.
//! What needs the catalog is added to the types of `kxmodel::plant` here.

use crate::plant::sheets;
use crate::sync::SyncStore;
use kxcatalog::{AggregateType, Catalog, ExpectedPoint, Status};
pub use kxmodel::plant::{plant_key, Aggregate, PlantModel};
use std::collections::BTreeMap;

/// What an aggregate needs the catalog for.
pub trait AggregateCatalog {
    /// Target data points from the catalog (empty when the type is unknown).
    fn expected_points<'a>(&self, cat: &'a Catalog) -> Vec<ExpectedPoint<'a>>;
    /// State of the link to the catalog.
    fn link<'a>(&self, cat: &'a Catalog) -> Link<'a>;
}

impl AggregateCatalog for Aggregate {
    fn expected_points<'a>(&self, cat: &'a Catalog) -> Vec<ExpectedPoint<'a>> {
        cat.aggregate_type(&self.type_id).map(|t| t.expected_points(&self.params)).unwrap_or_default()
    }

    fn link<'a>(&self, cat: &'a Catalog) -> Link<'a> {
        if self.type_id.is_empty() {
            return Link::Unlinked;
        }
        let Some(t) = cat.aggregate_type(&self.type_id) else { return Link::Missing };
        if t.meta.status == Status::Deprecated {
            return Link::Deprecated { ty: t, successor: t.meta.successor.as_deref().and_then(|s| cat.aggregate_type(s)) };
        }
        if t.meta.version > self.type_seen {
            return Link::Newer { ty: t, seen: self.type_seen };
        }
        Link::Ok(t)
    }
}

/// How an aggregate stands to its catalog entry.
#[derive(Clone, Debug, PartialEq)]
pub enum Link<'a> {
    Ok(&'a AggregateType),
    /// the catalog entry was changed since the project last saw it (`cat.changes(id, seen)` tells what)
    Newer {
        ty: &'a AggregateType,
        seen: u32,
    },
    Deprecated {
        ty: &'a AggregateType,
        successor: Option<&'a AggregateType>,
    },
    /// type id set, but not in the catalog (catalog offline or entry gone)
    Missing,
    /// no catalog type (taken over from a schema)
    Unlinked,
}

/// What the plant model needs the catalog for.
pub trait PlantCatalog {
    /// Adds an aggregate of a catalog type with the next free number. Returns its id.
    fn add(&mut self, anl: &str, ty: &AggregateType, name: &str, params: BTreeMap<String, String>, schema_tags: &[String]) -> u32;
    /// Marks the catalog version as seen (after the schema was brought up to date).
    fn mark_seen(&mut self, id: u32, cat: &Catalog);
}

impl PlantCatalog for PlantModel {
    fn add(&mut self, anl: &str, ty: &AggregateType, name: &str, params: BTreeMap<String, String>, schema_tags: &[String]) -> u32 {
        let num = self.next_num(anl, &ty.code, schema_tags);
        self.insert(anl, &ty.code, &num, name, &ty.meta.id, ty.meta.version, params)
    }

    fn mark_seen(&mut self, id: u32, cat: &Catalog) {
        if let Some(a) = self.get_mut(id) {
            if let Some(t) = cat.aggregate_type(&a.type_id) {
                a.type_seen = t.meta.version;
            }
        }
    }
}

/// `PU001 Pumpe` → (`PU`, `001`, `Pumpe`). Two capital letters, one to four digits, then end or blank.
pub fn parse_title(title: &str) -> Option<(String, String, String)> {
    let t = title.trim();
    let code: String = t.chars().take(2).collect();
    if code.chars().count() != 2 || !code.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let rest = &t[2..];
    let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if num.is_empty() || num.len() > 4 {
        return None;
    }
    let tail = &rest[num.len()..];
    if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
        return None;
    }
    Some((code, num, tail.trim().to_string()))
}

/// A place in the schema where an aggregate's column title stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Location {
    pub page: i64,
    pub column: i64,
    /// centre of the title text on the page
    pub at: [f64; 2],
}

/// Pages of a plant.
pub(crate) fn plant_pages<S: SyncStore + ?Sized>(s: &S, anl: &str) -> Vec<i64> {
    let anl = plant_key(anl);
    sheets::page_groups(s).into_iter().filter(|g| plant_key(&g.anl) == anl).flat_map(|g| g.pages).map(|p| p.0).collect()
}

/// Tags (`PU001`) found in the column titles of a plant's pages.
pub fn schema_tags<S: SyncStore + ?Sized>(s: &S, anl: &str) -> Vec<String> {
    let mut v = Vec::new();
    for n in plant_pages(s, anl) {
        for f in sheets::page_functions(s, n) {
            if let Some((c, n, _)) = parse_title(&f.title) {
                v.push(format!("{c}{n}"));
            }
        }
    }
    v
}

/// Where the aggregate's title stands: all pages of its plant, matching the tag (the name may differ).
pub fn locations<S: SyncStore + ?Sized>(s: &S, a: &Aggregate) -> Vec<Location> {
    let tag = a.tag();
    let mut v = Vec::new();
    for page in plant_pages(s, &a.anl) {
        for f in sheets::page_functions(s, page) {
            if parse_title(&f.title).map(|(c, n, _)| format!("{c}{n}") == tag).unwrap_or(false) {
                v.push(Location { page, column: f.column, at: f.at });
            }
        }
    }
    v
}

/// An aggregate found in the schema that the model does not know yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    pub anl: String,
    pub code: String,
    pub num: String,
    pub name: String,
    /// catalog type with this AKS code, if there is one
    pub type_id: Option<String>,
    pub pages: Vec<i64>,
}

/// Looks for column titles in the style `PU001 Pumpe` that are not in the model yet.
/// Changes nothing: the person confirms (`adopt`).
pub fn scan<S: SyncStore + ?Sized>(s: &S, model: &PlantModel, cat: Option<&Catalog>) -> Vec<Proposal> {
    let mut out: Vec<Proposal> = Vec::new();
    for g in sheets::page_groups(s) {
        let anl = plant_key(&g.anl);
        for (n, _) in &g.pages {
            for f in sheets::page_functions(s, *n) {
                let Some((code, num, name)) = parse_title(&f.title) else { continue };
                if model.find_tag(&anl, &format!("{code}{num}")).is_some() {
                    continue;
                }
                match out.iter_mut().find(|p| p.anl == anl && p.code == code && p.num == num) {
                    Some(p) => {
                        if !p.pages.contains(n) {
                            p.pages.push(*n);
                        }
                        if p.name.is_empty() {
                            p.name = name;
                        }
                    }
                    None => out.push(Proposal { type_id: cat.and_then(|c| c.type_for_code(&code)).map(|t| t.meta.id.clone()), anl: anl.clone(), code, num, name, pages: vec![*n] }),
                }
            }
        }
    }
    out
}

/// Takes the proposals over into the model, with their number as written in the schema. Returns how many.
pub fn adopt(model: &mut PlantModel, cat: Option<&Catalog>, props: &[Proposal]) -> usize {
    let mut n = 0;
    for p in props {
        if model.find_tag(&p.anl, &format!("{}{}", p.code, p.num)).is_some() {
            continue;
        }
        let seen = p.type_id.as_deref().and_then(|id| cat.and_then(|c| c.aggregate_type(id))).map(|t| t.meta.version).unwrap_or(0);
        model.insert(&p.anl, &p.code, &p.num, &p.name, p.type_id.as_deref().unwrap_or(""), seen, BTreeMap::new());
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxcatalog::Author;

    fn pump() -> AggregateType {
        kxcatalog::seed::default_types().into_iter().find(|t| t.code == "PU").unwrap()
    }

    fn catalog(name: &str) -> (std::path::PathBuf, Catalog) {
        let d = std::env::temp_dir().join(format!("kxsdk-plant-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Catalog::init_with_seed(&d, &Author("Test".into())).unwrap();
        let c = Catalog::open(&d);
        (d, c)
    }

    #[test]
    fn titles_are_parsed_like_the_aggregate_dialog_writes_them() {
        assert_eq!(parse_title("PU001 Pumpe"), Some(("PU".into(), "001".into(), "Pumpe".into())));
        assert_eq!(parse_title("  TF12 Vorlauf  Nord "), Some(("TF".into(), "12".into(), "Vorlauf  Nord".into())));
        assert_eq!(parse_title("VE001"), Some(("VE".into(), "001".into(), String::new())));
        for no in ["Steuersicherung", "pu001 Pumpe", "P001", "PU Pumpe", "PU12345 x", "PU001x", "", "PÜ001"] {
            assert_eq!(parse_title(no), None, "{no:?}");
        }
        let mut m = PlantModel::default();
        let id = m.add("=H12", &pump(), "Heizgruppenpumpe", BTreeMap::new(), &[]);
        assert_eq!(m.get(id).unwrap().title(), "PU001 Heizgruppenpumpe");
        assert_eq!(parse_title(&m.get(id).unwrap().title()).unwrap().0, "PU");
    }

    #[test]
    fn numbers_run_per_plant_and_code_and_are_never_reused() {
        let mut m = PlantModel::default();
        let p = pump();
        let a = m.add("H12", &p, "Pumpe 1", BTreeMap::new(), &[]);
        let b = m.add("H12", &p, "Pumpe 2", BTreeMap::new(), &[]);
        let c = m.add("H13", &p, "Pumpe 1", BTreeMap::new(), &[]);
        assert_eq!((m.get(a).unwrap().tag(), m.get(b).unwrap().tag(), m.get(c).unwrap().tag()), ("PU001".into(), "PU002".into(), "PU001".into()));
        // removing the last one does not free its number
        m.remove(b).unwrap();
        assert_eq!(m.next_num("H12", "PU", &[]), "003");
        // tags that are already in the schema count too
        assert_eq!(m.next_num("H12", "PU", &["PU007".into(), "VE009".into(), "PUxx".into()]), "008");
        // another code starts at 001
        assert_eq!(m.next_num("H12", "VE", &[]), "001");
        // ids are unique, also after a removal
        let d = m.add("H12", &p, "x", BTreeMap::new(), &[]);
        assert!(![a, b, c].contains(&d));
        assert_eq!(m.get(d).unwrap().num, "003");
    }

    #[test]
    fn a_chosen_number_is_refused_when_taken() {
        let mut m = PlantModel::default();
        let id = m.add_numbered("=H12", "PU", "005", "Pumpe", "aggr.pu", 1, BTreeMap::new()).unwrap();
        assert_eq!(m.get(id).unwrap().tag(), "PU005");
        assert_eq!(m.add_numbered("H12", "PU", "005", "doppelt", "", 0, BTreeMap::new()), None);
        // same tag in another plant is fine; an entry without catalog type is allowed
        assert!(m.add_numbered("H13", "PU", "005", "Pumpe", "", 0, BTreeMap::new()).is_some());
        assert_eq!(m.next_num("H12", "PU", &[]), "006");
    }

    #[test]
    fn find_and_list_ignore_the_equal_sign() {
        let mut m = PlantModel::default();
        m.add("=H12", &pump(), "P", BTreeMap::new(), &[]);
        assert!(m.find_tag("H12", "PU001").is_some() && m.find_tag(" =H12 ", "PU001").is_some());
        assert!(m.find_tag("H13", "PU001").is_none());
        assert_eq!(m.of_plant("=H12").count(), 1);
    }

    #[test]
    fn model_roundtrips_and_old_files_load() {
        let mut m = PlantModel::default();
        let mut params = BTreeMap::new();
        params.insert("drive".to_string(), "fu".to_string());
        let id = m.add("H12", &pump(), "Pumpe", params, &[]);
        m.remove(m.aggregates[0].id);
        m.add("H12", &pump(), "Pumpe", BTreeMap::new(), &[]);
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<PlantModel>(&json).unwrap(), m);
        assert_eq!(serde_json::from_str::<PlantModel>("{}").unwrap(), PlantModel::default());
        let _ = id;
    }

    #[test]
    fn expected_points_follow_the_aggregates_own_parameters() {
        let (d, c) = catalog("points");
        let ty = c.type_for_code("PU").unwrap().clone();
        let mut m = PlantModel::default();
        let direct = m.add("H12", &ty, "Pumpe", BTreeMap::new(), &[]);
        let mut fu = BTreeMap::new();
        fu.insert("drive".to_string(), "fu".to_string());
        let with_fu = m.add("H12", &ty, "Pumpe FU", fu, &[]);
        let codes = |id: u32| m.get(id).unwrap().expected_points(&c).iter().map(|p| p.code.clone()).collect::<Vec<_>>();
        assert_eq!(codes(direct), vec!["S01", "B01", "A01", "B02"]);
        assert_eq!(codes(with_fu), vec!["S01", "B01", "A01", "B02", "Y01", "X01"]);
        // an aggregate without a catalog type has no target points
        m.get_mut(direct).unwrap().type_id.clear();
        assert!(m.get(direct).unwrap().expected_points(&c).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn link_tells_what_happened_to_the_catalog_entry() {
        let (d, mut c) = catalog("link");
        let who = Author("Test".into());
        let ty = c.type_for_code("PU").unwrap().clone();
        let mut m = PlantModel::default();
        let id = m.add("H12", &ty, "Pumpe", BTreeMap::new(), &[]);
        assert!(matches!(m.get(id).unwrap().link(&c), Link::Ok(_)));
        // somebody changes the catalog entry
        let mut t = c.aggregate_type("aggr.pu").unwrap().clone();
        t.note = "neu".into();
        c.save_type(t, Some(1), &who, "Hinweis").unwrap();
        match m.get(id).unwrap().link(&c) {
            Link::Newer { seen, ty } => assert_eq!((seen, ty.meta.version), (1, 2)),
            other => panic!("{other:?}"),
        }
        assert_eq!(c.changes("aggr.pu", 1).len(), 1);
        m.mark_seen(id, &c);
        assert!(matches!(m.get(id).unwrap().link(&c), Link::Ok(_)));
        // deprecated, with and without a successor
        c.set_type_status("aggr.pu", Status::Deprecated, Some("aggr.ve".into()), &who).unwrap();
        match m.get(id).unwrap().link(&c) {
            Link::Deprecated { successor, .. } => assert_eq!(successor.unwrap().code, "VE"),
            other => panic!("{other:?}"),
        }
        // an entry that is not there (catalog at another place) and one never linked
        m.get_mut(id).unwrap().type_id = "aggr.weg".into();
        assert_eq!(m.get(id).unwrap().link(&c), Link::Missing);
        m.get_mut(id).unwrap().type_id.clear();
        assert_eq!(m.get(id).unwrap().link(&c), Link::Unlinked);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scan_finds_titles_and_adopt_keeps_their_numbers() {
        let (_b, mut s) = crate::testutil::open_sample("plant_scan");
        let (d, c) = catalog("scan");
        // a plant with two aggregates, written the way the aggregate dialog does it
        let page = s.page_list().iter().map(|p| p.0).find(|n| sheets::columns(&s, *n).is_some()).expect("sample has a page with columns");
        let anl = plant_key(&s.page_settings(page).unwrap().anl);
        sheets::add_function_title(&mut s, page, 1, "PU003 Ladepumpe");
        sheets::add_function_title(&mut s, page, 2, "TF007");
        sheets::add_function_title(&mut s, page, 3, "Steuersicherung");
        let mut model = PlantModel::default();
        let found = scan(&s, &model, Some(&c));
        let mine: Vec<&Proposal> = found.iter().filter(|p| p.anl == anl && (p.num == "003" || p.num == "007")).collect();
        assert_eq!(mine.len(), 2, "{found:?}");
        let pu = mine.iter().find(|p| p.code == "PU").unwrap();
        assert_eq!((pu.name.as_str(), pu.type_id.as_deref(), pu.pages.clone()), ("Ladepumpe", Some("aggr.pu"), vec![page]));
        assert!(!found.iter().any(|p| p.name == "Steuersicherung" || p.code == "ST"));
        // numbers of the schema survive; the next new one comes after them
        let n = adopt(&mut model, Some(&c), &found);
        assert_eq!(n, found.len());
        assert_eq!(model.find_tag(&anl, "PU003").unwrap().name, "Ladepumpe");
        assert_eq!(model.next_num(&anl, "PU", &[]), "004");
        // a second scan finds nothing new, a second adopt adds nothing
        assert!(scan(&s, &model, Some(&c)).is_empty());
        assert_eq!(adopt(&mut model, Some(&c), &found), 0);
        // the aggregate is found again in the schema
        let loc = locations(&s, model.find_tag(&anl, "PU003").unwrap());
        assert_eq!(loc.iter().map(|l| (l.page, l.column)).collect::<Vec<_>>(), vec![(page, 1)]);
        assert!(schema_tags(&s, &anl).contains(&"TF007".to_string()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_renamed_column_title_is_still_the_same_aggregate() {
        let (_b, mut s) = crate::testutil::open_sample("plant_rename");
        let page = s.page_list().iter().map(|p| p.0).find(|n| sheets::columns(&s, *n).is_some()).expect("sample has a page with columns");
        let anl = plant_key(&s.page_settings(page).unwrap().anl);
        let mut m = PlantModel::default();
        let id = m.add(&anl, &pump(), "Pumpe", BTreeMap::new(), &[]);
        // somebody wrote another name behind the tag in EWF
        sheets::add_function_title(&mut s, page, 1, "PU001 Umwälzpumpe Nord");
        assert_eq!(locations(&s, m.get(id).unwrap()).len(), 1);
        assert!(scan(&s, &m, None).iter().all(|p| p.code != "PU" || p.num != "001"), "known tag is not proposed again");
    }
}
