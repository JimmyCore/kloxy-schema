use super::*;
impl Source {
    pub(super) fn validate(&self) -> Result<(), String> {
        if [&self.document, &self.version, &self.location, &self.author].iter().any(|x| x.trim().is_empty() || x.len() > 512) {
            return Err("Quelle, Version, Fundstelle und Autor angeben.".into());
        }
        Ok(())
    }
}
// Preserve the cited text in planning. Only the exact range code enters the device binding.
pub(super) fn actuation_code(text: &str) -> &str {
    use kxmodel::Signal;
    match text.trim().replace(['–', '…'], "-").replace(' ', "").as_str() {
        "2-10V" => Signal::V2to10.code(),
        "0-10V" => Signal::V0to10.code(),
        _ => text,
    }
}

impl Property {
    pub fn allowed(self, kind: Kind) -> bool {
        kind.keys().contains(&self)
    }
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            Self::Communication => &["wired", "bus"],
            Self::Actuation => &["0-10V", "2-10V", "3-point", "on-off", "bus"],
            _ => &[],
        }
    }
}
impl Evidence {
    pub fn power_kw(&self) -> Option<f64> {
        let Some(Value::Number(n)) = self.value else { return None };
        match self.unit.as_str() {
            "W" => Some(n / 1000.0),
            "kW" => Some(n),
            _ => None,
        }
    }
    pub(super) fn validate(&self, key: Property) -> Result<(), String> {
        self.source.validate()?;
        let valid = match (&self.value, key) {
            (None, _) => self.unit.is_empty(),
            (Some(Value::Number(n)), Property::Power) => n.is_finite() && *n >= 0.0 && matches!(self.unit.as_str(), "W" | "kW"),
            (Some(Value::Text(s)), Property::Medium | Property::Sensor | Property::Actuator) => !s.trim().is_empty() && s.len() <= 512 && self.unit.is_empty(),
            (Some(Value::Text(s)), Property::Actuation) => key.choices().contains(&actuation_code(s)) && self.unit.is_empty(),
            (Some(Value::Text(s)), _) => key.choices().contains(&s.as_str()) && self.unit.is_empty(),
            (Some(Value::Flag(_)), _) => key.choices().is_empty() && !matches!(key, Property::Power | Property::Medium) && self.unit.is_empty(),
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err("Wert oder Einheit ungültig.".into())
        }
    }
}
impl Decision {
    pub fn approved(&self) -> bool {
        matches!(self.status, Status::Confirmed | Status::Excluded)
    }
    pub(super) fn validate(&self, kind: Kind, key: Property) -> Result<(), String> {
        if !key.allowed(kind) {
            return Err("Eigenschaft unzulässig.".into());
        }
        self.selected.validate(key)?;
        for other in self.alternatives.iter().chain(&self.rejected).chain(&self.corroborations) {
            other.validate(key)?;
        }
        if (self.status == Status::Conflict) != self.prior.is_some() || self.prior == Some(Status::Conflict) {
            return Err("Ungültiger Konfliktstatus.".into());
        }
        let underlying = self.prior.unwrap_or(self.status);
        if underlying == Status::Excluded && (!matches!(kind, Kind::Room | Kind::RoomType) || self.reason.trim().is_empty()) {
            return Err("Ausschluss nur bei Raumleistungen mit Begründung.".into());
        }
        if matches!(underlying, Status::Confirmed | Status::Excluded) && self.reviewed_by.trim().is_empty() {
            return Err("Prüfer fehlt.".into());
        }
        if (self.status == Status::Conflict) == self.alternatives.is_empty() || matches!(underlying, Status::Open | Status::Excluded) != self.selected.value.is_none() {
            return Err("Entscheid und Belege passen nicht zusammen.".into());
        }
        Ok(())
    }
    pub(super) fn suggest(&mut self, next: Evidence) {
        if self.selected == next || self.alternatives.contains(&next) || self.rejected.contains(&next) {
            return;
        }
        if self.selected.value == next.value && self.selected.unit == next.unit {
            if !self.corroborations.contains(&next) {
                self.corroborations.push(next);
            }
            return;
        }
        if self.status != Status::Conflict {
            self.prior = Some(self.status);
        }
        self.alternatives.push(next);
        self.status = Status::Conflict;
        self.deferred = false;
    }
}
