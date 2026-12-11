//! The tag rule of the project: numbering kind, path pattern and options, whether it applies now.

use crate::workspace::Document;
use kxmodel::edit::{Book, EditError, Schematic};
use kxmodel::DeviceId;

impl Document {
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

    /// The path rule as it applies, `None` when off: on an EWF project by the header `bmk` (`bks…`/`kbs…`, as EWF writes
    /// it) or the switch `tag_rule = pfad` of the project file, on a kloxy schematic by its project.
    pub fn path_rule(&self) -> Option<kxkxp::file::PathTags> {
        match (&self.session, &self.kloxy) {
            (None, Some(k)) => k.folder.data.project.path_tags.clone(),
            _ => kxsdk::pathtags::ewf_rule(&self.tag_mode(), self.kp.as_ref()),
        }
    }

    /// Is the path rule on?
    pub fn tag_rule_on(&self) -> bool {
        self.path_rule().is_some()
    }

    /// Numbering kind in the header `bmk` (first part: `knn`, `bks`, `kbs`, `man` …), empty without a project.
    pub fn tag_mode(&self) -> String {
        self.session.as_ref().filter(|s| s.project().is_some()).map(|s| s.tag_format().mode).unwrap_or_default()
    }

    /// Is the numbering of tags per plant (`nrm` in the header `bmk`)? Only an EWF project keeps that kind.
    pub fn tags_per_plant(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.project().is_some() && s.tag_format().per_anl)
    }

    /// Pattern of the path rule as it applies: own pattern from the project, else by the header (`kbs` = M1012), else
    /// the default "{blatt}{bk}{pfad}" (101M2).
    pub fn tag_pattern(&self) -> String {
        use kxmodel::pathtags::{mode_pattern, DEFAULT_PATTERN};
        if let (None, Some(k)) = (&self.session, &self.kloxy) {
            let p = k.folder.data.project.path_tags.as_ref().map(|r| r.pattern.trim().to_string()).unwrap_or_default();
            return if p.is_empty() { DEFAULT_PATTERN.to_string() } else { p };
        }
        self.kp
            .as_ref()
            .map(|k| k.tag_pattern.trim().to_string())
            .filter(|p| !p.is_empty())
            .or_else(|| mode_pattern(&self.tag_mode()).map(str::to_string))
            .unwrap_or_else(|| DEFAULT_PATTERN.to_string())
    }

    /// How the path rule works (pattern, index, strips, cables), from header and project.
    pub fn tag_options(&self) -> kxmodel::pathtags::PathTagOptions {
        if let (None, Some(k)) = (&self.session, &self.kloxy) {
            let options = k.folder.data.project.path_tags.as_ref().map(|r| r.options()).unwrap_or_default();
            return kxmodel::pathtags::PathTagOptions { pattern: self.tag_pattern(), ..options };
        }
        let k = self.kp.as_ref();
        kxmodel::pathtags::PathTagOptions {
            pattern: self.tag_pattern(),
            reorder: k.is_some_and(|k| k.tag_reorder),
            split_strips: k.is_some_and(|k| k.tag_split_strips),
            cables: !k.is_some_and(|k| k.tag_cables_serial),
        }
    }

    /// Runs `change` as one undo step and then marks (`on`) or frees the tag of the device `who` names, as set by hand for
    /// the path rule. An EWF project keeps the mark in its project file, which the caller saves.
    pub fn edit_fixing(&mut self, page: i64, change: impl FnOnce(&mut dyn Schematic) -> Result<(), EditError>, who: impl FnOnce(&dyn Book) -> Option<DeviceId>, on: bool) -> Result<(), EditError> {
        if self.session.is_none() {
            return self
                .edit_kloxy(page, false, |k| {
                    change(k)?;
                    if let Some(d) = who(k) {
                        k.set_tag_fixed(d, on);
                    }
                    Ok(())
                })
                .map(|_| ());
        }
        self.checkpoint();
        self.mark_side();
        let Some(s) = self.session.as_mut() else { return Err(EditError::Refused("Kein Schema geöffnet.".into())) };
        if let Err(e) = change(s) {
            self.drop_checkpoint();
            return Err(e);
        }
        if let (Some(d), Some(kp)) = (who(s), self.kp.as_mut()) {
            kp.fixed_tags.retain(|x| *x != d);
            if on {
                kp.fixed_tags.push(d);
            }
        }
        self.touch(page);
        Ok(())
    }

    /// When tagging by path is on and nothing is released yet, it applies now (without an own step). `None`: rule off or
    /// frozen, and on a kloxy schematic, where every edit applies it ([`Document::edit`]).
    pub(crate) fn apply_tag_rule(&mut self) -> Option<kxmodel::pathtags::PathTagReport> {
        if !self.tag_rule_live() {
            return None;
        }
        let fixed = self.path_rule()?.fixed();
        let opts = self.tag_options();
        self.session.as_mut()?.apply_path_tags(&fixed, &opts).ok()
    }
}
