//! Desktop commands for the users of the company and who is signed in. The Windows account is read here and handed to the
//! core; the core decides.

use crate::bench::Bench;
use crate::kern::CoreHandle;
use crate::startup::DevMode;
use kxcore::users::{self, SignedIn, Start, User};
use tauri::State;

/// The Windows account the program runs under.
fn account() -> String {
    std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default()
}

/// Signs in at start: the listed account at once, otherwise the window asks. Test runs sign in without a company list.
#[tauri::command]
pub async fn user_start(core: State<'_, CoreHandle>, bench: State<'_, Bench>, dev: State<'_, DevMode>) -> Result<Start, String> {
    let test_run = bench.0.is_some() || dev.0;
    let account = account();
    core.call_r(move |_| {
        if test_run {
            let missing = std::env::temp_dir().join("kloxy-ohne-firma");
            return users::start(&missing, &account);
        }
        users::start(&kxcore::projdata::company_dir(), &account)
    })
    .await
}

/// Who is signed in.
#[tauri::command]
pub fn user_current() -> SignedIn {
    users::current()
}

/// Signs in as the listed person `listed`, or as a guest.
#[tauri::command]
pub async fn user_choose(core: State<'_, CoreHandle>, listed: Option<String>) -> Result<SignedIn, String> {
    let account = account();
    core.call_r(move |_| users::choose(&kxcore::projdata::company_dir(), listed.as_deref(), &account)).await
}

/// Makes the user list of a company that has none, with this person as its first admin.
#[tauri::command]
pub async fn user_first_run(core: State<'_, CoreHandle>, name: String, short: String) -> Result<SignedIn, String> {
    let account = account();
    core.call_r(move |_| users::first_run(&kxcore::projdata::company_dir(), &account, &name, &short)).await
}

/// The users of the company.
#[tauri::command]
pub async fn users_list(core: State<'_, CoreHandle>) -> Result<Vec<User>, String> {
    core.call_r(|_| users::list(&kxcore::projdata::company_dir())).await
}

/// Saves the users of the company; gives who is signed in afterwards.
#[tauri::command]
pub async fn users_save(core: State<'_, CoreHandle>, list: Vec<User>) -> Result<SignedIn, String> {
    core.call_r(move |_| users::save(&kxcore::projdata::company_dir(), list)).await
}
