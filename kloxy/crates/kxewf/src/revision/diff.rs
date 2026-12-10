//! Differences of one page between two states.

use super::boxes::{box_of, boxes_of, cluster, union};
use super::changes::{Change, ChangeKind};
use super::devices::*;
use crate::doc::Doc;
use crate::raw::Record;
use std::collections::HashMap;

/// Revision clouds drawn by kloxy.ai are no changes of the schema.
fn is_cloud(o: &crate::doc::Obj) -> bool {
    o.raw_kind() == "Poly" && o.style.get(crate::style::Attr::Lcolor).map(|c| c.eq_ignore_ascii_case(crate::cloud::CLOUD_COLOR)).unwrap_or(false)
}

/// Objects that change on their own (fields, lists, references) and are
/// not changes made by the user.
fn ignored(kind: &str) -> bool {
    kind.starts_with("Feld")
        || kind.starts_with("List")
        || kind.starts_with("Logo")
        || kind.starts_with("Pict") && kind.ends_with("_lck")
        || matches!(kind, "sLge" | "sQue" | "qPin" | "SBeg" | "SEnd" | "Ext")
}

/// Fingerprint of an object that ignores what EWF renumbers or
/// rewrites on saving: references to symbols/extensions/tags (`sym`, `ext`,
/// `ken`, `ref`, `que`), sticky style lines (compared by effective value,
/// only the attributes the kind uses).
fn fp(o: &crate::doc::Obj) -> String {
    let kind = o.raw_kind();
    let mut s = kind.clone();
    for l in &o.rec.lines {
        let k = l.key();
        if crate::style::Attr::from_key(k).is_some() || matches!(k, b"ext" | b"sym" | b"ken" | b"ref" | b"que" | b"lage" | b"pge" | b"unit" | b"scale") {
            continue;
        }
        s.push('|');
        s.push_str(&String::from_utf8_lossy(&l.text));
        if let Some(p) = &l.payload {
            s.push('#');
            s.push_str(&String::from_utf8_lossy(p));
        }
    }
    for a in crate::style::relevant(&kind) {
        if let Some(v) = o.style.get(*a) {
            s.push_str(&format!("|{}={}", a.key(), v));
        }
    }
    s
}

fn cluster_label(doc: &Doc, v: &[(usize, [f64; 4])], kind: ChangeKind) -> String {
    let (mut wires, mut texts, mut shapes) = (0, 0, 0);
    let mut sample = String::new();
    for (i, _) in v {
        match doc.objects[*i].raw_kind().as_str() {
            "Line" | "Point" | "Line_arr" => wires += 1,
            "Text" => {
                texts += 1;
                if sample.is_empty() {
                    sample = doc.objects[*i].text().unwrap_or_default().replace('\n', " ");
                }
            }
            _ => shapes += 1,
        }
    }
    let mut parts = Vec::new();
    if wires > 0 {
        parts.push(format!("{wires} Leitung{}", if wires == 1 { "" } else { "en" }));
    }
    if texts == 1 && wires == 0 && shapes == 0 {
        return format!("Text „{}“ {}", sample.trim(), kind.label());
    }
    if texts > 0 {
        parts.push(format!("{texts} Text{}", if texts == 1 { "" } else { "e" }));
    }
    if shapes > 0 {
        parts.push(format!("{shapes} Grafik{}", if shapes == 1 { "" } else { "en" }));
    }
    format!("{} {}", parts.join(", "), kind.label())
}

/// Differences of one page.
pub fn diff_docs(old: &Doc, old_logos: &[Record], new: &Doc, new_logos: &[Record], page: i64) -> Vec<Change> {
    // ids of the objects of a change in the new and in the old page
    let nid = |v: Vec<usize>| new.ids_at(&v);
    let oid = |v: Vec<usize>| old.ids_at(&v);
    // quick exit: same objects (by what the user sees) = no change, no drawing needed
    let all_fp = |d: &Doc| {
        let mut v: Vec<String> = d.objects.iter().filter(|o| !o.is_locked() && !ignored(&o.raw_kind()) && !is_cloud(o)).map(fp).collect();
        v.sort();
        v
    };
    let (ofp, nfp) = (all_fp(old), all_fp(new));
    if ofp == nfp {
        // devices could still have moved: compare positions
        let (od, nd) = (devices(old), devices(new));
        let same_places = od.len() == nd.len() && {
            let mut a: Vec<(String, i64, i64)> = od.iter().map(|d| (d.sig.clone(), (d.pt[0] * 10.0) as i64, (d.pt[1] * 10.0) as i64)).collect();
            let mut b: Vec<(String, i64, i64)> = nd.iter().map(|d| (d.sig.clone(), (d.pt[0] * 10.0) as i64, (d.pt[1] * 10.0) as i64)).collect();
            a.sort();
            b.sort();
            a == b
        };
        if same_places {
            return Vec::new();
        }
    }
    let (ob, nb) = (boxes_of(old, old_logos), boxes_of(new, new_logos));
    let mut out: Vec<Change> = Vec::new();
    let gbox = |boxes: &HashMap<usize, [f64; 4]>, g: (usize, usize)| -> Option<[f64; 4]> { (g.0..=g.1).filter_map(|i| boxes.get(&i).copied()).fold(None, |a, b| Some(union(a, b))) };
    let (od, nd) = (devices(old), devices(new));
    let pairs = match_devices(&od, &nd, old, new);
    let mut in_group_old: Vec<(usize, usize)> = od.iter().map(|d| d.g).collect();
    let mut in_group_new: Vec<(usize, usize)> = nd.iter().map(|d| d.g).collect();
    in_group_old.sort();
    in_group_new.sort();
    let mut seen_o = vec![false; od.len()];
    for (oi, ni) in &pairs {
        seen_o[*oi] = true;
        let (o, n) = (&od[*oi], &nd[*ni]);
        let (so, sn) = (symb(old, o.g.0, o.g.1), symb(new, n.g.0, n.g.1));
        let (to, tn) = (group_texts(old, o.g.0, o.g.1), group_texts(new, n.g.0, n.g.1));
        let (typ_o, typ_n) = (so.and_then(|x| x.raw_get("typ")).unwrap_or_default(), sn.and_then(|x| x.raw_get("typ")).unwrap_or_default());
        let mut diffs: Vec<String> = Vec::new();
        for (tk, label) in TEXT_LABELS {
            let (a, b) = (to.get(*tk).cloned().unwrap_or_default(), tn.get(*tk).cloned().unwrap_or_default());
            if a != b && !diffs.iter().any(|d| d.starts_with(label)) {
                diffs.push(format!("{label} {} → {}", if a.is_empty() { "–" } else { &a }, if b.is_empty() { "–" } else { &b }));
            }
        }
        if typ_o.trim() != typ_n.trim() && !diffs.iter().any(|d| d.starts_with("Artikeltyp")) {
            diffs.push(format!("Artikel {} → {}", if typ_o.trim().is_empty() { "–" } else { typ_o.trim() }, if typ_n.trim().is_empty() { "–" } else { typ_n.trim() }));
        }
        let moved = dist(o.pt, n.pt) > 0.05;
        let label = device_label(&n.kind, &tn, &typ_n);
        let (new_box, old_box) = (gbox(&nb, n.g), gbox(&ob, o.g));
        let (new_objs, old_objs) = (nid((n.g.0..=n.g.1).collect()), oid((o.g.0..=o.g.1).collect()));
        let key = format!("{page}|dev|{}|{}", n.sig, o.sig);
        if !diffs.is_empty() {
            let mv = if moved { ", verschoben" } else { "" };
            out.push(Change { page, kind: ChangeKind::Changed, what: format!("{label}: {}{mv}", diffs.join("; ")), key: format!("{key}|chg"), new_box, old_box, new_objs, old_objs });
        } else if moved {
            out.push(Change { page, kind: ChangeKind::Moved, what: format!("{label} verschoben"), key: format!("{key}|mov"), new_box, old_box, new_objs, old_objs });
        }
    }
    for (ni, n) in nd.iter().enumerate() {
        if pairs.iter().any(|p| p.1 == ni) {
            continue;
        }
        let sn = symb(new, n.g.0, n.g.1);
        let tn = group_texts(new, n.g.0, n.g.1);
        out.push(Change {
            page,
            kind: ChangeKind::New,
            what: format!("{} neu", device_label(&n.kind, &tn, &sn.and_then(|x| x.raw_get("typ")).unwrap_or_default())),
            key: format!("{page}|dev|{}|new", n.sig),
            new_box: gbox(&nb, n.g),
            old_box: None,
            new_objs: nid((n.g.0..=n.g.1).collect()),
            old_objs: vec![],
        });
    }
    for (oi, o) in od.iter().enumerate() {
        if seen_o[oi] {
            continue;
        }
        let so = symb(old, o.g.0, o.g.1);
        let to = group_texts(old, o.g.0, o.g.1);
        out.push(Change {
            page,
            kind: ChangeKind::Removed,
            what: format!("{} entfallen", device_label(&o.kind, &to, &so.and_then(|x| x.raw_get("typ")).unwrap_or_default())),
            key: format!("{page}|dev|{}|del", o.sig),
            new_box: None,
            old_box: gbox(&ob, o.g),
            new_objs: vec![],
            old_objs: oid((o.g.0..=o.g.1).collect()),
        });
    }

    // loose objects (and small symbols without Sym): multiset of fingerprints
    let loose = |d: &Doc, groups: &[(usize, usize)]| -> Vec<usize> {
        d.objects.iter().enumerate().filter(|(i, o)| !groups.iter().any(|(s, e)| s <= i && i <= e) && !ignored(&o.raw_kind()) && !is_cloud(o) && !o.is_locked()).map(|(i, _)| i).collect()
    };
    let (lo, ln) = (loose(old, &in_group_old), loose(new, &in_group_new));
    let mut pool: HashMap<String, Vec<usize>> = HashMap::new();
    for &i in &lo {
        pool.entry(fp(&old.objects[i])).or_default().push(i);
    }
    let mut added: Vec<usize> = Vec::new();
    for &i in &ln {
        match pool.get_mut(&fp(&new.objects[i])).and_then(|v| v.pop()) {
            Some(_) => {}
            None => added.push(i),
        }
    }
    let mut removed: Vec<usize> = pool.into_values().flatten().collect();
    removed.sort();
    // a removed and an added text at the same place = changed text
    let mut changed_text: Vec<(usize, usize)> = Vec::new();
    for &r in &removed {
        if old.objects[r].raw_kind() != "Text" {
            continue;
        }
        let rb = old.objects[r].raw_nums("rect").unwrap_or_default();
        if let Some(&a) = added.iter().find(|&&a| {
            new.objects[a].raw_kind() == "Text"
                && !changed_text.iter().any(|c| c.1 == a)
                && new.objects[a].raw_nums("rect").map(|nb| rb.len() >= 2 && nb.len() >= 2 && (nb[0] - rb[0]).abs() < 30.0 && (nb[1] - rb[1]).abs() < 12.0).unwrap_or(false)
        }) {
            changed_text.push((r, a));
        }
    }
    for (r, a) in &changed_text {
        let (t0, t1) = (old.objects[*r].text().unwrap_or_default().replace('\n', " "), new.objects[*a].text().unwrap_or_default().replace('\n', " "));
        if t0.trim() == t1.trim() {
            continue; // same words, only layout (size, alignment) – not worth an entry
        }
        out.push(Change {
            page,
            kind: ChangeKind::Changed,
            what: format!("Text „{}“ → „{}“", t0.trim(), t1.trim()),
            key: format!("{page}|txt|{}", new.objects[*a].raw_nums("rect").map(|v| format!("{:.0},{:.0}", v[0], v[1])).unwrap_or_default()),
            new_box: nb.get(a).copied(),
            old_box: ob.get(r).copied(),
            new_objs: nid(vec![*a]),
            old_objs: oid(vec![*r]),
        });
    }
    added.retain(|a| !changed_text.iter().any(|c| c.1 == *a));
    removed.retain(|r| !changed_text.iter().any(|c| c.0 == *r));
    for (idxs, doc, boxes, kind) in [(&added, new, &nb, ChangeKind::New), (&removed, old, &ob, ChangeKind::Removed)] {
        let items: Vec<(usize, [f64; 4])> = idxs.iter().filter_map(|i| boxes.get(i).map(|b| (*i, *b))).collect();
        for c in cluster(items, 14.0) {
            let b = box_of(&c);
            let objs: Vec<usize> = c.iter().map(|x| x.0).collect();
            let (new_box, old_box, new_objs, old_objs) = if kind == ChangeKind::New { (Some(b), None, nid(objs), vec![]) } else { (None, Some(b), vec![], oid(objs)) };
            out.push(Change { page, kind, what: cluster_label(doc, &c, kind), key: format!("{page}|obj|{:?}|{:.0},{:.0}", kind, b[0], b[1]), new_box, old_box, new_objs, old_objs });
        }
    }
    // wires that only follow a device (moved, changed, new, removed: joined or
    // pulled along) are part of that device's change
    type Anchor = (usize, ChangeKind, Option<[f64; 4]>, Option<[f64; 4]>);
    let anchors: Vec<Anchor> = out.iter().enumerate().filter(|(_, c)| c.key.contains("|dev|")).map(|(i, c)| (i, c.kind, c.new_box, c.old_box)).collect();
    if !anchors.is_empty() {
        let near = |b: [f64; 4], a: [f64; 4]| b[0] <= a[2] + 14.0 && b[2] >= a[0] - 14.0 && b[1] <= a[3] + 14.0 && b[3] >= a[1] - 14.0;
        let mut folded: Vec<usize> = Vec::new();
        let mut hits: Vec<(usize, usize)> = Vec::new();
        for (i, c) in out.iter().enumerate() {
            let wire_only = c.what.contains("Leitung") && !c.what.contains("Text") && !c.what.contains("Grafik");
            if !wire_only || !matches!(c.kind, ChangeKind::New | ChangeKind::Removed) {
                continue;
            }
            for (ai, ak, anb, aob) in &anchors {
                let hit = match c.kind {
                    ChangeKind::New => c.new_box.map(|b| anb.map(|a| near(b, a)).unwrap_or(false) || (*ak == ChangeKind::Removed && aob.map(|a| near(b, a)).unwrap_or(false))).unwrap_or(false),
                    _ => c.old_box.map(|b| aob.map(|a| near(b, a)).unwrap_or(false) || (*ak == ChangeKind::New && anb.map(|a| near(b, a)).unwrap_or(false))).unwrap_or(false),
                };
                if hit {
                    folded.push(i);
                    hits.push((*ai, i));
                    break;
                }
            }
        }
        for (ai, ci) in &hits {
            let (no, oo) = (out[*ci].new_objs.clone(), out[*ci].old_objs.clone());
            out[*ai].new_objs.extend(no);
            out[*ai].old_objs.extend(oo);
        }
        let mut hs: Vec<usize> = hits.iter().map(|h| h.0).collect();
        hs.sort();
        hs.dedup();
        for h in hs {
            match out[h].kind {
                ChangeKind::Moved => out[h].what.push_str(", Leitungen nachgezogen"),
                ChangeKind::Removed | ChangeKind::New => out[h].what.push_str(", Leitungen angepasst"),
                _ => {}
            }
        }
        let mut i = 0;
        out.retain(|_| {
            let keep = !folded.contains(&i);
            i += 1;
            keep
        });
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.what.cmp(&b.what)));
    out
}
