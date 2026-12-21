use super::*;
use crate::principle::graph::{arrow_findings, Arrow, PNet};
use kxmodel::PlacementId;

fn port(page: i64, n: u32) -> Port {
    Port { page, id: ElementId::from_u32(n) }
}
fn point(n: u32, x: f64) -> PortRef {
    PortRef { sym: Some(PlacementId::from_i64(i64::from(n / 2))), name: format!("P{n}"), named: true, obj: port(1, n).id, at: [x, 0.], label: String::new() }
}
fn sheet(page: i64, medium: &str, direction: f64) -> PGraph {
    let mut g = PGraph { page, ..Default::default() };
    for n in [1, 3] {
        let line = port(page, 10 + n).id;
        let arrow = g.arrows.len();
        g.arrows.push(Arrow { obj: port(page, 20 + n).id, at: [5., 0.], dir: [direction, 0.], line: Some(line) });
        g.nets.push(PNet { lines: vec![line], ports: vec![point(n, 0.), point(n + 1, 10.)], media: vec![medium.into()], arrows: vec![arrow], ..Default::default() });
    }
    g.free_ports.push(point(5, 20.));
    arrow_findings(&mut g, &[(port(page, 11).id, [0., 0.], [10., 0.]), (port(page, 13).id, [0., 0.], [10., 0.])]);
    g
}
fn link(n: &mut Network) {
    n.passages.insert((port(1, 2), port(1, 3)), Passage::Mixing);
    n.continuations.insert("R".into(), (port(1, 4), port(2, 1)));
}
fn branch(m: &str) -> Branch {
    Branch {
        name: "return".into(),
        source: "K01/R".into(),
        start: port(1, 1),
        steps: vec![
            (Step::Pipe(m.into()), port(1, 2)),
            (Step::Equipment(Passage::Mixing), port(1, 3)),
            (Step::Pipe(m.into()), port(1, 4)),
            (Step::Continuation("R".into()), port(2, 1)),
            (Step::Pipe(m.into()), port(2, 2)),
        ],
    }
}
#[test]
fn branches_preserve_open_ports_and_report_the_changed_sheet() {
    for m in ["water", "air"] {
        let mut net = Network::default();
        net.replace(sheet(1, m, 1.)).unwrap();
        net.replace(sheet(2, m, 1.)).unwrap();
        link(&mut net);
        let b = branch(m);
        assert_eq!(net.verify(&b), []);
        assert!(net.is_open(port(2, 5)));
        let mut wrong = b.clone();
        wrong.steps[4] = (Step::Sensor(m.into()), port(2, 3));
        assert_eq!(net.verify(&wrong)[0].to, port(2, 3));
        net.passages.insert((port(1, 2), port(1, 3)), Passage::Closed);
        assert_eq!(net.verify(&b)[0].from, port(1, 2));
        for (medium, direction) in [("other", 1.), (m, -1.), (m, 0.)] {
            net.replace(sheet(2, medium, direction)).unwrap();
            link(&mut net);
            let mut fresh = Network::default();
            fresh.replace(sheet(2, medium, direction)).unwrap();
            fresh.replace(sheet(1, m, 1.)).unwrap();
            link(&mut fresh);
            let errors = net.verify(&b);
            assert_eq!(errors, fresh.verify(&b));
            assert_eq!(errors[0].source, "K01/R");
            assert_eq!(errors[0].to.page, 2);
        }
    }
}

#[test]
fn duplicate_ids_do_not_replace_the_last_good_graph() {
    let mut net = Network::default();
    net.replace(sheet(1, "air", 1.)).unwrap();
    net.replace(sheet(2, "air", 1.)).unwrap();
    link(&mut net);
    let mut duplicate = sheet(1, "air", -1.);
    duplicate.free_ports.push(point(1, 50.));
    assert!(net.replace(duplicate).is_err());
    assert!(net.verify(&branch("air")).is_empty());
    let mut reversed = sheet(1, "air", 1.);
    reversed.nets[0].ports[0].name = "Eintritt".into();
    net.replace(reversed).unwrap();
    link(&mut net);
    assert_eq!(net.verify(&branch("air"))[0].reason, "Ein- und Austritt vertauscht");
}
