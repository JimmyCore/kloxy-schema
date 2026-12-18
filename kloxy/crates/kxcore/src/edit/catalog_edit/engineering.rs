//! The engineering catalog editor checks exactly the version submitted for saving.
use kxcatalog::{
    repository::{CatalogEditor, CompanyCatalog},
    DeviceProfile, PlantType, Severity,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Deserialize, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum Entry {
    Plant(PlantType),
    Profile(DeviceProfile),
}

pub fn entries() -> Value {
    let cat = kxcatalog::store::company(&super::access::dir_or_default(None));
    json!({"plants":cat.plant_templates(),"profiles":cat.profiles(),"types":cat.offered_types().iter().map(|t|&t.meta.id).collect::<Vec<_>>()})
}

pub fn check(entry: Entry, save: bool) -> Result<Value, String> {
    let mut cat = kxcatalog::store::company(&super::access::dir_or_default(None));
    let issues = match &entry {
        Entry::Plant(p) => cat.validate_plant(p),
        Entry::Profile(p) => kxcatalog::check::check_profile(p),
    };
    let errors = issues.iter().any(|i| i.severity == Severity::Error);
    let mut version = None;
    if save && !errors {
        if !crate::users::may(crate::users::Role::Catalog) {
            return Err("Keine Berechtigung für die Katalogpflege.".into());
        }
        let who = super::author();
        let expected = |v| (v > 0).then_some(v);
        version = Some(
            match entry {
                Entry::Plant(p) => {
                    let v = expected(p.meta.version);
                    cat.save_plant(p, v, &who)
                }
                Entry::Profile(p) => {
                    let v = expected(p.meta.version);
                    cat.save_profile(p, v, &who)
                }
            }
            .map_err(|e| e.to_string())?,
        );
    }
    Ok(json!({"errors":errors,"issues":issues.iter().map(|i|&i.text).collect::<Vec<_>>(),"version":version}))
}
