//! "Leitungen ordnen" on an EWF session: the plan is made on the model (`kxmodel::tidy`) and applied as operations.

use super::Session;
pub use kxmodel::tidy::TidyReport;

impl Session {
    /// Tidies the wires of sheet `num`. `scope`: only these lines (and what they touch); `None` = the whole sheet.
    /// `tol`: how far off a line may be to count as "meant to be straight" (points).
    pub fn tidy_wires(&mut self, num: i64, scope: Option<&[kxmodel::ElementId]>, tol: f64) -> TidyReport {
        let Some(sheet) = self.sheet_id(num) else { return TidyReport::default() };
        kxmodel::tidy::tidy_wires(self, sheet, scope, tol).unwrap_or_default()
    }
}
