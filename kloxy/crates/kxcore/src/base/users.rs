//! The people of a company and who is signed in: who draws, who maintains the company standard and the catalog, who
//! manages the users.
//!
//! The list lives in the company folder (`Benutzer/users.json`), beside the standard but not part of its versions. At start
//! the program signs in the Windows account when the company lists it ([`start`]); otherwise the person chooses an entry
//! or goes on as a guest ([`choose`]), and a company without a list gets one with this person as its first admin
//! ([`first_run`]). The account is always an input: nothing here reads the environment.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// Folder of the list in the company folder.
pub const FOLDER: &str = "Benutzer";
/// The list.
pub const FILE: &str = "users.json";
/// The format this program writes.
pub const FORMAT: u32 = 1;

/// What a person may do. Everyone draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Draw,
    /// maintains the company standard: company values, locks, pipeline, versions
    Standard,
    /// maintains the company catalog: unit types, products, articles
    Catalog,
    /// manages the list of users
    Admin,
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Draw, Role::Standard, Role::Catalog, Role::Admin];

    pub fn label(self) -> &'static str {
        match self {
            Role::Draw => "Zeichnen",
            Role::Standard => "Firmenstandard",
            Role::Catalog => "Katalog",
            Role::Admin => "Benutzer verwalten",
        }
    }
}

/// One person of the company.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    /// the Windows login name
    pub account: String,
    pub name: String,
    /// initials for revisions and title blocks
    pub short: String,
    #[serde(default)]
    pub roles: Vec<Role>,
}

impl User {
    pub fn has(&self, role: Role) -> bool {
        role == Role::Draw || self.roles.contains(&role)
    }

    /// The roles in their order, drawing always first and none twice.
    fn tidy(mut self) -> User {
        self.account = self.account.trim().to_string();
        self.name = self.name.trim().to_string();
        self.short = self.short.trim().to_string();
        self.roles = Role::ALL.into_iter().filter(|r| self.has(*r)).collect();
        self
    }
}

/// The file `Benutzer/users.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct ListFile {
    format: u32,
    users: Vec<User>,
}

/// Accounts are compared as Windows does: without regard to case.
fn same_account(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Initials of a name or an account: the first letter of each of up to three words (`andrin.witschi` gives `AW`).
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split(|c: char| c.is_whitespace() || matches!(c, '.' | '_' | '-')).filter(|w| !w.is_empty()).collect();
    match words.as_slice() {
        [] => String::new(),
        [one] => one.chars().take(2).collect::<String>().to_uppercase(),
        many => many.iter().take(3).filter_map(|w| w.chars().next()).collect::<String>().to_uppercase(),
    }
}

pub fn file(company: &Path) -> PathBuf {
    company.join(FOLDER).join(FILE)
}

/// The users of the company; `None` when it has no list yet.
pub fn load(company: &Path) -> Result<Option<Vec<User>>, String> {
    let path = file(company);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let list: ListFile = serde_json::from_str(&text).map_err(|e| format!("Die Benutzerliste {} ist nicht lesbar: {e}", path.display()))?;
    Ok(Some(list.users.into_iter().map(User::tidy).collect()))
}

/// Why a list cannot be saved; `Ok` with the list tidied when it can.
pub fn check(users: Vec<User>) -> Result<Vec<User>, String> {
    let users: Vec<User> = users.into_iter().map(User::tidy).collect();
    for (i, u) in users.iter().enumerate() {
        if u.account.is_empty() {
            return Err(format!("Zeile {}: das Windows-Konto fehlt.", i + 1));
        }
        if u.name.is_empty() {
            return Err(format!("{}: der Name fehlt.", u.account));
        }
        if u.short.is_empty() {
            return Err(format!("{}: das Kürzel fehlt.", u.name));
        }
        if u.short.chars().count() > 4 {
            return Err(format!("{}: das Kürzel hat höchstens 4 Zeichen.", u.name));
        }
        if users[..i].iter().any(|o| same_account(&o.account, &u.account)) {
            return Err(format!("Das Konto {} steht zweimal in der Liste.", u.account));
        }
    }
    if !users.iter().any(|u| u.has(Role::Admin)) {
        return Err("Mindestens eine Person muss die Benutzer verwalten.".into());
    }
    Ok(users)
}

fn write(company: &Path, users: Vec<User>) -> Result<(), String> {
    let path = file(company);
    let dir = path.parent().expect("a folder");
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(&ListFile { format: FORMAT, users }).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------- signed in

/// The person at the program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SignedIn {
    /// the Windows account the program runs under
    pub account: String,
    pub name: String,
    pub short: String,
    pub roles: Vec<Role>,
    /// not in the company's list: draws only
    pub guest: bool,
    /// the company has no folder: nothing is kept, everything is allowed
    pub alone: bool,
}

impl SignedIn {
    pub fn has(&self, role: Role) -> bool {
        role == Role::Draw || self.roles.contains(&role)
    }

    /// A person of the list, at the program under `account`.
    pub fn as_user(u: &User, account: &str) -> SignedIn {
        SignedIn { account: account.trim().to_string(), name: u.name.clone(), short: u.short.clone(), roles: u.clone().tidy().roles, guest: false, alone: false }
    }

    /// A person with these roles, as tests and the AI benchmark need one.
    pub fn named(account: &str, name: &str, roles: &[Role]) -> SignedIn {
        SignedIn::as_user(&User { account: account.into(), name: name.into(), short: initials(name), roles: roles.to_vec() }, account)
    }

    /// Someone the company does not list: draws, under the name of the account.
    pub fn guest(account: &str) -> SignedIn {
        SignedIn { account: account.trim().to_string(), name: account.trim().to_string(), short: initials(account), roles: vec![Role::Draw], guest: true, alone: false }
    }

    /// Without a company folder: the account may do everything, nothing is written.
    pub fn alone(account: &str) -> SignedIn {
        SignedIn { account: account.trim().to_string(), name: account.trim().to_string(), short: initials(account), roles: Role::ALL.to_vec(), guest: false, alone: true }
    }

    /// Before anyone signed in (and in tests without a mark): draws only.
    fn nobody() -> SignedIn {
        SignedIn { account: String::new(), name: String::new(), short: String::new(), roles: vec![Role::Draw], guest: true, alone: false }
    }
}

static CURRENT: RwLock<Option<SignedIn>> = RwLock::new(None);

thread_local! {
    static HERE: std::cell::RefCell<Option<SignedIn>> = const { std::cell::RefCell::new(None) };
}

/// The person signed in on this thread while the mark lives (tests), like [`crate::settings::SettingsHere`].
pub struct SignedInHere(Option<SignedIn>);

impl SignedInHere {
    pub fn enter(who: SignedIn) -> SignedInHere {
        SignedInHere(HERE.with(|h| h.replace(Some(who))))
    }
}

impl Drop for SignedInHere {
    fn drop(&mut self) {
        let prev = self.0.take();
        HERE.with(|h| *h.borrow_mut() = prev);
    }
}

/// Who is signed in now.
pub fn current() -> SignedIn {
    if let Some(s) = HERE.with(|h| h.borrow().clone()) {
        return s;
    }
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(SignedIn::nobody)
}

/// Whether the person signed in has the role.
pub fn may(role: Role) -> bool {
    current().has(role)
}

/// The name changes are noted under: the signed-in person's.
pub fn author() -> String {
    current().name
}

fn sign_in(who: SignedIn) -> SignedIn {
    if HERE.with(|h| h.borrow().is_some()) {
        HERE.with(|h| *h.borrow_mut() = Some(who.clone()));
    } else {
        *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(who.clone());
    }
    who
}

// ---------------------------------------------------------------- start

/// What the start finds for an account.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Start {
    /// signed in: the company lists the account, or there is no company folder
    Ready { who: SignedIn },
    /// the company lists other people: the person chooses one or goes on as a guest
    Choose { account: String, users: Vec<User> },
    /// the company has no list yet: the person gives name and initials and becomes its first admin
    FirstRun { account: String },
}

/// Decides the start for `account` in `company` and signs in when nothing needs to be asked.
pub fn start(company: &Path, account: &str) -> Result<Start, String> {
    if !company.is_dir() {
        return Ok(Start::Ready { who: sign_in(SignedIn::alone(account)) });
    }
    match load(company)? {
        None => Ok(Start::FirstRun { account: account.trim().to_string() }),
        Some(users) => match users.iter().find(|u| same_account(&u.account, account)) {
            Some(u) => Ok(Start::Ready { who: sign_in(SignedIn::as_user(u, account)) }),
            None => Ok(Start::Choose { account: account.trim().to_string(), users }),
        },
    }
}

/// Signs in as the listed person with `listed` (their account), or as a guest when `None`.
pub fn choose(company: &Path, listed: Option<&str>, account: &str) -> Result<SignedIn, String> {
    let Some(listed) = listed else { return Ok(sign_in(SignedIn::guest(account))) };
    let users = load(company)?.unwrap_or_default();
    let u = users.iter().find(|u| same_account(&u.account, listed)).ok_or_else(|| format!("{listed} steht nicht in der Benutzerliste der Firma."))?;
    Ok(sign_in(SignedIn::as_user(u, account)))
}

/// Makes the list of a company that has none, with this person as the one who manages everything, and signs in.
pub fn first_run(company: &Path, account: &str, name: &str, short: &str) -> Result<SignedIn, String> {
    if crate::docs::projdata::ai_origin() {
        return Err("Die KI legt keine Benutzer an.".into());
    }
    if load(company)?.is_some() {
        return Err("Die Firma hat schon eine Benutzerliste.".into());
    }
    let short = if short.trim().is_empty() { initials(name) } else { short.trim().to_string() };
    let me = User { account: account.trim().to_string(), name: name.trim().to_string(), short, roles: Role::ALL.to_vec() };
    let users = check(vec![me.clone()])?;
    write(company, users)?;
    Ok(sign_in(SignedIn::as_user(&me, account)))
}

/// The users of the company for the window; empty when it has no list.
pub fn list(company: &Path) -> Result<Vec<User>, String> {
    Ok(load(company)?.unwrap_or_default())
}

/// Saves the list; only a person who manages the users does, never the AI. The person signed in takes their new roles.
pub fn save(company: &Path, users: Vec<User>) -> Result<SignedIn, String> {
    if crate::docs::projdata::ai_origin() {
        return Err("Die KI ändert die Benutzer nicht.".into());
    }
    if !may(Role::Admin) {
        return Err("Die Benutzer verwaltet nur, wer dafür eingetragen ist.".into());
    }
    let users = check(users)?;
    write(company, users.clone())?;
    let me = current();
    Ok(match users.iter().find(|u| same_account(&u.account, &me.account)) {
        Some(u) if !me.guest => sign_in(SignedIn::as_user(u, &me.account)),
        _ => me,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_come_from_words_or_the_account() {
        assert_eq!(initials("Anna Muster"), "AM");
        assert_eq!(initials("andrin.witschi"), "AW");
        assert_eq!(initials("hans peter muster meier"), "HPM");
        assert_eq!(initials("admin"), "AD");
        assert_eq!(initials("  "), "");
    }

    #[test]
    fn everyone_draws_and_roles_keep_their_order() {
        let u = User { account: " am ".into(), name: "Anna".into(), short: "AM".into(), roles: vec![Role::Admin, Role::Standard, Role::Admin] }.tidy();
        assert_eq!((u.account.as_str(), u.roles), ("am", vec![Role::Draw, Role::Standard, Role::Admin]));
    }
}
