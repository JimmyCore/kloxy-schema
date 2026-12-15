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

    /// Channel report with the rule of the session (`Session::aks_rule`), once per state like the nets (`Session::potentials`).
    /// It reads only pages and the project file, whose states the nets already compare.
    pub fn channel_report(&mut self) -> std::io::Result<Arc<ChanReport>> {
        let pot = self.potentials()?;
        if let Some((p, c)) = &self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).chan {
            if Arc::ptr_eq(p, &pot) {
                return Ok(c.clone());
            }
        }
        let chan = Arc::new(self.channel_report_with(&pot, &self.aks_rule));
        self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).chan = Some((pot, chan.clone()));
        Ok(chan)
    }

    /// Sets the AKS rule of the session; the channel report of the state is made again when it differs.
    pub fn set_aks_rule(&mut self, rule: AksRule) {
        if self.aks_rule != rule {
            self.aks_rule = rule;
            self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).chan = None;
        }
    }

    /// Like [`Session::channel_texts_with`], plus the text of every channel.
    pub fn channel_report_with(&self, pot: &Potentials, rule: &AksRule) -> ChanReport {
        let texts = self.sym_texts();
        let devices = self.devices();
        let tag_of = |s: kxmodel::PlacementId, page: i64| self.tag_of(s, page);
        let place_of = |s: kxmodel::PlacementId| devices.placement(s).map(|p| p.location.clone()).filter(|l| !l.is_empty());
        channel_report(&ChanSources { pot, syms: &texts, tag_of: &tag_of, place_of: &place_of }, rule)
    }
}
