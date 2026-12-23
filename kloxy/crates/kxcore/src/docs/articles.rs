//! Articles in the workspace: where the article folders are (settings), and the device commands that use the
//! article master: set a type (`dev.type`), assign a catalog product (`dev.article`), assign an auxiliary contact block
//! (`dev.aux`), place a device from an article. The article master itself is `kxdocs::articles`.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace};
use kxdocs::articles::{self as art, ArtHit, ArtPaths, ArtPlan, ProductChoice, TypeCand};
use kxmodel::edit::EditError;
use kxsdk::api::plant::article;
use serde::Serialize;
use std::path::PathBuf;

/// Where the articles come from. `None`: the defaults (article data beside the libraries, company folder, company
/// catalog). Tests give temp folders.
#[derive(Clone, Debug, Default)]
pub struct ArtSources {
    pub articles_dir: Option<PathBuf>,
    pub company_dir: Option<PathBuf>,
    pub catalog_dir: Option<PathBuf>,
}

impl ArtSources {
    /// The folders with the defaults filled in from the settings.
    pub fn paths(&self) -> ArtPaths {
        let articles = self
            .articles_dir
            .clone()
            .or_else(crate::base::settings::articles_dir)
            .or_else(|| crate::base::symbols::library_paths().first().and_then(|l| l.parent()).map(|p| p.join("Artikeldaten")))
            .filter(|p| p.is_dir());
        let catalog = self.catalog_dir.clone().unwrap_or_else(crate::plant::principle::catalog_dir);
        let company = self.company_dir.clone().filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(crate::docs::projdata::company_dir);
        ArtPaths { articles, catalog, company }
    }
}

/// The default article folders.
pub fn default_paths() -> ArtPaths {
    ArtSources::default().paths()
}

/// The selected device with all the windows need.
#[derive(Serialize, Clone, Debug)]
pub struct DeviceDetail {
    pub page: i64,
    /// device number
    pub sym: kxmodel::PlacementId,
    /// symbol of the device on the sheet
    pub obj: kxmodel::ElementId,
    pub tag: String,
    /// kind in the project (`MKon_K`, `mKon_K`, …)
    pub kind: String,
    pub typ: String,
    pub name: String,
    /// article group of the symbol (`K3L-10`), if it names one
    pub group: Option<String>,
    /// part symbol (lower-case letter in the kind): can be assigned to another device
    pub aux: bool,
    /// main device it belongs to (part symbols)
    pub master: Option<kxmodel::PlacementId>,
}

/// What the window shows as the kind of a device: its class in words, else the symbol it is drawn with.
fn kind_label(class: kxmodel::Class, symbol: &str) -> String {
    match class.word() {
        "" => symbol.trim().to_string(),
        word => word.to_string(),
    }
}

/// A candidate for the main device of an auxiliary contact block.
#[derive(Serialize, Clone, Debug)]
pub struct MasterCand {
    pub sym: kxmodel::PlacementId,
    pub tag: String,
    pub page: i64,
}

fn unique_master<'a>(candidates: &'a [MasterCand], master: &str) -> Result<&'a MasterCand, String> {
    let want = master.trim();
    let norm = |t: &str| t.trim().trim_start_matches(['-', '=', '+']).to_lowercase();
    let id = want.parse::<kxmodel::PlacementId>().ok();
    let tag = norm(want);
    let mut matches = candidates.iter().filter(|c| match id {
        Some(n) => c.sym == n,
        None => !tag.is_empty() && norm(&c.tag) == tag,
    });
    let hit = matches.next().ok_or_else(|| format!("„{want}“ ist kein passendes Hauptgerät (gleiche Familie nötig)."))?;
    if let Some(other) = matches.next() {
        return Err(format!("„{want}“ ist mehrdeutig (Blätter {} und {}). Bitte das Hauptgerät über die Platzierungs-ID wählen.", hit.page, other.page));
    }
    Ok(hit)
}

impl Workspace {
    /// Does the selection still match what a dialog saw when it opened (sheet and objects)? For callers outside the
    /// commands (Tauri `device_set_type` …): on `false` refuse the call.
    pub fn selection_matches(&self, page: i64, obj: &[kxmodel::ElementId]) -> bool {
        let want: std::collections::BTreeSet<kxmodel::ElementId> = obj.iter().copied().collect();
        self.view.sel_page() == page && self.sel_ids().into_iter().collect::<std::collections::BTreeSet<_>>() == want
    }

    /// The selected device (the first of the selection that is a device), on either store.
    pub fn device_detail(&mut self) -> Option<DeviceDetail> {
        let page = self.view.sel_page();
        let sel = self.sel_ids();
        let m = self.doc.model(page)?;
        let d = sel.iter().find_map(|i| m.device_of(*i).filter(|d| d.placement.is_some()))?;
        let (sym, obj) = (d.placement?, d.symbol);
        let group = Some(d.symbol_name.clone()).filter(|n| !n.is_empty()).and_then(|id| self.doc.book.named_definition(&id)).and_then(|f| f.article_group_name());
        let devs = self.doc.book()?.devices();
        let info = devs.placement(sym);
        let tag = devs.tagged_of(sym).map(|d| format!("-{}", d.tag().trim_start_matches('-'))).unwrap_or_else(|| format!("Sym {sym}"));
        let kind = kind_label(d.class, &d.symbol_name);
        Some(DeviceDetail {
            page,
            sym,
            obj,
            tag,
            kind,
            typ: d.article.clone(),
            name: info.map(|p| p.name.clone()).unwrap_or_default(),
            group,
            aux: d.role == kxmodel::Role::Part,
            master: info.and_then(|p| p.master),
        })
    }

    /// Whether the selected device has no class: a plain symbol, as the principle sheets are drawn with.
    pub(crate) fn device_without_class(&self) -> bool {
        let page = self.view.sel_page();
        let sel = self.sel_ids();
        self.doc.model(page).and_then(|m| sel.iter().find_map(|i| m.device_of(*i).filter(|d| d.placement.is_some()).map(|d| d.class.word().is_empty()))).unwrap_or(false)
    }

    /// Sets the article type of the selected device. If the catalog knows the type with a connection pattern, the pins get
    /// the article's terminal names. One undo step.
    pub fn device_set_type(&mut self, typ: &str, src: &ArtSources) -> Result<String, String> {
        self.doc.proposal.guard()?;
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        self.doc.type_apply(d.page, d.obj, typ, src, false)
    }

    /// Before and after, if the selected device got the product.
    pub fn article_plan(&mut self, product: &str, src: &ArtSources) -> Result<ArtPlan, String> {
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let m = self.doc.model(d.page).ok_or("Kein Gerät gewählt.")?;
        art::plan_for(m.placement(d.sym).ok_or("Kein Gerät gewählt.")?, product, &src.paths())
    }

    /// Resolve the selected electrical placement without editing its labels.
    /// The caller supplies the controller and project facts for this exact revision.
    pub fn preview_article_pins(
        &mut self,
        id: &str,
        version: u32,
        variant: &kxcatalog::equipment::evidence::Variant,
        proposed: &[kxcatalog::equipment::evidence::Fact],
        src: &ArtSources,
    ) -> Result<Vec<article::interface::NamedPin>, String> {
        use kxcatalog::repository::Articles;
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let m = self.doc.model(d.page).ok_or("Kein Blatt gewählt.")?;
        if m.kind.is_estimated() || m.kind.value != kxmodel::SheetKind::Electrical {
            return Err("Elektroblatt wählen.".into());
        }
        let place = m.placement(d.sym).ok_or("Kein Gerät gewählt.")?;
        let cat = art::catalog_of(&src.paths());
        let mut products = cat.products().iter().filter(|p| p.meta.id == id);
        let product = products.next().ok_or("Artikel fehlt.")?;
        if products.next().is_some() {
            return Err("Artikelkennung mehrdeutig.".into());
        }
        article::interface::electrical_pins(product, version, variant, proposed, &place.symbol_name, &place.pins)
    }

    /// Assigns a catalog product to the selected device: type and terminal names. One undo step.
    pub fn device_assign_article(&mut self, product: &str, src: &ArtSources) -> Result<String, String> {
        self.doc.proposal.guard()?;
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let p = art::find_product(&src.paths(), product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
        art::require_legacy_mapping(&p)?;
        let done = self.doc.edit(d.page, |s| {
            let a = article::apply(s, d.page, d.obj, &p);
            if a.found {
                Ok(a.text(p.typ.trim()))
            } else {
                Err(EditError::Refused("Das Gerät wurde nicht gefunden.".into()))
            }
        });
        let done = done.map_err(|e| e.to_string())?;
        self.doc.touch_all();
        Ok(done.value)
    }
}

impl Document {
    /// Sets the article type of the device `obj` is part of, on either store. `join`: part of the last undo step (a device
    /// just placed), else one of its own. Properties and lists do the same on the session.
    pub(crate) fn type_apply(&mut self, page: i64, obj: kxmodel::ElementId, typ: &str, src: &ArtSources, join: bool) -> Result<String, String> {
        let paths = src.paths();
        let done = self.edit_joined(page, join, |s| art::apply_type(s, page, obj, typ, &paths)).map_err(|e| e.to_string())?;
        if !join {
            self.touch_all();
        }
        Ok(done.value)
    }

    /// Resolve an explicit product symbol or a unique visible group member.
    pub fn article_symbol(&mut self, typ: &str, src: &ArtSources) -> Result<String, String> {
        let (symbol, group) = art::symbol_and_group(typ, &src.paths())?;
        self.symbol_for_article(typ.trim(), &symbol, &group)
    }

    /// Articles for the symbol search: catalog and article data by type, article number, maker,
    /// name and group, best first, each with the symbol placing takes.
    pub fn find_articles(&mut self, query: &str, max: usize, src: &ArtSources) -> Vec<ArtHit> {
        art::best_matches(query, max, &src.paths())
            .into_iter()
            .map(|m| {
                let resolved = if m.approximate {
                    Err("Ähnlicher Treffer. Welche genaue Bestellnummer und Schnittstelle sind vorgesehen?".into())
                } else if m.ambiguous {
                    Err(format!("Mehrere Artikel für {}. Bitte die Artikelkennung auswählen.", m.cand.typ))
                } else if m.needs_mapping {
                    Err("Produktvariante benötigt eine geprüfte Anschlusszuordnung.".into())
                } else {
                    self.symbol_for_article(&m.cand.typ, &m.symbol, &m.cand.group)
                };
                let (symbol, missing) = match resolved {
                    Ok(id) => (id, String::new()),
                    Err(e) => (String::new(), e),
                };
                ArtHit {
                    reason: m.reason,
                    order: m.order,
                    typ: m.cand.typ,
                    name: m.cand.name,
                    maker: m.cand.maker,
                    group: m.cand.group,
                    article_no: m.article_no,
                    source: m.cand.source,
                    price: m.cand.price,
                    symbol,
                    missing,
                }
            })
            .collect()
    }

    /// Type for a device just placed (objects `ids` of the sheet), in the step that placed it. The message, or `None`
    /// without a device.
    pub(crate) fn type_placed(&mut self, page: i64, ids: &[kxmodel::ElementId], typ: &str, src: &ArtSources) -> Option<String> {
        let m = self.model(page)?;
        let mut placed = m.devices.iter().filter(|d| ids.contains(&d.symbol) && d.placement.is_some());
        let obj = placed.next()?.symbol;
        if placed.next().is_some() {
            return Some("Mehrere Geräte platziert. Bitte den Artikel je Gerät zuweisen.".into());
        }
        Some(self.type_apply(page, obj, typ, src, true).unwrap_or_else(|e| e))
    }

    fn symbol_for_article(&mut self, typ: &str, symbol: &str, group: &str) -> Result<String, String> {
        let symbol = symbol.trim();
        if !symbol.is_empty() {
            return self.book.article_device(symbol);
        }
        let group = group.trim();
        if group.is_empty() {
            return Err(format!("Der Artikel {} nennt weder ein Symbol noch eine Artikelgruppe.", typ.trim()));
        }
        match self.book.article_symbols(group) {
            [id] => {
                let id = id.clone();
                self.book.article_device(&id)
            }
            [] => Err(format!("Kein sichtbares Gerätesymbol der Artikelgruppe {group}.")),
            ids => Err(format!("Mehrere Symbole für {group}. Bitte Symbol am Artikel festlegen ({}).", ids.iter().take(5).cloned().collect::<Vec<_>>().join(", "))),
        }
    }

    /// Catalog products to choose (words of the search in maker, type, article number; drafts and released ones).
    pub fn article_products(&self, query: &str, limit: usize, src: &ArtSources) -> Vec<ProductChoice> {
        art::article_products(query, limit, &src.paths())
    }
}

impl Workspace {
    /// Possible main devices for the selected part symbol (auxiliary contact block, further terminal of a strip): the main
    /// symbols of its family on every sheet, on either store.
    pub fn aux_candidates(&mut self) -> Result<Vec<MasterCand>, String> {
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        if !d.aux {
            return Err(format!("{} ist kein Teilsymbol (Hilfskontaktblock oder weitere Klemme eines Geräts).", d.tag));
        }
        let family = self.doc.model(d.page).and_then(|m| m.placement(d.sym).map(|p| p.family.clone())).unwrap_or_default();
        let devs = self.doc.book().map(|b| b.devices()).unwrap_or_default();
        let mut out = Vec::new();
        for page in self.doc.page_nums() {
            let Some(m) = self.doc.model(page) else { continue };
            for p in m.devices.iter().filter(|p| p.role == kxmodel::Role::Main && p.family == family) {
                let Some(sym) = p.placement.filter(|s| *s != d.sym) else { continue };
                let tag = devs.tagged_of(sym).map(|x| format!("-{}", x.tag().trim_start_matches('-'))).unwrap_or_else(|| format!("Sym {sym}"));
                out.push(MasterCand { sym, tag, page });
            }
        }
        Ok(out)
    }

    /// Assigns the selected auxiliary contact block to another main device (number or tag). Block and assigned
    /// contacts take its tag. One undo step.
    pub fn device_assign_master(&mut self, master: &str) -> Result<String, String> {
        self.doc.proposal.guard()?;
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let cands = self.aux_candidates()?;
        let hit = unique_master(&cands, master)?;
        if d.master == Some(hit.sym) {
            return Ok(format!("{} gehört schon zu {}.", d.tag.trim(), hit.tag.trim()));
        }
        // the block is linked to the device
        let device = self.doc.book().and_then(|b| b.devices().device_of(hit.sym).map(|x| kxmodel::TagId::Device(x.id))).ok_or("Das Hauptgerät gehört zu keinem Gerät.")?;
        self.doc.edit(d.page, |s| kxsdk::api::devices::link(s, d.page, d.obj, device)).map_err(|e| e.to_string())?;
        self.doc.touch_all();
        Ok(format!("{} gehört jetzt zu {}.", d.tag.trim(), hit.tag.trim()))
    }
}

/// Types to choose for the selected device: the EWF article data and the article master (catalog). All
/// words of the search must occur in type, name, maker, group or article number. `only_group`: only
/// articles of this group (that of the symbol), from both sources.
pub fn type_candidates(query: &str, only_group: Option<&str>, limit: usize, src: &ArtSources) -> Vec<TypeCand> {
    art::type_candidates(query, only_group, limit, &src.paths())
}

// ================================================================== place a device from an article

impl Workspace {
    /// Place a device from an article: the article's symbol hangs on the pointer, each placed device gets the article's
    /// type and terminal names (in the step of placing).
    pub fn start_place_article(&mut self, typ: &str, src: &ArtSources) -> Result<String, String> {
        let id = self.doc.article_symbol(typ, src)?;
        let m = self.start_place(&id)?;
        self.tool.set_place_type(typ, src);
        Ok(format!("{m}; Typ {}", typ.trim()))
    }
}

// ================================================================== commands

fn src_of(args: &[(String, String)]) -> ArtSources {
    ArtSources { articles_dir: get(args, &["artikeldaten"]).map(PathBuf::from), company_dir: get(args, &["firma"]).map(PathBuf::from), catalog_dir: get(args, &["katalog"]).map(PathBuf::from) }
}

fn result(w: &mut Workspace, r: Result<String, String>) -> CommandOut {
    match r {
        Ok(m) => {
            let pages = w.doc.page_nums();
            out(w, true, m, pages)
        }
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `dev.type` (set article type): `typ=<Typ>` or just the type. Acts on the selected device. An empty type removes it.
pub fn dev_type(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // selection signature (`seite=S;obj=1,2,3`, as in the inspector): refused if the selection changed since the dialog saw it
    if let Some(r) = crate::plant::inspector::stale(w, &args, true) {
        return r;
    }
    let typ = get(&args, &["typ", "type"]).or_else(|| bare(&args)).unwrap_or("").to_string();
    let r = w.device_set_type(&typ, &src_of(&args));
    result(w, r)
}

/// `dev.article` (assign article): `produkt=<id or type>` from the catalog; sets type and terminal names of the
/// selected device.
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

/// `dev.aux` (assign auxiliary contact): `master=<number or tag>`; the selected part symbol then belongs to this
/// main device. Without it the command names the candidates.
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
            Ok(c) if c.is_empty() => out(w, false, "Kein passendes Hauptgerät im Schema.", vec![]),
            Ok(c) => {
                let list: Vec<String> = c.iter().take(10).map(|m| format!("{} (Blatt {})", m.tag.trim(), m.page)).collect();
                out(w, false, format!("Zu welchem Gerät? (master=<Kennzeichen>): {}.", list.join(", ")), vec![])
            }
            Err(e) => out(w, false, e, vec![]),
        },
    }
}

#[cfg(test)]
mod master_tests {
    use super::*;

    #[test]
    fn repeated_local_tags_require_a_placement_id() {
        let candidate = |id, tag: &str, page| MasterCand { sym: kxmodel::PlacementId::from_i64(id), tag: tag.to_owned(), page };
        let mut rows = [candidate(4, "-K1", 10), candidate(8, "=k1", 12)];
        for _ in 0..2 {
            assert!(unique_master(&rows, "+K1").unwrap_err().contains("mehrdeutig"));
            assert_eq!(unique_master(&rows, "8").unwrap().page, 12);
            assert!(unique_master(&rows, "K2").is_err());
            rows.reverse();
        }
    }
}
