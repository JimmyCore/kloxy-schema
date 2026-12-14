//! The tag rule of the project: numbering kind, path pattern and options, whether it applies now.

use crate::workspace::{Document, Workspace};
use kxmodel::edit::{EditError, Schematic};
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
            (None, Some(k)) => k.path_rule().cloned(),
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
            let p = k.path_settings().map(|r| r.pattern.trim().to_string()).unwrap_or_default();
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
            let options = k.path_settings().map(|r| r.options()).unwrap_or_default();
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

    /// The devices whose tag was given by hand, so the path rule leaves them: kept while the rule is off.
    pub fn fixed_tags(&self) -> Vec<DeviceId> {
        match (&self.session, &self.kloxy) {
            (None, Some(k)) => k.path_settings().map(|r| r.fixed.iter().map(|d| DeviceId::from_i64(*d)).collect()).unwrap_or_default(),
            _ => self.kp.as_ref().map(|k| k.fixed_tags.clone()).unwrap_or_default(),
        }
    }

    /// Is `obj` on `page` the tag text of a device or cable?
    pub(crate) fn is_tag_text(&self, page: i64, obj: kxmodel::ElementId) -> bool {
        self.model(page).is_some_and(|m| m.device_of(obj).is_some_and(|d| d.text(&kxmodel::Field::Tag).is_some_and(|t| t.id == obj)))
    }

    /// Runs `change` as one undo step and then marks (`on`) or frees the tags of the devices it returns as set by hand for
    /// the path rule, whether the rule is on or off. An EWF project keeps the marks in its project file, which the
    /// caller saves ([`Workspace::edit_by_hand`]).
    pub fn edit_fixing<T>(&mut self, page: i64, change: impl FnOnce(&mut dyn Schematic) -> Result<(T, Vec<DeviceId>), EditError>, on: bool) -> Result<T, EditError> {
        if self.session.is_none() {
            return self
                .edit_kloxy(page, false, |k| {
                    let (value, devices) = change(k)?;
                    for d in devices {
                        k.set_tag_fixed(d, on);
                    }
                    Ok(value)
                })
                .map(|done| done.value);
        }
        if self.ensure_kp().is_none() {
            return Err(EditError::Refused("Kein Schema geöffnet.".into()));
        }
        let before = self.kp.as_ref().map(|k| k.fixed_tags.clone()).unwrap_or_default();
        self.checkpoint();
        self.mark_side();
        let s = self.session.as_mut().expect("session checked above");
        let tx = s.begin();
        let (value, devices) = match change(s) {
            Ok(done) => done,
            Err(e) => {
                tx.rollback(s);
                self.drop_checkpoint();
                return Err(e);
            }
        };
        let kp = self.kp.as_mut().expect("project file ensured above");
        for d in devices {
            kp.fixed_tags.retain(|x| *x != d);
            if on {
                kp.fixed_tags.push(d);
            }
        }
        let marked = kp.fixed_tags != before;
        if !marked && tx.delta(self.session.as_ref().expect("session checked above")).is_empty() {
            self.drop_checkpoint();
        } else {
            self.touch(page);
        }
        Ok(value)
    }

    /// Marks (`on`) or frees tags for the path rule outside an undo step of its own (an AI tool that set them). The
    /// project file is the caller's to save; returns whether a mark changed.
    pub(crate) fn fix_tags(&mut self, devices: &[DeviceId], on: bool) -> bool {
        if devices.is_empty() {
            return false;
        }
        let Some(kp) = self.ensure_kp() else { return false };
        let before = kp.fixed_tags.clone();
        for d in devices {
            kp.fixed_tags.retain(|x| x != d);
            if on {
                kp.fixed_tags.push(*d);
            }
        }
        kp.fixed_tags != before
    }

    /// [`Document::apply_tag_rule`] in the step that is running: what it renamed is noted for the follow-up message and
    /// every sheet is drawn again. Whether anything was renamed.
    pub(crate) fn apply_tag_rule_here(&mut self) -> bool {
        let Some(report) = self.apply_tag_rule().filter(|r| !r.renamed.is_empty()) else { return false };
        self.follow.tag_renames.extend(report.renamed);
        self.touch_all();
        true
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

impl Workspace {
    /// Sets the text `obj` on `page` as typed by a person: a tag stays as it is typed against the path rule (see
    /// [`Workspace::edit_by_hand`]). One undo step; other texts are set as they are.
    pub fn set_text_by_hand(&mut self, page: i64, obj: kxmodel::ElementId, text: &str) -> Result<(), EditError> {
        let tag = self.doc.is_tag_text(page, obj);
        if !tag {
            return self.doc.edit(page, |s| kxsdk::ops::set_text(s, page, obj, text)).map(|_| ());
        }
        self.edit_by_hand(page, |s| Ok(((), kxsdk::ops::set_text_by_hand(s, page, obj, text)?.into_iter().collect())))
    }

    /// Runs `change` as one undo step; the tags of the devices it returns are given by hand from now on and the path
    /// rule leaves them, also while it is switched off. An EWF project's project file is saved when that changed it.
    pub fn edit_by_hand<T>(&mut self, page: i64, change: impl FnOnce(&mut dyn Schematic) -> Result<(T, Vec<DeviceId>), EditError>) -> Result<T, EditError> {
        let value = self.doc.edit_fixing(page, change, true)?;
        crate::plant::io::kp_changed(self);
        Ok(value)
    }
}
