//! Letter profiles on any store: the tags of all devices take the letters of a profile (DIN 40719, IEC 81346), written
//! through operations.

use super::numbering::{handles, open_all, renumber_tags};
use kxmodel::edit::{Edit, EditError, Schematic};
use kxmodel::placing::split_tag;
use std::collections::HashSet;

pub use kxewf::session::designation::{check_register, DesignationIssue, Profile};

/// Gives every device whose letters differ from `profile` the letters of the profile and its old number, then numbers
/// the devices per letter anew (two kinds may end on the same letters). Terminals and cables keep their numbers.
/// Returns the number of devices whose letters changed.
pub fn apply_profile<S: Schematic + ?Sized>(s: &mut S, profile: Profile, per_plant: bool) -> Result<usize, EditError> {
    let issues = check_register(&s.devices(), profile);
    if issues.is_empty() {
        return Ok(0);
    }
    let sheets = open_all(s);
    let handle = handles(s, &sheets);
    let devs = s.devices();
    // the view to name each device by
    let views: Vec<_> = issues.iter().map(|i| handle.get(&i.sym).map(|(sheet, element, _)| (*sheet, *element))).collect();
    // tags that stay as they are, by plant, place and tag
    let renamed: HashSet<_> = issues.iter().map(|i| kxmodel::DeviceId::from_i64(i.ken)).collect();
    let key = |plant: &str, place: &str, tag: &str| (plant.to_string(), place.to_string(), tag.to_uppercase());
    let mut taken: HashSet<(String, String, String)> = devs.devices().iter().filter(|d| !renamed.contains(&d.id)).map(|d| key(&d.plant, &d.place, &d.tag)).collect();
    taken.extend(devs.cables().iter().map(|c| key(&c.plant, &c.place, &c.tag)));
    // first free every tag that changes, then give the new ones: two devices never meet on one tag
    for (k, view) in views.iter().enumerate() {
        let Some((sheet, device)) = view else { continue };
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: format!("~{k}") })?;
    }
    let mut count = 0;
    for (issue, view) in issues.iter().zip(&views) {
        let Some((sheet, device)) = view else { continue };
        let (plant, place) = devs.device(kxmodel::DeviceId::from_i64(issue.ken)).map(|d| (d.plant.clone(), d.place.clone())).unwrap_or_default();
        let mut n = split_tag(&issue.tag).1.unwrap_or(1);
        // equal letters may meet on one number (Q1 and F1 both become FC1): the numbering below sorts it out
        while !taken.insert(key(&plant, &place, &format!("{}{n}", issue.expected))) {
            n += 1;
        }
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: format!("{}{n}", issue.expected) })?;
        count += 1;
    }
    renumber_tags(s, per_plant)?;
    Ok(count)
}
