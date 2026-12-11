//! Switching simulation on a project: simtry <project.ewf>
use kxewf::session::Session;
use kxmodel::sim::{simulate, SimState};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = Session::open(std::path::Path::new(&a[1])).unwrap();
    let pot = s.potentials().unwrap();
    let name = |s: &Session, id: kxmodel::PlacementId| format!("{}({})", s.tag_of(id, 12), pot.fact(id).map(|f| f.family.as_str()).unwrap_or_default());
    let mut st = SimState::default();
    let r = simulate(&pot, &st);
    println!("idle: stable {} energized {:?}", r.stable, r.energized.iter().map(|x| name(&s, *x)).collect::<Vec<_>>());
    st.coils_on = r.coils_on.clone();
    let mut manual: Vec<kxmodel::PlacementId> = pot.facts.iter().filter(|(_, f)| f.family.as_str() == "Kon_S").map(|(i, _)| *i).collect();
    manual.sort();
    for m in manual {
        let mut t = st.clone();
        t.actuated.insert(m);
        let r1 = simulate(&pot, &t);
        t.actuated.remove(&m);
        t.coils_on = r1.coils_on.clone();
        let r2 = simulate(&pot, &t);
        let pins: Vec<String> = pot.sym_pins.get(&m).map(|v| v.iter().map(|p| p.2.clone()).collect()).unwrap_or_default();
        println!(
            "press {} pins {:?}: on {:?} -> after release {:?}",
            name(&s, m),
            pins,
            r1.energized.iter().map(|x| name(&s, *x)).collect::<Vec<_>>(),
            r2.energized.iter().map(|x| name(&s, *x)).collect::<Vec<_>>()
        );
    }
}
