//! The users of a company and who is signed in: the start decides by the account, the list and its rules, the roles that
//! gate the company standard, and the name changes are noted under.

use kxcore::settings::{self, Scope, SettingsHere};
use kxcore::users::{self, Role, SignedIn, SignedInHere, Start, User};
use kxcore::{projdata::CompanyDirHere, Workspace};
use serde_json::json;

fn user(account: &str, name: &str, roles: &[Role]) -> User {
    User { account: account.into(), name: name.into(), short: users::initials(name), roles: roles.to_vec() }
}

#[test]
fn without_a_company_folder_the_account_may_do_everything_and_nothing_is_written() {
    let _who = SignedInHere::enter(SignedIn::named("x", "x", &[]));
    let t = kxtest::Temp::new("users-alone");
    let missing = t.path().join("gibt-es-nicht");
    let Start::Ready { who } = users::start(&missing, "andrin.witschi").unwrap() else { panic!("signed in") };
    assert_eq!((who.name.as_str(), who.short.as_str(), who.alone, who.has(Role::Admin)), ("andrin.witschi", "AW", true, true));
    assert_eq!(users::current(), who);
    assert!(!missing.exists());
}

#[test]
fn a_company_without_a_list_asks_once_and_makes_the_first_admin() {
    let _who = SignedInHere::enter(SignedIn::named("x", "x", &[]));
    let t = kxtest::Temp::new("users-first");
    assert_eq!(users::start(t.path(), "anna").unwrap(), Start::FirstRun { account: "anna".into() });
    assert_eq!(users::current().account, "x", "nobody new is signed in before the answer");
    let me = users::first_run(t.path(), "anna", "Anna Muster", "").unwrap();
    assert_eq!((me.short.as_str(), me.roles.clone()), ("AM", Role::ALL.to_vec()));
    assert!(t.path().join("Benutzer").join("users.json").is_file());
    assert!(users::first_run(t.path(), "beat", "Beat", "B").unwrap_err().contains("schon"));
    // the next start signs in by the account, whatever its case
    assert!(matches!(users::start(t.path(), "ANNA").unwrap(), Start::Ready { who } if who.name == "Anna Muster" && !who.guest));
}

#[test]
fn an_account_the_list_lacks_chooses_an_entry_or_goes_on_as_a_guest() {
    let _who = SignedInHere::enter(SignedIn::named("anna", "Anna", &[Role::Admin]));
    let t = kxtest::Temp::new("users-choose");
    users::save(t.path(), vec![user("anna", "Anna Muster", &[Role::Admin, Role::Standard])]).unwrap();
    let Start::Choose { account, users: listed } = users::start(t.path(), "laptop7").unwrap() else { panic!("asks") };
    assert_eq!((account.as_str(), listed.len()), ("laptop7", 1));
    let guest = users::choose(t.path(), None, "laptop7").unwrap();
    assert_eq!((guest.name.as_str(), guest.guest, guest.roles.clone()), ("laptop7", true, vec![Role::Draw]));
    assert!(!users::may(Role::Standard));
    let anna = users::choose(t.path(), Some("anna"), "laptop7").unwrap();
    assert_eq!((anna.name.as_str(), anna.account.as_str(), anna.has(Role::Standard)), ("Anna Muster", "laptop7", true));
    assert!(users::choose(t.path(), Some("beat"), "laptop7").is_err());
}

#[test]
fn the_list_keeps_its_rules_and_only_an_admin_changes_it() {
    let t = kxtest::Temp::new("users-rules");
    {
        let _who = SignedInHere::enter(SignedIn::named("beat", "Beat", &[Role::Standard]));
        assert!(users::save(t.path(), vec![user("beat", "Beat", &[Role::Admin])]).unwrap_err().contains("verwaltet nur"));
    }
    let _who = SignedInHere::enter(SignedIn::named("anna", "Anna", &[Role::Admin]));
    let refused = |list: Vec<User>| users::save(t.path(), list).unwrap_err();
    assert!(refused(vec![user("anna", "Anna", &[Role::Standard])]).contains("Mindestens eine Person"));
    assert!(refused(vec![user("anna", "Anna", &[Role::Admin]), user("ANNA", "Anna 2", &[])]).contains("zweimal"));
    assert!(refused(vec![user("anna", "", &[Role::Admin])]).contains("Name"));
    assert!(refused(vec![User { short: "ABCDE".into(), ..user("anna", "Anna", &[Role::Admin]) }]).contains("Kürzel"));
    // saved: everyone draws, and the person signed in takes the roles the list now gives
    let me = users::save(t.path(), vec![user("anna", "Anna Muster", &[Role::Admin, Role::Catalog]), user("beat", "Beat", &[])]).unwrap();
    assert_eq!((me.name.as_str(), me.roles.clone()), ("Anna Muster", vec![Role::Draw, Role::Catalog, Role::Admin]));
    assert_eq!(users::list(t.path()).unwrap()[1].roles, vec![Role::Draw]);
    let _ai = kxcore::projdata::AiOrigin::enter();
    assert!(users::save(t.path(), vec![user("anna", "Anna", &[Role::Admin])]).unwrap_err().contains("KI"));
}

#[test]
fn company_values_need_the_standard_role_and_the_log_names_the_person() {
    let _here = SettingsHere::enter();
    let sample = kxtest::Projekt::mehrzweckhalle("users-standard");
    let _company = CompanyDirHere::enter(sample.firma());
    let mut w = Workspace::open(sample.path());
    {
        let _who = SignedInHere::enter(SignedIn::named("beat", "Beat", &[Role::Catalog]));
        assert!(!w.setting_set("numbering.terminal_insert", Scope::Company, Some(json!("between")), "x").ok);
        assert!(!w.setting_lock("numbering.terminal_insert", true).ok);
    }
    let _who = SignedInHere::enter(SignedIn::named("anna", "Anna Muster", &[Role::Standard]));
    assert!(w.setting_set("numbering.terminal_insert", Scope::Company, Some(json!("between")), "Zwischennummern").ok);
    let o = settings::admin::overview().unwrap();
    assert_eq!((o.manager, o.author.as_str(), o.log[0].author.as_str()), (true, "Anna Muster", "Anna Muster"));
}

#[test]
fn a_new_company_lists_the_person_who_set_it_up() {
    let _here = SettingsHere::enter();
    let _who = SignedInHere::enter(SignedIn::named("anna", "", &[]));
    let t = kxtest::Temp::new("users-setup");
    let spec = settings::admin::NewCompany {
        dir: t.path().join("Muster"),
        name: "Muster AG".into(),
        address: String::new(),
        logo: None,
        manager: "Anna Muster".into(),
        letters: settings::admin::Letters::Iec2020,
        colours: settings::admin::Colours::En60204,
        paper: kxsdk::standard::forms::Paper::A3Landscape,
    };
    settings::admin::set_up_company(&spec).unwrap();
    let listed = users::list(&spec.dir).unwrap();
    assert_eq!((listed.len(), listed[0].account.as_str(), listed[0].short.as_str(), listed[0].has(Role::Admin)), (1, "anna", "AM", true));
    assert_eq!(users::current().name, "Anna Muster");
}
