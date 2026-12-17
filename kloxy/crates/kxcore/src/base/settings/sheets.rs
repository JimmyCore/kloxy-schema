//! The sheet types of the company: the form each type of sheet takes and the document class code it suggests. The company
//! profile keeps both in one list of rules; the settings see them as two tables by the name of the type.

use crate::workspace::Document;
use kxmodel::form::SheetType;
use kxsdk::api::standard::company::{CompanyProfile, SheetTypeRule};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The name a type is stored under.
pub fn type_key(t: SheetType) -> String {
    serde_json::to_value(t).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// The sheet type of a stored name.
pub fn type_of_key(key: &str) -> Option<SheetType> {
    SheetType::ALL.into_iter().find(|t| type_key(*t) == key.trim())
}

pub(super) fn forms_of(p: &CompanyProfile) -> BTreeMap<String, PathBuf> {
    p.sheet_types.iter().filter_map(|r| Some((type_key(r.sheet), r.form.clone()?))).collect()
}

pub(super) fn dccs_of(p: &CompanyProfile) -> BTreeMap<String, String> {
    p.sheet_types.iter().filter(|r| !r.dcc.trim().is_empty()).map(|r| (type_key(r.sheet), r.dcc.clone())).collect()
}

/// Rebuilds the rules from the two tables; a type with neither a form nor a code has no rule.
fn rebuild(p: &mut CompanyProfile, forms: &BTreeMap<String, PathBuf>, dccs: &BTreeMap<String, String>) {
    p.sheet_types = SheetType::ALL
        .into_iter()
        .filter_map(|t| {
            let key = type_key(t);
            let rule = SheetTypeRule { sheet: t, form: forms.get(&key).filter(|f| !f.as_os_str().is_empty()).cloned(), dcc: dccs.get(&key).cloned().unwrap_or_default() };
            (rule.form.is_some() || !rule.dcc.trim().is_empty()).then_some(rule)
        })
        .collect();
}

pub(super) fn set_forms(p: &mut CompanyProfile, v: Option<BTreeMap<String, PathBuf>>) {
    let dccs = dccs_of(p);
    rebuild(p, &v.unwrap_or_default(), &dccs);
}

pub(super) fn set_dccs(p: &mut CompanyProfile, v: Option<BTreeMap<String, String>>) {
    let forms = forms_of(p);
    rebuild(p, &forms, &v.unwrap_or_default());
}

/// The document class code a sheet of type `t` suggests: the company's, else the usual one of the type.
pub fn dcc_of(doc: &Document, t: SheetType) -> String {
    super::SHEETS_TYPE_DCCS.value_in(doc).get(&type_key(t)).map(|d| d.trim()).filter(|d| !d.is_empty()).unwrap_or(t.usual_dcc()).to_string()
}

/// The forms the company gives types of sheets, those whose file is there.
pub fn assigned_forms(doc: &Document) -> Vec<(SheetType, PathBuf)> {
    super::SHEETS_TYPE_FORMS.value_in(doc).into_iter().filter_map(|(k, f)| Some((type_of_key(&k)?, f))).filter(|(_, f)| f.exists()).collect()
}
