//! Templates of the text group: which lines it has, its side and size, and which template a symbol gets.

use serde::{Deserialize, Serialize};

/// Where the group stands in relation to the symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Side {
    #[default]
    Right,
    Left,
    Below,
    Above,
}

impl Side {
    pub const ALL: [(Side, &'static str); 4] = [(Side::Right, "rechts"), (Side::Left, "links"), (Side::Below, "unten"), (Side::Above, "oben")];
}

/// Which lines the group has: patterns like the label templates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrincipleTemplate {
    pub name: String,
    /// which symbols: id prefixes (`FHP`, `KTB`) or words of the symbol name (`Pumpe`); empty = all
    #[serde(default)]
    pub applies: Vec<String>,
    pub lines: Vec<String>,
    /// text size (pt)
    pub size: f64,
    #[serde(default)]
    pub side: Side,
}

impl PrincipleTemplate {
    /// Whether the template is meant for this symbol (`applies` empty: it is the general one).
    pub fn matches(&self, id: &str, name: &str) -> bool {
        let (id, name) = (id.to_lowercase(), name.to_lowercase());
        self.applies.iter().map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()).any(|a| id.starts_with(&a) || name.contains(&a))
    }
}

pub fn starter_template() -> PrincipleTemplate {
    PrincipleTemplate {
        name: "Prinzip-Symbol".into(),
        applies: vec![],
        lines: vec!["{aks}".into(), "{aggregat.name}".into(), "{bmk} {verweis.elektro}".into(), "{artikel.bezeichnung}".into()],
        size: 10.0,
        side: Side::Right,
    }
}

/// The templates a company starts with.
pub fn starter_templates() -> Vec<PrincipleTemplate> {
    vec![starter_template()]
}

/// The template for a symbol: the first one that names it, else the general one (no `applies`),
/// else the first.
pub fn pick_template<'a>(tpls: &'a [PrincipleTemplate], id: &str, name: &str) -> Option<&'a PrincipleTemplate> {
    tpls.iter().find(|t| t.matches(id, name)).or_else(|| tpls.iter().find(|t| t.applies.iter().all(|a| a.trim().is_empty()))).or_else(|| tpls.first())
}
