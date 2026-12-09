//! What a check reports: rule, finding and the fix that goes with it.

use kxewf::style::Attr;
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
        match self {
            StdRule::Band => "Feldabgänge",
            StdRule::Symbol => "Symbolstil",
            StdRule::Text => "Texte",
            StdRule::Wire => "Leitungen",
            StdRule::Grid => "Raster",
            StdRule::Terminal => "Klemmen",
            StdRule::Tag => "Kennzeichnung",
        }
    }
}

/// How a finding is fixed.
#[derive(Clone, Debug, PartialEq)]
pub enum StdFix {
    /// set style values: (object, attribute, value)
    Styles { page: i64, changes: Vec<(ElementId, Attr, String)> },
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
