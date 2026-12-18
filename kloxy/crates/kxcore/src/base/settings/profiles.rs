//! Versioned profile selections are project settings. The selected values travel with the drawing.
use super::{find, Cx, Origin, Scope, NORM_CONDUCTOR_COLOURS};
use crate::{
    workspace::{Document, Workspace},
    CommandOut,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub title: String,
    pub version: String,
    pub source: String,
    pub values: BTreeMap<String, Value>,
    pub refs: Vec<String>,
    pub client: bool,
}

const CONSENT: &str = "profiles.client_lock_confirmation";

pub(super) fn confirmed(cx: &Cx, key: &str, locked_value: &Value) -> bool {
    if key != AKS {
        return false;
    }
    let Some(doc) = cx.doc else {
        return false;
    };
    let Some(profile) = selected(doc, CLIENT) else {
        return false;
    };
    doc.project_setting(CONSENT) == Some(serde_json::json!([profile, locked_value]))
}
const TERMINAL: &str = "numbering.terminal_insert";
const ORDER: &str = "norm.document_order";
const CLIENT: &str = "profiles.client";
const AKS: &str = "channels.aks";
const LETTERS: &str = "standard.tag_profile";
const COLOURS: &str = "norm.conductor_colours";
const STRUCTURE: &str = "checks.structure_classes";

fn slot(key: &str) -> Option<&'static str> {
    match key {
        TERMINAL => Some("profiles.terminal"),
        ORDER => Some("profiles.order"),
        AKS => Some("profiles.points"),
        LETTERS => Some("profiles.letters"),
        COLOURS => Some("profiles.colours"),
        STRUCTURE => Some("profiles.building"),
        _ => None,
    }
}

pub fn shipped() -> Result<Vec<Profile>, String> {
    let mut profiles: Vec<Profile> = serde_json::from_str(include_str!("profiles.json")).map_err(|e| e.to_string())?;
    for p in &mut profiles {
        if p.id == "iec60445" {
            p.values.insert(COLOURS.into(), serde_json::to_value(NORM_CONDUCTOR_COLOURS.default_value()).map_err(|e| e.to_string())?);
        }
        for (k, v) in &mut p.values {
            *v = find(k).ok_or_else(|| format!("Unbekannter Profilschlüssel {k}"))?.validate_value(v)?;
        }
    }
    Ok(profiles)
}

fn selected(doc: &Document, slot: &str) -> Option<Profile> {
    serde_json::from_value(doc.project_setting(slot)?).ok()
}

/// Profile data is read only for supported keys. Client rules outrank unlocked company defaults.
pub(super) fn layer(cx: &Cx, key: &str, company: bool) -> Option<(Origin, Value, String)> {
    let slot = slot(key)?;
    let client = (key == AKS).then(|| cx.doc.and_then(|doc| selected(doc, CLIENT))).flatten();
    let p = client.or_else(|| {
        if company && key != LETTERS {
            return None;
        }
        cx.doc.and_then(|doc| selected(doc, slot)).or_else(|| {
            if company {
                return None;
            }
            serde_json::from_value(cx.company().standard.as_ref()?.values.get(slot)?.clone()).ok()
        })
    })?;
    let value = p.values.get(key)?.clone();
    Some((if p.client { Origin::ClientProfile } else { Origin::StandardProfile }, value, format!("{} · {}", p.title, p.version)))
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Change {
    key: String,
    label: String,
    from: Value,
    to: Value,
    origin: String,
    locked: bool,
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Preview {
    profile: Profile,
    pub changes: Vec<Change>,
    pub affected: Vec<String>,
    pub targets: Vec<Impact>,
    pub findings: Vec<String>,
    prior: Option<Value>,
    company: Option<Value>,
    pub company_active: bool,
    pub active: bool,
    pub blocked: bool,
    pub conflict: bool,
}

/// Typed references keep identically labelled objects distinct during preview revalidation.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Impact {
    pub page: i64,
    pub object: String,
    pub elements: Vec<u32>,
    pub from: String,
    pub to: String,
}

fn matches_format(text: &str, mask: &str) -> bool {
    text.len() == mask.len()
        && text.bytes().zip(mask.bytes()).all(|(c, m)| match m {
            b'A' => c.is_ascii_uppercase(),
            b'N' => c.is_ascii_digit(),
            b'E' => c.is_ascii_uppercase() || c.is_ascii_digit(),
            _ => c == m,
        })
}

fn client_address(id: &str, raw: &str, point: bool) -> bool {
    let sep = if id == "uzh" || raw.contains('_') { '_' } else { '-' };
    let mut parts: Vec<_> = raw.split(sep).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    if point && !parts.pop().is_some_and(|s| matches_format(s, "ANN") && !s.ends_with("00")) {
        return false;
    }
    match id {
        "uzh" => parts.len() == 5 && parts.iter().zip(["AEE", "A", "ANNN", "ANNN", "ANNN"]).all(|(v, m)| matches_format(v, m)),
        "bern" => {
            // The economic unit BE-1234 contains the separator itself.
            let n = parts.len();
            (n == 9 || (n == 10 && parts[0] == "BE")) && matches_format(parts[n - 1], "AANNN") && matches_format(parts[n - 2], "ANNN")
        }
        _ => false,
    }
}

impl Document {
    pub(crate) fn matches_principle_plant(&self, raw: &str, code: &str, separator: char) -> bool {
        let address = raw.trim_start_matches('=');
        if address.strip_prefix(code).is_some_and(|tail| tail.starts_with(separator) || tail.starts_with('.')) {
            return true;
        }
        let Some(profile) = selected(self, CLIENT) else {
            return false;
        };
        let sep = if profile.id == "uzh" || address.contains('_') { '_' } else { '-' };
        (client_address(&profile.id, address, false) && address.rsplit(sep).nth(1) == Some(code)) || (client_address(&profile.id, address, true) && address.rsplit(sep).nth(2) == Some(code))
    }

    pub(crate) fn profile_findings(&self, override_client: Option<&Profile>, report: &kxmodel::chantext::ChanReport) -> Vec<(i64, Option<kxmodel::PlacementId>, String)> {
        let mut out = Vec::new();
        let current = selected(self, CLIENT);
        let client = override_client.or(current.as_ref());
        let structure = super::CHECKS_STRUCTURE_CLASSES.value_in(self);
        if client.is_none() && !structure {
            return out;
        }
        let devices = self.devices();
        if let Some(profile) = client {
            for (&sym, token) in &report.tokens {
                let Some(raw) = token.as_deref() else { continue };
                if !client_address(&profile.id, raw, true) {
                    out.push((devices.placement(sym).map_or(0, |p| p.page), Some(sym), format!("{} · Datenpunkt {raw} entspricht nicht dem Adressaufbau.", profile.title)));
                }
            }
            for (&sym, raw) in &report.devices {
                if !client_address(&profile.id, raw, false) {
                    out.push((devices.placement(sym).map_or(0, |p| p.page), Some(sym), format!("{} · Gerät {raw} entspricht nicht dem Adressaufbau.", profile.title)));
                }
            }
            if let Some(p) = self.objects_project() {
                for (_, pt) in p.objects().data_points.iter() {
                    let Some(pl) = p.objects().plants.get(pt.plant) else { continue };
                    if !pl.belongs_to(self.project.as_ref().map(|l| l.schematic)) {
                        continue;
                    }
                    let mask = if profile.id == "bern" { "AANNN" } else { "ANNN" };
                    if !matches_format(&pt.aggregate, mask) || !matches_format(&pl.code, "ANNN") || !(1..=99).contains(&pt.number) {
                        out.push((0, None, format!("{} · {} · Anlage ANNN, Apparat {mask}, Funktion 01–99 prüfen.", profile.title, pt.key(&pl.code))));
                    }
                }
            }
        }
        if structure {
            if let Some(p) = self.objects_project() {
                for (_, pl) in p.objects().plants.iter().filter(|(_, pl)| pl.belongs_to(self.project.as_ref().map(|l| l.schematic))) {
                    let letters = pl.code.bytes().take_while(u8::is_ascii_uppercase).count();
                    if !(1..=3).contains(&letters) || !pl.code[letters..].bytes().all(|b| b.is_ascii_digit()) {
                        out.push((0, None, format!("ISO 81346-12 · {} · Klassenkürzel der Anlage prüfen.", pl.code)));
                    }
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        out
    }
}

impl Profile {
    fn slot(&self) -> Result<&'static str, String> {
        if self.client {
            return Ok(CLIENT);
        }
        self.values.keys().next().and_then(|k| slot(k)).ok_or_else(|| "Ungültiges Profil.".into())
    }
}

impl Workspace {
    fn install_profile(&mut self, profile: &Profile, clear: bool) -> Result<(), String> {
        let key = profile.slot()?;
        let stored = if clear { None } else { Some(serde_json::to_value(profile).map_err(|e| e.to_string())?) };
        let consent = if profile.client && !clear && self.settings_cx().company().locks(AKS) {
            let cx = self.settings_cx();
            let locked = find(AKS).ok_or("AKS fehlt.")?.layer_json(Scope::Company, &cx);
            Some(serde_json::json!([profile, locked]))
        } else {
            None
        };
        let page = self.doc.page_nums().first().copied().ok_or("Kein Blatt geöffnet.")?;
        let letters = profile.values.get(LETTERS).and_then(Value::as_str).map(kxmodel::designation::Profile::from_id);
        self.doc
            .edit_kloxy(page, false, |k| {
                if let Some(prof) = letters.filter(|_| !clear) {
                    kxsdk::api::plant::designation::apply_profile(k, prof, false)?;
                    k.set_tag_profile(prof.id());
                }
                if profile.client {
                    k.set_setting(CONSENT, consent);
                }
                k.set_setting(key, stored);
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        self.doc.touch_all();
        Ok(())
    }

    pub fn profile_preview(&mut self, id: &str) -> Result<Preview, String> {
        if self.doc.proposal.is_open() {
            return Err("Zuerst den offenen Vorschlag abschliessen.".into());
        }
        if let Some(e) = self.settings_cx().company().error.clone() {
            return Err(e);
        }
        let profile = shipped()?.into_iter().find(|p| p.id == id).ok_or("Profil nicht gefunden.")?;
        let slot = profile.slot()?;
        let company = Cx::program().live().standard.as_ref().and_then(|s| s.values.get(slot)).cloned();
        let company_active = company.as_ref().is_some_and(|v| serde_json::from_value::<Profile>(v.clone()).ok().as_ref() == Some(&profile));
        let prior = self.doc.project_setting(slot);
        let mut active = selected(&self.doc, profile.slot()?).as_ref() == Some(&profile);
        let mut conflict = false;
        let mut changes = Vec::new();
        let mut affected = Vec::new();
        let mut targets = Vec::new();
        let mut blocked = false;
        for (key, value) in &profile.values {
            let def = find(key).ok_or("Einstellung fehlt.")?;
            let cx = self.settings_cx();
            let current = def.resolve_json(&cx);
            let lock = current.locked || (def.meta().lockable && cx.company().locks(key));
            let explicit = key != LETTERS && def.layer_json(Scope::Project, &cx).is_some();
            let company = !profile.client && key != LETTERS && def.layer_json(Scope::Company, &cx).is_some();
            let client = key == AKS && !profile.client && selected(&self.doc, CLIENT).is_some();
            let exception = lock && profile.client;
            if exception && (!active || current.origin != Origin::ClientProfile) {
                conflict = true;
                active = false;
            }
            let masked = !exception && (lock || explicit || company || client);
            blocked |= lock && !profile.client;
            let origin = if exception {
                "Kundenprofil · Konflikt mit Firmensperre"
            } else if lock {
                "Firma · gesperrt"
            } else if explicit {
                "Projektwert hat Vorrang"
            } else if client {
                "Kundenprofil hat Vorrang"
            } else if company {
                "Firma hat Vorrang"
            } else {
                &profile.title
            };
            changes.push(Change {
                key: key.clone(),
                label: def.meta().label.into(),
                from: current.value.clone(),
                to: if masked { current.value } else { value.clone() },
                origin: origin.to_owned(),
                locked: lock,
            });
            if key == LETTERS && !lock {
                if let Some(effect) = self.setting_effect(key, Some(value.clone()))? {
                    for item in effect.items {
                        affected.push(format!("Blatt {} · {} → {}", item.page, item.from, item.to));
                        targets.push(Impact { page: item.page, object: item.object, elements: item.objs.iter().map(|id| id.as_u32()).collect(), from: item.from, to: item.to });
                    }
                }
            }
        }
        if profile.values.contains_key(AKS) || profile.values.contains_key(STRUCTURE) {
            if let Some(p) = self.doc.objects_project() {
                for (id, pt) in p.objects().data_points.iter() {
                    if let Some(pl) = p.objects().plants.get(pt.plant).filter(|pl| pl.belongs_to(self.doc.project.as_ref().map(|l| l.schematic))) {
                        affected.push(format!("{} · {}", kxproject::ObjectId::from(id).code(), pt.key(&pl.code)));
                    }
                }
            }
        }
        if profile.values.contains_key(COLOURS) {
            affected.extend(self.doc.page_nums().into_iter().map(|p| format!("Blatt {p} · Leiterfarben prüfen")));
        }
        let mut findings = self.trial(|w| -> Result<Vec<String>, String> {
            if !blocked && (!active || !profile.values.contains_key(LETTERS)) {
                w.install_profile(&profile, active)?;
                let cx = w.settings_cx();
                for change in &mut changes {
                    let resolved = find(&change.key).ok_or("Einstellung fehlt.")?.resolve_json(&cx);
                    change.to = resolved.value;
                    if active {
                        change.origin = match resolved.origin {
                            Origin::StandardProfile => "Standardprofil",
                            Origin::ClientProfile => "Kundenprofil",
                            Origin::Company => "Firma",
                            Origin::Project => "Projekt",
                            Origin::User => "Benutzer",
                            Origin::Default => "Programmstandard",
                        }
                        .to_owned();
                    }
                }
            }
            let r = w.doc.chan_report()?;
            if profile.values.contains_key(AKS) {
                affected.extend(r.tokens.values().filter_map(Clone::clone));
                affected.extend(r.devices.values().cloned());
            }
            Ok(w.doc.profile_findings(None, &r).into_iter().map(|(_, _, s)| s).collect())
        })?;
        if profile.values.contains_key(ORDER) {
            affected.extend(self.doc.page_nums().into_iter().map(|p| format!("Blatt {p} · Reihenfolge prüfen")));
        }
        if let Some(value) = &prior {
            let pinned: Profile = serde_json::from_value(value.clone()).map_err(|_| "Gespeichertes Profil unvollständig. Profilversion prüfen.")?;
            if pinned.version.trim().is_empty() {
                return Err("Gespeicherte Profilversion fehlt.".into());
            }
            if !active {
                findings.insert(0, format!("Bisher festgelegt: {} · {}. Erst die Übernahme ersetzt diese Version.", pinned.title, pinned.version));
            }
        }
        targets.sort();
        targets.dedup();
        affected.sort();
        affected.dedup();
        Ok(Preview { conflict, company, company_active, profile, changes, affected, targets, findings, prior, active, blocked })
    }

    pub fn profile_apply(&mut self, preview: Preview, clear: bool, confirm_lock: bool) -> CommandOut {
        let result = (|| {
            let live = self.profile_preview(&preview.profile.id)?;
            if live != preview {
                return Err("Projekt oder Profil geändert. Vorschau aktualisieren.".to_string());
            }
            if live.conflict && !confirm_lock {
                return Err("Konflikt mit Firmensperre für dieses Projekt bestätigen.".into());
            }
            if live.blocked || clear != live.active || (clear && live.profile.values.contains_key(LETTERS)) {
                return Err("Profil kann nicht so übernommen werden.".into());
            }
            self.install_profile(&live.profile, clear)?;
            self.doc.refresh_numbering();
            Ok(format!("{} {}", live.profile.title, if clear { "entfernt." } else { "übernommen." }))
        })();
        match result {
            Ok(msg) => {
                let pages = self.doc.page_nums();
                crate::out::out(self, true, msg, pages)
            }
            Err(e) => crate::out::no(self, e),
        }
    }
}

impl Workspace {
    pub fn company_profile_set(&mut self, preview: Preview) -> CommandOut {
        let result = (|| {
            if crate::docs::projdata::ai_origin() || !crate::users::may(crate::users::Role::Standard) {
                return Err("Nur die Standardverwaltung darf Firmenprofile festlegen.".to_string());
            }
            let p = &preview.profile;
            if p.client || self.profile_preview(&p.id)? != preview {
                return Err("Vorschau ist nicht mehr aktuell oder gehört zu einem Auftraggeber.".into());
            }
            let slot = p.slot()?;
            let dir = crate::docs::projdata::company_dir();
            let note = format!("Standardprofil {} · {}", p.title, p.version);
            super::company::edit_company(&dir, &note, |std, _| {
                if std.values.get(slot) != preview.company.as_ref() {
                    return Err("Firmenprofil inzwischen geändert.".into());
                }
                if preview.company_active {
                    std.values.remove(slot);
                } else {
                    std.values.insert(slot.to_owned(), serde_json::to_value(p).map_err(|e| e.to_string())?);
                }
                Ok(())
            })?;
            self.doc.refresh_numbering();
            self.doc.touch_all();
            Ok(format!("{note} · Firmenstandard aktualisiert."))
        })();
        match result {
            Ok(s) => crate::out::out(self, true, s, vec![]),
            Err(e) => crate::out::no(self, e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn client_shapes_and_all_bundled_values() {
        assert!(client_address("uzh", "Y36_F_G351_L351_A800_M01", true));
        assert!(!client_address("uzh", "Y36_F_G351_L351_A800_M00", true));
        assert!(!client_address("uzh", "Y36_F_G351_L351_PU01_M01", true));
        assert!(client_address("bern", "BE-1234-510-01-1234-GA001-02-1235-L001-BK001-R01", true));
        assert!(!client_address("bern", "BE-1234-510-01-1234-GA001-02-1235-L001-BSK001-R01", true));
        let profiles = shipped().unwrap();
        assert_eq!(profiles.len(), 13);
        for p in profiles {
            assert!(p.slot().is_ok() && !p.source.is_empty() && !p.refs.is_empty() && !p.version.is_empty());
        }
    }
}
