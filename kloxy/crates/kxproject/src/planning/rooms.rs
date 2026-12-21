//! Compare provisional service groups. An unassigned zone never implies a shared plant.
use super::*;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub source: Source,
    pub reviewed_by: String,
    pub equipment: BTreeMap<String, u32>,
    pub points: u32,
    pub minutes: Option<u32>,
    pub cost_cents: Option<u32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub room_type: String,
    pub service: Property,
    pub individual: Profile,
    pub shared: Profile,
}
#[derive(Serialize)]
pub struct Estimate {
    pub groups: u64,
    pub equipment: BTreeMap<String, u64>,
    pub points: u64,
    pub minutes: Option<u64>,
    pub cost_cents: Option<u64>,
}
impl Profile {
    fn estimate(&self, n: usize) -> Result<Estimate, String> {
        self.source.validate()?;
        if self.reviewed_by.trim().is_empty() || self.equipment.is_empty() || self.equipment.iter().any(|(k, v)| k.trim().is_empty() || *v == 0) {
            return Err("Geprüftes Mengenprofil fehlt".into());
        }
        let groups = n as u64;
        let total = |v: u32| groups * u64::from(v);
        Ok(Estimate {
            groups,
            equipment: self.equipment.iter().map(|(k, v)| (k.clone(), total(*v))).collect(),
            points: total(self.points),
            minutes: self.minutes.map(total),
            cost_cents: self.cost_cents.map(total),
        })
    }
}
impl Planning {
    pub fn compare_rooms(&self, c: &Comparison) -> Result<serde_json::Value, String> {
        if !self.items.get(&c.room_type).is_some_and(|x| x.kind == Kind::RoomType) || !c.service.allowed(Kind::Room) {
            return Err("Raumtyp oder Bedarf fehlt".into());
        }
        let mut demand = vec![];
        let mut excluded = vec![];
        let mut missing = vec![];
        let mut zones = BTreeMap::<String, Vec<&String>>::new();
        let mut assigned = 0;
        let mut incomplete = false;
        for (id, r) in &self.items {
            if r.kind != Kind::Room || r.parent.as_ref() != Some(&c.room_type) {
                continue;
            }
            if r.binding.is_none() {
                missing.push(format!("{id}: Raum fehlt"));
                continue;
            }
            assigned += 1;
            match self.effective(id, c.service).map(|(_, d)| (d.status, &d.selected.value)) {
                Some((Status::Confirmed, Some(Value::Flag(true) | Value::Text(_)))) => {
                    demand.push(id);
                    let served = if r.zones.is_empty() { &self.items[&c.room_type].zones } else { &r.zones };
                    if served.len() == 1 {
                        zones.entry(served.first().unwrap().code()).or_default().push(id)
                    } else {
                        incomplete = true;
                        missing.push(format!("{id}: eindeutige Zone fehlt"))
                    }
                }
                Some((Status::Excluded, _) | (Status::Confirmed, Some(Value::Flag(false)))) => excluded.push(id),
                _ => missing.push(format!("{id}: Bedarf offen")),
            }
        }
        if self.items[&c.room_type].quantity != Some(assigned) {
            missing.push("Raumanzahl prüfen".into())
        }
        let individual = c.individual.estimate(demand.len())?;
        let shared = c.shared.estimate(zones.len())?;
        let difference = |a: Option<u64>, b: Option<u64>| if incomplete { None } else { a.zip(b).map(|(a, b)| i128::from(b) - i128::from(a)) };
        Ok(
            serde_json::json!({"assigned":assigned,"service":c.service,"rooms":demand,"excluded":excluded,"zones":zones,"missing":missing,"individual":individual,"shared":(!incomplete).then_some(&shared),"profiles":[&c.individual,&c.shared],"delta_minutes":difference(individual.minutes,shared.minutes),"delta_cents":difference(individual.cost_cents,shared.cost_cents),"question":"Je Raum oder gemeinsam je Zone planen? Vorläufige Mengen, keine Bestellung."}),
        )
    }
}
