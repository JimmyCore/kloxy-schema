//! A branch is an ordered list of observed ports. Never join equal names across sheets.
use super::{PGraph, PortRef, TOL};
use kxmodel::ElementId;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Port {
    pub page: i64,
    pub id: ElementId,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passage {
    Open,
    Closed,
    Mixing,
    Unknown,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Pipe(String),
    Equipment(Passage),
    Continuation(String),
    Sensor(String),
}
#[derive(Debug, Clone)]
pub struct Branch {
    pub name: String,
    pub source: String,
    pub start: Port,
    pub steps: Vec<(Step, Port)>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub branch: String,
    pub source: String,
    pub from: Port,
    pub to: Port,
    pub reason: &'static str,
}
/// Observed connections, kept separately from the independent branch expectations.
#[derive(Default)]
pub struct Network {
    pages: BTreeMap<i64, PGraph>,
    index: BTreeMap<Port, (Option<usize>, usize)>,
    pub passages: BTreeMap<(Port, Port), Passage>,
    pub continuations: BTreeMap<String, (Port, Port)>,
}
impl Network {
    /// Reindex only the changed sheet. Ambiguous identities reject the entire replacement.
    pub fn replace(&mut self, g: PGraph) -> Result<(), String> {
        let mut indices = BTreeMap::new();
        let mut add = |ports: &[PortRef], net: Option<usize>| {
            for (i, p) in ports.iter().enumerate() {
                if indices.insert(Port { page: g.page, id: p.obj }, (net, i)).is_some() {
                    return Err(format!("Blatt {}: Anschluss {} doppelt", g.page, p.obj.as_u32()));
                }
            }
            Ok(())
        };
        for (n, net) in g.nets.iter().enumerate() {
            add(&net.ports, Some(n))?
        }
        add(&g.free_ports, None)?;
        self.passages.retain(|(a, b), _| a.page != g.page && b.page != g.page);
        self.continuations.retain(|_, (a, b)| a.page != g.page && b.page != g.page);
        self.index.retain(|p, _| p.page != g.page);
        self.index.extend(indices);
        self.pages.insert(g.page, g);
        Ok(())
    }
    fn resolve(&self, p: Port) -> Option<(Option<usize>, &PortRef)> {
        let &(n, i) = self.index.get(&p)?;
        let page = self.pages.get(&p.page)?;
        Some((
            n,
            match n {
                Some(k) => &page.nets[k].ports[i],
                None => &page.free_ports[i],
            },
        ))
    }
    pub fn is_open(&self, p: Port) -> bool {
        matches!(self.resolve(p), Some((None, _))) && !self.continuations.values().any(|&(a, b)| a == p || b == p)
    }
    fn check(&self, a: Port, b: Port, step: &Step) -> Result<(), &'static str> {
        let (left, x) = self.resolve(a).ok_or("Startanschluss fehlt")?;
        let (right, y) = self.resolve(b).ok_or("Zielanschluss fehlt")?;
        if a == b {
            return Err("Identische Anschlüsse");
        }
        match step {
            Step::Pipe(m) | Step::Sensor(m) => {
                let n = left.ok_or("Offener Anschluss")?;
                if a.page != b.page || right != left {
                    return Err("Falscher Zweig oder Unterbruch");
                }
                let net = &self.pages[&a.page].nets[n];
                if m.trim().is_empty() || net.unstyled != 0 || net.media.as_slice() != std::slice::from_ref(m) {
                    return Err("Medium fehlt oder gemischt");
                }
                if matches!(step, Step::Pipe(_)) {
                    if super::INLET.iter().any(|word| x.name.to_lowercase().contains(word)) || super::OUTLET.iter().any(|word| y.name.to_lowercase().contains(word)) {
                        return Err("Ein- und Austritt vertauscht");
                    }
                    let [from, to] = net.flow.ok_or("Fliessrichtung unklar")?;
                    let near = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() < TOL && (p[1] - q[1]).abs() < TOL;
                    if near(x.at, to) && near(y.at, from) {
                        return Err("Fliessrichtung umgekehrt");
                    }
                    if !near(x.at, from) || !near(y.at, to) {
                        return Err("Fliessrichtung am Abzweig unklar");
                    }
                }
            }
            Step::Equipment(expected) => {
                if left.is_none() || right.is_none() || left == right || a.page != b.page || x.sym.is_none() || x.sym != y.sym || !x.named || !y.named || x.name == y.name {
                    return Err("Geräteanschlüsse unvereinbar");
                }
                match self.passages.get(&(a, b)) {
                    None | Some(Passage::Unknown) => return Err("Stellung unklar"),
                    Some(actual) if actual != expected => return Err("Stellung oder Mischweg falsch"),
                    _ => {}
                }
            }
            Step::Continuation(key) => {
                if self.continuations.values().filter(|(x, y)| *x == a || *y == b).count() != 1 || key.trim().is_empty() || a.page == b.page || self.continuations.get(key) != Some(&(a, b)) {
                    return Err("Blattfortsetzung fehlt oder ist vertauscht");
                }
                let media = |p: Port, n: Option<usize>| {
                    let net = &self.pages[&p.page].nets[n?];
                    (net.unstyled == 0 && net.media.len() == 1).then(|| &net.media[0])
                };
                let m = media(a, left).ok_or("Medium der Fortsetzung fehlt")?;
                if media(b, right) != Some(m) {
                    return Err("Medienwechsel an Fortsetzung");
                }
            }
        }
        Ok(())
    }
    pub fn verify(&self, branch: &Branch) -> Vec<Problem> {
        let mut from = branch.start;
        let mut issues = vec![];
        let mut seen = BTreeSet::from([from]);
        let problem = |from, to, reason| Problem { branch: branch.name.clone(), source: branch.source.clone(), from, to, reason };
        if branch.source.trim().is_empty() || branch.name.trim().is_empty() || branch.steps.is_empty() {
            issues.push(problem(from, from, "Quelle oder Pfad fehlt"))
        }
        for (i, (step, to)) in branch.steps.iter().enumerate() {
            if !seen.insert(*to) {
                issues.push(problem(from, *to, "Zyklischer Pfad"))
            }
            if matches!(step, Step::Equipment(Passage::Closed)) && i + 1 < branch.steps.len() {
                issues.push(problem(from, *to, "Pfad trotz Absperrung"))
            }
            if let Err(why) = self.check(from, *to, step) {
                issues.push(problem(from, *to, why))
            }
            from = *to;
        }
        issues
    }
}

#[cfg(test)]
#[path = "branch_tests.rs"]
mod tests;
