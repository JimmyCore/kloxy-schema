//! The type data of cables: from the cable data of the article in the article master, else estimated from the
//! designation. A cable takes them without typing them; what was set at it stays.

use kxcatalog::{repository::Articles, CableData};
use kxmodel::cable_type::{self, CableType, CoreType};
use kxmodel::{Cable, CoreColor, Devices, Origin, Role};

/// The type data of the cable article `article` and where they come from.
pub fn type_of(cat: Option<&dyn Articles>, article: &str) -> Option<(CableType, Origin)> {
    let data = cat.and_then(|c| crate::plant::article::find_product(c, article)).and_then(|p| p.cable.as_ref());
    match data {
        Some(d) => Some((from_data(d, article), origin(d.origin))),
        None => cable_type::from_designation(article).map(|t| (t, Origin::Estimated)),
    }
}

/// Type data of the article master; cores without colours in it are coloured as the designation gives them.
fn from_data(d: &CableData, article: &str) -> CableType {
    let cores = if d.core_colors.is_empty() {
        let up = article.to_uppercase();
        let protective = up.contains("-J") || cable_type::from_designation(article).is_some_and(|t| t.cores.iter().any(|c| c.color == Some(CoreColor::GreenYellow)));
        cable_type::core_types(d.cores, protective)
    } else {
        (0..d.cores)
            .map(|i| {
                let color = d.core_colors.get(i as usize).and_then(|c| CoreColor::from_code(c));
                CoreType { name: (i + 1).to_string(), color, usage: None }
            })
            .collect()
    };
    CableType { cores, cross_section_mm2: d.cross_section_mm2, shielded: Some(d.shielded), outer_diameter_mm: d.outer_diameter_mm }
}

fn origin(o: kxcatalog::Origin) -> Origin {
    match o {
        kxcatalog::Origin::Estimated => Origin::Estimated,
        kxcatalog::Origin::Stored | kxcatalog::Origin::DataSheet => Origin::Stored,
    }
}

/// The article of a cable: its own, else the one of its main symbol.
pub fn article_of(devs: &Devices, c: &Cable) -> String {
    c.attrs
        .article
        .as_ref()
        .map(|a| a.value.trim().to_string())
        .filter(|a| !a.is_empty())
        .unwrap_or_else(|| devs.placements_of_cable(c.id).find(|p| p.role == Role::Main).map(|p| p.article.trim().to_string()).unwrap_or_default())
}

/// The register with every cable taking the type data of its article.
pub fn typed(devs: &Devices, cat: Option<&dyn Articles>) -> Devices {
    let cables = devs
        .cables()
        .iter()
        .map(|c| match type_of(cat, &article_of(devs, c)) {
            Some((t, o)) => c.typed(&t, o),
            None => c.clone(),
        })
        .collect();
    Devices::new(devs.devices().to_vec(), cables, devs.placements().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxcatalog::{Author, Catalog, Product};
    use kxmodel::{CableAttrs, CableId, Known};

    fn cable(article: &str) -> Devices {
        let attrs = CableAttrs { article: Some(Known::set(article.to_string())), ..CableAttrs::default() };
        Devices::new(vec![], vec![Cable { id: CableId::from_i64(1), tag: "W1".into(), plant: String::new(), place: String::new(), attrs, cores: vec![], placements: vec![] }], vec![])
    }

    #[test]
    fn a_cable_takes_its_type_data_from_the_article_master_or_estimates_them() {
        let t = kxtest::Temp::new("kxsdk-cable-types");
        let typed_attrs = |cat: Option<&dyn Articles>, article: &str| typed(&cable(article), cat).cables()[0].clone();

        let w = typed_attrs(None, "NYM-J 5x2,5");
        assert_eq!((w.cores.len(), w.attrs.shielded), (5, Some(Known::estimated(false))), "estimated from the designation");

        let mut cat = Catalog::open(t.path());
        let data = CableData {
            cores: 4,
            cross_section_mm2: Some(0.75),
            shielded: true,
            outer_diameter_mm: Some(6.1),
            core_colors: vec!["BN".into(), "WH".into(), "GN".into(), "YE".into()],
            origin: kxcatalog::Origin::DataSheet,
        };
        cat.save_product(
            Product { meta: kxcatalog::Meta { id: "liycy-4x075".into(), ..kxcatalog::Meta::default() }, typ: "LiYCY 4x0,75".into(), cable: Some(data), ..Product::default() },
            None,
            &Author("test".into()),
            "",
        )
        .unwrap();
        let w = typed_attrs(Some(&cat), "LiYCY 4x0,75");
        assert_eq!(w.attrs.outer_diameter_mm, Some(Known::stored(6.1)), "from the article master");
        assert_eq!(w.cores.iter().map(|c| c.color.map(|k| k.value.code())).collect::<Vec<_>>(), [Some("BN"), Some("WH"), Some("GN"), Some("YE")]);
        assert_eq!(typed_attrs(Some(&cat), "Kabel ohne Angabe").cores.len(), 0, "nothing to go by");
    }
}
