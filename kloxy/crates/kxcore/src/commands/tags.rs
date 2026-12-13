//! Tag commands: the path rule, its pattern and options, and setting a tag by hand.

use super::inspect::selected_device;
use super::{done, failed, CommandOut};
use crate::workspace::Workspace;

/// `proj.tagrule` (Kennzeichnung): `pfad` = tags from page, letter and path (`-101M2`, several in one path `-101X2.1`,
/// `.2`), kept up to date live, also terminal strips (one strip per path); `nummer` = consecutive as before (the tags
/// stay as they are); `muster=…` sets the pattern (`{blatt}`, `{bk}`, `{pfad}`; empty = default).
/// Switching on or a new pattern renames at once, one undo step.
pub(super) fn tag_rule(w: &mut Workspace, arg: &str) -> CommandOut {
    if let Some(p) = arg.trim().strip_prefix("muster=") {
        return tag_pattern(w, p.trim());
    }
    if let Some((k, v)) = arg.trim().split_once('=') {
        return tag_option(w, k.trim(), v.trim());
    }
    let want = match arg.trim().to_lowercase().as_str() {
        "pfad" | "nach pfad" | "path" => "pfad",
        "nummer" | "fortlaufend" | "" => "",
        other => return failed(w, format!("Regel „{other}“ unbekannt: pfad oder nummer.")),
    };
    if w.doc.session.is_none() {
        return kloxy_rule(
            w,
            |k| k.set_path_rule_on(want == "pfad"),
            |n| {
                if want.is_empty() {
                    "Kennzeichnung fortlaufend: die Kennzeichen bleiben, wie sie sind.".into()
                } else {
                    format!("Kennzeichnung nach Blatt und Pfad: {n} Kennzeichen umbenannt.")
                }
            },
        );
    }
    if w.doc.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if w.doc.ensure_kp().is_none() {
        return failed(w, "Kein Schema geöffnet.");
    }
    if w.doc.tag_rule_on() == (want == "pfad") {
        return done(w, if want.is_empty() { "Kennzeichnung ist schon fortlaufend." } else { "Kennzeichnung ist schon nach Pfad." }, vec![]);
    }
    w.doc.checkpoint();
    w.doc.mark_side();
    if let Some(k) = w.doc.kp.as_mut() {
        k.tag_rule = want.to_string();
    }
    // in the header as EWF has it: bks (page first, 101M2) or kbs (M1012); off = consecutive
    let mode = if want.is_empty() {
        "knn"
    } else if w.doc.kp.as_ref().is_some_and(|k| k.tag_pattern.trim().starts_with("{bk}")) {
        "kbs"
    } else {
        "bks"
    };
    set_tag_mode_header(w, mode);
    let mut msg = if want.is_empty() { "Kennzeichnung fortlaufend: die Kennzeichen bleiben, wie sie sind.".to_string() } else { "Kennzeichnung nach Blatt und Pfad eingeschaltet.".to_string() };
    if want == "pfad" {
        if w.doc.tags_frozen() {
            msg.push_str(" Ein Stand ist schon freigegeben: bestehende Kennzeichen bleiben, bis die Regel nach einer neuen Revision gilt.");
        } else if let Some(rep) = w.doc.apply_tag_rule() {
            let shown: Vec<String> = rep.renamed.iter().take(3).map(|(a, b)| format!("{a} → {b}")).collect();
            msg = format!(
                "Kennzeichnung nach Blatt und Pfad: {} Kennzeichen umbenannt ({}{}), {} Klemmen neu nummeriert. Rückgängig mit Strg+Z.",
                rep.renamed.len(),
                shown.join(", "),
                if rep.renamed.len() > 3 { " …" } else { "" },
                rep.terminals
            );
        }
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.doc.touch_all();
    let pages = w.doc.loaded_pages();
    done(w, msg, pages)
}

/// `proj.tagrule muster=…`: sets the pattern of the path rule; while the rule runs it applies at once.
fn tag_pattern(w: &mut Workspace, pattern: &str) -> CommandOut {
    let std = kxmodel::pathtags::DEFAULT_PATTERN;
    let value = if pattern == std { "" } else { pattern };
    if !value.is_empty() {
        if let Err(e) = kxmodel::pathtags::check_pattern(value) {
            return failed(w, e);
        }
    }
    if w.doc.session.is_none() {
        let example = kxmodel::pathtags::path_base(if value.is_empty() { std } else { value }, "M", 101, 2);
        let on = w.doc.tag_rule_on();
        return kloxy_rule(
            w,
            |k| k.set_path_settings(kxkxp::file::PathTags { pattern: value.to_string(), ..settings_of(k) }),
            |n| {
                let applied = if on { format!("{n} Kennzeichen umbenannt.") } else { "Es gilt, sobald die Regel eingeschaltet ist.".to_string() };
                format!("Muster der Kennzeichnung nach Pfad: -{example} für einen Motor auf Blatt 101, Pfad 2; {applied}")
            },
        );
    }
    if w.doc.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if w.doc.ensure_kp().is_none() {
        return failed(w, "Kein Schema geöffnet.");
    }
    if w.doc.kp.as_ref().is_some_and(|k| k.tag_pattern == value) {
        return done(w, format!("Muster ist schon {}.", w.doc.tag_pattern()), vec![]);
    }
    w.doc.checkpoint();
    w.doc.mark_side();
    if let Some(k) = w.doc.kp.as_mut() {
        k.tag_pattern = value.to_string();
    }
    if w.doc.tag_rule_on() {
        set_tag_mode_header(w, if value.starts_with("{bk}") { "kbs" } else { "bks" });
    }
    let example = kxmodel::pathtags::path_base(&w.doc.tag_pattern(), "M", 101, 2);
    let mut msg = format!("Muster der Kennzeichnung nach Pfad: {} (Motor auf Blatt 101, Pfad 2: -{example}).", w.doc.tag_pattern());
    if let Some(rep) = w.doc.apply_tag_rule() {
        msg.push_str(&format!(" {} Kennzeichen umbenannt. Rückgängig mit Strg+Z.", rep.renamed.len()));
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.doc.touch_all();
    let pages = w.doc.loaded_pages();
    done(w, msg, pages)
}

/// What the project keeps of the path rule, or the settings of a rule never set up (off).
fn settings_of(k: &kxkxp::store::Project) -> kxkxp::file::PathTags {
    k.path_settings().cloned().unwrap_or(kxkxp::file::PathTags { off: true, ..Default::default() })
}

/// Changes the path rule of a kloxy schematic with `change` (true when it changed anything) as one undo step; the tags
/// follow it in the same step while the rule is on. `say` makes the message from the number of renamed devices.
fn kloxy_rule(w: &mut Workspace, change: impl FnOnce(&mut kxkxp::store::Project) -> bool, say: impl FnOnce(usize) -> String) -> CommandOut {
    let tags = |w: &Workspace| -> std::collections::HashMap<kxmodel::TagId, String> { w.doc.devices().tagged().map(|d| (d.id(), d.tag().to_string())).collect() };
    let before = tags(w);
    let page = w.doc.page_nums().first().copied().unwrap_or(0);
    match w.doc.edit_kloxy(page, false, |k| Ok(change(k))) {
        Ok(done) if !done.value => self::done(w, "Kennzeichnung: schon so eingestellt.", vec![]),
        Ok(_) => {
            let after = tags(w);
            let renamed = after.iter().filter(|(id, tag)| before.get(id).is_some_and(|b| b != *tag)).count();
            let pages = w.doc.loaded_pages();
            self::done(w, say(renamed), pages)
        }
        Err(e) => failed(w, e.to_string()),
    }
}

/// Sets the numbering kind in the header `bmk` (first part; additions like `_pre_upr` stay). `false`: nothing changed.
pub(crate) fn set_tag_mode_header(w: &mut Workspace, mode: &str) -> bool {
    let Some(p) = w.doc.session.as_mut().and_then(|s| s.project_mut()) else { return false };
    let cur = p.header("bmk").unwrap_or_else(|| "knn_pre_upr".into());
    let mut parts: Vec<&str> = cur.trim().split('_').collect();
    if parts.first() == Some(&mode) {
        return false;
    }
    if parts.is_empty() || parts[0].is_empty() {
        parts = vec!["knn", "pre", "upr"];
    }
    parts[0] = mode;
    let v = parts.join("_");
    if let Some(h) = p.main_mut().section_mut("HEADER") {
        h.set("bmk", &v);
    }
    p.mark_modified();
    true
}

/// `proj.tagrule index=stabil|neu`, `leisten=ganz|aufteilen`, `kabel=pfad|fortlaufend`: how the path rule works
/// (project settings). While the rule runs it applies at once, one undo step.
fn tag_option(w: &mut Workspace, key: &str, val: &str) -> CommandOut {
    let v = val.to_lowercase();
    let (field, on): (u8, bool) = match (key.to_lowercase().as_str(), v.as_str()) {
        ("index", "stabil" | "bleibt") => (0, false),
        ("index", "neu" | "lesereihenfolge" | "ordnen") => (0, true),
        ("leisten", "ganz" | "eine") => (1, false),
        ("leisten", "aufteilen" | "pfad") => (1, true),
        ("kabel", "pfad" | "nach pfad") => (2, false),
        ("kabel", "fortlaufend" | "nummer") => (2, true),
        _ => return failed(w, format!("„{key}={val}“ unbekannt: index=stabil|neu, leisten=ganz|aufteilen, kabel=pfad|fortlaufend.")),
    };
    if w.doc.session.is_none() {
        let change = |k: &mut kxkxp::store::Project| {
            let rule = settings_of(k);
            k.set_path_settings(match field {
                0 => kxkxp::file::PathTags { reorder: on, ..rule },
                1 => kxkxp::file::PathTags { split_strips: on, ..rule },
                _ => kxkxp::file::PathTags { running_cables: on, ..rule },
            })
        };
        return kloxy_rule(w, change, |n| format!("Kennzeichnung eingestellt, {n} Kennzeichen umbenannt."));
    }
    if w.doc.session.as_ref().and_then(|s| s.project()).is_none() {
        return failed(w, "Das braucht ein Projekt mit Blättern.");
    }
    if w.doc.ensure_kp().is_none() {
        return failed(w, "Kein Schema geöffnet.");
    }
    let cur = w.doc.kp.as_ref().map(|k| [k.tag_reorder, k.tag_split_strips, k.tag_cables_serial][field as usize]).unwrap_or(false);
    if cur == on {
        return done(w, "Kennzeichnung: schon so eingestellt.", vec![]);
    }
    w.doc.checkpoint();
    w.doc.mark_side();
    if let Some(k) = w.doc.kp.as_mut() {
        match field {
            0 => k.tag_reorder = on,
            1 => k.tag_split_strips = on,
            _ => k.tag_cables_serial = on,
        }
    }
    let what = match (field, on) {
        (0, false) => "Index stabil: passende Kennzeichen bleiben, neue bekommen den nächsten freien Index",
        (0, true) => "Index neu ordnen: je Pfad .1, .2 in Lesereihenfolge",
        (1, false) => "Klemmenleisten bleiben ganz",
        (1, true) => "abgesetzte Klemmen werden eine eigene Leiste",
        (_, false) => "Kabel nach Pfad",
        _ => "Kabel fortlaufend",
    };
    let mut msg = format!("Kennzeichnung: {what}.");
    if let Some(rep) = w.doc.apply_tag_rule() {
        if !rep.renamed.is_empty() {
            msg.push_str(&format!(" {} Kennzeichen umbenannt. Rückgängig mit Strg+Z.", rep.renamed.len()));
        }
    }
    if let Err(e) = crate::plant::io::save_kp(w) {
        msg = e;
    }
    w.doc.touch_all();
    let pages = w.doc.loaded_pages();
    done(w, msg, pages)
}

/// `dev.tag`: sets the tag of the selected device. A tag set by hand stays (fixed) against the path rule, also while the
/// rule is off, and `auto` gives it back to the rule. One undo step.
pub(super) fn set_tag(w: &mut Workspace, tag: &str) -> CommandOut {
    let tag = tag.trim().to_string();
    if tag.is_empty() {
        return failed(w, "Kennzeichen darf nicht leer sein.");
    }
    let Some((page, _, _, k, _)) = selected_device(w) else { return failed(w, "Kein Gerät gewählt.") };
    if tag.eq_ignore_ascii_case("auto") {
        let sym = w.doc.model(page).and_then(|m| m.device_of(k).and_then(|d| d.placement));
        let ken = w.doc.book().and_then(|book| sym.and_then(|s| book.devices().placement(s)?.device));
        let Some(ken) = ken else { return failed(w, "Das Gerät hat kein Kennzeichen.") };
        // the rule applies in this step on a kloxy schematic, at the next follow-up on an EWF one
        if let Err(e) = w.doc.edit_fixing(page, |_| Ok(((), vec![ken])), false) {
            return failed(w, e.to_string());
        }
        let _ = crate::plant::io::save_kp(w);
        let on = if w.doc.tag_rule_on() { "nach Pfad" } else { "nach Pfad, sobald die Regel gilt" };
        return done(w, format!("Kennzeichen wieder automatisch ({on})."), vec![page]);
    }
    let tag = if tag.starts_with(['-', '=', '+']) { tag } else { w.doc.tag_text(&tag) };
    if let Err(e) = w.set_text_by_hand(page, k, &tag) {
        return failed(w, e.to_string());
    }
    if w.doc.tag_rule_on() {
        return done(w, format!("Kennzeichen {tag} (von Hand, bleibt fest; „auto“ gibt es der Pfadregel zurück)"), vec![page]);
    }
    done(w, format!("Kennzeichen {tag}"), vec![page])
}
