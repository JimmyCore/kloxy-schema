//! The building structure from an IFC model (STEP file, IFC2x3 or IFC4): site, buildings, storeys, spaces and zones with
//! their GlobalId, name, long name, use and address. Importing matches by GlobalId, so a second import of a changed
//! model updates what it imported before and adds what is new; what the model no longer has is reported, never
//! deleted. Rooms then become locations of the reference designation ([`locations_from`]).

use crate::edit::{Delta, Edit, EditError};
use crate::kinds::{Object, ObjectId};
use crate::{Address, Id, Location, LocationKind, LocationLevel, Project, Space, SpaceKind};
use std::collections::HashMap;

/// A parameter of a STEP entity.
#[derive(Clone, Debug, PartialEq)]
enum P {
    Str(String),
    Ref(u32),
    List(Vec<P>),
    /// `$`, `*`, enums and numbers: nothing the structure reads
    Other,
}

impl P {
    fn text(&self) -> String {
        match self {
            P::Str(s) => s.trim().to_string(),
            _ => String::new(),
        }
    }

    fn reference(&self) -> Option<u32> {
        match self {
            P::Ref(r) => Some(*r),
            _ => None,
        }
    }

    fn refs(&self) -> Vec<u32> {
        match self {
            P::List(xs) => xs.iter().filter_map(P::reference).collect(),
            P::Ref(r) => vec![*r],
            _ => Vec::new(),
        }
    }
}

/// One entity: its type in upper case and its parameters.
struct Entity {
    ty: String,
    params: Vec<P>,
}

impl Entity {
    fn at(&self, i: usize) -> &P {
        self.params.get(i).unwrap_or(&P::Other)
    }
}

/// Why a file is not an IFC model. German, for the user.
#[derive(Clone, Debug, PartialEq)]
pub struct IfcError(pub String);

impl std::fmt::Display for IfcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A part of the building structure as the model has it.
#[derive(Clone, Debug, PartialEq)]
pub struct IfcSpace {
    pub guid: String,
    pub kind: SpaceKind,
    /// `Name` of the model: the number of a room, the short name of a storey
    pub code: String,
    /// `LongName`, else `Description`
    pub name: String,
    /// `ObjectType`: the use of a room or zone
    pub usage: String,
    pub address: Address,
    /// `LandTitleNumber` of a site (the EGRID in Switzerland)
    pub register_id: String,
    /// GlobalId of the part it lies in
    pub parent: Option<String>,
}

/// The building structure of a model, parents before their children.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IfcStructure {
    pub spaces: Vec<IfcSpace>,
    /// what could not be placed as the model has it (German)
    pub notes: Vec<String>,
}

/// Reads the building structure of an IFC file.
pub fn read(text: &str) -> Result<IfcStructure, IfcError> {
    if !text.trim_start().starts_with("ISO-10303-21") {
        return Err(IfcError("Das ist keine IFC-Datei (STEP, ISO-10303-21).".into()));
    }
    let data = text.find("DATA;").map(|i| &text[i + 5..]).ok_or_else(|| IfcError("Die IFC-Datei hat keinen DATA-Abschnitt.".into()))?;
    let entities = entities(data)?;
    let kind_of = |ty: &str| match ty {
        "IFCSITE" => Some(SpaceKind::Site),
        "IFCBUILDING" => Some(SpaceKind::Building),
        "IFCBUILDINGSTOREY" => Some(SpaceKind::Floor),
        "IFCSPACE" => Some(SpaceKind::Room),
        "IFCZONE" => Some(SpaceKind::Zone),
        _ => None,
    };
    // the parts, by entity number
    let mut parts: HashMap<u32, IfcSpace> = HashMap::new();
    for (n, e) in &entities {
        let Some(kind) = kind_of(&e.ty) else { continue };
        let long = if kind == SpaceKind::Zone { e.at(5).text() } else { e.at(7).text() };
        let address = match (kind, e.at(if kind == SpaceKind::Site { 13 } else { 11 }).reference()) {
            (SpaceKind::Site | SpaceKind::Building, Some(a)) => entities.get(&a).filter(|a| a.ty == "IFCPOSTALADDRESS").map(postal).unwrap_or_default(),
            _ => Address::default(),
        };
        parts.insert(
            *n,
            IfcSpace {
                guid: e.at(0).text(),
                kind,
                code: e.at(2).text(),
                name: if long.is_empty() { e.at(3).text() } else { long },
                usage: if matches!(kind, SpaceKind::Room | SpaceKind::Zone) { e.at(4).text() } else { String::new() },
                address,
                register_id: if kind == SpaceKind::Site { e.at(12).text() } else { String::new() },
                parent: None,
            },
        );
    }
    if parts.is_empty() {
        return Err(IfcError("Das IFC-Modell hat keine Gebäudestruktur (kein Areal, Gebäude, Geschoss oder Raum).".into()));
    }
    // who lies in whom, and which rooms a zone groups
    let mut up: HashMap<u32, u32> = HashMap::new();
    let mut members: HashMap<u32, Vec<u32>> = HashMap::new();
    for e in entities.values() {
        match e.ty.as_str() {
            "IFCRELAGGREGATES" => {
                if let Some(whole) = e.at(4).reference().filter(|w| parts.contains_key(w)) {
                    for part in e.at(5).refs().into_iter().filter(|p| parts.contains_key(p)) {
                        up.insert(part, whole);
                    }
                }
            }
            "IFCRELASSIGNSTOGROUP" => {
                if let Some(zone) = e.at(6).reference().filter(|z| parts.get(z).is_some_and(|p| p.kind == SpaceKind::Zone)) {
                    members.entry(zone).or_default().extend(e.at(4).refs().into_iter().filter(|r| parts.contains_key(r)));
                }
            }
            _ => {}
        }
    }
    let chain = |mut n: u32| {
        let mut out = Vec::new();
        while let Some(p) = up.get(&n) {
            if out.contains(p) {
                break;
            }
            out.push(*p);
            n = *p;
        }
        out
    };
    let mut notes = Vec::new();
    let mut parent: HashMap<u32, Option<u32>> = HashMap::new();
    for (n, s) in &parts {
        let above = if s.kind == SpaceKind::Zone {
            // the deepest part above all its rooms that may hold a zone
            let chains: Vec<Vec<u32>> = members.get(n).map(|m| m.iter().map(|r| chain(*r)).collect()).unwrap_or_default();
            chains.first().and_then(|first| first.iter().find(|c| chains.iter().all(|ch| ch.contains(c)) && s.kind.may_lie_in(Some(parts[c].kind))).copied())
        } else {
            // the nearest part above that may hold it (a room in a room lies on the floor)
            chain(*n).into_iter().find(|c| s.kind.may_lie_in(Some(parts[c].kind)))
        };
        if above.is_none() && !s.kind.may_lie_in(None) {
            notes.push(format!("{} «{}» liegt in keinem passenden Teil und fehlt.", s.kind.label(), label(s)));
            continue;
        }
        parent.insert(*n, above);
    }
    // parents first, then in the order of the file
    let depth = |n: u32| {
        let mut d = 0;
        let mut at = n;
        while let Some(Some(p)) = parent.get(&at) {
            d += 1;
            at = *p;
            if d > 16 {
                break;
            }
        }
        d
    };
    let mut order: Vec<u32> = parent.keys().copied().collect();
    order.sort_by_key(|n| (depth(*n), *n));
    let spaces = order
        .into_iter()
        .map(|n| {
            let mut s = parts[&n].clone();
            s.parent = parent[&n].map(|p| parts[&p].guid.clone());
            s
        })
        .collect();
    Ok(IfcStructure { spaces, notes })
}

fn label(s: &IfcSpace) -> String {
    crate::structure::join(&s.code, &s.name)
}

/// An `IFCPOSTALADDRESS` as an address.
fn postal(e: &Entity) -> Address {
    let lines: Vec<String> = match e.at(4) {
        P::List(xs) => xs.iter().map(P::text).filter(|t| !t.is_empty()).collect(),
        _ => Vec::new(),
    };
    Address { street: lines.join(", "), place: e.at(6).text(), region: e.at(7).text(), postcode: e.at(8).text(), country: crate::addressbook::import::country_code(&e.at(9).text()) }
}

/// The entities of the DATA section by number.
fn entities(data: &str) -> Result<HashMap<u32, Entity>, IfcError> {
    let mut out = HashMap::new();
    let chars: Vec<char> = data.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '#' => {
                let start = i + 1;
                i = start;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                let n: u32 = chars[start..i].iter().collect::<String>().parse().map_err(|_| IfcError("Kaputte Nummer in der IFC-Datei.".into()))?;
                while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '=') {
                    i += 1;
                }
                let ty_start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let ty: String = chars[ty_start..i].iter().collect::<String>().to_ascii_uppercase();
                while i < chars.len() && chars[i].is_whitespace() {
                    i += 1;
                }
                if chars.get(i) != Some(&'(') {
                    return Err(IfcError(format!("#{n}: «(» erwartet.")));
                }
                let (params, next) = list(&chars, i + 1)?;
                i = next;
                out.insert(n, Entity { ty, params });
            }
            'E' if chars[i..].starts_with(&['E', 'N', 'D', 'S', 'E', 'C']) => break,
            '/' if chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    Ok(out)
}

/// The parameters of a list that starts after its `(`; returns them and the place after the `)`.
fn list(c: &[char], mut i: usize) -> Result<(Vec<P>, usize), IfcError> {
    let mut out = Vec::new();
    loop {
        while i < c.len() && (c[i].is_whitespace() || c[i] == ',') {
            i += 1;
        }
        match c.get(i) {
            None => return Err(IfcError("Die IFC-Datei endet mitten in einem Eintrag.".into())),
            Some(')') => return Ok((out, i + 1)),
            Some('(') => {
                let (inner, next) = list(c, i + 1)?;
                out.push(P::List(inner));
                i = next;
            }
            Some('\'') => {
                let mut s = String::new();
                i += 1;
                loop {
                    match c.get(i) {
                        None => return Err(IfcError("Ein Text in der IFC-Datei ist nicht abgeschlossen.".into())),
                        Some('\'') if c.get(i + 1) == Some(&'\'') => {
                            s.push('\'');
                            i += 2;
                        }
                        Some('\'') => {
                            i += 1;
                            break;
                        }
                        Some(ch) => {
                            s.push(*ch);
                            i += 1;
                        }
                    }
                }
                out.push(P::Str(decode(&s)));
            }
            Some('#') => {
                let start = i + 1;
                i = start;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
                out.push(c[start..i].iter().collect::<String>().parse().map(P::Ref).unwrap_or(P::Other));
            }
            Some(_) => {
                // `$`, `*`, `.ENUM.`, numbers and typed values like IFCLABEL('x'): skipped as a whole
                let mut depth = 0;
                while let Some(ch) = c.get(i) {
                    match ch {
                        '(' => depth += 1,
                        ')' if depth == 0 => break,
                        ')' => depth -= 1,
                        ',' if depth == 0 => break,
                        '\'' => {
                            i += 1;
                            while i < c.len() && !(c[i] == '\'' && c.get(i + 1) != Some(&'\'')) {
                                i += if c[i] == '\'' { 2 } else { 1 };
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                out.push(P::Other);
            }
        }
    }
}

/// The text of a STEP string: `\X2\00E4\X0\` (UTF-16), `\X\E4` (Latin-1) and `\S\d` (upper half) to characters.
fn decode(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(body) = tail.strip_prefix("\\X2\\") {
            let end = body.find("\\X0\\").unwrap_or(body.len());
            let units: Vec<u16> = body.as_bytes()[..end].chunks(4).filter_map(|h| u16::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()).collect();
            out.push_str(&String::from_utf16_lossy(&units));
            rest = body.get(end + 4..).unwrap_or("");
        } else if let Some(body) = tail.strip_prefix("\\X\\") {
            match body.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(b) => {
                    out.push(char::from(b));
                    rest = &body[2..];
                }
                None => {
                    out.push('\\');
                    rest = &tail[1..];
                }
            }
        } else if let Some(body) = tail.strip_prefix("\\S\\") {
            match body.chars().next() {
                Some(ch) => {
                    out.push(char::from_u32(ch as u32 + 128).unwrap_or(ch));
                    rest = &body[ch.len_utf8()..];
                }
                None => rest = "",
            }
        } else {
            out.push('\\');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

/// What an import did.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Imported {
    pub added: usize,
    pub updated: usize,
    /// parts imported before that the model no longer has; they stay (German labels)
    pub missing: Vec<String>,
    /// what could not be taken as the model has it (German)
    pub notes: Vec<String>,
}

impl Imported {
    /// One line for the user.
    pub fn message(&self) -> String {
        let mut out = format!("IFC: {} neu, {} nachgeführt", self.added, self.updated);
        if !self.missing.is_empty() {
            out.push_str(&format!(", {} nicht mehr im Modell (bleiben)", self.missing.len()));
        }
        if !self.notes.is_empty() {
            out.push_str(&format!(", {} Hinweise", self.notes.len()));
        }
        out.push('.');
        out
    }
}

/// Takes the structure into the project, matched by GlobalId. All or nothing: on an error the project is as before.
pub fn import(p: &mut Project, model: &IfcStructure) -> Result<(Imported, Vec<Delta>), EditError> {
    let mut deltas = Vec::new();
    match import_into(p, model, &mut deltas) {
        Ok(r) => Ok((r, deltas)),
        Err(e) => {
            undo(p, &deltas);
            Err(e)
        }
    }
}

fn import_into(p: &mut Project, model: &IfcStructure, deltas: &mut Vec<Delta>) -> Result<Imported, EditError> {
    let mut by_guid: HashMap<String, Id<Space>> = p.objects().spaces.iter().filter(|(_, s)| !s.ifc_guid.is_empty()).map(|(id, s)| (s.ifc_guid.clone(), id)).collect();
    let mut out = Imported { notes: model.notes.clone(), ..Default::default() };
    for m in &model.spaces {
        let parent = m.parent.as_ref().and_then(|g| by_guid.get(g).copied());
        let have = by_guid.get(&m.guid).copied();
        let mut s = have.and_then(|id| p.objects().spaces.get(id).cloned()).unwrap_or_default();
        let before = s.clone();
        s.kind = m.kind;
        s.parent = parent;
        s.name = m.name.clone();
        s.usage = m.usage.clone();
        s.ifc_guid = m.guid.clone();
        if m.address != Address::default() {
            s.address = m.address.clone();
        }
        if !m.register_id.is_empty() {
            s.register_id = m.register_id.clone();
        }
        // codes are unique among siblings: a second room «2.14» on the floor becomes «2.14-2»
        let siblings: Vec<String> = p.objects().spaces.iter().filter(|(id, x)| x.parent == parent && Some(*id) != have).map(|(_, x)| x.code.clone()).collect();
        let base = if m.code.is_empty() { m.name.clone() } else { m.code.clone() };
        s.code = base.clone();
        let mut n = 2;
        while !s.code.is_empty() && siblings.contains(&s.code) {
            s.code = format!("{base}-{n}");
            n += 1;
        }
        if s.code != base {
            out.notes.push(format!("{} «{base}» gibt es dort schon: als «{}» übernommen.", m.kind.label(), s.code));
        }
        match have {
            Some(id) if s != before => {
                deltas.push(p.apply(&Edit::Set(id.into(), Object::Space(s)))?.delta);
                out.updated += 1;
            }
            Some(_) => {}
            None => {
                let a = p.apply(&Edit::Add(Object::Space(s)))?;
                if let Some(ObjectId::Space(id)) = a.new {
                    by_guid.insert(m.guid.clone(), id);
                }
                deltas.push(a.delta);
                out.added += 1;
            }
        }
    }
    let now: std::collections::HashSet<&str> = model.spaces.iter().map(|s| s.guid.as_str()).collect();
    out.missing = p.objects().spaces.iter().filter(|(_, s)| !s.ifc_guid.is_empty() && !now.contains(s.ifc_guid.as_str())).map(|(id, _)| p.label(id.into())).collect();
    Ok(out)
}

/// Makes the buildings, floors and rooms of `spaces` locations of the reference designation (`++`), with the parts
/// above them. Higher locations do not nest: the code is the path of codes below the site (`B1.EG.2.14`). A part that
/// has its location already keeps it. Returns how many locations are new.
pub fn locations_from(p: &mut Project, spaces: &[Id<Space>]) -> Result<(usize, Vec<Delta>), EditError> {
    let mut deltas = Vec::new();
    match locations_into(p, spaces, &mut deltas) {
        Ok(n) => Ok((n, deltas)),
        Err(e) => {
            undo(p, &deltas);
            Err(e)
        }
    }
}

fn locations_into(p: &mut Project, spaces: &[Id<Space>], deltas: &mut Vec<Delta>) -> Result<usize, EditError> {
    let kind_of = |k: SpaceKind| match k {
        SpaceKind::Building => Some(LocationKind::Building),
        SpaceKind::Floor => Some(LocationKind::Floor),
        SpaceKind::Room => Some(LocationKind::Room),
        SpaceKind::Site | SpaceKind::Zone => None,
    };
    // each part with the parts above it, top first
    let mut todo: Vec<Id<Space>> = Vec::new();
    for s in spaces {
        let mut up = Vec::new();
        let mut at = Some(*s);
        while let Some(id) = at {
            if up.contains(&id) {
                break;
            }
            up.push(id);
            at = p.objects().spaces.get(id).and_then(|x| x.parent);
        }
        for id in up.into_iter().rev() {
            if !todo.contains(&id) {
                todo.push(id);
            }
        }
    }
    let mut made = 0;
    for id in todo {
        let Some(space) = p.objects().spaces.get(id).cloned() else { continue };
        let Some(kind) = kind_of(space.kind) else { continue };
        if p.objects().locations.iter().any(|(_, l)| l.space == Some(id)) {
            continue;
        }
        // the path of codes from the building down
        let mut codes = vec![space.code.clone()];
        let mut at = space.parent;
        while let Some(up) = at {
            let Some(x) = p.objects().spaces.get(up) else { break };
            if kind_of(x.kind).is_none() {
                break;
            }
            codes.push(x.code.clone());
            at = x.parent;
        }
        codes.reverse();
        let l = Location { level: LocationLevel::Higher, code: codes.join("."), name: space.name.clone(), kind, space: Some(id), within: None };
        deltas.push(p.apply(&Edit::Add(Object::Location(l)))?.delta);
        made += 1;
    }
    Ok(made)
}

fn undo(p: &mut Project, deltas: &[Delta]) {
    for d in deltas.iter().rev() {
        let _ = p.revert(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_strings_decode() {
        assert_eq!(decode(r"Technikr\X2\00E4\X0\ume"), "Technikräume");
        assert_eq!(decode(r"Gr\X\FCn"), "Grün");
        assert_eq!(decode("ohne"), "ohne");
    }

    #[test]
    fn parameters_skip_enums_numbers_and_typed_values() {
        let c: Vec<char> = "'a''b',#12,$,.ELEMENT.,(#1,#2),IFCLABEL('x,y'),3.5)".chars().collect();
        let (ps, _) = list(&c, 0).unwrap();
        assert_eq!(ps, vec![P::Str("a'b".into()), P::Ref(12), P::Other, P::Other, P::List(vec![P::Ref(1), P::Ref(2)]), P::Other, P::Other]);
    }
}
