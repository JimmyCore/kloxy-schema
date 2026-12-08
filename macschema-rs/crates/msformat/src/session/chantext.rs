//! Channel texts ("Kanaltexte", plan `docs/cad-kern-plan.md` 0a, stage C3a): does the data point
//! text in an SPS I/O box (`L01.TF21.MW01`) still name the device that is actually wired to it?
//!
//! Today these texts are typed by hand. Copying an I/O box four times and forgetting to adapt the
//! texts gives four channels saying `L01.TF21.MW01`, while TF21…TF24 are connected. This check
//! finds that in existing schemas, without a plant model:
//!
//! * **Channel** = an I/O box of EWF's PLC symbols: kind `lMod…` ("SPS-Input/Output mit
//!   Text") or `LAbb_inp`/`LAbb_out` ("SPS Input/Output").
//! * **Channel text** = the first token in one of its text fields that reads like an AKS address
//!   with a data point code (`L01.TF21.MW01`). Which field does not matter.
//! * **Device** = what is wired to the channel's connection (through wires, terminals and cable
//!   cores, the same potentials the data point list uses), its main symbol. Its AKS is the first
//!   AKS-like token in one of its text fields (`L01.TF21`; a full data point address counts too).
//!
//! Nothing is changed here. Every finding that can be repaired carries the new text; the caller
//! applies it. Numbers given by repairs are unique over the whole run, so "repair all" is safe.

use super::datapoints::{channel_of, Channel};
use super::nets::{Potentials, Severity};
use super::Session;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

/// Text fields of a symbol that can hold an AKS (the sheet text objects with `sym`).
const FIELDS: &[kxmodel::Field] = &[kxmodel::Field::Text(1), kxmodel::Field::Text(2), kxmodel::Field::Text(3), kxmodel::Field::Text(4), kxmodel::Field::Desc, kxmodel::Field::Note];

/// How AKS addresses look (until the AKS profile of the catalog exists, plan E1).
#[derive(Clone, Debug, PartialEq)]
pub struct AksRule {
    /// separator between the levels (`L01.TF21.MW01`)
    pub sep: char,
    /// data point codes and the channel type they belong to
    pub codes: Vec<(String, Channel)>,
}

impl Default for AksRule {
    fn default() -> Self {
        let c = |s: &str, ch| (s.to_string(), ch);
        AksRule { sep: '.', codes: vec![c("MW", Channel::Ai), c("BM", Channel::Di), c("SM", Channel::Di), c("SB", Channel::Do), c("SW", Channel::Ao)] }
    }
}

impl AksRule {
    fn channel_of_code(&self, code: &str) -> Option<Channel> {
        self.codes.iter().find(|(c, _)| c.eq_ignore_ascii_case(code)).map(|(_, ch)| *ch)
    }

    /// Code used for a new text on a channel of this type (the first one listed).
    fn code_for(&self, ch: Channel) -> Option<&str> {
        self.codes.iter().find(|(_, c)| *c == ch).map(|(s, _)| s.as_str())
    }
}

/// A parsed AKS address: levels before the data point (`["L01", "TF21"]`) and the data point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aks {
    pub levels: Vec<String>,
    /// data point code and number (`("MW", 1)`)
    pub point: Option<(String, u32)>,
}

impl Aks {
    pub fn prefix(&self, sep: char) -> String {
        self.levels.join(&sep.to_string())
    }

    pub fn text(&self, sep: char) -> String {
        match &self.point {
            Some((c, n)) => format!("{}{sep}{c}{n:02}", self.prefix(sep)),
            None => self.prefix(sep),
        }
    }
}

/// Letters followed by digits ("TF21", "MW01"): (letters, number).
fn code_num(seg: &str) -> Option<(String, u32)> {
    let letters: String = seg.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let digits = &seg[letters.len()..];
    if letters.is_empty() || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((letters, digits.parse().ok()?))
}

/// Parses one token. A data point needs a known code in the last level; without one the token is
/// an aggregate address, which needs at least one level of the form letters + digits at its end.
pub fn parse_aks(token: &str, rule: &AksRule) -> Option<Aks> {
    let t = token.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    // at least two levels: a lone "PT100" or "B1" in a field is no address
    if t.is_empty() || !t.contains(rule.sep) {
        return None;
    }
    let segs: Vec<&str> = t.split(rule.sep).collect();
    if segs.iter().any(|s| s.is_empty() || !s.chars().all(|c| c.is_ascii_alphanumeric())) {
        return None;
    }
    let mut levels: Vec<String> = segs.iter().map(|s| s.to_string()).collect();
    let mut point = None;
    if levels.len() >= 2 {
        if let Some((c, n)) = code_num(levels.last().unwrap()) {
            if rule.channel_of_code(&c).is_some() {
                point = Some((c.to_ascii_uppercase(), n));
                levels.pop();
            }
        }
    }
    // the aggregate level: letters + digits (TF21, PU001)
    code_num(levels.last()?)?;
    Some(Aks { levels, point })
}

/// First AKS-like token of a text (`want_point`: only data point addresses).
fn find_aks(text: &str, rule: &AksRule, want_point: bool) -> Option<(Aks, String)> {
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').find_map(|tok| {
        let a = parse_aks(tok, rule)?;
        (!want_point || a.point.is_some()).then(|| (a, tok.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string()))
    })
}

/// Same address when the shorter one is the end of the longer (`H.L01.TF21` = `L01.TF21`).
fn same_prefix(a: &[String], b: &[String]) -> bool {
    let n = a.len().min(b.len());
    n > 0 && a[a.len() - n..].iter().zip(&b[b.len() - n..]).all(|(x, y)| x.eq_ignore_ascii_case(y))
}

/// Is this symbol kind an I/O box (channel)?
pub fn is_channel_kind(kind: &str) -> bool {
    let k = kind.trim().to_ascii_lowercase();
    k.starts_with("lmod") || k.starts_with("labb_inp") || k.starts_with("labb_out")
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ChanKind {
    /// the text names another device than the one wired to the channel
    WrongDevice,
    /// two channels with the same text (and the same, correct device)
    Duplicate,
    /// a text, but nothing is wired to the channel
    NoDevice,
    /// the data point code does not fit the channel type (MW on a digital output …)
    CodeMismatch,
    /// the wired device has no AKS, the text cannot be checked
    DeviceWithoutAks,
    /// a wired device with AKS, but no text on the channel
    Missing,
}

/// One text change of a repair.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFix {
    pub page: i64,
    pub obj: kxmodel::ElementId,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChanFinding {
    pub severity: Severity,
    pub kind: ChanKind,
    pub page: i64,
    /// objects to select (the box and its text)
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    /// label of the repair button and the changes it makes (none: cannot be repaired here)
    pub fix: Option<(String, Vec<TextFix>)>,
    /// the channel (Sym), its data point text and the AKS of the wired device (for [`ChanBaseline`])
    pub sym: kxmodel::PlacementId,
    pub token: Option<String>,
    pub device: Option<String>,
}

/// Result of a run: the findings and the data point text of every channel (`None`: no text).
#[derive(Clone, Debug, Default)]
pub struct ChanReport {
    pub findings: Vec<ChanFinding>,
    pub tokens: HashMap<kxmodel::PlacementId, Option<String>>,
    /// AKS of every device that has one (main symbol → `L01.TF21`)
    pub devices: HashMap<kxmodel::PlacementId, String>,
    /// channel → the (first) device wired to it
    pub wired: HashMap<kxmodel::PlacementId, kxmodel::PlacementId>,
}

/// A text field of a placed symbol (from the sheet facts).
use super::facts::SymText as Field;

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

    /// Kanalbericht mit der üblichen Regel (`AksRule::default`), einmal je Stand wie die Netze (`Session::potentials`).
    /// Er liest nur Blätter und Projektdatei, deren Stände die Netze schon vergleichen.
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
            let r = super::sim::root_of(pot, *s);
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
                    let root = super::sim::root_of(pot, *s);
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
            if super::sim::root_of(pot, *s) == *s && !is_channel_kind(kind_of(*s)) {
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

/// Keeping channel texts linked (plan C3): what was already there is left alone, what an edit
/// brought is repaired at once.
///
/// Taken after loading, after every automatic repair and after undo/redo. A later run is compared
/// with it: a finding that was there before (an old copy error in a schema from EWF) stays a
/// finding for the person to decide. A finding the last edit caused is repaired automatically, unless
/// the edit was typing the channel text itself:
///
/// * a box copied and wired to another sensor (new Sym) → text follows the sensor;
/// * a box rewired, or the AKS of the sensor changed (text unchanged) → text follows;
/// * a new box wired to a sensor with AKS, no text yet → text is set;
/// * someone typed a text into the box (text differs from the baseline) → never overwritten.
#[derive(Clone, Debug, Default)]
pub struct ChanBaseline {
    seen: HashSet<(i64, ChanKind, Option<String>, Option<String>)>,
    tokens: HashMap<kxmodel::PlacementId, Option<String>>,
    devices: HashMap<kxmodel::PlacementId, String>,
}

impl ChanBaseline {
    pub fn new(r: &ChanReport) -> ChanBaseline {
        ChanBaseline { seen: r.findings.iter().map(Self::key).collect(), tokens: r.tokens.clone(), devices: r.devices.clone() }
    }

    fn key(f: &ChanFinding) -> (i64, ChanKind, Option<String>, Option<String>) {
        (f.page, f.kind.clone(), f.token.as_ref().map(|t| t.to_ascii_uppercase()), f.device.as_ref().map(|t| t.to_ascii_uppercase()))
    }

    /// AKS renamed at a device since the baseline: `(old, new)`. Left out when the old AKS still
    /// belongs to another device (then a text naming it cannot be told apart).
    pub fn renames(&self, r: &ChanReport) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for (sym, old) in &self.devices {
            let Some(new) = r.devices.get(sym) else { continue };
            if new.eq_ignore_ascii_case(old) || r.devices.values().any(|v| v.eq_ignore_ascii_case(old)) {
                continue;
            }
            if !out.iter().any(|(o, _)| o.eq_ignore_ascii_case(old)) {
                out.push((old.clone(), new.clone()));
            }
        }
        out.sort();
        out
    }

    /// Indices of the findings to repair automatically.
    pub fn auto(&self, r: &ChanReport) -> Vec<usize> {
        (0..r.findings.len())
            .filter(|i| {
                let f = &r.findings[*i];
                let followable = matches!(f.kind, ChanKind::WrongDevice | ChanKind::Duplicate | ChanKind::Missing);
                // a box of the baseline whose text changed: typed by hand
                let typed = self.tokens.get(&f.sym).is_some_and(|old| old.as_ref().map(|t| t.to_ascii_uppercase()) != f.token.as_ref().map(|t| t.to_ascii_uppercase()));
                followable && f.fix.is_some() && !typed && !self.seen.contains(&Self::key(f))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_addresses() {
        let r = AksRule::default();
        let a = parse_aks("L01.TF21.MW01", &r).unwrap();
        assert_eq!(a.levels, vec!["L01", "TF21"]);
        assert_eq!(a.point, Some(("MW".into(), 1)));
        assert_eq!(a.text('.'), "L01.TF21.MW01");
        let b = parse_aks("L01.TF21", &r).unwrap();
        assert_eq!(b.point, None);
        assert!(parse_aks("TF21", &r).is_none(), "one level is no address");
        assert!(parse_aks("PT100", &r).is_none());
        // not an AKS
        assert!(parse_aks("DE1.1", &r).is_some_and(|a| a.point.is_none()) || parse_aks("DE1.1", &r).is_none());
        assert!(parse_aks("Vorlauf", &r).is_none());
        assert!(parse_aks("24V", &r).is_none());
        assert!(parse_aks("L01..TF21", &r).is_none());
        // unknown code: an aggregate level, not a data point
        assert_eq!(parse_aks("L01.TF21.XY01", &r).unwrap().point, None);
        assert!(same_prefix(&b.levels, &["TF21".to_string()]));
        assert!(!same_prefix(&b.levels, &["TF22".to_string()]));
        assert_eq!(find_aks("Vorlauf L01.TF21.MW01", &r, true).unwrap().1, "L01.TF21.MW01");
        assert!(find_aks("L01.TF21", &r, true).is_none());
    }
}
