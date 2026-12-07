//! Eigene Listenblätter (Plan `docs/symbolbibliothek-plan.md`, B4): ein Listenobjekt (`Obj List`) wird hier selbst
//! gebaut, auf ein Blatt mit dem Formular der Firma gesetzt und füllt die Zeichenfläche über dem Schriftfeld. Keine
//! fremde Vorlage nötig. Die Spalten sind die Schlüssel, die auch EWF kennt (`crate::lists`), mit eigenen Titeln und
//! Breiten; die Zeilen setzt danach `refresh_lists`.

use super::Session;
use crate::doc::Obj;
use crate::num::fmt_nums;
use crate::raw::Line;
use crate::style::Attr;

/// Familie eines Listenobjekts (Anfang von `kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListFamily {
    /// Inhaltsverzeichnis (`Pge`): Zeilen = Blattnummern
    Pages,
    /// Stückliste (`Stk`): Zeilen = `Typ`-Einträge
    Parts,
    /// Klemmenplan (`Kle`): Zeilen = `Kle`-Einträge
    Terminals,
    /// Kabelliste (`Kab`): Zeilen = Kabel (`Sym`)
    Cables,
}

impl ListFamily {
    pub const ALL: [ListFamily; 4] = [ListFamily::Pages, ListFamily::Parts, ListFamily::Terminals, ListFamily::Cables];

    /// Kürzel im Format (`Pge`, `Stk`, `Kle`, `Kab`).
    pub fn code(self) -> &'static str {
        match self {
            ListFamily::Pages => "Pge",
            ListFamily::Parts => "Stk",
            ListFamily::Terminals => "Kle",
            ListFamily::Cables => "Kab",
        }
    }

    pub fn from_code(code: &str) -> Option<ListFamily> {
        ListFamily::ALL.into_iter().find(|f| f.code() == code)
    }

    /// Spalten: Schlüssel, relative Breite, Titel.
    pub fn columns(self) -> &'static [(&'static str, f64, &'static str)] {
        match self {
            ListFamily::Pages => &[("pge_num", 1.0, "Blatt"), ("pge_idx", 0.8, "Index"), ("pge_anl", 1.6, "Anlage"), ("pge_ort", 1.6, "Ort"), ("pge_txt", 6.0, "Titel"), ("pge_mod", 1.8, "Geändert")],
            ListFamily::Parts => {
                &[("stk_cnt", 1.0, "Menge"), ("art_typ", 3.0, "Typ"), ("art_bez", 5.5, "Bezeichnung"), ("art_num", 2.2, "Artikelnr."), ("art_her", 2.6, "Hersteller"), ("art_lie", 2.6, "Lieferant")]
            }
            ListFamily::Terminals => &[
                ("kab_ken", 2.0, "Kabel"),
                ("kab_ans", 0.8, "Ader"),
                ("ext_ken", 2.4, "Ziel aussen"),
                ("ext_ans", 1.0, "Anschluss"),
                ("kle_ken", 1.6, "Leiste"),
                ("kle_ans", 1.0, "Klemme"),
                ("kle_typ", 2.0, "Typ"),
                ("int_ken", 2.4, "Ziel innen"),
                ("int_ans", 1.0, "Anschluss"),
                ("kle_lge", 1.2, "Pfad"),
            ],
            ListFamily::Cables => &[("ger_ken", 2.6, "Kabel"), ("ger_typ", 3.0, "Typ"), ("ger_ver", 1.0, "Adern"), ("ger_lge", 1.4, "Pfad"), ("ger_ort", 2.0, "Ort"), ("ger_nam", 4.0, "Benennung")],
        }
    }
}

/// Kopfhöhe und Zeilenhöhe der eigenen Listen (Punkte).
const HEADER: f64 = 30.0;
const ROW: f64 = 18.0;

/// Ein Listenobjekt der Familie im Rechteck `rect` (x, y, Breite, Höhe; y unten). `first`: erster Eintrag, den die
/// Liste zeigt. So viele Zeilen, wie in die Höhe passen: leer (`row 0`, die setzt `refresh_lists`), beim
/// Inhaltsverzeichnis fest die Blattnummern `first, first + 1, …` wie bei EWF.
pub fn list_obj(family: ListFamily, rect: [f64; 4], first: usize, enc: crate::text::Encoding) -> Obj {
    let mut st = super::default_line_style();
    st.set(Attr::Tfont, "Helvetica");
    st.set(Attr::Tsize, "10");
    st.set(Attr::Tline, "1");
    let mut o = Obj::new("List", st);
    let cols = family.columns();
    let count = (((rect[3] - HEADER) / ROW).floor().max(1.0)) as usize;
    let total: f64 = cols.iter().map(|c| c.1).sum();
    let l = &mut o.rec.lines;
    l.push(Line::new(format!("rect {}", fmt_nums(&rect))));
    l.push(Line::new(format!("kind {}_box_col_row", family.code())));
    l.push(Line::new("lst 0"));
    l.push(Line::new(format!("header {}", crate::num::fmt_num(HEADER))));
    l.push(Line::new(format!("height {}", crate::num::fmt_num(ROW))));
    l.push(Line::new("choice all"));
    l.push(Line::new(format!("columns {}", cols.len())));
    l.push(Line::new(format!("first {}", first.max(1))));
    l.push(Line::new(format!("count {count}")));
    for k in 0..count {
        let v = if family == ListFamily::Pages { first.max(1) + k } else { 0 };
        l.push(Line::new(format!("row {v}")));
    }
    l.push(Line::new("end"));
    // Breiten ganzzahlig, die letzte Spalte nimmt den Rest (wie EWF beim Zeichnen)
    let mut used = 0.0;
    for (i, (key, w, title)) in cols.iter().enumerate() {
        let width = if i + 1 == cols.len() { (rect[2] - used).max(10.0) } else { (rect[2] * w / total).round() };
        used += width;
        l.push(Line::new(format!("column {key}")));
        l.push(Line::new(format!("width {}", crate::num::fmt_num(width))));
        l.push(Line::new("tface 0"));
        l.push(Line::new("title"));
        l.push(Line::new("tface 1"));
        l.push(Line::new("tlines 1"));
        l.push(Line::with_payload("text", enc.encode(&crate::text::display_to_payload(title))));
        l.push(Line::new("end"));
    }
    o
}

/// Rechteck für eine Liste auf einem Blatt mit diesem Kopf: die Zeichenfläche ohne Rand und ohne das Schriftfeld unten
/// (gleiche Masse wie die Tabellenblätter, `tables`).
pub fn list_area(h: &crate::doc::PageHeader) -> [f64; 4] {
    let (x0, x1) = (h.frame[0] + 30.0, h.frame[0] + h.frame[2] - 30.0);
    let top = h.frame[1] + h.frame[3] - 40.0;
    let bottom = h.frame[1] + 150.0;
    [x0, bottom, (x1 - x0).max(100.0), (top - bottom).max(HEADER + ROW)]
}

impl Session {
    /// Neues Listenblatt `num` aus dem Formular `form` mit einer eigenen Liste der Familie, die ab Eintrag `first`
    /// zeigt. Die Zeilen setzt `refresh_lists`.
    pub fn add_list_page(&mut self, num: i64, form: &std::path::Path, title: &str, family: ListFamily, first: usize) -> std::io::Result<()> {
        self.add_page(num, form, title)?;
        let doc = self.doc_mut(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let area = list_area(&doc.header());
        let o = list_obj(family, area, first, doc.enc);
        doc.objects.push(o);
        Ok(())
    }

    /// Die Listen der Familie (`Pge`, `Stk`, `Kle`, `Kab`) auf Blatt `num` zeigen ab Eintrag `first`, eine nach der
    /// anderen. Beim Inhaltsverzeichnis stehen die Blattnummern fest in den Zeilen: sie rücken mit.
    pub fn set_list_first(&mut self, num: i64, family: &str, first: usize) {
        let Some(doc) = self.doc_mut(num) else { return };
        let mut next = first.max(1);
        for o in doc.objects.iter_mut().filter(|o| o.raw_kind() == "List" && o.raw_get("kind").unwrap_or_default().trim().split('_').next() == Some(family)) {
            o.rec.set("first", &next.to_string());
            let mut k = next;
            for l in o.rec.lines.iter_mut().filter(|l| l.key() == b"row") {
                if family == "Pge" {
                    *l = Line::new(format!("row {k}"));
                }
                k += 1;
            }
            next = k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_object_has_one_column_block_per_column_and_fills_its_height() {
        let o = list_obj(ListFamily::Terminals, [0.0, 0.0, 1000.0, 30.0 + 18.0 * 10.0], 5, crate::text::Encoding::MacRoman);
        assert_eq!(o.raw_kind(), "List");
        assert_eq!(o.raw_get("kind").unwrap(), "Kle_box_col_row");
        assert_eq!(o.raw_int("first"), Some(5));
        assert_eq!(o.rec.get_all("row").count(), 10);
        assert_eq!(o.rec.get_all("column").count(), ListFamily::Terminals.columns().len());
        let widths: f64 = o.rec.get_all("width").map(|l| l.value_str().trim().parse::<f64>().unwrap()).sum();
        assert!((widths - 1000.0).abs() < 0.5, "Spalten füllen die Breite: {widths}");
    }
}
