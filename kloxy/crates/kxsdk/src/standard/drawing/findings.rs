//! What a check reports: rule, finding and the fix that goes with it.

use kxmodel::edit::Look;
use kxmodel::ElementId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum StdRule {
    Text,
    Wire,
    Grid,
    Terminal,
    Tag,
    Symbol,
    Band,
}

impl StdRule {
    pub fn name(self) -> &'static str {
        self.rule().label()
    }

    /// The rule of the catalogue.
    pub fn rule(self) -> kxmodel::norm::RuleId {
        use kxmodel::norm::RuleId;
        match self {
            StdRule::Band => RuleId::StdBand,
            StdRule::Symbol => RuleId::StdSymbol,
            StdRule::Text => RuleId::StdText,
            StdRule::Wire => RuleId::StdWire,
            StdRule::Grid => RuleId::StdGrid,
            StdRule::Terminal => RuleId::StdTerminal,
            StdRule::Tag => RuleId::StdTag,
        }
    }
}

/// How a finding is fixed.
#[derive(Clone, Debug, PartialEq)]
pub enum StdFix {
    /// change the look of objects: (object, property)
    Styles { page: i64, changes: Vec<(ElementId, Look)> },
    /// move devices with their wires
    Moves { page: i64, moves: Vec<(ElementId, [f64; 2])> },
    /// change the code letters of the whole project by profile
    TagProfile(String),
    /// swap the devices of a page by the assignment
    SymbolStyle { page: i64, map: Vec<crate::symbols::style::StyleMap> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StdFinding {
    pub rule: StdRule,
    pub page: i64,
    pub objs: Vec<ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<StdFix>,
}
