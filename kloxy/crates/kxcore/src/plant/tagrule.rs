//! The tag rule of the project: numbering kind, path pattern and options, whether it applies now.

use crate::workspace::{Document, Workspace};

impl Workspace {
    /// When tagging by path is on and nothing is released yet, it applies now (without an own step).
    /// `None`: rule off or frozen.
    pub(crate) fn apply_tag_rule(&mut self) -> Option<kxewf::session::pathtags::PathTagReport> {
        if !self.tag_rule_live() {
            return None;
        }
        let fixed: std::collections::HashSet<kxmodel::DeviceId> = self.doc.kp.as_ref().map(|k| k.fixed_tags.iter().copied().collect()).unwrap_or_default();
        let opts = self.tag_options();
        self.doc.session.as_mut()?.apply_path_tags(&fixed, &opts).ok()
    }

    /// Pattern of the path rule as it applies: own pattern from the project, else by the header (`kbs` = M1012), else
    /// the default "{blatt}{bk}{pfad}" (101M2).
    pub fn tag_pattern(&self) -> String {
        use kxewf::session::pathtags::{mode_pattern, DEFAULT_PATTERN};
        self.doc
            .kp
            .as_ref()
            .map(|k| k.tag_pattern.trim().to_string())
            .filter(|p| !p.is_empty())
            .or_else(|| mode_pattern(&self.doc.tag_mode()).map(str::to_string))
            .unwrap_or_else(|| DEFAULT_PATTERN.to_string())
    }

    /// How the path rule works (pattern, index, strips, cables), from header and project.
    pub fn tag_options(&self) -> kxewf::session::pathtags::PathTagOptions {
        let k = self.doc.kp.as_ref();
        kxewf::session::pathtags::PathTagOptions {
            pattern: self.tag_pattern(),
            reorder: k.is_some_and(|k| k.tag_reorder),
            split_strips: k.is_some_and(|k| k.tag_split_strips),
            cables: !k.is_some_and(|k| k.tag_cables_serial),
        }
    }

    /// Is the path rule on? Yes when the header `bmk` says so (`bks…`/`kbs…`, as EWF writes it) or
    /// the project carries the switch `tag_rule = pfad` from an older version.
    pub fn tag_rule_on(&self) -> bool {
        kxewf::session::pathtags::mode_pattern(&self.doc.tag_mode()).is_some() || self.doc.kp.as_ref().is_some_and(|k| k.tag_rule == "pfad")
    }

    /// On and not frozen: after a revision index is released kloxy.ai no longer numbers by itself
    /// (else the labels in the plant no longer match the schematic).
    pub fn tag_rule_live(&self) -> bool {
        self.tag_rule_on() && !self.tags_frozen()
    }

    /// Is a state released already?
    pub fn tags_frozen(&self) -> bool {
        let r = self.revisions();
        r.available && !matches!(r.current_index.trim(), "" | "-" | "0")
    }
}

impl Document {
    /// Numbering kind in the header `bmk` (first part: `knn`, `bks`, `kbs`, `man` …), empty without a project.
    pub fn tag_mode(&self) -> String {
        self.session.as_ref().filter(|s| s.project().is_some()).map(|s| s.tag_format().mode).unwrap_or_default()
    }
}
