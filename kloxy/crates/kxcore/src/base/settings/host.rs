//! One registry for built-ins and typed extension settings. Registration is limited to project values.
use super::{find, Def, Scope};
use crate::Workspace;
use kxsdk::api::settings::{Proposal, SettingsHost};
use serde_json::Value;
use std::sync::RwLock;

static EXTENSIONS: std::sync::LazyLock<RwLock<Vec<&'static dyn Def>>> = std::sync::LazyLock::new(|| RwLock::new(vec![&INCLUDE_SHEETS]));

pub(super) fn registered() -> impl Iterator<Item = &'static dyn Def> {
    let extra = EXTENSIONS.read().unwrap_or_else(|e| e.into_inner()).clone();
    super::catalog::ALL.iter().copied().chain(extra)
}

fn permitted(d: &dyn Def) -> bool {
    d.has_scope(Scope::Project) && (d.project_value_is_chosen() || d.meta().key == super::NUMBERING_TERMINAL_INSERT.meta.key)
}

impl SettingsHost for Workspace {
    type Definition = dyn Def;
    fn register(namespace: &str, definitions: &[&'static dyn Def]) -> Result<(), String> {
        if namespace.is_empty() || !namespace.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
            return Err("Ungültiger Erweiterungsname.".into());
        }
        let prefix = format!("ext.{namespace}.");
        let mut extra = EXTENSIONS.write().unwrap_or_else(|e| e.into_inner());
        let mut keys = std::collections::BTreeSet::new();
        for &d in definitions {
            let m = d.meta();
            if !m.key.strip_prefix(&prefix).is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'))
                || m.scopes != [Scope::Project]
                || !d.project_value_is_chosen()
                || !keys.insert(m.key)
                || extra.iter().chain(super::catalog::ALL.iter()).any(|old| old.meta().key == m.key)
            {
                return Err(format!("Ungültige oder doppelte Erweiterungseinstellung: {}", m.key));
            }
            d.validate_value(&d.default_json())?;
        }
        extra.extend_from_slice(definitions);
        Ok(())
    }

    fn settings(&self, search: &str) -> Result<Vec<Value>, String> {
        self.setting_view(None, search)
            .into_iter()
            .filter(|v| v.meta.scopes.contains(&Scope::Project))
            .map(|v| {
                let mut row = serde_json::to_value(&v).map_err(|e| e.to_string())?;
                row["proposable"] = Value::Bool(!v.locked && find(v.meta.key).is_some_and(permitted));
                Ok(row)
            })
            .collect()
    }

    fn propose_setting(&self, key: &str, value: Value) -> Result<Proposal, String> {
        let d = find(key).filter(|d| permitted(*d)).ok_or("Diese Einstellung kann nicht als Projektwert vorgeschlagen werden.")?;
        let current = d.resolve_json(&self.settings_cx());
        if current.locked {
            return Err("Die Firma hat die Einstellung gesperrt.".into());
        }
        let value = d.validate_value(&value)?;
        if current.value == value {
            return Err("Wert bereits eingestellt.".into());
        }
        Ok(Proposal { key: key.into(), previous: current.value, value })
    }
}

impl Workspace {
    /// Revalidate effective settings, including a company lock applied while the proposal was open.
    pub(crate) fn review_settings(&self, p: &kxsdk::api::tools::Proposal) -> Result<(), String> {
        if p.settings.is_empty() {
            return Ok(());
        }
        let cx = self.settings_cx();
        for change in p.settings.values() {
            let d = find(&change.key).filter(|d| permitted(*d)).ok_or("Einstellung nicht mehr verfügbar.")?;
            let current = d.resolve_json(&cx);
            if current.locked || current.value != change.value || self.doc.project_setting(&change.key).as_ref() != Some(&change.value) {
                return Err(format!("{} wurde inzwischen geändert oder gesperrt. Vorschlag verwerfen und neu prüfen.", change.key));
            }
        }
        Ok(())
    }

    pub(crate) fn stage_setting(&mut self, p: Proposal) -> Result<String, String> {
        if !self.doc.proposal.ai_command {
            return Err("Nur innerhalb eines Vorschlags.".into());
        }
        let checked = self.propose_setting(&p.key, p.value)?;
        if checked.previous != p.previous {
            return Err("Einstellung inzwischen geändert.".into());
        }
        let page = self.doc.page_nums().first().copied().ok_or("Kein Blatt geöffnet.")?;
        self.doc
            .edit_kloxy(page, false, |k| {
                k.set_setting(&checked.key, Some(checked.value.clone()));
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        self.doc.refresh_numbering();
        Ok(format!("{}: {} → {}", checked.key, checked.previous, checked.value))
    }
}

// The GA extension opts into exporting entire shared schematic sheets separately from the plant data.
pub(crate) static INCLUDE_SHEETS: super::Setting<bool> = super::Setting {
    meta: super::Meta::firm(
        "ext.ga.include_sheets",
        super::Area::Automation,
        super::Level::Experte,
        "Prinzipschema im HMI-Paket",
        "Vollständige verknüpfte Prinzipblätter einbetten, auch wenn sie weitere Anlagen zeigen.",
    )
    .scopes(&[Scope::Project])
    .unlockable()
    .synonyms(&["SVG", "HMI", "Inbetriebnahme"]),
    kind: super::Kind::Switch,
    default: || false,
    user: None,
    company: None,
    project: Some(super::ProjectField::Own),
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extension_registration_checks_the_namespace_and_exposes_the_field() {
        let found = super::super::search("ext.ga.include_sheets");
        assert_eq!(found.len(), 1);
        assert!(Workspace::register("other", &[&INCLUDE_SHEETS]).is_err());
        assert!(Workspace::register("ga", &[&INCLUDE_SHEETS]).is_err());
    }
}
