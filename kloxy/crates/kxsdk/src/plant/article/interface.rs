//! Compare a specific drawing and controller configuration with one reviewed interface.
//! This says nothing about the hydraulic selection or an installation's release.
use kxcatalog::{
    equipment::evidence::{Fact, Variant},
    ConnRole, Current, Product, Status,
};
use kxmodel::Signal;

pub fn check(product: &Product, variant: &Variant, proposed: &[Fact]) -> Result<(), String> {
    if product.meta.status != Status::Released {
        return Err("Artikel nicht freigegeben.".into());
    }
    let facts = product.verified_facts(variant)?;
    for f in &facts {
        let matches = match f {
            Fact::Supply { millivolts, current } => proposed.iter().any(|p| matches!(p,Fact::Supply{millivolts:v,current:c} if v==millivolts && (*current==Current::AcDc || c==current))),
            _ => proposed.contains(f),
        };
        if !matches {
            return Err(match f {
                Fact::Supply { .. } => "Speisung prüfen.".into(),
                Fact::Protocol { name } => format!("Protokoll {name} prüfen."),
                Fact::Endpoint { name, function, .. } => format!("Anschluss {name} und Richtung von {function} prüfen."),
                Fact::Signal { function, code } => format!("{function} benötigt {code}."),
                Fact::Scaling { function, .. } => format!("Skalierung von {function} prüfen."),
            });
        }
    }
    if !facts.iter().any(|f| matches!(f, Fact::Supply { .. })) || !facts.iter().any(|f| matches!(f, Fact::Protocol { .. })) {
        return Err("Speisung oder Schnittstelle nicht belegt.".into());
    }
    if !facts.iter().any(|f| matches!(f, Fact::Endpoint { .. })) {
        return Err("Anschlüsse fehlen.".into());
    }
    for f in &facts {
        if let Fact::Endpoint { role: ConnRole::SignalIn | ConnRole::SignalOut, function, .. } = f {
            let code = facts
                .iter()
                .find_map(|f| match f {
                    Fact::Signal { function: n, code } if n == function => Signal::from_code(code),
                    _ => None,
                })
                .ok_or_else(|| format!("Signal von {function} nicht belegt."))?;
            if !code.is_binary() && !facts.iter().any(|f| matches!(f,Fact::Scaling{function:n,..} if n==function)) {
                return Err(format!("Skalierung von {function} fehlt."));
            }
        }
    }
    if proposed.len() != facts.len() {
        return Err("Weitere oder doppelte Anschlüsse und Angaben prüfen.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxcatalog::equipment::evidence::{Contact, Observation};

    fn actuator() -> Vec<Fact> {
        let mut facts = vec![Fact::Supply { millivolts: 24000, current: Current::AcDc }, Fact::Protocol { name: "wired".into() }];
        for (name, role, function) in [("1", ConnRole::Zero, "G0"), ("2", ConnRole::Plus, "G"), ("3", ConnRole::SignalIn, "Y"), ("5", ConnRole::SignalOut, "U")] {
            facts.push(Fact::Endpoint { kind: Contact::Lead, name: name.into(), role, function: function.into() });
        }
        for function in ["Y", "U"] {
            facts.push(Fact::Signal { function: function.into(), code: Signal::V2to10.code().into() });
            facts.push(Fact::Scaling { function: function.into(), low: 0, high: 100, unit: "%".into() });
        }
        facts
    }

    #[test]
    fn only_a_reviewed_exact_variant_matches_the_drawing_and_controller() {
        let mut product = Product { maker: "Test".into(), order_number: "A24".into(), ..Default::default() };
        product.meta.status = Status::Released;
        let v = Variant { maker: "Test".into(), series: "A".into(), order: "A24".into(), market: "CH".into(), revision: "1".into() };
        let drawing = actuator();
        let records: Vec<_> =
            drawing.iter().map(|fact| Observation { variant: v.clone(), source: "Fixture".into(), page: if matches!(fact, Fact::Endpoint { .. }) { 3 } else { 1 }, fact: fact.clone() }).collect();
        let mut invalid = records.clone();
        invalid.last_mut().unwrap().page = 0;
        assert!(product.observe(invalid).is_err());
        assert!(product.evidence.is_empty());
        assert_eq!(product.observe(records.clone()).unwrap(), records.len());
        assert!(check(&product, &v, &drawing).is_err());
        for item in &records {
            product.review_observation(item, "Test").unwrap();
        }
        assert_eq!(product.observe(records.clone()).unwrap(), 0);
        let mut product: Product = serde_json::from_str(&serde_json::to_string(&product).unwrap()).unwrap();
        check(&product, &v, &drawing).unwrap();
        let mut changed = drawing.clone();
        changed.reverse();
        check(&product, &v, &changed).unwrap();
        for (i, replacement) in [
            (0, Fact::Supply { millivolts: 230000, current: Current::Ac }),
            (1, Fact::Protocol { name: "bus".into() }),
            (5, Fact::Endpoint { kind: Contact::Lead, name: "4".into(), role: ConnRole::SignalOut, function: "U".into() }),
            (5, Fact::Endpoint { kind: Contact::Terminal, name: "5".into(), role: ConnRole::SignalOut, function: "U".into() }),
            (4, Fact::Endpoint { kind: Contact::Lead, name: "3".into(), role: ConnRole::SignalOut, function: "U".into() }),
            (6, Fact::Signal { function: "Y".into(), code: Signal::V0to10.code().into() }),
            (7, Fact::Scaling { function: "Y".into(), low: 0, high: 90, unit: "%".into() }),
        ] {
            let mut changed = drawing.clone();
            changed[i] = replacement;
            assert!(check(&product, &v, &changed).is_err());
        }
        assert!(check(&product, &v, &drawing[1..]).is_err());
        let mut newer = records[6].clone();
        newer.variant.revision = "2".into();
        product.observe(vec![newer.clone()]).unwrap();
        product.review_observation(&newer, "Test").unwrap();
        assert!(check(&product, &newer.variant, &drawing).is_err());
        check(&product, &v, &drawing).unwrap();
        let mut conflict = records[6].clone();
        conflict.fact = Fact::Signal { function: "Y".into(), code: "0-10V".into() };
        conflict.source = "Other".into();
        product.observe(vec![conflict]).unwrap();
        assert!(check(&product, &v, &drawing).unwrap_err().contains("Widersprüchliche"));
    }
}
