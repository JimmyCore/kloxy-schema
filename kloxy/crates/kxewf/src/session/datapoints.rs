//! Data point list of a session: the list of `kxmodel::datapoints`, fed from the loaded sheets.

pub use kxmodel::datapoints::{channel_of, default_patterns, rows_for_csv, DataPoint};
/// Channel types: the I/O class of the model.
pub use kxmodel::IoClass as Channel;

use super::nets::Potentials;
use super::Session;
use kxmodel::datapoints::{data_points, DataSources, PageData};

impl Session {
    /// Builds the data point list. `patterns`: names or tags of controllers.
    pub fn data_points(&mut self, patterns: &[String]) -> std::io::Result<Vec<DataPoint>> {
        let pot = self.potentials()?;
        Ok(self.data_points_with(&pot, patterns))
    }

    pub fn data_points_with(&self, pot: &Potentials, patterns: &[String]) -> Vec<DataPoint> {
        let devices = self.devices();
        let tag_of = |s: kxmodel::PlacementId, page: i64| self.tag_of(s, page);
        let page = |num: i64| {
            let ps = self.page_settings(num).unwrap_or_default();
            let title = self.page_list().into_iter().find(|p| p.0 == num).map(|p| p.1).unwrap_or_default();
            PageData { plant: ps.anl, place: ps.ort, title, columns: self.page_functions(num).into_iter().map(|f| (f.column, f.title)).collect() }
        };
        data_points(&DataSources { pot, devices: &devices, tag_of: &tag_of, page: &page }, patterns)
    }
}
