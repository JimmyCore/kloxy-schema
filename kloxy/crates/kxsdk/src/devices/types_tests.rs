//! Every Saia card loads as a device type without losing a terminal, a channel or a port.

use super::types::{from_module, module_type_id, role_of};
use kxcatalog::{ConnKind, ConnRole, Status};
use kxplc::Catalog;

#[test]
fn every_saia_card_is_a_device_type_without_loss() {
    let all = Catalog::bundled().all();
    assert!(all.len() > 50, "the bundled Saia data: {}", all.len());
    for m in all {
        let t = from_module(m);
        let what = &m.typ;
        assert_eq!((t.typ.as_str(), t.maker.as_str(), t.name.as_str()), (m.typ.as_str(), m.maker.as_str(), m.title.as_str()), "{what}");
        assert_eq!(t.meta.id, module_type_id(&m.typ));
        // every terminal once, as printed and with its label
        let mut names: Vec<&str> = t.connections.iter().map(|c| c.name.as_str()).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "{what}: a terminal twice");
        for term in &m.terminals {
            let c = t.connections.iter().find(|c| c.name == term.id).unwrap_or_else(|| panic!("{what}: terminal {} missing", term.id));
            assert_eq!(c.label, term.label, "{what} {}", term.id);
        }
        // every channel a group, its terminals with their roles and signals, in order
        for ch in &m.channels {
            let g = t.groups.iter().find(|g| g.name == ch.name).unwrap_or_else(|| panic!("{what}: channel {}", ch.name));
            assert_eq!((g.kind.as_str(), g.index, &g.reference), (ch.kind.code(), Some(ch.index), &ch.reference), "{what} {}", ch.name);
            for term in &ch.terminals {
                let c = t.connections.iter().find(|c| c.name == term.terminal).unwrap();
                assert_eq!((c.group.as_str(), c.role), (ch.name.as_str(), role_of(term.role, ch.kind)), "{what} {} {}", ch.name, term.terminal);
                let signals: Vec<&str> = ch.signals.iter().map(|s| s.code()).collect();
                assert_eq!(c.limits.signals, signals, "{what} {}", ch.name);
            }
        }
        // every port a group with its protocol, every variant an option of one choice
        for p in &m.ports {
            let g = t.groups.iter().find(|g| g.name == p.name).unwrap_or_else(|| panic!("{what}: port {}", p.name));
            assert_eq!(g.protocol, p.protocol);
            for id in &p.terminals {
                let c = t.connections.iter().find(|c| &c.name == id).unwrap();
                assert!(c.group == p.name || m.channels.iter().any(|ch| ch.name == c.group), "{what} {id}");
            }
            for v in &p.variants {
                let o = t.option(&format!("{}={}", p.select, v.value)).unwrap_or_else(|| panic!("{what}: variant {}", v.value));
                assert_eq!(o.choice, p.select);
                assert_eq!(t.groups_with(std::slice::from_ref(&o.key)).iter().find(|g| g.name == p.name).map(|g| g.protocol.as_str()), Some(v.protocol.as_str()));
                let got: Vec<(&str, &str)> = o.connections.iter().map(|c| (c.name.as_str(), c.label.as_str())).collect();
                let want: Vec<(&str, &str)> = v.labels.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
                assert_eq!(got, want, "{what} {}", v.value);
            }
        }
    }
}

#[test]
fn inputs_read_and_outputs_give_and_contacts_keep_their_role() {
    let cat = Catalog::bundled();
    let di = from_module(cat.get("PCD2.E110").unwrap());
    assert!(di.connections.iter().filter(|c| !c.group.is_empty()).all(|c| c.role == ConnRole::SignalIn));
    assert!(di.connections.iter().all(|c| c.kind == ConnKind::Terminal));
    let relay = from_module(cat.get("PCD3.A200").unwrap());
    assert!(relay.connections.iter().filter(|c| !c.group.is_empty()).all(|c| c.role == ConnRole::SignalOut));
    assert_eq!(relay.connections.iter().filter(|c| c.group.is_empty()).map(|c| (c.name.as_str(), c.role)).collect::<Vec<_>>(), [("8", ConnRole::Plus), ("9", ConnRole::Zero)], "coil supply");
    let changeover = cat.all().iter().find(|m| m.channels.iter().any(|c| c.terminals.iter().any(|t| t.role == kxplc::Role::Make))).map(from_module).expect("a changeover card");
    assert!(changeover.connections.iter().any(|c| c.role == ConnRole::ContactMake), "{}", changeover.typ);
}

#[test]
fn the_life_of_a_card_sets_the_status() {
    for m in Catalog::bundled().all() {
        let want = match (&m.lifecycle, m.review.is_checked()) {
            (kxplc::Lifecycle::Discontinued { .. }, _) => Status::Deprecated,
            (_, true) => Status::Released,
            _ => Status::Draft,
        };
        assert_eq!(from_module(m).meta.status, want, "{}", m.typ);
    }
}

mod typed {
    use super::super::types::{type_of, typed_connections};
    use kxcatalog::{Conn, ConnRole, DevOption, DeviceType, Meta};
    use kxmodel::{Class, Device, DeviceId, Devices, PlacementId, PlacementInfo, Role};

    fn view(id: i64, role: Role, article: &str, pins: &[&str]) -> PlacementInfo {
        PlacementInfo {
            id: PlacementId::from_i64(id),
            device: Some(DeviceId::from_i64(1)),
            page: 102,
            location: "102.1".into(),
            class: Class::Equipment,
            role,
            letter: String::new(),
            symbol: String::new(),
            name: String::new(),
            article: article.into(),
            pins: pins.iter().map(|s| s.to_string()).collect(),
            master: None,
            partner: None,
            slots: vec![],
            texts: vec![],
            card: None,
            terminal: None,
            cable: None,
            channel: None,
        }
    }

    fn pump(views: Vec<PlacementInfo>) -> Devices {
        Devices::new(vec![Device { id: DeviceId::from_i64(1), tag: "M1".into(), class: Class::Equipment, plant: String::new(), place: String::new(), placements: vec![] }], vec![], views)
    }

    fn pump_type() -> DeviceType {
        let c = |n: &str, role| Conn { name: n.into(), role, ..Default::default() };
        DeviceType {
            meta: Meta::new("geraet.pumpe"),
            typ: "UP 25".into(),
            connections: vec![c("L", ConnRole::L), c("N", ConnRole::N), c("PE", ConnRole::Pe)],
            options: vec![DevOption {
                key: "stoermeldung".into(),
                label: "Störmeldung".into(),
                connections: vec![c("11", ConnRole::ContactCommon), c("14", ConnRole::ContactMake)],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_device_finds_its_type_by_the_article_of_its_views() {
        let types = [pump_type()];
        let plc = |a: &str| kxplc::Catalog::bundled().get(a).cloned();
        let one = DeviceId::from_i64(1);
        assert_eq!(type_of(&pump(vec![view(10, Role::Main, "up 25", &["L"])]), one, &types, plc).map(|t| t.meta.id), Some("geraet.pumpe".into()));
        assert_eq!(
            type_of(&pump(vec![view(10, Role::Main, "", &["L"]), view(20, Role::Linked, "UP 25", &["11"])]), one, &types, plc).map(|t| t.meta.id),
            Some("geraet.pumpe".into()),
            "any view's article"
        );
        assert_eq!(type_of(&pump(vec![view(10, Role::Main, "PCD2.E110", &[])]), one, &types, plc).map(|t| t.meta.id), Some("plc.pcd2.e110".into()), "a PLC card by its module");
        assert!(type_of(&pump(vec![view(10, Role::Main, "", &["L"])]), one, &types, plc).is_none());
        let own = DeviceType { meta: Meta::new("geraet.e110"), typ: "PCD2.E110".into(), ..Default::default() };
        assert_eq!(type_of(&pump(vec![view(10, Role::Main, "PCD2.E110", &[])]), one, &[own], plc).map(|t| t.meta.id), Some("geraet.e110".into()), "the company's own type first");
    }

    #[test]
    fn the_connections_come_from_the_type_with_its_options_and_what_is_drawn() {
        let d = pump(vec![view(10, Role::Main, "UP 25", &["L", "N", "PE"]), view(20, Role::Linked, "", &["X9"])]);
        let t = pump_type();
        let row = |c: &super::super::types::TypedConn| (c.name.clone(), c.option.as_ref().map(|o| o.1.clone()), c.drawn_only, c.views.len());
        let plain: Vec<_> = typed_connections(&d, DeviceId::from_i64(1), Some(&t), &[]).iter().map(row).collect();
        assert_eq!(plain, [("L".into(), None, false, 1), ("N".into(), None, false, 1), ("PE".into(), None, false, 1), ("X9".into(), None, true, 1)]);
        let with: Vec<_> = typed_connections(&d, DeviceId::from_i64(1), Some(&t), &["stoermeldung".into()]).iter().map(row).collect();
        assert_eq!(with[3..5], [("11".into(), Some("Störmeldung".into()), false, 0), ("14".into(), Some("Störmeldung".into()), false, 0)], "free extra terminals");
        let untyped: Vec<_> = typed_connections(&d, DeviceId::from_i64(1), None, &[]).iter().map(|c| c.drawn_only).collect();
        assert_eq!(untyped, [true; 4]);
    }
}
