//! Repository views borrow a consistent snapshot for one operation.
use crate::{AggregateType, Author, Catalog, Change, DeviceType, Product, SaveError};

pub trait Articles {
    fn products(&self) -> &[Product];

    fn resolve_article(&self, number: &str, key: &crate::identity::ArticleKey) -> crate::identity::Resolution<'_> {
        crate::identity::resolve_number(self.products(), number, key)
    }

    fn unique_article(&self, text: &str) -> Option<&Product> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut hits = self.products().iter().filter(|p| [p.typ.as_str(), &p.article_no, &p.meta.id].iter().any(|s| text.eq_ignore_ascii_case(s.trim())));
        let first = hits.next()?;
        hits.next().is_none().then_some(first)
    }

    fn product(&self, id: &str) -> Option<&Product> {
        self.products().iter().find(|p| p.meta.id == id)
    }
}

pub trait ArticleRepository: Articles {
    fn save_product(&mut self, product: Product, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError>;
    fn article_changes(&self, id: &str, after: u32) -> Vec<Change>;
}

pub trait AggregateTypes {
    fn types(&self) -> &[AggregateType];
    fn aggregate_type(&self, id: &str) -> Option<&AggregateType> {
        self.types().iter().find(|t| t.meta.id == id)
    }
    fn type_for_code(&self, code: &str) -> Option<&AggregateType>;
}

pub trait AggregateHistory: AggregateTypes {
    fn changes(&self, id: &str, after: u32) -> Vec<Change>;
}

impl AggregateHistory for Catalog {
    fn changes(&self, id: &str, after: u32) -> Vec<Change> {
        Catalog::changes(self, id, after).into_iter().filter(|c| c.kind == <AggregateType as crate::store::FileEntry>::KIND).collect()
    }
}

pub trait CatalogView: Articles + AggregateTypes {}
impl<T: Articles + AggregateTypes + ?Sized> CatalogView for T {}

pub trait EngineeringCatalog: CatalogView {
    fn check_interfaces(&self, ty: &crate::PlantType) -> Result<(), String>;
    fn offered_plant_types(&self) -> Vec<&crate::PlantType>;
    fn plant_type(&self, id: &str) -> Option<&crate::PlantType>;
    fn device_profile(&self, id: &str) -> Option<&crate::DeviceProfile>;
}

impl EngineeringCatalog for Catalog {
    fn check_interfaces(&self, ty: &crate::PlantType) -> Result<(), String> {
        for a in &ty.aggregates {
            if let Some(i) = &a.interface {
                self.check_interface(a, i)?
            }
        }
        Ok(())
    }
    fn offered_plant_types(&self) -> Vec<&crate::PlantType> {
        Catalog::offered_plant_types(self)
    }
    fn plant_type(&self, id: &str) -> Option<&crate::PlantType> {
        Catalog::plant_type(self, id)
    }
    fn device_profile(&self, id: &str) -> Option<&crate::DeviceProfile> {
        Catalog::device_profile(self, id)
    }
}

pub trait CatalogEditor: ArticleRepository + EngineeringCatalog {
    fn plant_templates(&self) -> &[crate::PlantType];
    fn profiles(&self) -> &[crate::DeviceProfile];
    fn validate_plant(&self, t: &crate::PlantType) -> Vec<crate::Issue>;
    fn save_plant(&mut self, t: crate::PlantType, expected: Option<u32>, who: &Author) -> Result<u32, SaveError>;
    fn save_profile(&mut self, t: crate::DeviceProfile, expected: Option<u32>, who: &Author) -> Result<u32, SaveError>;
    fn set_type_status(&mut self, id: &str, status: crate::Status, successor: Option<String>, who: &Author) -> Result<u32, SaveError>;
    fn remove_product(&mut self, id: &str, expected: Option<u32>, who: &Author, note: &str) -> Result<(), SaveError>;
}

impl CatalogEditor for Catalog {
    fn plant_templates(&self) -> &[crate::PlantType] {
        &self.plant_types
    }
    fn profiles(&self) -> &[crate::DeviceProfile] {
        &self.profiles
    }
    fn validate_plant(&self, t: &crate::PlantType) -> Vec<crate::Issue> {
        self.check_plant_type(t)
    }
    fn save_plant(&mut self, t: crate::PlantType, expected: Option<u32>, who: &Author) -> Result<u32, SaveError> {
        self.save_plant_type(t, expected, who, "Anlagentyp")
    }
    fn save_profile(&mut self, t: crate::DeviceProfile, expected: Option<u32>, who: &Author) -> Result<u32, SaveError> {
        self.save_device_profile(t, expected, who, "Geräteprofil")
    }
    fn set_type_status(&mut self, id: &str, status: crate::Status, successor: Option<String>, who: &Author) -> Result<u32, SaveError> {
        Catalog::set_type_status(self, id, status, successor, who)
    }
    fn remove_product(&mut self, id: &str, expected: Option<u32>, who: &Author, note: &str) -> Result<(), SaveError> {
        Catalog::remove_product(self, id, expected, who, note)
    }
}

/// Capabilities of a company source. Consumers accept only the subset they use.
pub trait CompanyCatalog: AggregateHistory + CatalogEditor + DeviceTypeRepository + TypicalEditor {
    fn offered_types(&self) -> Vec<&AggregateType>;
    fn offline_since(&self) -> Option<&str>;
    fn problems(&self) -> &[String];
}

impl CompanyCatalog for Catalog {
    fn offered_types(&self) -> Vec<&AggregateType> {
        Catalog::offered_types(self)
    }
    fn offline_since(&self) -> Option<&str> {
        Catalog::offline_since(self)
    }
    fn problems(&self) -> &[String] {
        &self.problems
    }
}

pub trait TypicalRepository {
    type Typical;
    fn typicals(&self) -> Vec<Self::Typical>;
}

impl TypicalRepository for Catalog {
    type Typical = crate::Typical;
    fn typicals(&self) -> Vec<Self::Typical> {
        self.offered_typicals().into_iter().cloned().collect()
    }
}

pub trait TypicalEditor: TypicalRepository<Typical = crate::Typical> {
    fn typical(&self, id: &str) -> Option<&crate::Typical>;
    fn save_typical(&mut self, value: crate::Typical, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError>;
}

impl TypicalEditor for Catalog {
    fn typical(&self, id: &str) -> Option<&crate::Typical> {
        Catalog::typical(self, id)
    }
    fn save_typical(&mut self, value: crate::Typical, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        Catalog::save_typical(self, value, expected, who, note)
    }
}

pub trait DeviceTypes {
    fn device_types(&self) -> &[DeviceType];
    fn device_type(&self, id: &str) -> Option<&DeviceType> {
        self.device_types().iter().find(|t| t.meta.id == id)
    }
    fn device_type_for(&self, maker: &str, typ: &str) -> Option<&DeviceType> {
        crate::device_type::find(self.device_types(), maker, typ)
    }
}

pub trait DeviceTypeRepository: DeviceTypes {
    fn save_device_type(&mut self, value: DeviceType, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError>;
}

impl Articles for Catalog {
    fn products(&self) -> &[Product] {
        &self.products
    }
}

impl AggregateTypes for Catalog {
    fn types(&self) -> &[AggregateType] {
        &self.types
    }
    fn type_for_code(&self, code: &str) -> Option<&AggregateType> {
        Catalog::type_for_code(self, code)
    }
}

impl ArticleRepository for Catalog {
    fn save_product(&mut self, product: Product, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        Catalog::save_product(self, product, expected, who, note)
    }

    fn article_changes(&self, id: &str, after: u32) -> Vec<Change> {
        self.changes(id, after).into_iter().filter(|change| change.kind == <Product as crate::store::FileEntry>::KIND).collect()
    }
}

impl DeviceTypes for Catalog {
    fn device_types(&self) -> &[DeviceType] {
        &self.device_types
    }
}

impl DeviceTypeRepository for Catalog {
    fn save_device_type(&mut self, value: DeviceType, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        Catalog::save_device_type(self, value, expected, who, note)
    }
}
