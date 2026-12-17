//! The roles of the company standard: which symbol serves which role.

use super::book::{bump_rev, SymbolBook};
use super::hit::RoleUse;
use kxsdk::api::symbols::libs;
use kxsdk::api::tools::SymInfo;
use std::collections::BTreeMap;

impl SymbolBook {
    /// Choice of the company standard per role (role → symbol id); read from the company folder on first use.
    pub fn chosen_roles(&mut self) -> &BTreeMap<String, String> {
        self.roles.get_or_insert_with(|| crate::base::settings::STANDARD_SYMBOL_ROLES.value())
    }

    /// Sets the choice per role (after saving the company standard, in tests).
    pub fn set_roles(&mut self, chosen: BTreeMap<String, String>) {
        self.roles = Some(chosen);
        bump_rev();
    }

    /// The symbol of a role (`kxsdk::api::symbols::roles`): choice of the company standard, else the default, else kind and name.
    pub fn role(&mut self, key: &str) -> Option<SymInfo> {
        let chosen = self.chosen_roles().clone();
        kxsdk::api::symbols::roles::resolve(&self.index(), &chosen, key).cloned()
    }

    /// The roles whose symbol is this one today (choice of the company standard or default).
    pub fn roles_served_by(&mut self, id: &str) -> Vec<RoleUse> {
        kxsdk::api::symbols::roles::ROLES
            .iter()
            .filter(|r| self.role(r.key).is_some_and(|s| s.id.eq_ignore_ascii_case(id.trim())))
            .map(|r| RoleUse { key: r.key.into(), label: r.label.into() })
            .collect()
    }

    /// Roles for which a symbol is an own version of today's symbol (`libs::is_version_of`, kind fits the role): after
    /// «copy to company library» the copy can be used for the role with one click.
    pub fn role_offers(&mut self, id: &str) -> Vec<RoleUse> {
        let Some(s) = self.find(id) else { return vec![] };
        kxsdk::api::symbols::roles::ROLES
            .iter()
            .filter(|r| kxsdk::api::symbols::roles::kind_fits(r, &s))
            .filter(|r| self.role(r.key).is_some_and(|c| !c.id.eq_ignore_ascii_case(&s.id) && libs::is_version_of(&s, &c)))
            .map(|r| RoleUse { key: r.key.into(), label: r.label.into() })
            .collect()
    }
}
