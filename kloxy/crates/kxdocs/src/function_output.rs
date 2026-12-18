//! Render the same ordered content to a printable form and an editable Word document.
use kxcatalog::zip::{write, Archive};
use kxmodel::draw::{wrap_text, Color, Item, Prim};
use kxprint::pdf::{to_pdf, PdfPage};
use kxproject::functions::Chapter;

pub struct Report<'a> {
    pub company: &'a str,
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
        for c in self.chapters {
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
            for msg in &c.findings {
                out.push(Text(format!("Prüfen – {msg}")));
            }
        }
        out
    }

    pub fn pdf(&self) -> Vec<u8> {
        let mut pages = Vec::new();
        let mut page = paper(self.company, self.revision, 1);
        let mut y = 758.;
        for line in self.content() {
            let size = match &line {
                Line::Title(_) => 17.,
                Line::Heading(_) => 13.,
                _ => 10.,
            };
            if size > 10. {
                y -= 10.;
            }
            for raw in line.text().split('\n') {
                for s in wrap_text(raw, size, 480.).split('\n') {
                    if y < 60. + size {
                        pages.push(page);
                        page = paper(self.company, self.revision, pages.len() + 1);
                        y = 758.;
                    }
                    page.items.push(text(s, y, size, size > 10.));
                    y -= size * 1.5;
                }
            }
        }
        pages.push(page);
        to_pdf(&pages)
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
            let marker = xml.find("{{FUNCTIONS}}").ok_or("In der Word-Vorlage fehlt ein Absatz mit {{FUNCTIONS}}.")?;
            let start = xml[..marker].rmatch_indices("<w:p").find(|(i, _)| xml[*i + 4..].starts_with([' ', '>'])).map(|(i, _)| i).ok_or("Absatz fehlt.")?;
            let end = marker + xml[marker..].find("</w:p>").ok_or("Absatz unvollständig.")? + 6;
            let visible = xml[start..end].split('<').filter_map(|part| part.split_once('>').map(|(_, text)| text)).collect::<String>();
            if visible.trim() != "{{FUNCTIONS}}" || xml.matches("{{FUNCTIONS}}").count() != 1 {
                return Err("{{FUNCTIONS}} muss genau einmal in einem eigenen Absatz stehen.".into());
            }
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

fn text(s: &str, y: f64, size: f64, bold: bool) -> Item {
    Item {
        obj: None,
        prim: Prim::Text {
            origin: [50., y],
            w: 495.,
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
    PdfPage { width: 595., height: 842., items: vec![text(company, 796., 11., true), text(&format!("Funktionsbeschreibung     ·     Rev. {revision}     ·     {n}"), 30., 9., false)] }
}
