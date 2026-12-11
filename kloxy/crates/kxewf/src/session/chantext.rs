//! Channel texts of a session: the check of `kxmodel::chantext`, fed from the loaded sheets.

pub use kxmodel::chantext::*;

use super::nets::Potentials;
use super::Session;
use std::sync::Arc;

impl Session {
    /// Checks all channel texts. Loads all pages.
    pub fn check_channel_texts(&mut self, rule: &AksRule) -> std::io::Result<Vec<ChanFinding>> {
        let pot = self.potentials()?;
        Ok(self.channel_texts_with(&pot, rule))
    }

    pub fn channel_texts_with(&self, pot: &Potentials, rule: &AksRule) -> Vec<ChanFinding> {
        self.channel_report_with(pot, rule).findings
    }

    /// Channel report with the usual rule (`AksRule::default`), once per state like the nets (`Session::potentials`).
    /// It reads only pages and the project file, whose states the nets already compare.
    pub fn channel_report(&mut self) -> std::io::Result<Arc<ChanReport>> {
        let pot = self.potentials()?;
        if let Some((p, c)) = &self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).chan {
            if Arc::ptr_eq(p, &pot) {
                return Ok(c.clone());
            }
        }
        let chan = Arc::new(self.channel_report_with(&pot, &AksRule::default()));
        self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).chan = Some((pot, chan.clone()));
        Ok(chan)
    }

    /// Like [`Session::channel_texts_with`], plus the text of every channel.
    pub fn channel_report_with(&self, pot: &Potentials, rule: &AksRule) -> ChanReport {
        let texts = self.sym_texts();
        let devices = self.devices();
        let tag_of = |s: kxmodel::PlacementId, page: i64| self.tag_of(s, page);
        let place_of = |s: kxmodel::PlacementId| devices.placement(s).map(|p| p.location.clone()).filter(|l| !l.is_empty());
        channel_report(&ChanSources { pot, syms: &texts, tag_of: &tag_of, place_of: &place_of }, rule)
    }

    /// Free texts (`Text`, not part of a symbol) that name the AKS `old`, alone or as the start of a
    /// data point (`L01.TF21`, `L01.TF21.MW01`), rewritten to `new`. Used when the AKS of a device
    /// changes: the label in the principle diagram and notes on other sheets follow.
    pub fn aks_text_fixes(&self, old: &str, new: &str, rule: &AksRule) -> Vec<TextFix> {
        let Some(o) = parse_aks(old, rule) else { return vec![] };
        let Some(n) = parse_aks(new, rule) else { return vec![] };
        let mut out = Vec::new();
        for (num, _) in self.page_list() {
            let Some(doc) = self.doc(num) else { continue };
            for (i, obj) in doc.ids().into_iter().map(kxmodel::ElementId::from_u32).zip(&doc.objects) {
                if obj.raw_kind() != "Text" || obj.raw_int("sym").is_some_and(|s| s > 0) {
                    continue;
                }
                let Some(text) = obj.text() else { continue };
                let mut changed = text.clone();
                for tok in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
                    let t = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                    let Some(a) = parse_aks(t, rule) else { continue };
                    if a.levels.len() == o.levels.len() && same_prefix(&a.levels, &o.levels) {
                        let repl = Aks { levels: n.levels.clone(), point: a.point.clone() }.text(rule.sep);
                        changed = changed.replacen(t, &repl, 1);
                    }
                }
                if changed != text {
                    out.push(TextFix { page: num, obj: i, text: changed });
                }
            }
        }
        out
    }

    /// Applies the text changes of a repair (one or several findings). Returns the number of texts set.
    pub fn apply_text_fixes(&mut self, fixes: &[TextFix]) -> usize {
        let mut n = 0;
        for f in fixes {
            if self.doc(f.page).and_then(|d| d.obj(f.obj)).is_some() {
                self.set_object_text(f.page, f.obj, &f.text);
                n += 1;
            }
        }
        n
    }
}
