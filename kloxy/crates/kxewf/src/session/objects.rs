//! Zeichenobjekte: Linien, Punkte, Texte, Formen, Verschieben, Löschen, Reihenfolge, Transformationen, Stil.

use super::*;

impl Session {
    // ------------------------------------------------------------ drawing objects

    /// Die nächste Kennung, die Blatt `num` vergibt: vor einer Reihe von Zeichenschritten merken, danach liefert
    /// [`Session::added_since`] alles, was dazukam (neue Objekte bekommen immer grössere Kennungen).
    pub fn next_id(&self, num: i64) -> kxmodel::ElementId {
        kxmodel::ElementId::from_u32(self.doc(num).map_or(1, |d| d.next_free_id()))
    }

    /// Objekte von Blatt `num`, die seit `from` (aus [`Session::next_id`]) dazukamen, in Zeichenreihenfolge.
    pub fn added_since(&self, num: i64, from: kxmodel::ElementId) -> Vec<kxmodel::ElementId> {
        self.doc(num).map(|d| d.ids().into_iter().filter(|i| *i >= from.as_u32()).map(kxmodel::ElementId::from_u32).collect()).unwrap_or_default()
    }

    /// Zeichnet eine Linie; gibt ihre Kennung zurück.
    pub fn add_line(&mut self, num: i64, a: [f64; 2], b: [f64; 2], style: &Style) -> Option<kxmodel::ElementId> {
        let doc = self.doc_mut(num)?;
        let mut o = Obj::new("Line", style.clone());
        o.rec.lines.push(Line::new(key_nums("line", &[a[0], a[1], b[0], b[1]])));
        Some(doc.push_obj(o))
    }

    /// Setzt einen Verbindungspunkt; gibt seine Kennung zurück.
    pub fn add_point(&mut self, num: i64, p: [f64; 2]) -> Option<kxmodel::ElementId> {
        let doc = self.doc_mut(num)?;
        let mut st = Style::initial();
        st.set(Attr::Lsize, "1");
        let mut o = Obj::new("Point", st);
        o.rec.lines.push(Line::new(key_nums("pt", &[p[0], p[1]])));
        Some(doc.push_obj(o))
    }

    /// Schreibt einen freien Text; gibt seine Kennung zurück.
    pub fn add_text(&mut self, num: i64, at: [f64; 2], text: &str, size: f64) -> Option<kxmodel::ElementId> {
        let doc = self.doc_mut(num)?;
        let enc = doc.enc;
        let st = default_text_style(size);
        let mut o = Obj::new("Text", st);
        let (w, h) = kxmodel::new_text_box(text, size);
        o.rec.lines.push(Line::new(key_nums("rect", &[at[0], at[1], w, h])));
        o.set_text(text, enc);
        Some(doc.push_obj(o))
    }

    /// Sets the text of an object and fits its rect width (keeping the
    /// justified edge in place).
    pub fn set_object_text(&mut self, num: i64, id: kxmodel::ElementId, text: &str) {
        if let Some(i) = self.doc(num).and_then(|d| d.slot_of(id.as_u32())) {
            self.set_object_text_slots(num, i, text);
        }
    }

    /// Sets the text of a derived text (the contact mirror) and leaves its frame as it is.
    pub fn set_derived_text(&mut self, num: i64, id: kxmodel::ElementId, text: &str) {
        let Some(k) = self.doc(num).and_then(|d| d.slot_of(id.as_u32())) else { return };
        if let Some(doc) = self.doc_mut(num) {
            let enc = doc.enc;
            doc.objects[k].set_text(text, enc);
        }
    }

    /// Widens the bounds of the groups holding `ids` to cover them (texts that grew after the group was drawn).
    pub fn widen_group_bounds(&mut self, num: i64, ids: &[kxmodel::ElementId]) {
        let Some(doc) = self.doc_mut(num) else { return };
        for i in doc.slots_of(ids) {
            doc.grow_group_bound(i);
        }
    }

    /// Sets the text of one object and fits its frame, nothing else: no tag record, article or connection name follows.
    pub fn set_text_alone(&mut self, num: i64, id: kxmodel::ElementId, text: &str) {
        let Some(i) = self.doc(num).and_then(|d| d.slot_of(id.as_u32())) else { return };
        let Some(doc) = self.doc_mut(num) else { return };
        let enc = doc.enc;
        if let Some(o) = doc.objects.get_mut(i) {
            o.set_text(text, enc);
            fit_rect(o, text);
        }
    }

    /// Wie `set_object_text`, mit dem Platz eines eben gesetzten Objekts (bis das Setzen Kennungen liefert).
    pub fn set_object_text_slots(&mut self, num: i64, idx: usize, text: &str) {
        let Some(doc) = self.doc_mut(num) else { return };
        let enc = doc.enc;
        let Some(o) = doc.objects.get_mut(idx) else { return };
        o.set_text(text, enc);
        fit_rect(o, text);
        let kind = o.raw_kind();
        let sym_ref = o.raw_int("sym").filter(|s| *s > 0);
        if kind == "sKen" {
            if let Some(sym) = sym_ref {
                let is_contact = self.project().and_then(|p| p.sym(sym)).and_then(|r| r.get_str("kind")).map(|k| k.starts_with('L') && k.contains("Kon")).unwrap_or(false);
                if is_contact {
                    self.unassign_contact(sym);
                }
                let shown = self.retag_symbol(num, sym, text);
                if is_contact {
                    self.assign_contact(sym);
                }
                if let Some(shown) = shown {
                    if shown != text {
                        let doc = self.doc_mut(num).unwrap();
                        let o = &mut doc.objects[idx];
                        o.set_text(&shown, enc);
                        fit_rect(o, &shown);
                    }
                }
            }
        }
        if kind == "sTyp" {
            self.set_device_type_slots(num, idx, text);
        }
        // connection name: main.ewm keeps it in the `ans` lines of the Sym
        // (EWF and the linking of interruption points read it there)
        if kind == "sAns" {
            if let Some(sym) = sym_ref {
                self.set_sym_ans(num, idx, sym, text);
            }
        }
        // SPS-Kanaltexte: Kanalzeile und Box zeigen dasselbe
        if let Some(sym) = sym_ref.filter(|_| super::plcnative::text_key(&kind).is_some()) {
            self.plc_text_changed(sym, &kind, text);
        }
    }

    /// Writes a connection name into the `ans` line of the Sym in main.ewm.
    /// The `kind` of the `sAns` object is the number of the line (0 = first);
    /// without it the place among the `sAns` of the same Sym counts.
    pub(super) fn set_sym_ans(&mut self, num: i64, idx: usize, sym: i64, text: &str) {
        let Some(doc) = self.doc(num) else { return };
        let k = doc.objects[idx]
            .raw_int("kind")
            .filter(|k| *k >= 0)
            .map(|k| k as usize)
            .unwrap_or_else(|| doc.objects[..idx].iter().filter(|o| o.raw_kind() == "sAns" && o.raw_int("sym") == Some(sym)).count());
        let Some(p) = self.project_mut() else { return };
        let Some(r) = p.main_mut().section_mut("SYMBOLS").and_then(|s| s.records_mut().find(|r| rec_index(r) == sym)) else { return };
        let line = crate::raw::Line::new(format!("ans {}", text.trim()));
        let at: Vec<usize> = r.lines.iter().enumerate().filter(|(_, l)| l.key() == b"ans").map(|(i, _)| i).collect();
        match at.get(k) {
            Some(i) => {
                if r.lines[*i].value_str().trim() == text.trim() {
                    return;
                }
                r.lines[*i] = line;
            }
            // a missing line: only the next one in order can be added
            None if k == at.len() => {
                let pos = at.last().map(|i| i + 1).or_else(|| r.lines.iter().position(|l| l.key() == b"abb")).unwrap_or(r.lines.len());
                r.lines.insert(pos, line);
            }
            None => return,
        }
        p.mark_modified();
    }

    /// Moves objects (whole device groups are expanded by the caller).
    pub fn move_objects(&mut self, num: i64, ids: &[kxmodel::ElementId], dx: f64, dy: f64) {
        let idx = self.doc(num).map(|d| d.slots_of(ids)).unwrap_or_default();
        self.move_objects_slots(num, &idx, dx, dy);
    }

    /// Wie `move_objects`, mit Plätzen eben gesetzter Objekte.
    pub fn move_objects_slots(&mut self, num: i64, idx: &[usize], dx: f64, dy: f64) {
        let pins_before = if self.follow_wires { self.doc(num).map(|d| wires::pins(d, idx)).unwrap_or_default() } else { vec![] };
        self.follow_wires(num, &pins_before, idx, dx, dy);
        let Some(doc) = self.doc_mut(num) else { return };
        let mut moved_syms = Vec::new();
        for &i in idx {
            if let Some(o) = doc.objects.get_mut(i) {
                o.translate(dx, dy);
                if o.raw_kind() == "Symb" {
                    if let (Some(s), Some(pt)) = (o.raw_int("sym"), o.raw_nums("pt")) {
                        if s > 0 {
                            moved_syms.push((s, pt));
                        }
                    }
                }
            }
        }
        let doc = &self.pages[&num].doc;
        let ph = Project::paper_height(doc);
        let lages: Vec<(i64, [f64; 2], String)> = moved_syms.iter().map(|(s, pt)| (*s, [pt[0], pt[1]], Project::lage(doc, num, pt[0]))).collect();
        if let Some(p) = self.project_mut() {
            for (s, pt, lage) in lages {
                if let Some(mut r) = p.sym(s).cloned() {
                    r.set("lage", &lage);
                    r.set("pt", &fmt_nums(&[pt[0], ph - pt[1]]));
                    p.put_sym(r);
                }
            }
        }
    }

    /// Die Objekte mit ganzen Gerätegruppen, in Zeichenreihenfolge.
    pub fn expand_groups(&self, num: i64, ids: &[kxmodel::ElementId]) -> Vec<kxmodel::ElementId> {
        let Some(doc) = self.doc(num) else { return vec![] };
        doc.ids_at(&self.expand_groups_slots(num, &doc.slots_of(ids)))
    }

    /// Indices including complete device groups.
    pub fn expand_groups_slots(&self, num: i64, idx: &[usize]) -> Vec<usize> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let groups = doc.groups();
        let mut set = BTreeSet::new();
        for &i in idx {
            match groups.iter().find(|(s, e)| *s <= i && i <= *e) {
                Some((s, e)) => set.extend(*s..=*e),
                None => {
                    set.insert(i);
                }
            }
        }
        set.into_iter().collect()
    }

    /// Löscht die Objekte (Gerätegruppen ganz).
    pub fn delete_objects(&mut self, num: i64, ids: &[kxmodel::ElementId]) {
        let idx = self.doc(num).map(|d| d.slots_of(ids)).unwrap_or_default();
        self.delete_objects_slots(num, &idx);
    }

    /// Wie `delete_objects`, mit Plätzen eben gesetzter Objekte.
    pub fn delete_objects_slots(&mut self, num: i64, idx: &[usize]) {
        let all = self.expand_groups_slots(num, idx);
        let removed_pins = if self.auto_break { self.doc(num).map(|d| wires::pins(d, &all)).unwrap_or_default() } else { vec![] };
        let Some(doc) = self.doc_mut(num) else { return };
        let mut syms = Vec::new();
        for &i in all.iter().rev() {
            if i < doc.objects.len() {
                let o = doc.objects.remove(i);
                if o.raw_kind() == "Symb" {
                    if let Some(s) = o.raw_int("sym").filter(|s| *s > 0) {
                        syms.push(s);
                    }
                }
            }
        }
        if !syms.is_empty() {
            self.removed_syms.extend(syms.iter().copied());
            if let Some(p) = self.project_mut() {
                // Partners lose their link right away; numbering is compacted on save.
                p.remove_syms(&syms);
            }
        }
        self.close_wires(num, &removed_pins);
    }

    // ------------------------------------------------------------ arrange

    /// Moves objects (groups complete) to the front (end of list) or back. Die Kennungen bleiben.
    pub fn reorder(&mut self, num: i64, ids: &[kxmodel::ElementId], to_front: bool) {
        let idx = self.doc(num).map(|d| d.slots_of(ids)).unwrap_or_default();
        self.reorder_slots(num, &idx, to_front);
    }

    fn reorder_slots(&mut self, num: i64, idx: &[usize], to_front: bool) -> Vec<usize> {
        let all = self.expand_groups_slots(num, idx);
        let Some(doc) = self.doc_mut(num) else { return vec![] };
        let set: BTreeSet<usize> = all.iter().copied().collect();
        let mut moved = Vec::new();
        let mut rest = Vec::new();
        for (i, o) in doc.objects.drain(..).enumerate() {
            if set.contains(&i) {
                moved.push(o)
            } else {
                rest.push(o)
            }
        }
        // locked form objects stay behind everything
        let n = moved.len();
        let first_free = if to_front { rest.len() } else { rest.iter().position(|o| !o.is_locked()).unwrap_or(rest.len()) };
        let mut out = rest;
        let tail = out.split_off(first_free);
        out.extend(moved);
        out.extend(tail);
        doc.objects = out;
        (first_free..first_free + n).collect()
    }

    /// Snaps objects to the grid (devices by their insertion point).
    pub fn align_to_grid(&mut self, num: i64, ids: &[kxmodel::ElementId], grid: f64) {
        let idx = self.doc(num).map(|d| d.slots_of(ids)).unwrap_or_default();
        let all = self.expand_groups_slots(num, &idx);
        let Some(doc) = self.doc(num) else { return };
        let mut units: Vec<(Vec<usize>, [f64; 2])> = Vec::new();
        let groups = doc.groups();
        let mut done = BTreeSet::new();
        for &i in &all {
            if done.contains(&i) {
                continue;
            }
            if let Some((s, e)) = groups.iter().find(|(s, e)| *s <= i && i <= *e) {
                let pt = doc.objects[*s..=*e].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_nums("pt")).unwrap_or_default();
                if pt.len() >= 2 {
                    units.push(((*s..=*e).collect(), [pt[0], pt[1]]));
                }
                done.extend(*s..=*e);
            } else {
                let o = &doc.objects[i];
                let p = o.raw_nums("pt").or_else(|| o.raw_nums("line")).or_else(|| o.raw_nums("rect")).unwrap_or_default();
                if p.len() >= 2 {
                    units.push((vec![i], [p[0], p[1]]));
                }
                done.insert(i);
            }
        }
        for (ids, p) in units {
            let dx = (p[0] / grid).round() * grid - p[0];
            let dy = (p[1] / grid).round() * grid - p[1];
            if dx != 0.0 || dy != 0.0 {
                self.move_objects_slots(num, &ids, dx, dy);
            }
        }
    }

    /// Locks (`on`) or unlocks objects for the user, device groups as a whole; a part of the form is locked by its
    /// nature and stays as it is, except that unlocking frees the drawing objects EWF locked itself (`_lck`). Returns
    /// how many objects changed; a sheet where none does is left untouched.
    pub fn set_user_lock(&mut self, num: i64, ids: &[kxmodel::ElementId], on: bool) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let all = self.expand_groups_slots(num, &doc.slots_of(ids));
        let todo: Vec<usize> = all.iter().copied().filter(|i| doc.objects.get(*i).is_some_and(|o| !o.is_locked() && o.user_lock != on)).collect();
        let native: Vec<kxmodel::ElementId> = if on { Vec::new() } else { doc.ids_at(&all.iter().copied().filter(|i| doc.objects.get(*i).is_some_and(|o| o.is_locked())).collect::<Vec<_>>()) };
        if !native.is_empty() {
            self.set_protected(num, &native, false);
        }
        if todo.is_empty() {
            return native.len();
        }
        if let Some(doc) = self.doc_mut(num) {
            for i in &todo {
                doc.objects[*i].user_lock = on;
            }
        }
        todo.len() + native.len()
    }

    /// The keys of the locked objects of the loaded pages, by page number (the companion file keeps them).
    pub fn lock_keys(&self) -> std::collections::BTreeMap<i64, std::collections::BTreeSet<String>> {
        self.pages.iter().map(|(n, p)| (*n, p.doc.lock_keys())).filter(|(_, k)| !k.is_empty()).collect()
    }

    /// Reads the pages with locks and locks their objects by key, as when the project opens. A change of state, not
    /// of the schematic: nothing is marked as changed.
    pub fn apply_lock_keys(&mut self, keys: &std::collections::BTreeMap<i64, std::collections::BTreeSet<String>>) {
        for (num, set) in keys.iter().filter(|(_, k)| !k.is_empty()) {
            if self.ensure_loaded(*num).is_err() {
                continue;
            }
            if let Some(st) = self.pages.get_mut(num) {
                crate::doc::edit_doc(&mut st.doc).lock_by_keys(set);
            }
        }
    }

    /// Protect (`_lck`) or unprotect drawing objects. Device parts are skipped.
    pub fn set_protected(&mut self, num: i64, ids: &[kxmodel::ElementId], protect: bool) {
        let Some(doc) = self.doc_mut(num) else { return };
        for i in doc.slots_of(ids) {
            let Some(o) = doc.objects.get_mut(i) else { continue };
            let k = o.raw_kind();
            let base = style::base_kind(&k).to_string();
            // only kinds whose `_lck` variant exists in EWF files
            if !matches!(base.as_str(), "Line" | "Text" | "Rect" | "Oval" | "Poly" | "Feld" | "Pict" | "Logo") || k.ends_with("_arr") {
                continue;
            }
            let nk = if protect { format!("{base}_lck") } else { base };
            if nk != k {
                o.rec.head = Line::new(format!("Obj {nk}"));
            }
        }
    }

    /// Adds a drawing shape. `kind`: Rect, Oval, RRect, Arc, Poly, Line_arr.
    pub fn add_shape(&mut self, num: i64, kind: &str, pts: &[[f64; 2]], style: &Style) -> Option<kxmodel::ElementId> {
        let doc = self.doc_mut(num)?;
        let mut o = Obj::new(kind, style.clone());
        let rect = |a: [f64; 2], b: [f64; 2]| [a[0].min(b[0]), a[1].min(b[1]), (a[0] - b[0]).abs(), (a[1] - b[1]).abs()];
        match kind {
            "Rect" | "Oval" if pts.len() >= 2 => o.rec.lines.push(Line::new(key_nums("rect", &rect(pts[0], pts[1])))),
            "RRect" if pts.len() >= 2 => {
                let r = rect(pts[0], pts[1]);
                o.rec.lines.push(Line::new(format!("radius {}", crate::num::fmt_num((r[2].min(r[3]) / 4.0).round()))));
                o.rec.lines.push(Line::new(key_nums("rect", &r)));
            }
            "Arc" if pts.len() >= 2 => {
                // quarter circle from a to b (center at the corner)
                let (a, b) = (pts[0], pts[1]);
                let (rx, ry) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
                let c = [a[0], b[1]];
                o.rec.lines.push(Line::new(key_nums("rect", &[c[0] - rx, c[1] - ry, 2.0 * rx, 2.0 * ry])));
                let start = if b[0] >= a[0] {
                    if b[1] <= a[1] {
                        0
                    } else {
                        90
                    }
                } else if b[1] <= a[1] {
                    270
                } else {
                    180
                };
                o.rec.lines.push(Line::new(format!("ang {start}")));
                o.rec.lines.push(Line::new("arc 90"));
            }
            "Poly" if pts.len() >= 2 => {
                o.rec.lines.push(Line::new(format!("poly {}", pts.len())));
                for p in pts {
                    o.rec.lines.push(Line::new(key_nums("pt", p)));
                }
                o.rec.lines.push(Line::new("end"));
            }
            "Line_arr" if pts.len() >= 2 => {
                o.rec.lines.push(Line::new("arrend Af_9_3"));
                o.rec.lines.push(Line::new(key_nums("line", &[pts[0][0], pts[0][1], pts[1][0], pts[1][1]])));
            }
            _ => return None,
        }
        Some(doc.push_obj(o))
    }

    /// Rotates (multiples of 90°) or mirrors free drawing objects around
    /// the centre of their bounding box. Devices are skipped (EWF's
    /// storage of rotated devices is not known yet). Returns skipped count.
    pub fn transform_graphics(&mut self, num: i64, ids: &[kxmodel::ElementId], op: Transform) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let groups = doc.groups();
        let mut free = Vec::new();
        let mut skipped = 0;
        for i in doc.slots_of(ids) {
            if groups.iter().any(|(s, e)| *s <= i && i <= *e) {
                skipped += 1;
            } else {
                free.push(i);
            }
        }
        let bb = free.iter().filter_map(|i| doc.objects[*i].bbox()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, c| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])]);
        if free.is_empty() {
            return skipped;
        }
        let c = [((bb[0] + bb[2]) / 2.0).round(), ((bb[1] + bb[3]) / 2.0).round()];
        let f = move |p: [f64; 2]| -> [f64; 2] {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            match op {
                Transform::Rot90 => [c[0] - y, c[1] + x],
                Transform::Rot180 => [c[0] - x, c[1] - y],
                Transform::Rot270 => [c[0] + y, c[1] - x],
                Transform::FlipH => [c[0] - x, c[1] + y],
                Transform::FlipV => [c[0] + x, c[1] - y],
            }
        };
        let Some(doc) = self.doc_mut(num) else { return skipped };
        for i in free {
            let o = &mut doc.objects[i];
            let k = o.raw_kind();
            let base = style::base_kind(&k).to_string();
            if base == "Arc" {
                let ang = o.raw_nums("ang").and_then(|v| v.first().copied()).unwrap_or(0.0);
                let arc = o.raw_nums("arc").and_then(|v| v.first().copied()).unwrap_or(90.0);
                // QuickDraw angles: clockwise from 12 o'clock
                let nang = match op {
                    Transform::Rot90 => ang - 90.0,
                    Transform::Rot180 => ang + 180.0,
                    Transform::Rot270 => ang + 90.0,
                    Transform::FlipH => -ang - arc,
                    Transform::FlipV => 180.0 - ang - arc,
                };
                o.rec.set("ang", &crate::num::fmt_num(nang.rem_euclid(360.0)));
            }
            let is_text = o.text().is_some() && base != "Line";
            if is_text {
                // texts keep reading direction for mirroring; rotate the box
                let r = o.raw_nums("rect").unwrap_or_default();
                if r.len() >= 4 {
                    let rot = match op {
                        Transform::Rot90 => 90.0,
                        Transform::Rot180 => 0.0,
                        Transform::Rot270 => -90.0,
                        _ => 0.0,
                    };
                    let mid = f([r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]);
                    o.raw_set_nums("rect", &[mid[0] - r[2] / 2.0, mid[1] - r[3] / 2.0, r[2], r[3]]);
                    if rot != 0.0 {
                        let cur = o.style.rotate();
                        let nr = (cur + rot).rem_euclid(360.0);
                        o.style.set(Attr::Rotate, &crate::num::fmt_num(nr));
                        if let Some(l) = o.rec.lines.iter_mut().find(|l| l.key() == b"rotate") {
                            *l = Line::new(format!("rotate {}", crate::num::fmt_num(nr)));
                        }
                    }
                }
            } else {
                o.map_points(&f);
            }
        }
        skipped
    }

    /// Changes a style attribute of an object; later objects keep their look
    /// because the writer re-inserts what they need.
    pub fn set_obj_style(&mut self, num: i64, id: kxmodel::ElementId, attr: Attr, value: &str) {
        if let Some(i) = self.doc(num).and_then(|d| d.slot_of(id.as_u32())) {
            self.set_obj_style_slots(num, i, attr, value);
        }
    }

    /// Wie `set_obj_style`, mit dem Platz eines eben gesetzten Objekts.
    pub fn set_obj_style_slots(&mut self, num: i64, idx: usize, attr: Attr, value: &str) {
        let Some(doc) = self.doc_mut(num) else { return };
        let Some(o) = doc.objects.get_mut(idx) else { return };
        o.style.set(attr, value);
        let key = attr.key();
        if let Some(l) = o.rec.lines.iter_mut().find(|l| l.key() == key.as_bytes()) {
            *l = Line::new(format!("{} {}", key, attr.format_value(value)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Neue Objekte bekommen Kennungen hinter allen alten; `added_since` findet sie auch nach Löschen davor, `objs` und
    /// `object_keys` lesen sie über die Kennung.
    #[test]
    fn new_objects_are_found_by_their_ids() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        let mut s = Session::open(&p).expect("Beispielprojekt Mehrzweckhalle Nord");
        let num = s.page_list().iter().map(|p| p.0).find(|n| *n > 1).expect("ein Blatt");
        s.ensure_loaded(num).unwrap();
        let first = s.doc(num).unwrap().ids()[0];
        let from = s.next_id(num);
        assert!(s.doc(num).unwrap().ids().iter().all(|i| *i < from.as_u32()));
        let st = super::super::default_line_style();
        let a = s.add_line(num, [5000.0, 700.0], [5100.0, 700.0], &st).unwrap();
        let t = s.add_text(num, [5000.0, 760.0], "Neu", 10.0).unwrap();
        assert_eq!((a, s.added_since(num, from)), (from, vec![a, t]));
        // davor löschen verschiebt die Plätze, nicht die Kennungen
        s.delete_objects(num, &[kxmodel::ElementId::from_u32(first)]);
        assert_eq!(s.added_since(num, from), vec![a, t]);
        let d = s.doc(num).unwrap();
        let kinds: Vec<String> = d.objs(&[t, a]).into_iter().map(|o| o.raw_kind()).collect();
        assert_eq!(kinds, ["Text", "Line"]);
        assert!(d.object_keys().iter().any(|(id, _)| *id == a));
    }
}
