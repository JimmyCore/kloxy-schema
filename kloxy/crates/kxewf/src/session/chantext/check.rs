//! The check itself: reads the I/O boxes and the devices wired to them, and builds the findings and repairs.

use super::aks::*;
use super::types::*;
use crate::session::datapoints::{channel_of, Channel};
use crate::session::nets::{Potentials, Severity};
use crate::session::Session;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Text fields of a symbol that can hold an AKS (the sheet text objects with `sym`).
const FIELDS: &[kxmodel::Field] = &[kxmodel::Field::Text(1), kxmodel::Field::Text(2), kxmodel::Field::Text(3), kxmodel::Field::Text(4), kxmodel::Field::Desc, kxmodel::Field::Note];

/// Is this symbol kind an I/O box (channel)?
pub fn is_channel_kind(kind: &str) -> bool {
    let k = kind.trim().to_ascii_lowercase();
    k.starts_with("lmod") || k.starts_with("labb_inp") || k.starts_with("labb_out")
}

/// A text field of a placed symbol (from the sheet facts).
use crate::session::facts::SymText as Field;

struct ChannelInfo {
    sym: kxmodel::PlacementId,
    page: i64,
    symb: Option<kxmodel::ElementId>,
    at: Option<[f64; 2]>,
    /// channel type from the address field (`DE1.1`, `AI3`) or the kind (input/output)
    channel: Option<Channel>,
    input: Option<bool>,
    /// the data point text: (field, parsed, token)
    point: Option<(Field, Aks, String)>,
    /// field for a new text (an empty `sTx1`)
    free: Option<Field>,
    /// wired devices (main symbols)
    devices: Vec<kxmodel::PlacementId>,
}

impl Session {
    /// Checks all channel texts. Loads all pages.
    pub fn check_channel_texts(&mut self, rule: &AksRule) -> std::io::Result<Vec<ChanFinding>> {
        let pot = self.potentials()?;
        Ok(self.channel_texts_with(&pot, rule))
    }

    pub fn channel_texts_with(&self, pot: &Potentials, rule: &AksRule) -> Vec<ChanFinding> {
        self.channel_report_with(pot, rule).findings
    }

    /// Channel report with the usual rule (`AksRule::default`), once per state like the nets (`Session::potentials`).
    /// It reads only pages and the project file, whose states the nets already compare.
    pub fn channel_report(&mut self) -> std::io::Result<Arc<ChanReport>> {
        let pot = self.potentials()?;
        if let Some((p, c)) = &self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).chan {
            if Arc::ptr_eq(p, &pot) {
                return Ok(c.clone());
            }
        }
        let chan = Arc::new(self.channel_report_with(&pot, &AksRule::default()));
        self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).chan = Some((pot, chan.clone()));
        Ok(chan)
    }

    /// Like [`Session::channel_texts_with`], plus the text of every channel.
    pub fn channel_report_with(&self, pot: &Potentials, rule: &AksRule) -> ChanReport {
        let sep = rule.sep;
        // text fields and box position of every symbol on the sheets (sheet facts, once per state)
        let st = self.sym_texts();
        let symb = &st.symb;
        let fields: HashMap<kxmodel::PlacementId, Vec<&Field>> = st
            .texts
            .iter()
            .filter_map(|(s, v)| {
                let v: Vec<&Field> = v.iter().filter(|f| FIELDS.contains(&f.field)).collect();
                (!v.is_empty()).then_some((*s, v))
            })
            .collect();
        let kind_of = |s: kxmodel::PlacementId| pot.kinds.get(&s).map(|k| k.as_str()).unwrap_or("");
        // who is on which potential
        let mut by_pot: HashMap<usize, Vec<kxmodel::PlacementId>> = HashMap::new();
        for (sym, pins) in &pot.sym_pins {
            for (pg, net, _) in pins {
                if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                    by_pot.entry(*p).or_default().push(*sym);
                }
            }
        }
        // the AKS of a device: its own fields, then those of its sub-symbols
        let mut subs: HashMap<kxmodel::PlacementId, Vec<kxmodel::PlacementId>> = HashMap::new();
        for s in pot.kinds.keys() {
            let r = crate::session::sim::root_of(pot, *s);
            if r != *s {
                subs.entry(r).or_default().push(*s);
            }
        }
        let device_aks = |d: kxmodel::PlacementId| -> Option<Aks> {
            let mut syms = vec![d];
            let mut more = subs.get(&d).cloned().unwrap_or_default();
            more.sort();
            syms.extend(more);
            syms.iter().flat_map(|s| fields.get(s).into_iter().flatten()).find_map(|f| find_aks(&f.text, rule, false)).map(|(mut a, _)| {
                a.point = None;
                a
            })
        };

        // the channels
        let mut chans: Vec<kxmodel::PlacementId> = pot.kinds.iter().filter(|(_, k)| is_channel_kind(k)).map(|(s, _)| *s).collect();
        chans.sort();
        let mut infos: Vec<ChannelInfo> = Vec::new();
        for c in chans {
            let Some(&(page, obj, at)) = symb.get(&c) else { continue };
            let fs = fields.get(&c).cloned().unwrap_or_default();
            let channel = fs.iter().filter(|f| f.field == kxmodel::Field::Desc).find_map(|f| f.text.split_whitespace().next().and_then(channel_of));
            let k = kind_of(c).to_ascii_lowercase();
            let input = channel.map(|ch| matches!(ch, Channel::Di | Channel::Ai)).or(if k.contains("inp") {
                Some(true)
            } else if k.contains("out") {
                Some(false)
            } else {
                None
            });
            let point = fs.iter().find_map(|f| find_aks(&f.text, rule, true).map(|(a, t)| (*f, a, t)));
            let free = fs.iter().find(|f| f.field == kxmodel::Field::Text(1) && f.text.trim().is_empty()).cloned();
            // wired devices
            let mut devices: Vec<kxmodel::PlacementId> = Vec::new();
            for (pg, net, _) in pot.sym_pins.get(&c).into_iter().flatten() {
                let Some(p) = pot.of_net.get(&(*pg, *net)) else { continue };
                for s in by_pot.get(p).into_iter().flatten() {
                    let ks = kind_of(*s);
                    let kl = ks.to_ascii_lowercase();
                    if *s == c || ks.contains("Kle") || ks.contains("Kab") || kl.starts_with("labb") || is_channel_kind(ks) || kl.contains("mod_") {
                        continue;
                    }
                    let root = crate::session::sim::root_of(pot, *s);
                    if is_channel_kind(kind_of(root)) || kind_of(root).to_ascii_lowercase().contains("mod_") {
                        continue;
                    }
                    if !devices.contains(&root) {
                        devices.push(root);
                    }
                }
            }
            devices.sort();
            let (point, free) = (point.map(|(f, a, t)| (f.clone(), a, t)), free.cloned());
            infos.push(ChannelInfo { sym: c, page, symb: Some(obj), at, channel, input, point, free, devices });
        }

        // numbers in use per (prefix, code), over all channel texts
        let mut used: HashMap<(String, String), BTreeSet<u32>> = HashMap::new();
        for i in &infos {
            if let Some((_, a, _)) = &i.point {
                if let Some((c, n)) = &a.point {
                    used.entry((a.prefix(sep).to_ascii_uppercase(), c.clone())).or_default().insert(*n);
                }
            }
        }
        let mut take = |prefix: &str, code: &str, want: Option<u32>| -> u32 {
            let set = used.entry((prefix.to_ascii_uppercase(), code.to_string())).or_default();
            let n = match want {
                Some(w) if !set.contains(&w) => w,
                _ => (1..).find(|n| !set.contains(n)).unwrap(),
            };
            set.insert(n);
            n
        };

        let tag = |s: kxmodel::PlacementId| self.tag_of(s, symb.get(&s).map(|x| x.0).unwrap_or(0));
        let chan_name = |i: &ChannelInfo| -> String {
            let addr = fields.get(&i.sym).and_then(|fs| fs.iter().find(|f| f.field == kxmodel::Field::Desc)).map(|f| f.text.split_whitespace().next().unwrap_or("").to_string()).unwrap_or_default();
            if addr.is_empty() || addr.contains('#') {
                // no channel address: name it by its place (sheet.path)
                let lage = self.devices().placement(i.sym).map(|p| p.location.clone()).filter(|l| !l.is_empty());
                match lage {
                    Some(l) => format!("Kanal bei {l}"),
                    None => format!("Kanal auf Blatt {}", i.page),
                }
            } else {
                format!("Kanal {addr}")
            }
        };
        let replace = |f: &Field, token: &str, new: &str| -> TextFix { TextFix { page: f.page, obj: f.obj, text: f.text.replacen(token, new, 1) } };

        let mut out: Vec<ChanFinding> = Vec::new();
        let mut correct: HashMap<String, Vec<usize>> = HashMap::new();
        for (ix, i) in infos.iter().enumerate() {
            let mut objs: Vec<kxmodel::ElementId> = i.symb.into_iter().collect();
            if let Some((f, _, _)) = &i.point {
                objs.push(f.obj);
            }
            let with_aks: Vec<(kxmodel::PlacementId, Aks)> = i.devices.iter().filter_map(|d| device_aks(*d).map(|a| (*d, a))).collect();
            let token = i.point.as_ref().map(|p| p.2.clone());
            let device = with_aks.first().map(|(_, a)| a.prefix(sep));
            let mk =
                |severity, kind, text: String, fix| ChanFinding { severity, kind, page: i.page, objs: objs.clone(), at: i.at, text, fix, sym: i.sym, token: token.clone(), device: device.clone() };
            match &i.point {
                Some((f, a, token)) => {
                    let (code, num) = a.point.clone().unwrap();
                    // code against channel type
                    if let Some(want) = rule.channel_of_code(&code) {
                        let bad = match (i.channel, i.input) {
                            (Some(ch), _) => ch != want,
                            (None, Some(inp)) => inp != matches!(want, Channel::Di | Channel::Ai),
                            _ => false,
                        };
                        if bad {
                            let ty = i.channel.map(|c| c.code().to_string()).unwrap_or_else(|| if i.input == Some(true) { "Eingang".into() } else { "Ausgang".into() });
                            out.push(mk(Severity::Warning, ChanKind::CodeMismatch, format!("{}: „{token}“ – {code} passt nicht zu {ty}", chan_name(i)), None));
                        }
                    }
                    if i.devices.is_empty() {
                        out.push(mk(Severity::Warning, ChanKind::NoDevice, format!("{}: „{token}“, aber kein Gerät angeschlossen", chan_name(i)), None));
                        continue;
                    }
                    if with_aks.is_empty() {
                        let d = i.devices[0];
                        // offer to write the channel's address onto the device
                        let target = fields.get(&d).and_then(|fs| fs.iter().find(|x| x.field == kxmodel::Field::Text(1) && x.text.trim().is_empty()));
                        let fix = target.map(|t| (format!("AKS {} an {} schreiben", a.prefix(sep), tag(d)), vec![TextFix { page: t.page, obj: t.obj, text: a.prefix(sep) }]));
                        out.push(mk(Severity::Info, ChanKind::DeviceWithoutAks, format!("{}: angeschlossen ist {}, es hat keine AKS – „{token}“ ungeprüft", chan_name(i), tag(d)), fix));
                        continue;
                    }
                    if with_aks.iter().any(|(_, da)| same_prefix(&da.levels, &a.levels)) {
                        correct.entry(a.text(sep).to_ascii_uppercase()).or_default().push(ix);
                        continue;
                    }
                    // wrong device: keep the leading levels the device's AKS does not have
                    let (d, da) = &with_aks[0];
                    let mut levels = a.levels.clone();
                    if da.levels.len() < levels.len() {
                        levels.truncate(levels.len() - da.levels.len());
                        levels.extend(da.levels.iter().cloned());
                    } else {
                        levels = da.levels.clone();
                    }
                    let prefix = levels.join(&sep.to_string());
                    let n = take(&prefix, &code, Some(num));
                    let new = Aks { levels, point: Some((code.clone(), n)) }.text(sep);
                    let more = if with_aks.len() > 1 { format!(" (und {} weitere)", with_aks.len() - 1) } else { String::new() };
                    out.push(mk(
                        Severity::Warning,
                        ChanKind::WrongDevice,
                        format!("{}: Text „{token}“, angeschlossen ist {} {}{more}", chan_name(i), da.prefix(sep), tag(*d)),
                        Some((format!("Text auf {new} setzen"), vec![replace(f, token, &new)])),
                    ));
                }
                None => {
                    let Some((d, da)) = with_aks.first() else { continue };
                    let ch = i.channel.or(match i.input {
                        Some(true) => Some(Channel::Di),
                        Some(false) => Some(Channel::Do),
                        None => None,
                    });
                    let fix = match (ch.and_then(|c| rule.code_for(c)), &i.free) {
                        (Some(code), Some(free)) => {
                            let n = take(&da.prefix(sep), code, None);
                            let new = Aks { levels: da.levels.clone(), point: Some((code.to_string(), n)) }.text(sep);
                            Some((format!("Text {new} setzen"), vec![TextFix { page: free.page, obj: free.obj, text: new }]))
                        }
                        _ => None,
                    };
                    out.push(mk(Severity::Info, ChanKind::Missing, format!("{}: kein Datenpunkt-Text, angeschlossen ist {} {}", chan_name(i), da.prefix(sep), tag(*d)), fix));
                }
            }
        }
        // the same correct text on several channels: the first one keeps it
        let mut dups: Vec<(String, Vec<usize>)> = correct.into_iter().filter(|(_, v)| v.len() > 1).collect();
        dups.sort();
        for (_, list) in dups {
            let first = &infos[list[0]];
            for ix in &list[1..] {
                let i = &infos[*ix];
                let (f, a, token) = i.point.clone().unwrap();
                let (code, _) = a.point.clone().unwrap();
                let n = take(&a.prefix(sep), &code, None);
                let new = Aks { levels: a.levels.clone(), point: Some((code, n)) }.text(sep);
                out.push(ChanFinding {
                    severity: Severity::Warning,
                    kind: ChanKind::Duplicate,
                    page: i.page,
                    objs: i.symb.into_iter().chain([f.obj]).collect(),
                    at: i.at,
                    text: format!("{}: „{token}“ steht auch bei {} (Blatt {})", chan_name(i), chan_name(first), first.page),
                    fix: Some((format!("Nächste freie Nummer: {new}"), vec![replace(&f, &token, &new)])),
                    sym: i.sym,
                    token: Some(token.clone()),
                    device: Some(a.prefix(sep)),
                });
            }
        }
        out.sort_by(|a, b| (a.page, a.at.map(|p| (p[0] as i64, -(p[1] as i64)))).cmp(&(b.page, b.at.map(|p| (p[0] as i64, -(p[1] as i64))))));
        let tokens = infos.iter().map(|i| (i.sym, i.point.as_ref().map(|p| p.2.clone()))).collect();
        let mut devices = HashMap::new();
        for s in fields.keys() {
            if crate::session::sim::root_of(pot, *s) == *s && !is_channel_kind(kind_of(*s)) {
                if let Some(a) = device_aks(*s) {
                    devices.insert(*s, a.prefix(sep));
                }
            }
        }
        let wired = infos.iter().filter_map(|i| Some((i.sym, *i.devices.first()?))).collect();
        ChanReport { findings: out, tokens, devices, wired }
    }

    /// Free texts (`Text`, not part of a symbol) that name the AKS `old`, alone or as the start of a
    /// data point (`L01.TF21`, `L01.TF21.MW01`), rewritten to `new`. Used when the AKS of a device
    /// changes: the label in the principle diagram and notes on other sheets follow.
    pub fn aks_text_fixes(&self, old: &str, new: &str, rule: &AksRule) -> Vec<TextFix> {
        let Some(o) = parse_aks(old, rule) else { return vec![] };
        let Some(n) = parse_aks(new, rule) else { return vec![] };
        let mut out = Vec::new();
        for (num, _) in self.page_list() {
            let Some(doc) = self.doc(num) else { continue };
            for (i, obj) in doc.ids().into_iter().map(kxmodel::ElementId::from_u32).zip(&doc.objects) {
                if obj.raw_kind() != "Text" || obj.raw_int("sym").is_some_and(|s| s > 0) {
                    continue;
                }
                let Some(text) = obj.text() else { continue };
                let mut changed = text.clone();
                for tok in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
                    let t = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                    let Some(a) = parse_aks(t, rule) else { continue };
                    if a.levels.len() == o.levels.len() && same_prefix(&a.levels, &o.levels) {
                        let repl = Aks { levels: n.levels.clone(), point: a.point.clone() }.text(rule.sep);
                        changed = changed.replacen(t, &repl, 1);
                    }
                }
                if changed != text {
                    out.push(TextFix { page: num, obj: i, text: changed });
                }
            }
        }
        out
    }

    /// Applies the text changes of a repair (one or several findings). Returns the number of texts set.
    pub fn apply_text_fixes(&mut self, fixes: &[TextFix]) -> usize {
        let mut n = 0;
        for f in fixes {
            if self.doc(f.page).and_then(|d| d.obj(f.obj)).is_some() {
                self.set_object_text(f.page, f.obj, &f.text);
                n += 1;
            }
        }
        n
    }
}
