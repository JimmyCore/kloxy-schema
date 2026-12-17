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

    /// The path rule as it applies, `None` when off.
    pub fn path_rule(&self) -> Option<kxkxp::file::PathTags> {
        self.kloxy.as_ref()?.path_rule().cloned()
    }

    /// Is the path rule on?
    pub fn tag_rule_on(&self) -> bool {
        self.path_rule().is_some()
    }

    /// Pattern of the path rule as it applies: the own pattern of the project, else the default "{blatt}{bk}{pfad}"
    /// (101M2).
    pub fn tag_pattern(&self) -> String {
        use kxmodel::pathtags::DEFAULT_PATTERN;
        let p = self.kloxy.as_ref().and_then(|k| k.path_settings()).map(|r| r.pattern.trim().to_string()).unwrap_or_default();
        if p.is_empty() {
            DEFAULT_PATTERN.to_string()
        } else {
            p
        }
    }

    /// How the path rule works (pattern, index, strips, cables), from the project.
    pub fn tag_options(&self) -> kxmodel::pathtags::PathTagOptions {
        let options = self.kloxy.as_ref().and_then(|k| k.path_settings()).map(|r| r.options()).unwrap_or_default();
        kxmodel::pathtags::PathTagOptions { pattern: self.tag_pattern(), ..options }
    }

    /// The devices whose tag was given by hand, so the path rule leaves them: kept while the rule is off.
    pub fn fixed_tags(&self) -> Vec<DeviceId> {
        self.kloxy.as_ref().and_then(|k| k.path_settings()).map(|r| r.fixed.iter().map(|d| DeviceId::from_i64(*d)).collect()).unwrap_or_default()
    }

    /// Is `obj` on `page` the tag text of a device or cable?
    pub(crate) fn is_tag_text(&self, page: i64, obj: kxmodel::ElementId) -> bool {
        self.model(page).is_some_and(|m| m.device_of(obj).is_some_and(|d| d.text(&kxmodel::Field::Tag).is_some_and(|t| t.id == obj)))
    }

    /// Runs `change` as one undo step and then marks (`on`) or frees the tags of the devices it returns as set by hand for
    /// the path rule, whether the rule is on or off.
    pub fn edit_fixing<T>(&mut self, page: i64, change: impl FnOnce(&mut dyn Schematic) -> Result<(T, Vec<DeviceId>), EditError>, on: bool) -> Result<T, EditError> {
        self.edit_kloxy(page, false, |k| {
            let (value, devices) = change(k)?;
            for d in devices {
                k.set_tag_fixed(d, on);
            }
            Ok(value)
        })
        .map(|done| done.value)
    }
}

impl Workspace {
    /// Sets the text `obj` on `page` as typed by a person: a tag stays as it is typed against the path rule (see
    /// [`Workspace::edit_by_hand`]). One undo step; other texts are set as they are.
    pub fn set_text_by_hand(&mut self, page: i64, obj: kxmodel::ElementId, text: &str) -> Result<(), EditError> {
        let tag = self.doc.is_tag_text(page, obj);
        if !tag {
            return self.doc.edit(page, |s| kxsdk::api::ops::set_text(s, page, obj, text)).map(|_| ());
        }
        self.edit_by_hand(page, |s| Ok(((), kxsdk::api::ops::set_text_by_hand(s, page, obj, text)?.into_iter().collect())))
    }

    /// Runs `change` as one undo step; the tags of the devices it returns are given by hand from now on and the path
    /// rule leaves them, also while it is switched off.
    pub fn edit_by_hand<T>(&mut self, page: i64, change: impl FnOnce(&mut dyn Schematic) -> Result<(T, Vec<DeviceId>), EditError>) -> Result<T, EditError> {
        self.doc.edit_fixing(page, change, true)
    }
}
