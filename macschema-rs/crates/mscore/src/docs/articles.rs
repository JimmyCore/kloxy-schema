//! Artikel als Kernfunktionen (Logik aus `msedit`: panels/articleui.rs, panels/evalui.rs, sheet/special.rs,
//! shell/devnavart.rs; die Fachlogik liegt in `msformat::pricelist`, `msformat::session::{tags, cabinet}` und
//! `msproject::articleconn`).
//!
//! * **Artikelliste der Firma**: `schemagpt-preise.csv` im Firmenordner (Typ, Preis, Lieferant, ETIM, Bezeichnung,
//!   Hersteller, Bemerkung). Sie ergänzt die Artikeldaten von EWF und übersteuert sie, wo eine Zelle gefüllt ist.
//!   Lesen, Prüfen, Speichern (mit Sicherung `.csv.bak`), Preislisten einlesen (CSV, neue Typen kommen dazu, gefüllte
//!   Zellen ersetzen, leere löschen nichts), Ausgeben, Typen des Projekts übernehmen. Jede Funktion nimmt den Ordner
//!   entgegen (`dir`, Vorgabe: der Firmenordner); die Tests schreiben nur in Temp-Ordner.
//! * **Gerät**: `dev.type` (Artikeltyp aus Artikeldaten, Firmenliste und Katalog wählen), `dev.article` (Produkt des
//!   Katalogs zuweisen: Typ und Anschlussbezeichnungen) und `dev.aux` (Hilfskontaktblock einem anderen Schütz zuordnen).
//!   Jeder Befehl ist ein Rückgängig-Schritt und wirkt auf das gewählte Gerät.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use mscatalog::{Catalog, Product, Status};
use msformat::library::{load_articles, symbol_article_group, Article};
use msformat::pricelist::{self, Row};
use msproject::articleconn;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// ================================================================== Artikelliste der Firma

/// Eine Zeile der Artikelliste (wie `msformat::pricelist::Row`, mit Serde für die Oberfläche).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ArtRow {
    pub typ: String,
    /// wie eingetippt (`12,50`, `1'250.50`)
    pub price: String,
    pub supplier: String,
    pub etim: String,
    pub name: String,
    pub maker: String,
    pub note: String,
}

impl From<&Row> for ArtRow {
    fn from(r: &Row) -> Self {
        ArtRow { typ: r.typ.clone(), price: r.price.clone(), supplier: r.supplier.clone(), etim: r.etim.clone(), name: r.name.clone(), maker: r.maker.clone(), note: r.note.clone() }
    }
}

impl From<&ArtRow> for Row {
    fn from(r: &ArtRow) -> Self {
        Row { typ: r.typ.clone(), price: r.price.clone(), supplier: r.supplier.clone(), etim: r.etim.clone(), name: r.name.clone(), maker: r.maker.clone(), note: r.note.clone() }
    }
}

/// Ein Befund der Prüfung.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ArtProblem {
    /// Zeile ab 0
    pub row: usize,
    pub text: String,
}

/// Die Artikelliste für das Fenster.
#[derive(Serialize, Clone, Debug)]
pub struct ArticleList {
    /// Datei (`…/schemagpt-preise.csv`)
    pub file: String,
    pub exists: bool,
    pub rows: Vec<ArtRow>,
    pub problems: Vec<ArtProblem>,
    /// die Datei gibt es, ist aber nicht lesbar: die Liste ist leer, gespeichert wird nichts, bis das behoben ist
    pub error: Option<String>,
}

/// Ergebnis des Einlesens einer Preisliste.
#[derive(Serialize, Clone, Debug)]
pub struct ArticleImport {
    pub message: String,
    pub added: usize,
    pub updated: usize,
    pub list: ArticleList,
}

/// Die Datei der Artikelliste im Ordner (`dir`, Vorgabe: Firmenordner).
pub fn price_file(dir: Option<&Path>) -> PathBuf {
    dir.filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(crate::docs::projdata::company_dir).join("schemagpt-preise.csv")
}

/// Die Zeilen der Datei; fehlt sie, ist die Liste leer. Ist sie vorhanden, aber nicht lesbar, ein Fehler: so wird eine
/// kaputte Firmenliste nie stillschweigend durch eine leere ersetzt.
fn read_rows(file: &Path) -> Result<Vec<Row>, String> {
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(format!("Artikelliste {} nicht lesbar: {e}", file.display())),
    };
    pricelist::parse(&pricelist::decode(&bytes)).map_err(|e| format!("Artikelliste {} nicht lesbar: {e}", file.display()))
}

fn rows_of(file: &Path) -> Vec<Row> {
    read_rows(file).unwrap_or_default()
}

/// Prüft eine Liste (doppelte Typen, Preise, ETIM-Klassen).
pub fn article_check(rows: &[ArtRow]) -> Vec<ArtProblem> {
    let r: Vec<Row> = rows.iter().map(Row::from).collect();
    pricelist::problems(&r).into_iter().map(|(row, text)| ArtProblem { row, text }).collect()
}

fn list_of(file: &Path, rows: Vec<ArtRow>) -> ArticleList {
    let problems = article_check(&rows);
    ArticleList { file: file.display().to_string(), exists: file.is_file(), rows, problems, error: None }
}

/// Die Artikelliste der Firma lesen (fehlt die Datei, ist sie leer).
pub fn article_list(dir: Option<&Path>) -> ArticleList {
    let file = price_file(dir);
    match read_rows(&file) {
        Ok(rows) => list_of(&file, rows.iter().map(ArtRow::from).collect()),
        Err(e) => ArticleList { error: Some(e), ..list_of(&file, vec![]) },
    }
}

fn write_rows(file: &Path, rows: &[Row]) -> Result<(), String> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", parent.display()))?;
    }
    // der Stand vor der ersten Änderung des Tages bleibt daneben liegen (mehrmaliges Speichern am Tag überschreibt ihn nicht)
    if file.is_file() {
        let bak = file.with_extension("csv.bak");
        let today = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0);
        let day_of = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() / 86400);
        if day_of(&bak) != Some(today) {
            // gelesen und neu geschrieben (nicht kopiert): die Sicherung trägt den Zeitpunkt der Sicherung
            let old = std::fs::read(file).map_err(|e| format!("Sicherung der Artikelliste nicht möglich: {e}"))?;
            std::fs::write(&bak, old).map_err(|e| format!("Sicherung der Artikelliste nicht möglich: {e}"))?;
        }
    }
    // über eine Zwischendatei: ein Absturz oder voller Datenträger lässt nie eine halbe Liste zurück
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(".tmp~");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, pricelist::to_csv(rows)).map_err(|e| format!("Artikelliste nicht gespeichert: {e}"))?;
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Artikelliste nicht gespeichert: {e}")
    })
}

/// Die Artikelliste speichern: Zeilen ohne Typ fallen weg, ETIM-Klassen werden in die übliche Form gebracht
/// (`ec42` → `EC000042`). Befunde (doppelte Typen, unlesbare Preise) verhindern das Speichern nicht, sie stehen in der Antwort.
pub fn article_save(dir: Option<&Path>, rows: &[ArtRow]) -> Result<ArticleList, String> {
    let file = price_file(dir);
    // eine vorhandene, aber nicht lesbare Liste wird nicht überschrieben
    read_rows(&file)?;
    let tidy: Vec<Row> = rows
        .iter()
        .filter(|r| !r.typ.trim().is_empty())
        .map(|r| {
            let mut x = Row::from(r);
            x.etim = pricelist::tidy_etim(&x.etim);
            x
        })
        .collect();
    write_rows(&file, &tidy)?;
    // so, wie die Datei jetzt gelesen wird (Preise mit zwei Stellen)
    Ok(list_of(&file, read_rows(&file)?.iter().map(ArtRow::from).collect()))
}

/// Eine Preisliste (CSV, Tabulator oder Komma; Spalten nach Namen) einlesen und in die Firmenliste übernehmen.
pub fn article_import(dir: Option<&Path>, csv: &Path) -> Result<ArticleImport, String> {
    let bytes = std::fs::read(csv).map_err(|e| format!("{}: {e}", csv.display()))?;
    let new = pricelist::parse(&pricelist::decode(&bytes))?;
    if new.is_empty() {
        return Err("Die Datei enthält keine Artikel (Zeilen mit einem Typ).".into());
    }
    let file = price_file(dir);
    let mut rows = read_rows(&file)?;
    let n = pricelist::merge(&mut rows, new);
    write_rows(&file, &rows)?;
    let list = list_of(&file, read_rows(&file)?.iter().map(ArtRow::from).collect());
    Ok(ArticleImport { message: format!("Preisliste übernommen: {} neu, {} geändert, {} Artikel insgesamt.", n.added, n.updated, list.rows.len()), added: n.added, updated: n.updated, list })
}

/// Die Firmenliste als CSV an einen anderen Ort schreiben. Liefert die Zahl der Artikel.
pub fn article_export(dir: Option<&Path>, to: &Path) -> Result<usize, String> {
    let rows = read_rows(&price_file(dir))?;
    std::fs::write(to, pricelist::to_csv(&rows)).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(rows.iter().filter(|r| !r.typ.trim().is_empty()).count())
}

// ================================================================== Artikeldaten (EWF) und Quellen

/// Wo die Artikel herkommen. Alles `None`: die Vorgaben (Artikeldaten neben den Bibliotheken, Firmenordner,
/// Firmenkatalog). Die Tests geben Temp-Ordner an.
#[derive(Clone, Debug, Default)]
pub struct ArtSources {
    pub articles_dir: Option<PathBuf>,
    pub company_dir: Option<PathBuf>,
    pub catalog_dir: Option<PathBuf>,
}

impl ArtSources {
    fn articles(&self) -> Option<PathBuf> {
        self.articles_dir
            .clone()
            .or_else(crate::base::settings::articles_dir)
            .or_else(|| crate::base::symbols::library_paths().first().and_then(|l| l.parent()).map(|p| p.join("Artikeldaten")))
            .filter(|p| p.is_dir())
    }

    fn catalog(&self) -> PathBuf {
        self.catalog_dir.clone().unwrap_or_else(crate::plant::principle::catalog_dir)
    }
}

type ArticleCache = Option<(PathBuf, std::time::SystemTime, Arc<Vec<Article>>)>;
static ARTICLES: Mutex<ArticleCache> = Mutex::new(None);

/// Neueste Änderungszeit der Dateien eines Ordners (Merkmal, ob die Artikeldaten neu gelesen werden müssen).
fn stamp(dir: &Path) -> std::time::SystemTime {
    std::fs::read_dir(dir).map(|r| r.flatten().filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok())).max().unwrap_or(std::time::UNIX_EPOCH)).unwrap_or(std::time::UNIX_EPOCH)
}

/// Artikeldaten der Hersteller (`Artikeldaten/*.txt`), zwischengespeichert bis sich eine Datei ändert.
pub fn articles_data(src: &ArtSources) -> Arc<Vec<Article>> {
    let Some(dir) = src.articles() else { return Arc::new(vec![]) };
    let st = stamp(&dir);
    if let Ok(g) = ARTICLES.lock() {
        if let Some((d, s, v)) = g.as_ref() {
            if *d == dir && *s == st {
                return v.clone();
            }
        }
    }
    let v = Arc::new(load_articles(&dir));
    if let Ok(mut g) = ARTICLES.lock() {
        *g = Some((dir, st, v.clone()));
    }
    v
}

/// Preise und Lieferanten der Firmenliste nach Typ (für die Bauteilliste).
pub fn price_map(dir: Option<&Path>) -> std::collections::HashMap<String, msformat::session::cabinet::PriceEntry> {
    pricelist::to_map(&rows_of(&price_file(dir)))
}

// ================================================================== Gerät: Typ, Artikel, Hilfskontakt

/// Das gewählte Gerät mit allem, was die Fenster brauchen.
#[derive(Serialize, Clone, Debug)]
pub struct DeviceDetail {
    pub page: i64,
    /// Gerätenummer
    pub sym: i64,
    /// Objekt des Symbols im Blatt
    pub obj: usize,
    pub tag: String,
    /// Art im Projekt (`MKon_K`, `mKon_K`, …)
    pub kind: String,
    pub typ: String,
    pub name: String,
    /// Artikelgruppe des Symbols (`K3L-10`), wenn es eine nennt
    pub group: Option<String>,
    /// Teilsymbol (Kleinbuchstabe in der Art): kann einem anderen Gerät zugeordnet werden
    pub aux: bool,
    /// Hauptgerät, zu dem es gehört (Teilsymbole)
    pub master: Option<i64>,
}

/// Ein Typ zur Auswahl.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TypeCand {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub group: String,
    /// `artikeldaten`, `firma` oder `katalog`
    pub source: &'static str,
    pub price: Option<f64>,
}

/// Ein Produkt des Katalogs zur Auswahl.
#[derive(Serialize, Clone, Debug)]
pub struct ProductChoice {
    pub id: String,
    pub maker: String,
    pub typ: String,
    pub article_no: String,
    pub price: Option<f64>,
    pub released: bool,
    /// `Pt1000, 2 Anschlüsse`, leer ohne Anschlussbild
    pub summary: String,
}

/// Was das Zuweisen eines Produkts am Gerät ändern würde.
#[derive(Serialize, Clone, Debug)]
pub struct ArtPlan {
    pub rows: Vec<(String, String, String)>,
    /// Pin ab 1, jetzt, danach
    pub pins: Vec<(usize, String, String)>,
    pub warnings: Vec<String>,
}

/// Ein Kandidat für das Hauptgerät eines Hilfskontaktblocks.
#[derive(Serialize, Clone, Debug)]
pub struct MasterCand {
    pub sym: i64,
    pub tag: String,
    pub page: i64,
}

fn catalog_of(src: &ArtSources) -> Catalog {
    let dir = src.catalog();
    Catalog::open(&dir)
}

impl Workspace {
    /// Stimmt die Auswahl noch mit dem überein, was ein Dialog beim Öffnen sah (Blatt und Objekte)? Für Aufrufer ausserhalb
    /// der Befehle (Tauri `device_set_type` …): bei `false` den Aufruf ablehnen („Auswahl hat sich geändert“).
    pub fn selection_matches(&self, page: i64, obj: &[usize]) -> bool {
        let want: std::collections::BTreeSet<usize> = obj.iter().copied().collect();
        self.sel_page == page && self.selection.iter().copied().collect::<std::collections::BTreeSet<usize>>() == want
    }

    /// Gerät, das gerade gewählt ist (das erste der Auswahl, das ein Gerät ist).
    pub fn device_detail(&mut self) -> Option<DeviceDetail> {
        let page = self.sel_page;
        let sel = self.selection.clone();
        let (sym, obj, group_name) = {
            let s = self.session.as_ref()?;
            let doc = s.doc(page)?;
            let mut found = None;
            for i in sel {
                let Some((a, b)) = doc.group_of(i) else { continue };
                let Some(si) = (a..=b).find(|j| doc.objects[*j].raw_kind() == "Symb") else { continue };
                let Some(sym) = doc.objects[si].raw_int("sym").filter(|x| *x > 0) else { continue };
                let id = doc.objects[si].raw_int("ext").and_then(|e| doc.ext(e)).and_then(|x| x.get_str("symbol")).map(|x| x.trim().to_string());
                found = Some((sym, si, id));
                break;
            }
            found?
        };
        let group = group_name.and_then(|id| self.book.find(&id)).and_then(|info| self.book.symbol(&info.path)).and_then(|f| symbol_article_group(&f));
        let s = self.session.as_ref()?;
        let rec = s.project().and_then(|p| p.sym(sym));
        let kind = rec.and_then(|r| r.get_str("kind")).unwrap_or_default().trim().to_string();
        let name = rec.and_then(|r| r.get_str("name")).unwrap_or_default().trim().to_string();
        let typ = articleconn::typ_of(s, page, sym);
        let master = rec.and_then(msformat::session::xref::master_of);
        Some(DeviceDetail { page, sym, obj, tag: s.tag_of_sym(sym, page), aux: kind.starts_with('m'), kind, typ, name, group, master })
    }

    /// Typen zur Auswahl für das gewählte Gerät: die Artikeldaten der Hersteller (mit Gruppe des Symbols), die Firmenliste
    /// und die Produkte des Katalogs. Alle Wörter der Suche müssen in Typ, Bezeichnung, Hersteller oder Gruppe vorkommen.
    pub fn type_candidates(&mut self, query: &str, only_group: Option<&str>, limit: usize, src: &ArtSources) -> Vec<TypeCand> {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
        let prices = price_map(src.company_dir.as_deref());
        let hit = |typ: &str, name: &str, maker: &str, group: &str| {
            let hay = format!("{typ} {name} {maker} {group}").to_lowercase();
            words.iter().all(|w| hay.contains(w))
        };
        let mut v: Vec<TypeCand> = Vec::new();
        for a in articles_data(src).iter() {
            if only_group.map(|g| a.group != g).unwrap_or(false) || !hit(&a.typ, &a.name, &a.maker, &a.group) {
                continue;
            }
            v.push(TypeCand {
                typ: a.typ.clone(),
                name: a.name.clone(),
                maker: a.maker.clone(),
                group: a.group.clone(),
                source: "artikeldaten",
                price: prices.get(a.typ.trim()).and_then(|p| p.price),
            });
        }
        if only_group.is_none() {
            for (typ, e) in &prices {
                if v.iter().any(|c| c.typ == *typ) || !hit(typ, &e.name, &e.maker, "") {
                    continue;
                }
                v.push(TypeCand { typ: typ.clone(), name: e.name.clone(), maker: e.maker.clone(), group: String::new(), source: "firma", price: e.price });
            }
            let cat = catalog_of(src);
            for p in cat.products.iter().filter(|p| p.meta.status != Status::Deprecated) {
                if v.iter().any(|c| c.typ == p.typ) || !hit(&p.typ, "", &p.maker, "") {
                    continue;
                }
                v.push(TypeCand { typ: p.typ.clone(), name: format!("{} {}", p.maker, p.typ).trim().to_string(), maker: p.maker.clone(), group: String::new(), source: "katalog", price: p.price });
            }
        }
        v.sort_by(|a, b| a.typ.to_lowercase().cmp(&b.typ.to_lowercase()));
        v.truncate(limit.max(1));
        v
    }

    /// Setzt den Artikeltyp des gewählten Geräts. Kennt der Katalog den Typ mit Anschlussbild, bekommen die Pins die
    /// Anschlussbezeichnungen des Artikels. Ein Rückgängig-Schritt.
    pub fn device_set_type(&mut self, typ: &str, src: &ArtSources) -> Result<String, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let typ = typ.trim().to_string();
        if d.aux {
            // Teilsymbole tragen den Typ ihres Hauptgeräts mit: erlaubt, aber das Hauptgerät ist meist gemeint
        }
        self.checkpoint();
        let msg = self.type_apply(d.page, d.sym, d.obj, &typ, src);
        self.touch_all();
        Ok(msg)
    }

    /// Artikeltyp eines Geräts setzen, ohne eigenen Rückgängig-Schritt (Eigenschaften und Listen rufen dies). `obj`: ein
    /// Objekt der Gruppe. Kennt der Katalog den Typ mit Anschlussbild, bekommen die Pins die Anschlussbezeichnungen.
    pub(crate) fn type_apply(&mut self, page: i64, sym: i64, obj: usize, typ: &str, src: &ArtSources) -> String {
        let typ = typ.trim();
        let product = if typ.is_empty() { None } else { articleconn::find_product(&catalog_of(src), typ).cloned().filter(|p| p.connection.is_some()) };
        let Some(s) = self.session.as_mut() else { return String::new() };
        match product {
            Some(p) => articleconn::apply(s, page, sym, &p).text(typ),
            None => {
                s.set_device_type(page, obj, typ);
                if typ.is_empty() {
                    "Artikeltyp entfernt.".to_string()
                } else {
                    format!("Artikeltyp {typ} gesetzt.")
                }
            }
        }
    }

    /// Produkte des Katalogs zur Auswahl (Wörter der Suche in Hersteller, Typ, Artikelnummer; Entwürfe und Freigegebene).
    pub fn article_products(&self, query: &str, limit: usize, src: &ArtSources) -> Vec<ProductChoice> {
        let cat = catalog_of(src);
        articleconn::products_for(&cat, None, query)
            .into_iter()
            .take(limit.max(1))
            .map(|p| ProductChoice {
                id: p.meta.id.clone(),
                maker: p.maker.clone(),
                typ: p.typ.clone(),
                article_no: p.article_no.clone(),
                price: p.price,
                released: p.meta.status == Status::Released,
                summary: p.connection.as_ref().map(articleconn::summary).unwrap_or_default(),
            })
            .collect()
    }

    fn find_product(src: &ArtSources, id_or_typ: &str) -> Option<Product> {
        let cat = catalog_of(src);
        cat.product(id_or_typ.trim()).cloned().or_else(|| articleconn::find_product(&cat, id_or_typ).cloned())
    }

    /// Vorher/nachher, wenn das gewählte Gerät das Produkt bekäme.
    pub fn article_plan(&mut self, product: &str, src: &ArtSources) -> Result<ArtPlan, String> {
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let new = Self::find_product(src, product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
        let cat = catalog_of(src);
        let old = articleconn::find_product(&cat, &d.typ).cloned();
        let s = self.session.as_ref().expect("Schema offen: device_detail lieferte ein Gerät");
        let pins = articleconn::pin_texts(s, d.page, d.sym);
        let sign = articleconn::sign_of(s, d.sym);
        let p = articleconn::plan(old.as_ref(), &d.typ, &new, &pins, &sign, 0);
        Ok(ArtPlan { rows: p.rows.iter().map(|r| (r.what.to_string(), r.from.clone(), r.to.clone())).collect(), pins: p.pins, warnings: p.warnings })
    }

    /// Weist dem gewählten Gerät ein Produkt des Katalogs zu: Typ und Anschlussbezeichnungen. Ein Rückgängig-Schritt.
    pub fn device_assign_article(&mut self, product: &str, src: &ArtSources) -> Result<String, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let p = Self::find_product(src, product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
        self.checkpoint();
        let a = articleconn::apply(self.session.as_mut().expect("Schema offen: device_detail lieferte ein Gerät"), d.page, d.sym, &p);
        if !a.found {
            self.rollback();
            return Err("Das Gerät wurde nicht gefunden.".into());
        }
        self.touch_all();
        Ok(a.text(p.typ.trim()))
    }
}

/// Typen, die im Projekt vorkommen und noch nicht in `rows` stehen, mit dem, was die Artikeldaten (Preis, Lieferant,
/// ETIM, Bezeichnung, Hersteller) schon wissen. Zum Übernehmen in die Firmenliste; ändert nichts.
pub fn article_project_types(w: &Workspace, rows: &[ArtRow], src: &ArtSources) -> Result<Vec<ArtRow>, String> {
    let ov = w.parts_overview(src)?;
    let mut add: Vec<ArtRow> = Vec::new();
    for c in ov.cabinets {
        for p in c.parts {
            let typ = p.typ.trim();
            if typ.is_empty() || rows.iter().chain(add.iter()).any(|r| r.typ.trim() == typ) {
                continue;
            }
            add.push(ArtRow {
                typ: typ.to_string(),
                price: p.price.map(|v| format!("{v:.2}")).unwrap_or_default(),
                supplier: p.supplier,
                etim: p.etim,
                name: p.name,
                maker: p.maker,
                note: String::new(),
            });
        }
    }
    Ok(add)
}

impl Workspace {
    /// Mögliche Hauptgeräte für das gewählte Teilsymbol (Hilfskontaktblock).
    pub fn aux_candidates(&mut self) -> Result<Vec<MasterCand>, String> {
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        if !d.aux {
            return Err(format!("{} ist kein Teilsymbol (Hilfskontaktblock, Kleinbuchstabe in der Art, z. B. mKon_K).", d.kind));
        }
        let s = self.session.as_ref().expect("Schema offen: device_detail lieferte ein Gerät");
        Ok(s.master_candidates(d.sym).into_iter().filter(|c| c.0 != d.sym).map(|(sym, tag, page)| MasterCand { sym, tag, page }).collect())
    }

    /// Ordnet den gewählten Hilfskontaktblock einem anderen Hauptgerät zu (Gerätenummer oder Kennzeichen). Block und
    /// zugeordnete Kontakte übernehmen dessen Kennzeichen. Ein Rückgängig-Schritt.
    pub fn device_assign_master(&mut self, master: &str) -> Result<String, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let cands = self.aux_candidates()?;
        let want = master.trim();
        let norm = |t: &str| t.trim().trim_start_matches(['-', '=', '+']).to_lowercase();
        let hit = match want.parse::<i64>() {
            Ok(n) => cands.iter().find(|c| c.sym == n),
            Err(_) => cands.iter().find(|c| norm(&c.tag) == norm(want)),
        }
        .ok_or_else(|| format!("„{want}“ ist kein passendes Hauptgerät (gleiche Familie nötig)."))?
        .clone();
        if d.master == Some(hit.sym) {
            return Ok(format!("{} gehört schon zu {}.", d.tag.trim(), hit.tag.trim()));
        }
        self.checkpoint();
        match self.session.as_mut().expect("Schema offen: device_detail lieferte ein Gerät").assign_master(d.sym, hit.sym) {
            Ok(()) => {
                self.touch_all();
                Ok(format!("{} gehört jetzt zu {}.", d.tag.trim(), hit.tag.trim()))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }
}

// ================================================================== Befehle

fn src_of(args: &[(String, String)]) -> ArtSources {
    ArtSources { articles_dir: get(args, &["artikeldaten"]).map(PathBuf::from), company_dir: get(args, &["firma"]).map(PathBuf::from), catalog_dir: get(args, &["katalog"]).map(PathBuf::from) }
}

fn result(w: &mut Workspace, r: Result<String, String>) -> CommandOut {
    match r {
        Ok(m) => {
            let pages = w.session.as_ref().map(|s| s.page_list().into_iter().map(|p| p.0).collect()).unwrap_or_default();
            out(w, true, m, pages)
        }
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `dev.type` (Artikeltyp setzen): `typ=<Typ>` oder nur der Typ. Wirkt auf das gewählte Gerät. Ein leerer Typ entfernt ihn.
pub fn dev_type(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // Auswahl-Signatur (`seite=S;obj=1,2,3`, wie beim Inspektor): hat die Auswahl gewechselt, seit der Dialog sie sah, wird abgelehnt
    if let Some(r) = crate::plant::inspector::stale(w, &args, true) {
        return r;
    }
    let typ = get(&args, &["typ", "type"]).or_else(|| bare(&args)).unwrap_or("").to_string();
    let r = w.device_set_type(&typ, &src_of(&args));
    result(w, r)
}

/// `dev.article` (Artikel zuweisen): `produkt=<Kennung oder Typ>` aus dem Katalog; setzt Typ und Anschlussbezeichnungen
/// des gewählten Geräts.
pub fn dev_article(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if let Some(r) = crate::plant::inspector::stale(w, &args, true) {
        return r;
    }
    let Some(p) = get(&args, &["produkt", "product", "artikel", "typ"]).or_else(|| bare(&args)).filter(|p| !p.is_empty()) else {
        return out(w, false, "Welches Produkt? (produkt=<Kennung oder Typ>)", vec![]);
    };
    let p = p.to_string();
    let r = w.device_assign_article(&p, &src_of(&args));
    result(w, r)
}

/// `dev.aux` (Hilfskontakt zuordnen): `master=<Gerätenummer oder Kennzeichen>`; das gewählte Teilsymbol gehört danach zu
/// diesem Hauptgerät. Ohne Angabe nennt der Befehl die Kandidaten.
pub fn dev_aux(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if let Some(r) = crate::plant::inspector::stale(w, &args, true) {
        return r;
    }
    match get(&args, &["master", "hauptgeraet", "hauptgerät", "zu"]).or_else(|| bare(&args)).filter(|m| !m.is_empty()) {
        Some(m) => {
            let m = m.to_string();
            let r = w.device_assign_master(&m);
            result(w, r)
        }
        None => match w.aux_candidates() {
            Ok(c) if c.is_empty() => out(w, false, "Kein passendes Hauptgerät im Projekt.", vec![]),
            Ok(c) => {
                let list: Vec<String> = c.iter().take(10).map(|m| format!("{} (Blatt {})", m.tag.trim(), m.page)).collect();
                out(w, false, format!("Zu welchem Gerät? (master=<Kennzeichen>): {}.", list.join(", ")), vec![])
            }
            Err(e) => out(w, false, e, vec![]),
        },
    }
}
