//! Closed sets of functional paths for the supported public assemblies.
use super::super::starter::examples::Family;
use super::*;
use kxproject::planning::Value as Fact;

type Paths = BTreeMap<String, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Check {
    family: Family,
    source: Source,
    #[serde(default)]
    protected: Paths,
    #[serde(default)]
    gaps: BTreeSet<String>,
    proposed: Option<Paths>,
    basis: Option<String>,
}

impl Check {
    pub(super) fn evaluate(self, p: &Project, root: &str) -> Result<Value, String> {
        use Family::*;
        let Self { family, source, protected, gaps, proposed, basis } = self;
        if !cited(&source) || protected.len() > 128 || proposed.as_ref().is_some_and(|m| m.len() > 1024) {
            return Err("Beleg und Umfang prüfen.".into());
        }
        let mut paths = Paths::new();
        let mut roles = BTreeMap::new();
        let mut motor = |id: &str| {
            paths.insert(format!("{id}.S01"), format!("{id}.R01"));
        };
        let expected = match family {
            Heating => {
                motor("H01.PU001");
                roles.extend([("H01.PU001", Kind::Pump), ("H01.V01", Kind::Valve), ("H01.T01", Kind::Sensor), ("H01.T02", Kind::Sensor)]);
                paths.extend(pairs(&[("H01.T01", "H01.V01"), ("H01.T02", "H01.return"), ("H01.MV001.Y01", "H01.TF001.X01")]));
                "H01"
            }
            Ventilation => {
                motor("L01.VE001");
                motor("L01.VE002");
                roles.extend([
                    ("L01.F01", Kind::Fan),
                    ("L01.F02", Kind::Fan),
                    ("L01.T01", Kind::Sensor),
                    ("L01.T02", Kind::Sensor),
                    ("L01.D01", Kind::Damper),
                    ("L01.D02", Kind::Damper),
                    ("L01.D03", Kind::Damper),
                ]);
                paths.extend(pairs(&[
                    ("L01.T01", "L01.F01"),
                    ("L01.T02", "L01.F02"),
                    ("L01.KL003.Y01", "L01.TF001.X01"),
                    ("L01.F01", "L01.recovery.supply"),
                    ("L01.F02", "L01.recovery.extract"),
                    ("L01.recovery.supply", "L01.D01"),
                    ("L01.recovery.extract", "L01.D02"),
                    ("L01.bypass", "L01.D03"),
                ]));
                "L01"
            }
            Cooling => {
                roles.extend([("K01.V01", Kind::Valve), ("K01.T01", Kind::Sensor), ("K01.T02", Kind::Sensor)]);
                paths.extend(pairs(&[("K01.T01", "K01.V01"), ("K01.T02", "K01.coil.return"), ("K01.coil.inlet", "K01.T01"), ("K01.RV001.Y01", "K01.TF001.X01")]));
                "K01"
            }
            Combined => {
                motor("H02.PU001");
                motor("L02.VE001");
                roles.extend([("H02.PU001", Kind::Pump), ("H02.V01", Kind::Valve), ("H02.T01", Kind::Sensor), ("L02.F01", Kind::Fan), ("L02.T01", Kind::Sensor)]);
                paths.extend(pairs(&[("H02.T01", "H02.V01"), ("L02.T01", "L02.F01"), ("L02.coil", "H02.coil"), ("H02.RV001.Y01", "H02.TF001.X01")]));
                "H02"
            }
            Rooms => "R01",
        };
        if root != expected {
            return Err("Anlage passt nicht zum Funktionsprofil.".into());
        }
        let plan = p.planning();
        let mut findings = vec![];
        let media: &[(&str, &str)] = match family {
            Heating => &[("H01", "Wasser")],
            Cooling => &[("K01", "Kaltwasser")],
            Combined => &[("H02", "Heizwasser"), ("L02", "Luft")],
            Ventilation => &[("L01", "Luft")],
            Rooms => &[],
        };
        for &(id, medium) in media {
            if !plan
                .effective(id, Property::Medium)
                .is_some_and(|(_, d)| matches!(d.status, Status::Proposed | Status::Confirmed) && !d.deferred && d.selected.value == Some(Fact::Text(medium.into())))
            {
                findings.push(json!({"object":id,"expectedMedium":medium}));
            }
        }
        for (&id, &kind) in &roles {
            if !plan.items().get(id).is_some_and(|item| item.kind == kind && item.parent.as_deref() == id.split_once('.').map(|x| x.0)) {
                findings.push(json!({"object":id,"expectedRole":kind}));
            }
        }
        if matches!(family, Rooms) {
            let total = plan.items()[root].quantity.ok_or("Raumtyp fehlt.")?;
            let rooms: Vec<_> = plan.items().iter().filter(|(_, r)| r.parent.as_deref() == Some(root)).collect();
            if rooms.len() != total as usize || total == 0 || total > 512 {
                findings.push(json!({"object":root,"expectedRooms":total,"listed":rooms.len()}));
            }
            for (id, _) in rooms {
                match plan.effective(id, Property::Cooling).map(|(_, d)| d) {
                    Some(d) if d.status == Status::Excluded => (),
                    Some(d) if d.approved() && d.selected.value == Some(Fact::Flag(false)) => (),
                    Some(d) if d.approved() && d.selected.value == Some(Fact::Flag(true)) => {
                        paths.insert(format!("{id}.cooling"), format!("{id}.demand"));
                    }
                    _ => findings.push(json!({"object":id,"expected":"Kühlbedarf bestätigen"})),
                }
            }
        }
        if gaps.iter().any(|k| k != "H01.T02" || !paths.contains_key(k) || protected.contains_key(k))
            || protected.iter().any(|(k, v)| v.trim().is_empty() || (paths.get(k) != Some(v) && !k.starts_with("existing:")))
        {
            return Err("Geschützte Verbindungen oder offene Enden widersprechen dem Profil.".into());
        }
        paths.extend(protected.clone());
        let stamp = token((p.planning_revision(), family, &source, &paths, &gaps, &protected));
        if let Some(actual) = &proposed {
            if basis.as_ref() != Some(&stamp) {
                return Err("Prüfgrundlage geändert. Funktionspfade neu laden.".into());
            }
            for (id, value) in &paths {
                if actual.get(id) != Some(value) && (!gaps.contains(id) || actual.contains_key(id)) {
                    findings.push(json!({"object":id,"actual":actual.get(id),"expected":value}));
                }
            }
            for (id, value) in actual.iter().filter(|(id, _)| !paths.contains_key(*id)) {
                findings.push(json!({"object":id,"actual":value,"expected":null,"action":"Nicht belegte Verbindung entfernen."}));
            }
        }
        Ok(json!({"basis":stamp,"source":source,"roles":roles,"expected":paths,"protected":protected,"gaps":gaps,
            "matches":proposed.is_some() && findings.is_empty(),"findings":findings,"verified":false}))
    }
}

fn pairs(edges: &[(&str, &str)]) -> Paths {
    edges.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}
