//! Consistency check of the whole catalog.

use crate::device_profile::DeviceProfile;
use crate::model::*;
use crate::plant_type::PlantType;
use crate::store::Catalog;
use crate::typical::{placeholders, PartKind, PipeEnd, Typical};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// the entry cannot work as written
    Error,
    /// works, but something is missing or odd
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    /// entry id (empty for the catalog as a whole)
    pub id: String,
    pub text: String,
}

impl Catalog {
    /// Checks all entries. Unreadable files (`problems`) are reported as errors too.
    pub fn check(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        let mut add = |sev: Severity, id: &str, text: String| out.push(Issue { severity: sev, id: id.into(), text });
        for p in &self.problems {
            add(Severity::Error, "", p.clone());
        }
        for t in &self.types {
            out.extend(self.check_type(t));
        }
        for p in &self.products {
            out.extend(self.check_product(p));
        }
        for t in &self.plant_types {
            out.extend(self.check_plant_type(t));
        }
        for p in &self.profiles {
            out.extend(check_profile(p));
        }
        for t in &self.typicals {
            out.extend(self.check_typical(t));
        }
        out
    }

    /// Checks one aggregate type (also one that is being edited and not saved yet).
    pub fn check_type(&self, t: &AggregateType) -> Vec<Issue> {
        let mut out = Vec::new();
        let mut add = |sev: Severity, id: &str, text: String| out.push(Issue { severity: sev, id: id.into(), text });
        {
            let id = t.meta.id.as_str();
            if !valid_id(id) {
                add(Severity::Error, id, format!("Kennung „{id}“: nur a–z, 0–9, Punkt, Strich, Unterstrich"));
            }
            if let Some(other) = self.types.iter().find(|o| o.meta.id != t.meta.id && o.code == t.code && o.meta.status == Status::Released && t.meta.status == Status::Released) {
                add(Severity::Warning, id, format!("Code {} ist auch bei „{}“ freigegeben: beim Einlesen aus Spaltentiteln wird der erste genommen", t.code, other.meta.id));
            }
            let code_ok = t.code.len() == 2 && t.code.chars().all(|c| c.is_ascii_uppercase());
            if !code_ok {
                add(Severity::Error, id, format!("AKS-Code „{}“: zwei Grossbuchstaben erwartet", t.code));
            }
            if t.name.trim().is_empty() {
                add(Severity::Error, id, "Bezeichnung fehlt".into());
            }
            let mut keys = HashSet::new();
            for p in &t.params {
                if p.key.is_empty() || !keys.insert(p.key.as_str()) {
                    add(Severity::Error, id, format!("Parameter „{}“: Schlüssel leer oder doppelt", p.key));
                }
                if let Some(d) = &p.default {
                    if !p.choices.is_empty() && !p.choices.contains(d) {
                        add(Severity::Error, id, format!("Parameter „{}“: Vorgabe „{d}“ steht nicht in der Auswahl", p.key));
                    }
                }
            }
            for d in &t.datapoints {
                if d.text.trim().is_empty() {
                    add(Severity::Error, id, format!("Datenpunkt {}: Text fehlt", d.function.letter()));
                }
                let ok = match d.function {
                    Function::S => matches!(d.channel, Channel::Do | Channel::Bus),
                    Function::R => matches!(d.channel, Channel::Di | Channel::Bus),
                    Function::Y => matches!(d.channel, Channel::Ao | Channel::Bus),
                    Function::X => matches!(d.channel, Channel::Ai | Channel::Di | Channel::Bus),
                    Function::A | Function::B => matches!(d.channel, Channel::Di | Channel::Bus),
                };
                if !ok {
                    add(Severity::Warning, id, format!("Datenpunkt „{}“: Funktion {} und Kanal {} passen nicht zusammen", d.text, d.function.letter(), d.channel.code()));
                }
                if let Some(c) = &d.when {
                    match t.params.iter().find(|p| p.key == c.param) {
                        None => add(Severity::Error, id, format!("Datenpunkt „{}“: Bedingung nennt unbekannten Parameter „{}“", d.text, c.param)),
                        Some(p) => {
                            for v in &c.equals {
                                if !p.choices.is_empty() && !p.choices.contains(v) {
                                    add(Severity::Error, id, format!("Datenpunkt „{}“: „{v}“ ist keine Auswahl von „{}“", d.text, c.param));
                                }
                            }
                        }
                    }
                }
            }
            if t.meta.status == Status::Released {
                if t.datapoints.is_empty() {
                    add(Severity::Warning, id, "freigegeben, aber ohne Datenpunkte".into());
                }
                if !t.datapoints.iter().any(|d| d.required) && !t.datapoints.is_empty() {
                    add(Severity::Warning, id, "kein Datenpunkt als Pflicht markiert".into());
                }
            }
            if let Some(s) = &t.meta.successor {
                match self.aggregate_type(s) {
                    None => add(Severity::Error, id, format!("Nachfolger „{s}“ gibt es nicht")),
                    Some(n) if n.meta.status == Status::Deprecated => add(Severity::Warning, id, format!("Nachfolger „{s}“ ist selbst abgekündigt")),
                    Some(_) => {}
                }
            }
            if t.meta.status == Status::Deprecated && t.meta.successor.is_none() {
                add(Severity::Warning, id, "abgekündigt ohne Nachfolger".into());
            }
            if t.symbol.is_none() {
                add(Severity::Warning, id, "kein Symbol für das Prinzipschema zugeordnet".into());
            }
        }
        out
    }

    /// Checks one plant type (also one that is being edited and not saved yet).
    pub fn check_plant_type(&self, t: &PlantType) -> Vec<Issue> {
        let mut out = Vec::new();
        let id = t.meta.id.as_str();
        let mut add = |sev: Severity, text: String| out.push(Issue { severity: sev, id: id.into(), text });
        if !valid_id(id) {
            add(Severity::Error, format!("Kennung „{id}“: nur a–z, 0–9, Punkt, Strich, Unterstrich"));
        }
        if t.name.trim().is_empty() {
            add(Severity::Error, "Bezeichnung fehlt".into());
        }
        let mut keys = HashSet::new();
        for o in &t.options {
            if o.key.is_empty() || !keys.insert(o.key.as_str()) {
                add(Severity::Error, format!("Option „{}“: Schlüssel leer oder doppelt", o.key));
            }
            if let Some(d) = &o.default {
                if !o.choices.is_empty() && !o.choices.contains(d) {
                    add(Severity::Error, format!("Option „{}“: Vorgabe „{d}“ steht nicht in der Auswahl", o.key));
                }
            }
        }
        if t.aggregates.is_empty() {
            add(Severity::Warning, "keine Aggregate".into());
        }
        for a in &t.aggregates {
            let what = format!("Aggregat {}", a.code);
            match &a.interface {
                Some(i) => {
                    if let Err(e) = self.check_interface(a, i) {
                        add(Severity::Error, format!("{what}: {e}"))
                    }
                }
                None => add(Severity::Warning, format!("{what}: keine geprüfte Schnittstelle")),
            }
            match self.aggregate_type(&a.aggregate_type) {
                None => add(Severity::Error, format!("{what}: Aggregattyp „{}“ gibt es nicht", a.aggregate_type)),
                Some(ty) => {
                    if ty.code != a.code {
                        add(Severity::Warning, format!("{what}: der Aggregattyp „{}“ hat den Code {}", ty.meta.id, ty.code));
                    }
                    for k in a.params.keys().chain(a.from_options.keys()) {
                        if !ty.params.iter().any(|p| &p.key == k) {
                            add(Severity::Error, format!("{what}: «{k}» ist kein Parameter von „{}“", ty.meta.id));
                        }
                    }
                }
            }
            for o in a.from_options.values().chain(a.connection_option.iter()).chain(a.when.iter().map(|c| &c.param)) {
                if !t.options.iter().any(|x| &x.key == o) {
                    add(Severity::Error, format!("{what}: die Option «{o}» gibt es nicht"));
                }
            }
            if let Some(o) = a.connection_option.as_deref().and_then(|k| t.options.iter().find(|x| x.key == k)) {
                if o.choices.iter().any(|c| c != "wired" && c != "bus") {
                    add(Severity::Error, format!("{what}: die Option «{}» bestimmt den Anschluss und darf nur wired und bus anbieten", o.key));
                }
            }
            if a.count == 0 {
                add(Severity::Error, format!("{what}: Anzahl 0"));
            }
            for no in [&a.article, &a.bus_article].into_iter().filter(|n| !n.is_empty()) {
                if !self.products.iter().any(|p| &p.article_no == no) {
                    add(Severity::Warning, format!("{what}: den Artikel «{no}» gibt es im Katalog nicht"));
                }
            }
        }
        out
    }

    /// Checks one typical (also one that is being edited and not saved yet). The names of the kits, field devices and
    /// macros belong to the editor and the company folder; the placeholders to the engineering model: those are checked
    /// where they are known.
    pub fn check_typical(&self, t: &Typical) -> Vec<Issue> {
        let mut out = Vec::new();
        let id = t.meta.id.as_str();
        let mut add = |sev: Severity, text: String| out.push(Issue { severity: sev, id: id.into(), text });
        if !valid_id(id) {
            add(Severity::Error, format!("Kennung „{id}“: nur a–z, 0–9, Punkt, Strich, Unterstrich"));
        }
        if t.name.trim().is_empty() {
            add(Severity::Error, "Bezeichnung fehlt".into());
        }
        let mut keys = HashSet::new();
        for o in &t.options {
            if o.key.is_empty() || !keys.insert(o.key.as_str()) {
                add(Severity::Error, format!("Option „{}“: Schlüssel leer oder doppelt", o.key));
            }
            if let Some(d) = &o.default {
                if !o.choices.is_empty() && !o.choices.contains(d) {
                    add(Severity::Error, format!("Option „{}“: Vorgabe „{d}“ steht nicht in der Auswahl", o.key));
                }
            }
        }
        for b in &t.binds {
            if self.aggregate_type(&b.aggregate_type).is_none() {
                add(Severity::Error, format!("Aggregattyp „{}“ gibt es nicht", b.aggregate_type));
            }
        }
        if t.parts.is_empty() {
            add(Severity::Error, "keine Teile".into());
        }
        let mut part_keys = HashSet::new();
        for p in &t.parts {
            let what = format!("Teil {}", p.key);
            if p.key.trim().is_empty() || !part_keys.insert(p.key.as_str()) {
                add(Severity::Error, format!("Teil „{}“: Schlüssel leer oder doppelt", p.key));
            }
            if p.what.target().trim().is_empty() {
                add(Severity::Error, format!("{what}: es steht nicht, was gezeichnet wird"));
            }
            if let Some(c) = &p.when {
                match t.options.iter().find(|o| o.key == c.param) {
                    None => add(Severity::Error, format!("{what}: die Option «{}» gibt es nicht", c.param)),
                    Some(o) => {
                        for v in c.equals.iter().filter(|v| !o.choices.is_empty() && !o.choices.contains(v)) {
                            add(Severity::Error, format!("{what}: «{v}» steht nicht in der Auswahl der Option «{}»", c.param));
                        }
                    }
                }
            }
            for key in p.texts.keys() {
                if key.trim().is_empty() {
                    add(Severity::Error, format!("{what}: ein Textfeld hat keinen Namen"));
                }
            }
            let literal = !p.article.is_empty() && placeholders(&p.article).is_empty();
            if literal && !self.products.iter().any(|x| x.article_no == p.article) {
                add(Severity::Warning, format!("{what}: den Artikel «{}» gibt es im Katalog nicht", p.article));
            }
            for text in p.texts.values().map(String::as_str).chain([p.article.as_str(), p.signal.as_str()]) {
                if text.matches('{').count() != text.matches('}').count() {
                    add(Severity::Error, format!("{what}: Klammern in «{text}» passen nicht zusammen"));
                }
            }
            for n in p.texts.values().flat_map(|x| placeholders(x)).chain(placeholders(&p.article)).chain(placeholders(&p.signal)) {
                if let Some(opt) = n.strip_prefix("option.") {
                    if !t.options.iter().any(|o| o.key == opt) {
                        add(Severity::Error, format!("{what}: die Option «{opt}» gibt es nicht"));
                    }
                }
            }
        }
        for (i, pipe) in t.pipes.iter().enumerate() {
            if pipe.medium.trim().is_empty() {
                add(Severity::Error, format!("Rohr {}: das Medium fehlt", i + 1));
            }
            for end in [&pipe.from, &pipe.to] {
                if let PipeEnd::Port { part, .. } = end {
                    if !t.parts.iter().any(|p| &p.key == part && matches!(p.what, PartKind::Symbol { .. })) {
                        add(Severity::Error, format!("Rohr {}: das Symbol «{part}» gibt es im Baustein nicht", i + 1));
                    }
                }
            }
        }
        out
    }

    /// Checks one product (also one that is being edited and not saved yet).
    pub fn check_product(&self, p: &Product) -> Vec<Issue> {
        check_product(self, p)
    }
}

pub fn check_product(source: &(impl crate::repository::EngineeringCatalog + ?Sized), p: &Product) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut add = |sev: Severity, id: &str, text: String| out.push(Issue { severity: sev, id: id.into(), text });
    {
        let id = p.meta.id.as_str();
        let mut variants = Vec::new();
        for record in &p.evidence {
            if let Err(issue) = record.observation().validate(p) {
                add(Severity::Error, id, issue);
                continue;
            }
            let v = &record.observation().variant;
            if !variants.contains(&v) {
                variants.push(v);
                if let Err(reason) = p.verified_facts(v) {
                    add(Severity::Warning, id, format!("{} {} ({}): {reason}", v.series, v.market, v.revision));
                }
            }
        }
        if !valid_id(id) {
            add(Severity::Error, id, format!("Kennung „{id}“: nur a–z, 0–9, Punkt, Strich, Unterstrich"));
        }
        // electrical articles (contactor, terminal) have no aggregate type
        match source.aggregate_type(&p.aggregate_type) {
            None if p.aggregate_type.is_empty() => {}
            None => add(Severity::Error, id, format!("Aggregattyp „{}“ gibt es nicht", p.aggregate_type)),
            Some(t) => {
                if p.meta.status == Status::Released && t.meta.status != Status::Released {
                    add(Severity::Warning, id, format!("freigegeben, aber Aggregattyp „{}“ ist {}", t.meta.id, t.meta.status.label()));
                }
                for k in p.data.keys() {
                    if !t.params.iter().any(|d| d.key == *k) {
                        add(Severity::Warning, id, format!("Datum „{k}“ ist kein Parameter von „{}“", t.meta.id));
                    }
                }
            }
        }
        if !p.profile.is_empty() && source.device_profile(&p.profile).is_none() {
            add(Severity::Error, id, format!("Geräteprofil „{}“ gibt es nicht", p.profile));
        }
        if p.typ.trim().is_empty() {
            add(Severity::Error, id, "Typ fehlt".into());
        } else if p.maker.trim().is_empty() {
            add(Severity::Warning, id, "Hersteller fehlt".into());
        }
        if let Some(c) = &p.connection {
            let mut seen: Vec<&str> = Vec::new();
            for t in &c.terminals {
                let n = t.name.trim();
                if n.is_empty() {
                    add(Severity::Warning, id, "Anschluss ohne Bezeichnung".into());
                } else if seen.contains(&n) {
                    add(Severity::Warning, id, format!("Anschluss „{n}“ kommt doppelt vor"));
                } else {
                    seen.push(n);
                }
            }
            if c.va.is_some_and(|v| v < 0.0) {
                add(Severity::Warning, id, "Leistung in VA ist negativ".into());
            }
        }
    }
    out
}

/// Checks one device profile.
pub fn check_profile(p: &DeviceProfile) -> Vec<Issue> {
    let mut out = Vec::new();
    let id = p.meta.id.as_str();
    let mut add = |sev: Severity, text: String| out.push(Issue { severity: sev, id: id.into(), text });
    if !valid_id(id) {
        add(Severity::Error, format!("Kennung „{id}“: nur a–z, 0–9, Punkt, Strich, Unterstrich"));
    }
    if p.name.trim().is_empty() {
        add(Severity::Error, "Bezeichnung fehlt".into());
    }
    if p.bus.trim().is_empty() {
        add(Severity::Error, "Busart fehlt".into());
    }
    let mut keys = HashSet::new();
    for v in &p.values {
        if v.key.is_empty() || !keys.insert(v.key.as_str()) {
            add(Severity::Error, format!("Wert „{}“: Schlüssel leer oder doppelt", v.key));
        }
        if v.address.trim().is_empty() {
            add(Severity::Warning, format!("Wert „{}“: Adresse im Gerät fehlt", v.key));
        }
    }
    if p.values.is_empty() {
        add(Severity::Warning, "keine Werte".into());
    }
    out
}
