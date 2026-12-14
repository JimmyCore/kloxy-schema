//! The documents of a project: the kind of each sheet (cover, contents, circuit diagram, lists), the order the kinds
//! come in, the kinds a project must have and the fields of the title block that must be filled.
//!
//! The kinds and their codes follow the document kind classification of IEC 61355-1; the order and what is required are
//! values of a profile. [`DocumentProfile::default`] asks for the order of the codes, a cover sheet and a filled title
//! and project name in the title block; a profile of a norm or a client sets more.

use crate::form::layout::Form;
use crate::form::required::{missing, TitleField};
use crate::form::{free_fields, FieldKey};
use crate::norm::{Finding, RuleId};
use crate::{ElementId, FormKind, ListOf, Sheet, SheetKind, TableKind};

/// What a sheet is as a document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DocKind {
    /// cover sheet
    Cover,
    /// table of contents
    Contents,
    /// circuit diagram
    Circuit,
    /// principle diagram of the plant
    Principle,
    /// parts list
    PartsList,
    /// terminal plan, cable list: documents of connections
    Connections,
    /// cabinet layout
    Layout,
    /// a sheet without a drawing or a list (a text page, a spare sheet)
    Blank,
}

impl DocKind {
    pub const ALL: [DocKind; 8] = [DocKind::Cover, DocKind::Contents, DocKind::Circuit, DocKind::Principle, DocKind::PartsList, DocKind::Connections, DocKind::Layout, DocKind::Blank];

    /// The id a profile stores the kind under.
    pub fn id(self) -> &'static str {
        match self {
            DocKind::Cover => "cover",
            DocKind::Contents => "contents",
            DocKind::Circuit => "circuit",
            DocKind::Principle => "principle",
            DocKind::PartsList => "parts",
            DocKind::Connections => "connections",
            DocKind::Layout => "layout",
            DocKind::Blank => "blank",
        }
    }

    /// The kind of an id.
    pub fn from_id(id: &str) -> Option<DocKind> {
        DocKind::ALL.into_iter().find(|k| k.id() == id.trim())
    }

    /// The name lists show.
    pub fn name(self) -> &'static str {
        match self {
            DocKind::Cover => "Deckblatt",
            DocKind::Contents => "Inhaltsverzeichnis",
            DocKind::Circuit => "Stromlaufplan",
            DocKind::Principle => "Prinzipschema",
            DocKind::PartsList => "Stückliste",
            DocKind::Connections => "Verbindungsdokument",
            DocKind::Layout => "Aufbauplan",
            DocKind::Blank => "Textblatt",
        }
    }

    /// The code of the kind in IEC 61355-1; empty where the classification has none for the kind.
    pub fn code(self) -> &'static str {
        match self {
            DocKind::Cover => "&BAA",
            DocKind::Contents => "&BAB",
            DocKind::Circuit => "&EFS",
            DocKind::PartsList => "&EPC",
            DocKind::Connections => "&EM..",
            DocKind::Layout => "&EL..",
            DocKind::Principle | DocKind::Blank => "",
        }
    }
}

/// What a profile asks of the documents of a project.
#[derive(Clone, Debug, PartialEq)]
pub struct DocumentProfile {
    /// the kinds in the order they come in the book: kinds of one group may follow each other in any order
    pub order: Vec<Vec<DocKind>>,
    /// kinds the book must have
    pub required: Vec<DocKind>,
    /// words that make a sheet without a drawing a cover sheet when its title has one of them (any case)
    pub cover_words: Vec<String>,
    /// data fields of the title block every sheet must show filled
    pub title_fields: Vec<FieldKey>,
    /// free fields of the title block (by the label next to them, any case) that must be filled
    pub free_fields: Vec<String>,
    /// fields the title block of every form must have, filled or not
    pub title_block: Vec<TitleField>,
}

impl Default for DocumentProfile {
    /// Cover, contents, then the diagrams, then the lists: the order of the document kind codes. A project has a cover
    /// sheet, and every sheet has a title and the name of the project.
    fn default() -> Self {
        DocumentProfile {
            order: vec![vec![DocKind::Cover], vec![DocKind::Contents], vec![DocKind::Circuit, DocKind::Principle], vec![DocKind::PartsList, DocKind::Connections, DocKind::Layout]],
            required: vec![DocKind::Cover],
            cover_words: ["deckblatt", "titelblatt", "cover"].iter().map(|w| w.to_string()).collect(),
            title_fields: vec![FieldKey::SheetTitle(0), FieldKey::Project(0)],
            free_fields: vec![],
            title_block: TitleField::ALL.to_vec(),
        }
    }
}

impl DocumentProfile {
    /// The place of a kind in the order (the group it is in); `None` for a kind the order says nothing about.
    fn rank(&self, kind: DocKind) -> Option<usize> {
        self.order.iter().position(|g| g.contains(&kind))
    }

    /// The kind of a sheet: its lists, else its drawing, else (without any) a cover when its title says so.
    pub fn kind_of(&self, sheet: &Sheet, title: &str, principle: bool) -> DocKind {
        if let Some(t) = sheet.tables.first() {
            return match t.kind {
                TableKind::List(ListOf::Pages) => DocKind::Contents,
                TableKind::List(ListOf::Parts) => DocKind::PartsList,
                TableKind::List(ListOf::Terminals) | TableKind::List(ListOf::Cables) => DocKind::Connections,
                TableKind::List(ListOf::Cabinet) | TableKind::Work => DocKind::Layout,
                TableKind::List(ListOf::Other) => DocKind::Blank,
            };
        }
        if principle || sheet.kind.value == SheetKind::Principle {
            return DocKind::Principle;
        }
        if !sheet.devices.is_empty() || !sheet.wires.is_empty() {
            return DocKind::Circuit;
        }
        let title = title.to_lowercase();
        if self.cover_words.iter().any(|w| title.contains(&w.to_lowercase())) {
            DocKind::Cover
        } else {
            DocKind::Blank
        }
    }
}

/// A sheet of the book with the kind it is as a document.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetDoc {
    pub page: i64,
    pub title: String,
    pub kind: DocKind,
    /// the field with the title of the sheet in its title block, to select
    pub title_field: Option<ElementId>,
}

/// The sheets that stand out of the order of the profile, and the kinds the profile requires that no sheet has. Of the
/// sheets, as many as possible keep their place (the longest run in order); the others are the findings, so one stray
/// sheet is one finding.
pub fn order_findings(profile: &DocumentProfile, book: &[SheetDoc]) -> Vec<Finding> {
    let ranked: Vec<(&SheetDoc, usize)> = book.iter().filter_map(|s| Some((s, profile.rank(s.kind)?))).collect();
    // longest non-decreasing run; of equal ones the one that keeps the earliest sheets
    let n = ranked.len();
    let mut best = vec![1usize; n];
    let mut prev: Vec<Option<usize>> = vec![None; n];
    for i in 0..n {
        for j in 0..i {
            if ranked[j].1 <= ranked[i].1 && best[j] + 1 > best[i] {
                best[i] = best[j] + 1;
                prev[i] = Some(j);
            }
        }
    }
    let mut keep = vec![false; n];
    let mut at = (0..n).rev().max_by_key(|i| (best[*i], std::cmp::Reverse(*i)));
    while let Some(i) = at {
        keep[i] = true;
        at = prev[i];
    }
    let mut out = Vec::new();
    for (i, (s, _)) in ranked.iter().enumerate().filter(|(i, _)| !keep[*i]) {
        let rank = ranked[i].1;
        let text = match ranked[..i].iter().rev().find(|(_, r)| *r > rank) {
            Some((b, _)) => format!("Blatt {} ({}) steht nach dem {}: {} gehört davor.", s.page, s.kind.name(), b.kind.name(), s.kind.name()),
            None => match ranked[i + 1..].iter().find(|(_, r)| *r < rank) {
                Some((a, _)) => format!("Blatt {} ({}) steht vor dem {}: {} gehört dahinter.", s.page, s.kind.name(), a.kind.name(), s.kind.name()),
                None => format!("Blatt {} ({}) steht nicht in der Blattfolge des Profils.", s.page, s.kind.name()),
            },
        };
        out.push(Finding::new(RuleId::DocOrder, s.page, s.title_field.into_iter().collect(), None, text));
    }
    for kind in &profile.required {
        if !book.iter().any(|s| s.kind == *kind) {
            let code = if kind.code().is_empty() { String::new() } else { format!(" ({})", kind.code()) };
            out.push(Finding::new(RuleId::DocKindMissing, 0, vec![], None, format!("Im Projekt fehlt ein {}{code}.", kind.name())));
        }
    }
    out
}

/// The name of a title block field in messages.
fn field_name(key: &FieldKey) -> String {
    match key {
        FieldKey::SheetTitle(0) => "Blatttitel".into(),
        FieldKey::SheetTitle(n) => format!("Blatttitel, Zeile {}", n + 1),
        FieldKey::Project(n) => format!("Projekttext {}", n + 1),
        FieldKey::Plant => "Anlage".into(),
        FieldKey::Place => "Ort".into(),
        FieldKey::RevisionIndex => "Revisionsindex".into(),
        other => other.code(),
    }
}

/// The fields of the title block of one sheet that the profile asks for and that are empty. A sheet whose form has no
/// such field has nothing to fill.
pub fn title_block_findings(profile: &DocumentProfile, page: i64, sheet: &Sheet) -> Vec<Finding> {
    let mut out = Vec::new();
    for item in &sheet.form_items {
        let FormKind::Field(code) = &item.kind else { continue };
        let key = FieldKey::parse(code);
        if profile.title_fields.contains(&key) && item.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
            out.push(Finding::new(RuleId::DocTitleField, page, vec![item.id], None, format!("Blatt {page}: Feld «{}» im Schriftfeld ist leer.", field_name(&key))));
        }
    }
    if !profile.free_fields.is_empty() {
        for field in free_fields(sheet).into_iter().filter(|f| f.text.trim().is_empty()) {
            let label = field.label.trim().to_lowercase();
            if let Some(want) = profile.free_fields.iter().find(|w| !label.is_empty() && label.contains(&w.to_lowercase())) {
                let id = sheet
                    .form_items
                    .iter()
                    .find(|f| f.kind == FormKind::Field(crate::form::FREE_FIELD.into()) && f.bbox.is_some_and(|b| crate::form::same_rect(&crate::form::xywh(b), &field.rect)))
                    .map(|f| f.id);
                out.push(Finding::new(RuleId::DocTitleField, page, id.into_iter().collect(), None, format!("Blatt {page}: Feld «{want}» im Schriftfeld ist leer.")));
            }
        }
    }
    out
}

/// The forms whose title block lacks a field the profile asks for. Sheets drawn on forms that lack the same fields make
/// one finding, on the first of them, so a form used on every sheet is one finding, not one per sheet.
pub fn form_findings(profile: &DocumentProfile, forms: &[(i64, &Form)]) -> Vec<Finding> {
    let mut groups: Vec<(Vec<TitleField>, Vec<i64>)> = Vec::new();
    for (page, form) in forms {
        let lacks: Vec<TitleField> = missing(form).into_iter().filter(|f| profile.title_block.contains(f)).collect();
        if lacks.is_empty() {
            continue;
        }
        match groups.iter_mut().find(|(l, _)| *l == lacks) {
            Some((_, pages)) => pages.push(*page),
            None => groups.push((lacks, vec![*page])),
        }
    }
    groups
        .into_iter()
        .map(|(lacks, pages)| {
            let names = lacks.iter().map(|f| f.label()).collect::<Vec<_>>().join(", ");
            let at = match pages.len() {
                1 => format!("Blatt {}", pages[0]),
                n => format!("Blatt {} und {} weitere", pages[0], n - 1),
            };
            Finding::new(RuleId::FormTitleMissing, pages[0], vec![], None, format!("{at}: dem Schriftfeld fehlt {names} (ISO 7200)."))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_document_kind_has_an_id_that_finds_it_again() {
        for k in DocKind::ALL {
            assert_eq!(DocKind::from_id(k.id()), Some(k));
        }
        assert_eq!(DocKind::from_id("nothing"), None);
        assert_eq!(DocKind::ALL.iter().map(|k| k.id()).collect::<std::collections::HashSet<_>>().len(), DocKind::ALL.len());
    }

    use super::*;
    use crate::{FormItem, Table};

    fn table(kind: TableKind) -> Table {
        Table { id: ElementId::from_u32(1), kind, first: 1, rows: 10, filled: 0, place: String::new() }
    }

    fn doc(page: i64, kind: DocKind) -> SheetDoc {
        SheetDoc { page, title: format!("Blatt {page}"), kind, title_field: Some(ElementId::from_u32(page as u32)) }
    }

    #[test]
    fn a_sheet_is_a_document_by_its_list_its_drawing_or_its_title() {
        let p = DocumentProfile::default();
        let with_table = |k| Sheet { tables: vec![table(k)], ..Sheet::default() };
        assert_eq!(p.kind_of(&with_table(TableKind::List(ListOf::Pages)), "", false), DocKind::Contents);
        assert_eq!(p.kind_of(&with_table(TableKind::List(ListOf::Terminals)), "", false), DocKind::Connections);
        assert_eq!(p.kind_of(&with_table(TableKind::Work), "", false), DocKind::Layout);
        assert_eq!(p.kind_of(&Sheet::default(), "Prinzip", true), DocKind::Principle);
        assert_eq!(p.kind_of(&Sheet { wires: vec![crate::Wire { id: ElementId::from_u32(1), a: [0.0, 0.0], b: [1.0, 0.0], width: 1.0 }], ..Sheet::default() }, "", false), DocKind::Circuit);
        assert_eq!(p.kind_of(&Sheet::default(), "Deckblatt Halle", false), DocKind::Cover);
        assert_eq!(p.kind_of(&Sheet::default(), "Hinweise", false), DocKind::Blank);
        assert_eq!((DocKind::Cover.code(), DocKind::Circuit.code(), DocKind::Blank.code()), ("&BAA", "&EFS", ""));
    }

    #[test]
    fn one_stray_sheet_is_one_finding_however_many_sheets_follow_it() {
        let p = DocumentProfile::default();
        let book = [
            doc(1, DocKind::Cover),
            doc(5, DocKind::PartsList),
            doc(10, DocKind::Circuit),
            doc(11, DocKind::Circuit),
            doc(12, DocKind::Principle),
            doc(13, DocKind::Contents),
            doc(14, DocKind::Blank),
        ];
        let found = order_findings(&p, &book);
        assert_eq!(found.iter().map(|f| (f.rule, f.page)).collect::<Vec<_>>(), vec![(RuleId::DocOrder, 5), (RuleId::DocOrder, 13)]);
        assert_eq!(found[1].objs, vec![ElementId::from_u32(13)]);
        assert_eq!(found[1].text, "Blatt 13 (Inhaltsverzeichnis) steht nach dem Prinzipschema: Inhaltsverzeichnis gehört davor.");
    }

    #[test]
    fn a_book_in_order_has_no_finding_and_kinds_of_a_group_mix() {
        let p = DocumentProfile::default();
        let book = [
            doc(1, DocKind::Cover),
            doc(2, DocKind::Contents),
            doc(3, DocKind::Principle),
            doc(4, DocKind::Circuit),
            doc(5, DocKind::Principle),
            doc(6, DocKind::Connections),
            doc(7, DocKind::PartsList),
        ];
        assert!(order_findings(&p, &book).is_empty());
    }

    #[test]
    fn a_required_kind_that_no_sheet_has_is_a_finding_of_the_project() {
        let p = DocumentProfile { required: vec![DocKind::Cover, DocKind::Contents], ..DocumentProfile::default() };
        let found = order_findings(&p, &[doc(1, DocKind::Cover), doc(2, DocKind::Circuit)]);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].rule, found[0].page, found[0].text.as_str()), (RuleId::DocKindMissing, 0, "Im Projekt fehlt ein Inhaltsverzeichnis (&BAB)."));
    }

    fn field(id: u32, key: &str, text: Option<&str>) -> FormItem {
        FormItem { id: ElementId::from_u32(id), kind: FormKind::Field(key.into()), text: text.map(String::from), bbox: None }
    }

    #[test]
    fn an_empty_field_the_profile_asks_for_is_a_finding_of_its_sheet() {
        let sheet = Sheet { form_items: vec![field(1, "Pge_tit_0", Some("  ")), field(2, "Pro_0", None), field(3, "Pge_num", Some("4"))], ..Sheet::default() };
        let p = DocumentProfile { title_fields: vec![FieldKey::SheetTitle(0), FieldKey::Project(0), FieldKey::SheetNumber], ..DocumentProfile::default() };
        let found = title_block_findings(&p, 4, &sheet);
        assert_eq!(
            found.iter().map(|f| (f.objs.clone(), f.text.as_str())).collect::<Vec<_>>(),
            vec![(vec![ElementId::from_u32(1)], "Blatt 4: Feld «Blatttitel» im Schriftfeld ist leer."), (vec![ElementId::from_u32(2)], "Blatt 4: Feld «Projekttext 1» im Schriftfeld ist leer."),]
        );
        assert!(title_block_findings(&p, 4, &Sheet::default()).is_empty(), "a form without the field has nothing to fill");
    }

    #[test]
    fn a_form_without_a_revision_is_one_finding_however_many_sheets_use_it() {
        use crate::form::layout::{FormField, TitleBlock};
        let field = |c: &str| FormField { key: FieldKey::parse(c), rect: [0.0; 4], text: String::new() };
        let all = ["Pro_0", "Pge_tit_0", "kx:document.dcc", "0", "Pge_cre_dd.MM.yyyy", "Pge_idx", "Pge_num"];
        let texts = ["Bearb.", "Gepr."];
        let form = |codes: &[&str]| {
            let mut f = Form::of("Test", &Sheet::default());
            f.title_block =
                TitleBlock { fields: codes.iter().map(|c| field(c)).collect(), texts: texts.iter().map(|t| ([0.0; 4], t.to_string())).collect(), logo: Some([0.0; 4]), ..TitleBlock::default() };
            f
        };
        let (full, no_rev) = (form(&all), form(&all.iter().copied().filter(|c| *c != "Pge_idx").collect::<Vec<_>>()));
        let p = DocumentProfile::default();
        assert!(form_findings(&p, &[(1, &full)]).is_empty(), "{:?}", form_findings(&p, &[(1, &full)]));
        let found = form_findings(&p, &[(1, &full), (2, &no_rev), (3, &no_rev)]);
        assert_eq!(
            found.iter().map(|f| (f.rule, f.page, f.text.as_str())).collect::<Vec<_>>(),
            vec![(RuleId::FormTitleMissing, 2, "Blatt 2 und 1 weitere: dem Schriftfeld fehlt Revisionsindex (ISO 7200).")]
        );
        let lenient = DocumentProfile { title_block: vec![], ..DocumentProfile::default() };
        assert!(form_findings(&lenient, &[(2, &no_rev)]).is_empty());
    }
}
