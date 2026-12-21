//! The reference outcome of every benchmark task: whether a correct run is accepted, how many questions to the user it
//! may ask, and whether a person reviewed this outcome. A run is measured against it (verified completion, false block,
//! unnecessary questions); its checks are in `aufgaben.rs`.

use kxagents::eval::Outcome;

/// What a correct run of a task ends in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reference {
    /// a correct run passes the gate and is accepted
    pub accepted: bool,
    /// questions to the user a correct run may ask (the task leaves something open on purpose)
    pub questions: usize,
    /// a person checked this outcome against the sample project; the report marks those that wait for it
    pub reviewed: bool,
}

const PLAIN: Reference = Reference { accepted: true, questions: 0, reviewed: false };

/// A run of task `id` before it starts: the questions it may ask, and whether it is meant to be blocked (a correct run is
/// not accepted).
pub fn outcome(id: &str) -> Outcome {
    let r = of(id);
    Outcome { id: id.into(), warranted_questions: r.map_or(0, |r| r.questions), faulty: r.is_some_and(|r| !r.accepted), ..Outcome::default() }
}

/// The reference outcome of task `id`; `None` for a task without one.
pub fn of(id: &str) -> Option<Reference> {
    Some(match id {
        "heat-recovery-valid" | "heat-recovery-fault" | "smoke-retrofit-valid" | "smoke-retrofit-fault" | "glycol-loop-valid" | "glycol-loop-fault" => {
            Reference { accepted: !id.ends_with("-fault"), questions: usize::from(id.starts_with("glycol-")), reviewed: false }
        }
        "register" | "prinzip" | "ausschreibung" => PLAIN,
        // every task names what to draw, where and how: a correct run asks nothing and is accepted
        "anlagenliste" | "heizgruppe" | "anlage-kopieren" | "fuehler-ergaenzen" | "schrift-wie" | "klemmen-nummerieren" | "sicherheitskette" | "anlage-mehrere-blaetter" | "vermerk-alle-blaetter" => {
            PLAIN
        }
        // "something is wrong with the wires": finding it is the task, one question about the fix is fair
        "befund-beheben" => Reference { questions: 1, ..PLAIN },
        _ => return None,
    })
}
