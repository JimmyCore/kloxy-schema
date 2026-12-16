//! Replay of recorded input: a typed list of what the user did (pointer events, commands, the idle work the core thread
//! does between them), played through `Workspace::input_answer` and `exec_arg` as the app's core thread does. What the
//! core costs per kind of step is measured on the way.

use super::project::Plant;
use super::stats::{ms, timed, Stat};
use kxcore::{exec_arg, InputEv, Workspace};
use serde::{Deserialize, Serialize};

/// A recorded sequence. Sheets are those of the sample plant (100 …105); a replay maps them to the sheets of the plant it
/// runs on, so the same recording runs on a project of any size.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recording {
    pub name: String,
    pub steps: Vec<Step>,
}

/// What the pointer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pointer {
    Move,
    Down,
    Up,
    Dwell,
    Leave,
}

impl Pointer {
    fn kind(self) -> &'static str {
        match self {
            Pointer::Move => "move",
            Pointer::Down => "down",
            Pointer::Up => "up",
            Pointer::Dwell => "dwell",
            Pointer::Leave => "leave",
        }
    }
}

/// The argument of a command.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arg {
    #[default]
    None,
    /// the text as the command takes it
    Text(String),
    /// a symbol, found in the symbol book by this search text; the command takes its id
    Symbol(String),
}

/// One step of a recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// The user looks at sheet `sheet` of the plant (sample numbering).
    Show { sheet: i64 },
    /// A pointer event at a place of the sheet shown.
    Pointer {
        kind: Pointer,
        x: f64,
        y: f64,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        alt: bool,
        #[serde(default)]
        ctrl: bool,
    },
    /// A command of the menu or a shortcut.
    Command {
        id: String,
        #[serde(default)]
        arg: Arg,
    },
    /// The core is idle: the follow-up and the lists run, as the core thread does when no input comes.
    Settle,
    /// The user's screen asks for the picture of the sheet shown.
    Picture,
}

/// What a step cost, by what it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// a pointer move or dwell: the answer must be there at once
    PointerMove,
    PointerPress,
    /// the release of the button carries the change
    PointerRelease,
    Command,
    /// the follow-up and the lists after a change
    Settle,
    Picture,
}

/// What a replay measured: the cost of every step that does work, by kind.
#[derive(Debug, Default)]
pub struct Played {
    pub costs: Vec<(Kind, f64)>,
    /// steps whose answer said the change was refused or the command failed (a recording must run through)
    pub failed: Vec<String>,
}

impl Played {
    /// The cost statistic of a kind of step; `None` when the recording has none of it.
    pub fn stat(&self, kind: Kind) -> Option<Stat> {
        let v: Vec<f64> = self.costs.iter().filter(|(k, _)| *k == kind).map(|(_, c)| *c).collect();
        (!v.is_empty()).then(|| Stat::of(v))
    }
}

impl Recording {
    /// The recording stored in a file of this crate's tests.
    pub fn parse(json: &str) -> Recording {
        serde_json::from_str(json).unwrap_or_else(|e| panic!("recording: {e}"))
    }

    /// Plays the recording on `w`, which has the project open, on `plant`.
    pub fn play(&self, w: &mut Workspace, plant: &Plant) -> Played {
        let mut out = Played::default();
        let mut page = plant.sheet(100);
        for (n, step) in self.steps.iter().enumerate() {
            match step {
                Step::Show { sheet } => {
                    page = plant.sheet(*sheet);
                    w.set_view_page(page);
                    w.view.set_sel_page(page);
                }
                Step::Pointer { kind, x, y, shift, alt, ctrl } => {
                    let ev = InputEv { kind: kind.kind().into(), page, x: *x, y: *y, tol: 3.0, shift: *shift, alt: *alt, ctrl: *ctrl };
                    let (answer, cost) = timed(|| w.input_answer(ev));
                    let class = match kind {
                        Pointer::Down => Kind::PointerPress,
                        Pointer::Up => Kind::PointerRelease,
                        Pointer::Move | Pointer::Dwell | Pointer::Leave => Kind::PointerMove,
                    };
                    out.costs.push((class, cost));
                    if answer.message.contains("abgewiesen") {
                        out.failed.push(format!("step {n}: {}", answer.message));
                    }
                }
                Step::Command { id, arg } => {
                    let text = match arg {
                        Arg::None => None,
                        Arg::Text(t) => Some(t.clone()),
                        Arg::Symbol(q) => Some(w.doc.book.search(q, false, 5).first().unwrap_or_else(|| panic!("step {n}: no symbol for «{q}»")).id.clone()),
                    };
                    let (r, cost) = timed(|| exec_arg(w, id, text.as_deref()));
                    out.costs.push((Kind::Command, cost));
                    if !r.ok {
                        out.failed.push(format!("step {n}: {id}: {}", r.message));
                    }
                }
                Step::Settle => out.costs.push((Kind::Settle, settle(w))),
                Step::Picture => {
                    let (_, cost) = timed(|| w.doc.page_bytes(page));
                    out.costs.push((Kind::Picture, cost));
                }
            }
        }
        out
    }
}

/// The work of the core thread when it is idle after a change, in the order it does it: the reports the worker would
/// compute ahead, the follow-up, then the navigator, findings and I/O list. Milliseconds.
pub fn settle(w: &mut Workspace) -> f64 {
    let t = std::time::Instant::now();
    if w.follow_due() {
        if let Some(job) = w.follow_ahead_job() {
            if let Some(a) = job.run() {
                w.doc.take_ahead(a);
            }
        }
        w.follow_pending();
    }
    if let Some(job) = w.lists_job() {
        w.doc.take_lists(job.run());
    }
    ms(t.elapsed())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_reads_and_writes_the_same_steps() {
        let r = Recording {
            name: "t".into(),
            steps: vec![
                Step::Show { sheet: 101 },
                Step::Pointer { kind: Pointer::Down, x: 1.0, y: 2.0, shift: true, alt: false, ctrl: false },
                Step::Command { id: "tool.place".into(), arg: Arg::Symbol("Schütz".into()) },
                Step::Settle,
                Step::Picture,
            ],
        };
        let text = serde_json::to_string(&r).unwrap();
        assert_eq!(Recording::parse(&text).steps, r.steps);
        assert!(text.contains(r#""step":"pointer""#) && text.contains(r#""symbol":"Schütz""#), "{text}");
    }

    #[test]
    fn the_everyday_recording_runs_through_on_the_sample_project() {
        let p = kxtest::Projekt::mehrzweckhalle("tempo-replay");
        let mut w = Workspace::open(p.path());
        assert!(w.doc.is_open(), "{:?}", w.doc.error);
        let plant = Plant { code: "L01".into(), first: 100 };
        let played = Recording::parse(include_str!("everyday.json")).play(&mut w, &plant);
        assert!(played.failed.is_empty(), "{:?}", played.failed);
        for kind in [Kind::PointerMove, Kind::PointerPress, Kind::PointerRelease, Kind::Command, Kind::Settle, Kind::Picture] {
            assert!(played.stat(kind).is_some(), "the recording has steps of kind {kind:?}");
        }
        // it ends with an undo: the steps it made are there to redo
        assert!(w.doc.can_redo(), "the recording made changes and took the last one back");
    }
}
