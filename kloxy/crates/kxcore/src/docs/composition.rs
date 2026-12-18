//! Assemble independent electrical feeders from company-approved alternatives.
//! Keep the stable role key across replacements so regeneration can recognise hand edits.
use super::TypicalSource;
use kxcatalog::{Bind, Channel, Meta, PartKind, Typical, TypicalPart};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    id: String,
    pub(super) aggregate_type: String,
    pub(super) connection: String,
    roles: Vec<Role>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Role {
    key: String,
    channel: Option<Channel>,
    kit: Option<String>,
    device: Option<String>,
    #[serde(default)]
    signal: String,
    /// Company preference order. Only single, unconditional parts qualify.
    alternatives: Vec<String>,
}

impl Recipe {
    pub(super) fn compose(&self, available: &[(Typical, TypicalSource)]) -> Result<Option<Typical>, String> {
        if self.id.trim().is_empty() || self.aggregate_type.trim().is_empty() || self.roles.is_empty() || !matches!(self.connection.as_str(), "wired" | "bus") {
            return Err("Anlagentyp, Anschlussart oder Rollen fehlen.".into());
        }
        if available.iter().any(|(t, _)| t.meta.id == self.id || t.binds.iter().any(|b| b.aggregate_type == self.aggregate_type && (b.variant.is_empty() || b.variant == self.connection))) {
            return Ok(None);
        }
        let mut keys = BTreeSet::new();
        let mut parts = Vec::new();
        let mut sources = Vec::new();
        for r in &self.roles {
            if r.key.trim().is_empty()
                || !keys.insert(&r.key)
                || (self.connection == "bus") != (r.channel == Some(Channel::Bus))
                || match (&r.kit, &r.device, r.channel) {
                    (Some(name), None, None) | (None, Some(name), None) => name.trim().is_empty() || !r.signal.is_empty(),
                    (None, None, Some(_)) => r.signal.trim().is_empty(),
                    _ => true,
                }
            {
                return Err(format!("{} · Rolle oder Anschluss unklar.", r.key));
            }
            let mut chosen = None;
            for id in &r.alternatives {
                let mut candidates = available.iter().filter(|(t, source)| *source == TypicalSource::Catalog && t.meta.id == *id);
                let Some((t, _)) = candidates.next() else { continue };
                let [p] = t.parts.as_slice() else { continue };
                if candidates.next().is_some()
                    || !t.options.is_empty()
                    || !t.pipes.is_empty()
                    || !t.notes.is_empty()
                    || p.when.is_some()
                    || !match &p.what {
                        PartKind::Feeder { device } => !device.trim().is_empty() && (r.channel.is_some() || r.device.as_ref() == Some(device)),
                        PartKind::Kit { name } => r.kit.as_ref() == Some(name),
                        _ => false,
                    }
                    || p.channel != r.channel
                    || p.signal != r.signal
                {
                    continue;
                }
                chosen = Some((id, p));
                break;
            }
            let Some((id, p)) = chosen else {
                return Err(format!("{} · Kein passender Abgang für {:?} {}.", r.key, r.channel, r.signal));
            };
            sources.push(format!("{} = {}", r.key, id));
            parts.push(TypicalPart { key: r.key.clone(), ..p.clone() });
        }
        Ok(Some(Typical {
            meta: Meta::new(&self.id),
            name: self.id.clone(),
            description: sources.join(", "),
            aliases: vec![],
            binds: vec![Bind { aggregate_type: self.aggregate_type.clone(), variant: self.connection.clone() }],
            options: vec![],
            parts,
            pipes: vec![],
            notes: vec![],
            note: String::new(),
        }))
    }
}

#[test]
fn compose_by_port_before_preference() {
    let recipe: Recipe = serde_json::from_value(serde_json::json!({"id":"pair","aggregate_type":"pump","connection":"wired","roles":[
        {"key":"start","channel":"DO","signal":"24V","alternatives":["feedback","enable"]},
        {"key":"return","channel":"DI","signal":"24V","alternatives":["feedback"]}
    ]}))
    .unwrap();
    let feeder = |id: &str, channel| {
        let mut t = kxcatalog::typical::builtin().remove(0);
        t.meta = Meta::new(id);
        t.parts[0].what = PartKind::Feeder { device: id.into() };
        t.parts[0].channel = Some(channel);
        t.parts[0].signal = "24V".into();
        (t, TypicalSource::Catalog)
    };
    let mut catalog = vec![feeder("enable", Channel::Do)];
    assert!(recipe.compose(&catalog).unwrap_err().contains("return"));
    catalog.push(feeder("feedback", Channel::Di));
    let t = recipe.compose(&catalog).unwrap().unwrap();
    assert_eq!(t.parts[0].channel, Some(Channel::Do));
    assert_eq!(t.parts[1].channel, Some(Channel::Di));
    catalog.push((t, TypicalSource::CompanyFile));
    assert!(recipe.compose(&catalog).unwrap().is_none());
}
