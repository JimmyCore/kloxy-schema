//! Compare candidate layouts without reserving a slot or editing the installed station.
use crate::{auto_assign, check, AutoOptions, Catalog, CheckContext, Demand, Placed, PlcProject, Severity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub limit: u32,
    pub reserve: u32,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub source: String,
    pub station: u32,
    pub spare_channels: u8,
    pub modules: Budget,
    pub cabinet_mm: Budget,
    pub terminals: Budget,
    pub supply_ma: Budget,
    pub bus: Budget,
    pub installed_mm: u32,
    pub installed_ma: u32,
    pub installed_terminals: u32,
    pub per_channel_terminals: u32,
    pub per_channel_ma: u32,
    pub cards: BTreeMap<u16, Card>,
    pub nodes: BTreeMap<String, Node>,
}
#[derive(Deserialize, Serialize)]
pub struct Card {
    pub article: String,
    pub width_mm: u32,
    pub supply_ma: u32,
}
#[derive(Deserialize, Serialize)]
pub struct Node {
    pub address: u16,
    pub supply_ma: u32,
    pub article: String,
    pub terminals: u32,
    pub width_mm: u32,
}

impl Profile {
    pub fn compare(&self, cat: &Catalog, p: &PlcProject, demands: &[Demand]) -> Result<serde_json::Value, String> {
        if self.source.trim().is_empty() || self.per_channel_terminals == 0 {
            return Err("Profil oder Klemmenbedarf fehlt".into());
        }
        let wired = self.variant(cat, p, demands, false)?;
        let bus = self.variant(cat, p, demands, true)?;
        Ok(serde_json::json!({"profile":self,"wired":wired,"bus":bus,"provisional":true}))
    }
    fn variant(&self, cat: &Catalog, p: &PlcProject, demands: &[Demand], bus: bool) -> Result<serde_json::Value, String> {
        let mut next = p.clone();
        let mut issues = vec![];
        let mut parts = BTreeMap::<&str, u64>::new();
        let mut mm = u64::from(self.installed_mm);
        let mut ma = u64::from(self.installed_ma);
        let mut terminals = u64::from(self.installed_terminals);
        let st = next.station_mut(self.station).ok_or("Station fehlt")?;
        for (&slot, card) in &self.cards {
            if st.module_at(slot).is_some() || cat.get(&card.article).is_none() || card.width_mm == 0 {
                issues.push(format!("Steckplatz {slot} belegt oder Modul unbekannt"));
                continue;
            }
            st.modules.push(Placed { slot, typ: card.article.clone(), ..Default::default() });
            *parts.entry(&card.article).or_default() += 1;
            ma += u64::from(card.supply_ma);
            mm += u64::from(card.width_mm);
        }
        let modules = st.modules.len() as u64;
        let mut addresses = BTreeSet::new();
        for address in p.stations.iter().filter_map(|s| s.bus_addr) {
            if !addresses.insert(address) {
                issues.push(format!("Busadresse {address} doppelt"))
            }
        }
        let locked: BTreeSet<_> = p.stations.iter().flat_map(|st| st.uses.iter().map(|u| &u.dp)).collect();
        let mut todo = vec![];
        let mut network = BTreeMap::new();
        let mut keys = BTreeSet::new();
        for d in demands {
            if !keys.insert(&d.dp) {
                issues.push(format!("Datenpunkt {} doppelt", d.dp));
                continue;
            }
            if bus && self.nodes.contains_key(&d.device) && !locked.contains(&d.dp) {
                let node = &self.nodes[&d.device];
                if !network.contains_key(&d.device) {
                    if d.device.is_empty() || node.article.trim().is_empty() || !addresses.insert(node.address) {
                        issues.push(format!("{}: Busadresse {} doppelt oder Gerät fehlt", d.device, node.address));
                        todo.push(d.clone());
                        continue;
                    }
                    *parts.entry(&node.article).or_default() += 1;
                    ma += u64::from(node.supply_ma);
                    mm += u64::from(node.width_mm);
                    terminals += u64::from(node.terminals);
                }
                network.entry(&d.device).or_insert_with(Vec::new).push(&d.dp);
            } else {
                todo.push(d.clone())
            }
        }
        let (proposals, missing) = auto_assign(cat, &next, self.station, &todo, &AutoOptions { spare_channels: self.spare_channels, set_config: false });
        let n = proposals.len() as u64;
        ma += n * u64::from(self.per_channel_ma);
        terminals += n * u64::from(self.per_channel_terminals);
        let station = next.station_mut(self.station).ok_or("Station fehlt")?;
        station.uses.extend(proposals.iter().map(|v| crate::ChannelUse { dp: v.dp.clone(), slot: v.slot, channel: v.channel.clone(), ..Default::default() }));
        let context = CheckContext { demands: &todo, spare_channels: Some(self.spare_channels), ..Default::default() };
        for f in check(cat, &next, &context) {
            if f.severity == Severity::Error {
                issues.push(f.message)
            }
        }
        let mut remaining = BTreeMap::new();
        for (key, used, b) in [
            ("modules", modules, &self.modules),
            ("cabinet_mm", mm, &self.cabinet_mm),
            ("supply_ma", ma, &self.supply_ma),
            ("terminals", terminals, &self.terminals),
            ("bus", addresses.len() as u64, &self.bus),
        ] {
            let free = i128::from(b.limit) - i128::from(b.reserve) - i128::from(used);
            if free < 0 {
                issues.push(format!("{key}: Kapazität um {} überschritten", -free))
            }
            remaining.insert(key, free);
        }
        let channels: Vec<_> = proposals.iter().map(|v| (&v.dp, v.slot, &v.channel)).collect();
        Ok(
            serde_json::json!({"channels":channels,"network":network,"unassigned":missing,"issues":issues,"remaining":remaining,"added_parts":parts,"added_terminals":terminals-u64::from(self.installed_terminals)}),
        )
    }
}

#[test]
fn bus_capacity_preserves_installed_channels_and_reports_overload() {
    use crate::{ChannelUse, IoClass, Station};
    let mut project = PlcProject::default();
    project.stations.push(Station { id: 1, bus_addr: Some(1), uses: vec![ChannelUse { dp: "A".into(), channel: "X".into(), ..Default::default() }], ..Default::default() });
    let initial = project.clone();
    let demand = |key: &str| Demand { dp: key.into(), device: key.into(), class: IoClass::Di, signal: None, text: String::new() };
    let node = |address| Node { article: "Node".into(), address, width_mm: 10, supply_ma: 20, terminals: 2 };
    let budget = || Budget { limit: 20, reserve: 1 };
    let profile = Profile {
        source: "test".into(),
        station: 1,
        spare_channels: 1,
        modules: budget(),
        cabinet_mm: budget(),
        terminals: budget(),
        supply_ma: budget(),
        bus: budget(),
        installed_mm: 0,
        installed_ma: 0,
        installed_terminals: 0,
        per_channel_terminals: 1,
        per_channel_ma: 1,
        cards: BTreeMap::new(),
        nodes: [("A".into(), node(3)), ("B".into(), node(2)), ("C".into(), node(1))].into(),
    };
    let report = profile.compare(Catalog::bundled(), &project, &[demand("A"), demand("B"), demand("C")]).unwrap();
    assert_eq!(project, initial);
    assert_eq!(report["bus"]["added_parts"]["Node"], 1);
    assert_eq!(report["bus"]["remaining"]["supply_ma"], -1);
    assert!(report["bus"]["issues"].to_string().contains("doppelt"));
    assert_eq!(report["wired"]["unassigned"].as_array().unwrap().len(), 2);
    assert_eq!(report["bus"]["unassigned"].as_array().unwrap().len(), 1);
}
