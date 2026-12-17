//! Which tools a task gets and may call, on sheet 102 of the sample, without a model: the list the model sees, a direct
//! call, a call from a script and a call of a subtask are decided alike. And a check of an open proposal is evaluated
//! once per state of what it depends on.

use super::both::{on_sample, PAGE};
use kxagents::agents::Who;
use kxcore::users::{Role, SignedIn, SignedInHere};
use kxcore::Workspace;
use kxmodel::edit::Edit;
use serde_json::json;

/// Bundled agents: the drawer works on the schematic only, the tagger may only tag, the lead does every kind of work.
const DRAFTER: u64 = 1;
const TAGGER: u64 = 3;
const LEAD: u64 = 7;

/// A new task of `agent` on `PAGE`; it has a message, so the next one of the same agent is a task of its own.
fn task_of(w: &mut Workspace, agent: u64, parent: Option<u64>) -> u64 {
    let t = w.ai_new_task(agent).unwrap();
    let s = w.ai.sessions.iter_mut().find(|s| s.id == t).unwrap();
    s.ctx_page = PAGE;
    s.parent = parent;
    s.push(Who::User, "Auftrag", vec![]);
    t
}

fn person(roles: &[Role]) -> SignedInHere {
    SignedInHere::enter(SignedIn::named("anna", "Anna Muster", roles))
}

const COMMERCIAL: [&str; 9] = ["add_article", "edit_article", "delete_articles", "take_project_articles", "export_articles", "preview_price_list", "import_price_list", "add_party", "create_offer"];

#[test]
fn an_engineering_task_is_offered_no_commercial_tools() {
    on_sample("rights-tools", |mut w| {
        let _who = person(&[Role::Draw, Role::Catalog]);
        let drafter = task_of(&mut w, DRAFTER, None);
        let tools = w.ai_tool_names(drafter);
        for t in COMMERCIAL.iter().chain(&["import_symbols", "export_symbols", "draft_device_type"]) {
            assert!(!tools.iter().any(|n| n == t), "{t} offered to an engineering task");
        }
        for t in ["place_symbol", "connect", "find_point", "search_article_master", "set_plant", "run_script"] {
            assert!(tools.iter().any(|n| n == t), "{t} missing");
        }
        let err = w.ai_tool(drafter, "create_offer", &json!({ "customer": "Muster AG" })).unwrap_err();
        assert!(err.contains("gehört nicht zu diesem Auftrag"), "{err}");

        // a task of every kind of work gets them, the catalogue writers only for whoever keeps the catalogue
        let lead = task_of(&mut w, LEAD, None);
        let all = w.ai_tool_names(lead);
        assert!(COMMERCIAL.iter().all(|t| all.iter().any(|n| n == t)), "{all:?}");
        let _guest = person(&[Role::Draw]);
        let drawer_only = w.ai_tool_names(lead);
        assert!(!drawer_only.iter().any(|n| n == "add_article") && drawer_only.iter().any(|n| n == "create_offer"), "{drawer_only:?}");
    });
}

#[test]
fn direct_script_and_delegated_calls_are_refused_alike() {
    on_sample("rights-paths", |mut w| {
        let _who = person(&[Role::Draw]);
        let text = json!({ "x": 600, "y": 300, "text": "Vom Kennzeichner" });

        // the tagger may not draw: directly, in a script, as a subtask of the lead
        let tagger = task_of(&mut w, TAGGER, None);
        let direct = w.ai_tool(tagger, "add_text", &text).unwrap_err();
        assert!(direct.contains("braucht das Recht „Zeichnen“"), "{direct}");
        let scripted = w.ai_tool(tagger, "run_script", &json!({ "code": format!("kx.add_text({text});") })).unwrap_err();
        assert!(scripted.contains(&direct), "{scripted}");
        let lead = task_of(&mut w, LEAD, None);
        let child = task_of(&mut w, TAGGER, Some(lead));
        assert_eq!(w.ai_tool(child, "add_text", &text).unwrap_err(), direct);
        assert!(w.doc.proposal.current.is_none(), "nothing was drawn");

        // only a lead's own task hands out subtasks: not the tagger, not a subtask of the lead
        let subs = json!({ "tasks": [{ "agent": "Prüfer", "task": "Schema prüfen" }] });
        let no_subs = "Du darfst keine Unteraufträge vergeben.";
        assert_eq!(w.ai_tool(tagger, "run_agents", &subs).unwrap_err(), no_subs);
        assert_eq!(w.ai_tool(child, "run_agents", &subs).unwrap_err(), no_subs);
        let own = w.ai_tool(lead, "run_agents", &subs).unwrap_err();
        assert!(own.contains("nur direkt"), "the lead passes the rights: {own}");

        // a subtask does no more than its lead's task: a drawer's helper offers nothing
        let drafter = task_of(&mut w, DRAFTER, None);
        let helper = task_of(&mut w, LEAD, Some(drafter));
        let offer = json!({ "customer": "Muster AG" });
        assert_eq!(w.ai_tool(helper, "create_offer", &offer).unwrap_err(), w.ai_tool(drafter, "create_offer", &offer).unwrap_err());

        // the catalogue only for whoever keeps it, also for the lead and its subtasks
        let article = json!({ "maker": "Muster", "typ": "M-1" });
        let refused = w.ai_tool(lead, "add_article", &article).unwrap_err();
        assert!(refused.contains("Rolle „Katalog“"), "{refused}");
        let sub = task_of(&mut w, LEAD, Some(lead));
        assert_eq!(w.ai_tool(sub, "add_article", &article).unwrap_err(), refused);
        assert!(!w.ai_tool_names(lead).iter().any(|n| n == "add_article"));
    });
}

#[test]
fn a_subtask_does_no_more_than_its_leads_mode_and_rights() {
    on_sample("rights-lead", |mut w| {
        let _who = person(&[Role::Draw]);
        let text = json!({ "x": 600, "y": 300, "text": "Vom Unterauftrag" });

        // a lead that only asks: its drawing subtask draws nothing
        let lead = task_of(&mut w, LEAD, None);
        let child = task_of(&mut w, DRAFTER, Some(lead));
        w.ai.sessions.iter_mut().find(|s| s.id == lead).unwrap().mode = kxagents::flow::Mode::Ask;
        let e = w.ai_tool(child, "add_text", &text).unwrap_err();
        assert!(e.contains("Im Modus „"), "{e}");
        assert!(w.doc.proposal.current.is_none(), "nothing was drawn");

        // a lead that may not draw: neither may its subtask
        let reader = w
            .agent_create(kxagents::agents::Agent {
                name: "Leser mit Team".into(),
                prompt: "Lies und verteile.".into(),
                perms: kxagents::agents::Perms { delegate: true, ..kxagents::agents::Perms::default() },
                ..kxagents::agents::Agent::default()
            })
            .unwrap();
        let lead = task_of(&mut w, reader, None);
        let child = task_of(&mut w, DRAFTER, Some(lead));
        let e = w.ai_tool(child, "add_text", &text).unwrap_err();
        assert!(e.contains("braucht das Recht „Zeichnen“"), "{e}");
        assert!(!w.ai_tool_names(child).iter().any(|n| n == "add_text"));
    });
}

#[test]
fn a_check_of_an_unchanged_proposal_is_evaluated_once() {
    on_sample("rights-check", |mut w| {
        let drafter = task_of(&mut w, DRAFTER, None);
        w.ai_tool(drafter, "add_text", &json!({ "x": 600, "y": 300, "text": "Vorschlag" })).unwrap_or_else(|e| panic!("{e}"));
        let runs = |w: &Workspace| w.doc.proposal_evaluations();
        let before = runs(&w);
        let first = w.gate_state();
        assert_eq!(w.gate_state(), first);
        w.ai_tool(drafter, "check_consistency", &json!({})).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(runs(&w), before + 1, "one evaluation for repeated checks");

        // a manual edit on another sheet
        let m = w.doc.model(104).unwrap();
        let text = m.devices.iter().find(|d| d.tag() == "-104R2").unwrap().text(&kxmodel::Field::Text(2)).unwrap().id;
        crate::projekt::apply_edit(&mut w, 104, |sheet| Edit::SetText { sheet, text, to: "Fortlufttemperatur".into() });
        let _ = w.gate_state();
        assert_eq!(runs(&w), before + 2, "a changed sheet forces a new check");
        let _ = w.gate_state();
        assert_eq!(runs(&w), before + 2);

        // the company catalogue
        let cat = kxcore::settings::catalog_dir();
        std::fs::create_dir_all(&cat).unwrap();
        std::fs::write(cat.join("neu.json"), "{}").unwrap();
        let _ = w.gate_state();
        assert_eq!(runs(&w), before + 3, "a changed catalogue forces a new check");

        // a company value kept in the profile alone: the standard and its version stay as they are
        let rules = w.doc.rules_revision();
        let lines = kxcore::settings::find("company.logo_lines").unwrap();
        lines.set_company_json(&kxcore::settings::company_dir(), Some(&json!(["Muster AG"])), "").unwrap();
        assert_eq!(w.doc.rules_revision(), rules);
        let _ = w.gate_state();
        assert_eq!(runs(&w), before + 4, "a changed setting forces a new check");
        let _ = w.gate_state();
        assert_eq!(runs(&w), before + 4);

        // the proposal itself
        w.ai_tool(drafter, "add_text", &json!({ "x": 700, "y": 300, "text": "Noch einer" })).unwrap_or_else(|e| panic!("{e}"));
        let _ = w.gate_state();
        assert_eq!(runs(&w), before + 5, "a changed proposal forces a new check");
    });
}
