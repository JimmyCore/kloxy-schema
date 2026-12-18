//! The check itself: reads the I/O boxes and the devices wired to them, and builds the findings and repairs.

use super::aks::*;
use super::types::*;
use crate::connections::Severity;
use crate::symtexts::{SymText as Field, SymTexts};
use crate::{ElementId, IoClass as Channel, PlacementId, Potentials};
use std::collections::{BTreeSet, HashMap};

/// Text fields of a symbol that can hold an AKS.
const FIELDS: &[crate::Field] = &[crate::Field::Text(1), crate::Field::Text(2), crate::Field::Text(3), crate::Field::Text(4), crate::Field::Desc, crate::Field::Note];

struct ChannelInfo {
    sym: PlacementId,
    page: i64,
    symb: Option<ElementId>,
    at: Option<[f64; 2]>,
    /// channel type from the address field (`DE1.1`, `AI3`) or the kind (input/output)
    channel: Option<Channel>,
    input: Option<bool>,
    /// the data point text: (field, parsed, token)
    point: Option<(Field, Aks, String)>,
    /// field for a new text (an empty `sTx1`)
    free: Option<Field>,
    /// wired devices (main symbols)
    devices: Vec<PlacementId>,
}

/// What the check reads of a project, from either store.
pub struct ChanSources<'a> {
    pub pot: &'a Potentials,
    /// the symbols and texts of every placement
    pub syms: &'a SymTexts,
    /// the tag a placement shows on a page ("-K1")
    pub tag_of: &'a dyn Fn(PlacementId, i64) -> String,
    /// the place of a placement (sheet path), when it has one
    pub place_of: &'a dyn Fn(PlacementId) -> Option<String>,
}

/// The channel report of a project: findings, the data point text of every channel, the AKS of every device.
pub fn channel_report(src: &ChanSources, rule: &AksRule) -> ChanReport {
    let sep = rule.sep;
    let pot = src.pot;
    let symb = &src.syms.symb;
    let fields: HashMap<PlacementId, Vec<&Field>> = src
        .syms
        .texts
        .iter()
        .filter_map(|(s, v)| {
            let v: Vec<&Field> = v.iter().filter(|f| FIELDS.contains(&f.field)).collect();
            (!v.is_empty()).then_some((*s, v))
        })
        .collect();
    let unknown = crate::PlacementFacts::default();
    let fact_of = |s: PlacementId| pot.fact(s).unwrap_or(&unknown);
    // who is on which potential
    let mut by_pot: HashMap<usize, Vec<PlacementId>> = HashMap::new();
    for (sym, pins) in &pot.sym_pins {
        for (pg, net, _) in pins {
            if let Some(p) = pot.of_net.get(&(*pg, *net)) {
                by_pot.entry(*p).or_default().push(*sym);
            }
        }
    }
    // the AKS of a device: its own fields, then those of its sub-symbols
    let mut subs: HashMap<PlacementId, Vec<PlacementId>> = HashMap::new();
    for s in pot.facts.keys() {
        let r = pot.root_of(*s);
        if r != *s {
            subs.entry(r).or_default().push(*s);
        }
    }
    let device_aks = |d: PlacementId| -> Option<Aks> {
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
    let mut chans: Vec<PlacementId> = pot.facts.iter().filter(|(_, f)| f.is_channel()).map(|(s, _)| *s).collect();
    chans.sort();
    let mut infos: Vec<ChannelInfo> = Vec::new();
    for c in chans {
        let Some(&(page, obj, at)) = symb.get(&c) else { continue };
        let fs = fields.get(&c).cloned().unwrap_or_default();
        let channel = fs.iter().filter(|f| f.field == crate::Field::Desc).find_map(|f| f.text.split_whitespace().next().and_then(Channel::of_channel_name));
        let k = fact_of(c).family.letter().to_ascii_lowercase();
        let input = channel.map(|ch| matches!(ch, Channel::Di | Channel::Ai)).or(if k.contains("inp") {
            Some(true)
        } else if k.contains("out") {
            Some(false)
        } else {
            None
        });
        let point = fs.iter().find_map(|f| find_aks(&f.text, rule, true).map(|(a, t)| (*f, a, t)));
        let free = fs.iter().find(|f| f.field == crate::Field::Text(1) && f.text.trim().is_empty()).cloned();
        // wired devices
        let mut devices: Vec<PlacementId> = Vec::new();
        for (pg, net, _) in pot.sym_pins.get(&c).into_iter().flatten() {
            let Some(p) = pot.of_net.get(&(*pg, *net)) else { continue };
            for s in by_pot.get(p).into_iter().flatten() {
                let f = fact_of(*s);
                if *s == c || f.is_terminal() || f.is_core() || f.is_break() || f.is_channel() || f.class == crate::Class::PlcModule {
                    continue;
                }
                let root = pot.root_of(*s);
                if fact_of(root).is_channel() || fact_of(root).class == crate::Class::PlcModule {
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

    let tag = |s: PlacementId| (src.tag_of)(s, symb.get(&s).map(|x| x.0).unwrap_or(0));
    let chan_name = |i: &ChannelInfo| -> String {
        let addr = fields.get(&i.sym).and_then(|fs| fs.iter().find(|f| f.field == crate::Field::Desc)).map(|f| f.text.split_whitespace().next().unwrap_or("").to_string()).unwrap_or_default();
        if addr.is_empty() || addr.contains('#') {
            // no channel address: name it by its place (sheet.path)
            let lage = (src.place_of)(i.sym);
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
        let mut objs: Vec<ElementId> = i.symb.into_iter().collect();
        if let Some((f, _, _)) = &i.point {
            objs.push(f.obj);
        }
        let with_aks: Vec<(PlacementId, Aks)> = i.devices.iter().filter_map(|d| device_aks(*d).map(|a| (*d, a))).collect();
        let token = i.point.as_ref().map(|p| p.2.clone());
        let device = with_aks.first().map(|(_, a)| a.prefix(sep));
        let mk = |severity, kind, text: String, fix| ChanFinding { severity, kind, page: i.page, objs: objs.clone(), at: i.at, text, fix, sym: i.sym, token: token.clone(), device: device.clone() };
        match &i.point {
            Some((f, a, token)) => {
                let (code, num) = a.point.clone().unwrap();
                // code against channel type
                if rule.channel_of_code(&code).is_some() {
                    // A command may drive either an analog or a binary output (e.g. Bern Y).
                    let matches = rule.codes.iter().filter(|(c, _)| c.eq_ignore_ascii_case(&code)).any(|(_, want)| match (i.channel, i.input) {
                        (Some(ch), _) => ch == *want,
                        (None, Some(input)) => input == matches!(want, Channel::Di | Channel::Ai),
                        _ => true,
                    });
                    if !matches {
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
                    let target = fields.get(&d).and_then(|fs| fs.iter().find(|x| x.field == crate::Field::Text(1) && x.text.trim().is_empty()));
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
        if pot.root_of(*s) == *s && !fact_of(*s).is_channel() {
            if let Some(a) = device_aks(*s) {
                devices.insert(*s, a.prefix(sep));
            }
        }
    }
    let wired = infos.iter().filter_map(|i| Some((i.sym, *i.devices.first()?))).collect();
    ChanReport { findings: out, tokens, devices, wired }
}
