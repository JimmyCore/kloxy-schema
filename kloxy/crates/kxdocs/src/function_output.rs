//! Render the same ordered content to a printable form and an editable Word document.
use kxcatalog::zip::{write, Archive};
use kxmodel::draw::{wrap_text_set, Color, Item, Prim};
use kxprint::pdf::{to_pdf, PdfPage};
use kxproject::functions::Chapter;

pub struct Report<'a> {
    pub company: &'a str,
    pub tables: &'a [Vec<crate::lists::functions::Table>],
    pub chapters: &'a [Chapter],
    pub revision: &'a str,
    pub history: Vec<String>,
}

enum Line {
    Title(String),
    Heading(String),
    Text(String),
    Row(Vec<String>),
}

impl Line {
    fn text(&self) -> String {
        match self {
            Self::Title(t) | Self::Heading(t) | Self::Text(t) => t.clone(),
            Self::Row(c) => c.join("  |  "),
        }
    }
}

impl Report<'_> {
    fn content(&self) -> Vec<Line> {
        use Line::*;
        let mut out = vec![Title("Funktionsbeschreibung".into()), Text(self.company.into()), Text(format!("Revision {}", self.revision)), Heading("Inhalt".into())];
        for c in self.chapters {
            out.push(Text(format!("{}  {}", c.code, c.name)));
        }
        out.push(Heading("Revisionen und Versand".into()));
        out.push(Row(vec!["Revision".into(), "Ausgabe".into()]));
        for entry in &self.history {
            out.push(Row(entry.split('\t').map(String::from).collect()));
        }
        out.push(Row(vec![self.revision.into(), "Aktueller Stand".into()]));
        for (i, c) in self.chapters.iter().enumerate() {
            let tables = self.tables.get(i).map(Vec::as_slice).unwrap_or_default();
            out.push(Title(format!("{}  {}", c.code, c.name)));
            for p in &c.paragraphs {
                out.push(Heading(p.title.clone()));
                out.push(Text(p.text.clone()));
                if p.stale {
                    out.push(Text("Veraltet – Text prüfen".into()));
                }
            }
            if !c.description.functions.is_empty() {
                out.push(Heading("Funktionsliste".into()));
                for f in &c.description.functions {
                    let point = c.points.iter().find(|p| Some(p.id) == f.point).map(|p| p.key.as_str()).unwrap_or("–");
                    out.push(Row(vec![f.kind.label().into(), f.key.clone(), point.into(), f.text.clone(), f.value.clone(), f.priority.clone()]));
                }
            }
            for table in tables.iter().filter(|t| !t.rows.is_empty()) {
                out.push(Heading(table.title.clone()));
                out.push(Row(table.headers.clone()));
                out.extend(table.rows.iter().cloned().map(Row));
            }
            for msg in &c.findings {
                out.push(Text(format!("Prüfen – {msg}")));
            }
        }
        out
    }

    pub fn pdf(&self) -> Vec<u8> {
        let pages: Vec<_> = self
            .layout([40., 50., 555., 770.])
            .into_iter()
            .enumerate()
            .map(|(n, items)| {
                let mut page = paper(self.company, self.revision, n + 1);
                page.items.extend(items);
                page
            })
            .collect();
        to_pdf(&pages)
    }

    pub fn layout(&self, [left, bottom, right, top]: kxmodel::Rect) -> Vec<Vec<Item>> {
        let mut pages = Vec::new();
        let mut page = Vec::new();
        let mut y = top - 12.;
        let width = right - left - 20.;
        for line in self.content() {
            let size = match line {
                Line::Title(_) => 17.,
                Line::Heading(_) => 13.,
                _ => 10.,
            };
            let bold = size > 10.;
            if bold {
                y -= 10.;
            }
            for raw in wrap_text_set(&line.text(), size, width, bold, 0.).split('\n') {
                let mut rest = raw;
                loop {
                    if y < bottom + 10. + size * 1.5 && !page.is_empty() {
                        pages.push(std::mem::take(&mut page));
                        y = top - 12.;
                    }
                    let mut used = 0.;
                    let end = rest
                        .char_indices()
                        .find_map(|(i, ch)| {
                            let mut buf = [0; 4];
                            used += kxmodel::draw::text_width_set(ch.encode_utf8(&mut buf), size, bold, 0.);
                            (i > 0 && used > width).then_some(i)
                        })
                        .unwrap_or(rest.len());
                    y -= size * 1.5;
                    page.push(text(&rest[..end], left + 10., y, width, size, bold));
                    rest = &rest[end..];
                    if rest.is_empty() {
                        break;
                    }
                }
            }
        }
        pages.push(page);
        pages
    }

    pub fn word(&self, template: Option<&[u8]>) -> Result<Vec<u8>, String> {
        let mut body = String::new();
        for line in self.content() {
            match line {
                Line::Row(cells) => {
                    body.push_str("<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/></w:tblPr><w:tblGrid>");
                    for _ in &cells {
                        body.push_str("<w:gridCol/>");
                    }
                    body.push_str("</w:tblGrid><w:tr>");
                    for cell in cells {
                        body.push_str(&format!("<w:tc>{}</w:tc>", paragraph(&cell, 20, false)));
                    }
                    body.push_str("</w:tr></w:tbl>");
                }
                Line::Title(s) => body.push_str(&paragraph(&s, 34, true)),
                Line::Heading(s) => body.push_str(&paragraph(&s, 26, true)),
                Line::Text(s) => body.push_str(&paragraph(&s, 21, false)),
            }
        }
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let doc = if let Some(bytes) = template {
            let archive = Archive::open(bytes, "Keine Word-Vorlage.")?;
            let xml = archive.text("word/document.xml")?.ok_or("Word-Dokument fehlt.")?;
            let range = marker_paragraph(&xml)?;
            let (start, end) = (range.start, range.end);
            for name in archive.names().filter(|n| *n != "word/document.xml") {
                if let Some(data) = archive.bytes(name)? {
                    files.push((name.into(), data));
                }
            }
            format!("{}{}{}", &xml[..start], body, &xml[end..])
        } else {
            files.push(("[Content_Types].xml".into(),br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_vec()));
            files.push(("_rels/.rels".into(),br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_vec()));
            format!(r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}<w:sectPr/></w:body></w:document>"#)
        };
        files.push(("word/document.xml".into(), doc.into_bytes()));
        Ok(write(&files))
    }
}

fn paragraph(s: &str, size: u32, bold: bool) -> String {
    let text = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\n', "</w:t><w:br/><w:t xml:space=\"preserve\">");
    let weight = if bold { "<w:b/>" } else { "" };
    format!(r#"<w:p><w:r><w:rPr>{weight}<w:sz w:val="{size}"/></w:rPr><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

fn text(s: &str, x: f64, y: f64, width: f64, size: f64, bold: bool) -> Item {
    Item {
        obj: None,
        prim: Prim::Text {
            origin: [x, y],
            w: width,
            h: size,
            text: s.into(),
            size,
            just: 0,
            bold,
            italic: false,
            line: size * 1.2,
            rotate: 0.,
            color: Color::BLACK,
            font: "Helvetica".into(),
            kern: 0.,
        },
    }
}

fn paper(company: &str, revision: &str, n: usize) -> PdfPage {
    PdfPage {
        width: 595.,
        height: 842.,
        items: vec![text(company, 50., 796., 495., 11., true), text(&format!("Funktionsbeschreibung     ·     Rev. {revision}     ·     {n}"), 50., 30., 495., 9., false)],
    }
}

fn marker_paragraph(xml: &str) -> Result<std::ops::Range<usize>, String> {
    const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    const MARK: &str = "{{FUNCTIONS}}";
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("Ungültige Word-Vorlage: {e}"))?;
    let mut found = None;
    for para in doc.descendants().filter(|n| n.has_tag_name((WORD, "p"))) {
        let text: String = para.descendants().filter(|n| n.has_tag_name((WORD, "t"))).filter_map(|n| n.text()).collect();
        if !text.contains(MARK) {
            continue;
        }
        if text.trim() != MARK
            || found.is_some()
            || !para.parent().is_some_and(|n| n.has_tag_name((WORD, "body")))
            || para.parent().and_then(|n| n.lookup_namespace_uri(Some("w"))) != Some(WORD)
            || para.descendants().any(|n| n.is_element() && matches!(n.tag_name().name(), "drawing" | "object" | "pict" | "sectPr" | "fldChar" | "instrText" | "altChunk"))
        {
            return Err("{{FUNCTIONS}} muss genau einmal in einem eigenen, leeren Absatz im Haupttext stehen.".into());
        }
        found = Some(para.range());
    }
    found.ok_or_else(|| "In der Word-Vorlage fehlt ein Absatz mit {{FUNCTIONS}}.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_preserves_surroundings_and_accepts_split_runs() {
        let xml = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>A</w:t></w:r></w:p><w:p><w:r><w:t>{{FUN</w:t></w:r><w:r><w:t>CTIONS}}</w:t></w:r></w:p><w:sectPr/></w:body></w:document>"#;
        let range = marker_paragraph(xml).unwrap();
        assert!(xml[..range.start].ends_with("</w:p>") && xml[range.end..].starts_with("<w:sectPr"));
        assert!(marker_paragraph(&xml.replace("{{FUN", "X {{FUN")).is_err());
        assert!(marker_paragraph(&xml.replace(">A<", ">{{FUNCTIONS}}<")).is_err());
        assert!(marker_paragraph(&xml.replace("{{FUN", "{{FUN</w:t><w:drawing/><w:t>")).is_err());
    }
}
