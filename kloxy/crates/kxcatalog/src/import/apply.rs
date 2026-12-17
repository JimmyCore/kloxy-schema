//! Saving the planned products.

use super::plan::{ImportPlan, RowOutcome};
use crate::repository::ArticleRepository;
use crate::Author;

/// What [`apply`] did.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    pub added: usize,
    pub updated: usize,
    /// products that could not be saved (id, reason), e.g. somebody else saved the entry meanwhile
    pub failed: Vec<(String, String)>,
}

/// Saves the new and changed products of a plan. `source` (file name) goes into the change log.
pub fn apply(cat: &mut dyn ArticleRepository, plan: &ImportPlan, who: &Author, source: &str) -> Applied {
    let mut done = Applied::default();
    for o in &plan.outcomes {
        match o {
            RowOutcome::New { product, .. } => match cat.save_product(product.clone(), None, who, &format!("Import {source}")) {
                Ok(_) => done.added += 1,
                Err(e) => done.failed.push((product.meta.id.clone(), e.to_string())),
            },
            RowOutcome::Changed { product, fields, .. } => {
                let seen = product.meta.version;
                match cat.save_product(product.clone(), Some(seen), who, &format!("Import {source}: {}", fields.join(", "))) {
                    Ok(_) => done.updated += 1,
                    // includes "somebody else saved this product meanwhile" (`SaveError::Conflict`)
                    Err(e) => done.failed.push((product.meta.id.clone(), e.to_string())),
                }
            }
            _ => {}
        }
    }
    done
}
