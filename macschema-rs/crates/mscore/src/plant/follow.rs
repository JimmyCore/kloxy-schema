//! Nachlauf nach jeder Änderung (Plan `docs/eigenstaendig-durchgaengig-plan.md`, A1): Texte, die sich aus etwas anderem
//! ergeben, folgen von selbst, im selben Rückgängig-Schritt wie die Änderung.
//!
//! Nach jedem Befehl (`commands::exec_arg`) und jeder Zeiger-Eingabe (`Workspace::input`) schaut [`Workspace::follow_after`],
//! ob sich der Stand geändert hat:
//! * **Änderung** (neuer oder fortgesetzter Rückgängig-Schritt): Kanaltexte, die die Änderung falsch gemacht hat (kopierter
//!   E/A-Kasten an einem anderen Fühler, geänderte Geräte-AKS), freie Texte mit einer umbenannten AKS, Texte der
//!   Beschriftungsvorlagen, die Textgruppen an Prinzip-Symbolen, die Datenpunkt-Kreise und die Querverweise (Kontaktspiegel,
//!   Verweislagen) werden nachgeführt. Alte Fehler und von Hand Getipptes bleiben (`ChanBaseline`, `LabelBaseline`).
//! * **Rückgängig, Wiederholen, Öffnen:** nur den neuen Stand als Grundlage merken, nichts schreiben.
//!
//! Der Nachlauf legt keinen eigenen Schritt an: der Schnappschuss des Schritts stammt von vor der Änderung, Rückgängig nimmt
//! also beides zurück. Während gezogen wird (Gerät, Leitungsgriff) wartet er bis zum Loslassen.
//!
//! **Wann** (Tempo-Plan P3, `docs/tempo-plan.md`): Befehle (`exec_arg`) und [`Workspace::input`] laufen ihn gleich danach.
//! Die Oberfläche nimmt [`Workspace::input_answer`]: die Antwort auf das Loslassen kommt ohne Nachlauf, der Kern-Thread
//! holt ihn nach, sobald er frei ist ([`Workspace::follow_due`], [`Workspace::follow_pending`]), und meldet das Ergebnis
//! als Ereignis. Steht er noch aus, läuft er vor dem nächsten Befehl und vor jeder Eingabe ausser Bewegungen
//! ([`Workspace::settle_follow`]): so gehört er zum Schritt seiner Änderung, und wer Objekte wählt, sieht seinen Stand.
//!
//! **Vorausrechnen** (Tempo-Plan P2): Die Berichte, die der Nachlauf liest (Netze, Kanalbericht, Beschriftungsbericht),
//! rechnet ein Arbeiter-Thread auf einer Lese-Kopie der Sitzung, sobald eine Änderung da ist ([`Workspace::follow_ahead_job`],
//! [`AheadJob::run`]). Der Nachlauf im Kern-Thread nimmt sie, wenn die Sitzung noch denselben Stand hat (dieselben
//! Potentiale), und schreibt nur noch. Kommt die Kopie zu spät oder hat sich der Stand geändert, rechnet er selbst.
//!
//! Herkunft: `App::chan_follow` des alten Editors (`archiv/msedit-2026-11-26/src/panels/chantextui.rs`).

use crate::workspace::Workspace;
use msformat::session::chantext::{AksRule, ChanBaseline, ChanReport, TextFix};
use msproject::labels::{LabelBaseline, LabelReport, LabelTemplate};
use msproject::princlabel::{self, PrincipleTemplate};
use std::collections::HashMap;
use std::sync::Arc;

/// Was der Nachlauf zuletzt gesehen hat.
#[derive(Default)]
pub struct FollowState {
    chan: Option<ChanBaseline>,
    labels: Option<LabelBaseline>,
    /// Stand (`Workspace::gen`) der Grundlage
    gen: u64,
    /// Zähler der Rückgängig-/Wiederholen-Schritte (`Workspace::navs`) zur Zeit der Grundlage
    navs: u64,
    /// abgeschaltet (Prüfhaken für Tests, die den Rohzustand sehen wollen)
    pub off: bool,
    /// SPS: Stand und Rückgängig-Zähler beim letzten Nachziehen (eigener Takt: auch die erste Änderung nach dem Öffnen)
    plc_gen: u64,
    plc_navs: u64,
    /// Stand und Rückgängig-Zähler nach dem letzten ganzen Lauf (`None`: noch keiner seit dem Öffnen)
    ran: Option<(u64, u64)>,
    /// Stand und Rückgängig-Zähler, für die ein Arbeiter die Berichte vorausrechnet
    ahead_sent: Option<(u64, u64)>,
    /// was der Arbeiter vorausgerechnet hat
    ahead: Option<Ahead>,
    /// wie oft der Nachlauf Vorausgerechnetes genommen hat
    ahead_hits: u64,
}

/// Was der Nachlauf ausser der Sitzung liest: Beschriftungsvorlagen, Katalog (nur mit Prinzip-Beschriftungen oder
/// Datenpunkt-Kreisen), Artikel für die Platzhalter.
pub(crate) struct FollowInputs {
    templates: Vec<LabelTemplate>,
    cat: Option<mscatalog::Catalog>,
    articles: Arc<Vec<msformat::library::Article>>,
}

impl FollowInputs {
    fn load(need_cat: bool) -> FollowInputs {
        let cat = need_cat.then(|| crate::plant::principle::open_catalog(None).1);
        let articles = follow_articles(cat.as_ref());
        FollowInputs { templates: label_templates(), cat, articles }
    }
}

/// Auftrag an den Arbeiter: die Berichte für den Nachlauf auf einer Lese-Kopie der Sitzung vorausrechnen.
pub struct AheadJob {
    view: msformat::session::Session,
    need_cat: bool,
    princ_labels: Vec<princlabel::PrincipleLabel>,
    gen: u64,
    navs: u64,
}

/// Vorausgerechnete Berichte mit dem, woraus sie gerechnet sind.
pub struct Ahead {
    gen: u64,
    navs: u64,
    pot: Arc<msformat::session::nets::Potentials>,
    need_cat: bool,
    princ_labels: Vec<princlabel::PrincipleLabel>,
    inputs: FollowInputs,
    chan: Arc<ChanReport>,
    labels: LabelReport,
}

impl AheadJob {
    /// Rechnet im Arbeiter-Thread. Nebenbei füllt die Kopie die geteilten Zwischenspeicher der Sitzung (Netze,
    /// Kanalbericht, Blatt-Fakten, Verbindungsprüfung, Index): Navigator, Befunde und E/A-Liste finden sie danach.
    pub fn run(self) -> Option<Ahead> {
        let mut s = self.view;
        s.project()?;
        let inputs = FollowInputs::load(self.need_cat);
        let prinz = principle_places(&s, &self.princ_labels);
        let pot = s.potentials().ok()?;
        let chan = s.channel_report().ok()?;
        let labels = msproject::labels::label_report_with(&s, &pot, &chan, &inputs.templates, &inputs.articles, &|aks| prinz.get(&aks.to_ascii_uppercase()).cloned().unwrap_or_default());
        let _ = s.check_connections();
        let _ = s.index();
        Some(Ahead { gen: self.gen, navs: self.navs, pot, need_cat: self.need_cat, princ_labels: self.princ_labels, inputs, chan, labels })
    }
}

/// Ergebnis eines Nachlaufs: geänderte Blätter und eine Zeile für die Statusleiste.
#[derive(Default, Debug)]
pub struct Followed {
    pub pages: Vec<i64>,
    pub message: String,
}

/// Ergebnis für die Oberfläche (wie ein Befehlsergebnis: Blätter neu laden, Meldung zeigen).
#[derive(serde::Serialize, Clone, Debug)]
pub struct FollowOut {
    pub message: String,
    pub changed: Vec<i64>,
    pub gen: u64,
    pub flags: crate::workspace::Flags,
}

/// Beschriftungsvorlagen der Firma, sonst die Startvorlagen.
pub(crate) fn label_templates() -> Vec<LabelTemplate> {
    msproject::firma::CompanyProfile::load(&crate::base::settings::company_dir()).and_then(|c| c.labels).filter(|t| !t.is_empty()).unwrap_or_else(msproject::labels::starter_templates)
}

fn princ_templates() -> Vec<PrincipleTemplate> {
    crate::plant::plantcmd::princ_templates()
}

/// Verweis vom Elektro-Gerät ins Prinzipschema: „/3.4“ (Blatt.Spalte des Prinzip-Symbols, IEC 61082), je AKS.
fn principle_places(s: &msformat::session::Session, princ_labels: &[princlabel::PrincipleLabel]) -> HashMap<String, String> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let devs = s.devices();
    for l in princ_labels.iter().filter(|l| !l.aks.trim().is_empty()) {
        if let Some(lage) = devs.placement(l.sym).map(|p| p.location.clone()).filter(|x| !x.is_empty()) {
            let v = out.entry(l.aks.to_ascii_uppercase()).or_default();
            if !v.contains(&lage) {
                v.push(lage);
            }
        }
    }
    out.into_iter()
        .map(|(k, mut v)| {
            v.sort();
            (k, msproject::labels::place_refs(&v))
        })
        .collect()
}

impl Workspace {
    /// Beide Berichte des offenen Projekts (`None`: kein Projekt oder Netze nicht berechenbar). Netze und Kanalbericht
    /// kommen einmal je Stand aus der Sitzung.
    fn text_reports(&mut self, articles: &[msformat::library::Article], templates: &[LabelTemplate]) -> Option<(Arc<ChanReport>, LabelReport)> {
        let labs = self.princ_labels();
        let s = self.session.as_mut()?;
        let prinz = principle_places(s, &labs);
        s.project()?;
        let pot = s.potentials().ok()?;
        let chan = s.channel_report().ok()?;
        let labels = msproject::labels::label_report_with(s, &pot, &chan, templates, articles, &|aks| prinz.get(&aks.to_ascii_uppercase()).cloned().unwrap_or_default());
        Some((chan, labels))
    }

    /// Für den Kern-Thread nach einer Änderung: der Auftrag an den Arbeiter, wenn ein Nachlauf aussteht und für diesen
    /// Stand noch keiner unterwegs ist.
    pub fn follow_ahead_job(&mut self) -> Option<AheadJob> {
        let now = (self.gen, self.navs);
        if !self.follow_due() || self.follow.ahead_sent == Some(now) {
            return None;
        }
        let s = self.session.as_ref().filter(|s| s.project().is_some())?;
        self.follow.ahead_sent = Some(now);
        Some(AheadJob { view: s.read_view(), need_cat: self.need_cat(), princ_labels: self.princ_labels(), gen: now.0, navs: now.1 })
    }

    /// Ergebnis des Arbeiters ablegen (veraltete fallen gleich weg).
    pub fn take_ahead(&mut self, a: Ahead) {
        if (a.gen, a.navs) == (self.gen, self.navs) {
            self.follow.ahead = Some(a);
        }
    }

    /// Liegen vorausgerechnete Berichte für den jetzigen Stand bereit?
    pub fn ahead_ready(&self) -> bool {
        self.follow.ahead.as_ref().is_some_and(|a| (a.gen, a.navs) == (self.gen, self.navs))
    }

    /// Wie oft der Nachlauf vorausgerechnete Berichte genommen hat (Prüfung und Messung).
    pub fn follow_ahead_hits(&self) -> u64 {
        self.follow.ahead_hits
    }

    /// Rechnet ein Arbeiter für den jetzigen Stand und ist noch nicht fertig?
    pub fn ahead_pending(&self) -> bool {
        self.follow.ahead_sent == Some((self.gen, self.navs)) && !self.ahead_ready()
    }

    fn need_cat(&self) -> bool {
        self.kp.as_ref().is_some_and(|k| !k.plant.princ_labels.is_empty() || !k.plant.dp_marks.is_empty())
    }

    fn princ_labels(&self) -> Vec<princlabel::PrincipleLabel> {
        self.kp.as_ref().map(|k| k.plant.princ_labels.clone()).unwrap_or_default()
    }

    /// Die vorausgerechneten Berichte, wenn sie zum jetzigen Stand passen: dieselben Potentiale (also dieselben Blätter
    /// und dieselbe Projektdatei) und dieselben Prinzip-Beschriftungen.
    fn ahead_for_now(&mut self) -> Option<Ahead> {
        let a = self.follow.ahead.take()?;
        let (need_cat, labels) = (self.need_cat(), self.princ_labels());
        let pot = self.session.as_mut()?.potentials().ok()?;
        let fits = Arc::ptr_eq(&pot, &a.pot) && a.need_cat == need_cat && a.princ_labels == labels;
        self.follow.ahead_hits += u64::from(fits);
        fits.then_some(a)
    }
}

/// Artikel für die Platzhalter: Artikeldaten der Hersteller und, wenn ein Katalog da ist, seine Produkte.
fn follow_articles(cat: Option<&mscatalog::Catalog>) -> std::sync::Arc<Vec<msformat::library::Article>> {
    let base = crate::docs::articles::articles_data(&Default::default());
    match cat {
        // nur mit Katalog eine eigene Liste (die Artikeldaten sind gross, sonst geteilt)
        Some(c) if !c.products.is_empty() => {
            let mut v: Vec<msformat::library::Article> = base.as_ref().clone();
            v.extend(msproject::articleconn::as_articles(&c.products));
            std::sync::Arc::new(v)
        }
        _ => base,
    }
}

impl Workspace {
    /// Nachlauf nach einer Eingabe oder einem Befehl (siehe Modulbeschreibung). Ändert nur, wenn seit dem letzten Lauf eine
    /// Änderung (kein Rückgängig/Wiederholen) geschehen ist. Zuletzt die SPS (nach der Pfadregel: Kennzeichen folgen).
    pub fn follow_after(&mut self) -> Followed {
        let mut res = self.follow_texts();
        if self.follow.off || self.proposal_open() || self.tool.drag.is_some() || self.tool.wdrag.is_some() {
            return res;
        }
        // SPS: die Daten folgen der Zeichnung nach jeder Änderung (gelöscht, eingefügt, verschoben, getauscht), auch
        // der ersten nach dem Öffnen; nach Rückgängig/Wiederholen nicht (der Schritt bringt seine SPS-Daten mit)
        if self.follow.plc_gen != self.gen {
            let nav = self.follow.plc_navs != self.navs;
            self.follow.plc_navs = self.navs;
            if !nav && self.can_undo() && crate::plant::plcdraw::follow_drawing(self) > 0 {
                self.touch_all();
                res.pages = self.all_page_nums();
            }
            self.follow.plc_gen = self.gen;
        }
        self.follow.ran = Some((self.gen, self.navs));
        res
    }

    /// Steht ein Nachlauf aus? Vergleicht nur Stände (billig, für den Kern-Thread nach jedem Auftrag). Nie während des
    /// Ziehens, bei offenem KI-Vorschlag oder abgeschaltetem Nachlauf: dort liefe er ohnehin nicht.
    pub fn follow_due(&self) -> bool {
        let idle = self.follow.off || self.proposal_open() || self.tool.drag.is_some() || self.tool.wdrag.is_some();
        !idle && self.follow.ran != Some((self.gen, self.navs))
    }

    /// Einen ausstehenden Nachlauf jetzt nachholen (vor einem Befehl, vor Klick und Loslassen), damit er zum Schritt
    /// seiner Änderung gehört. Ohne Grundlage (vor dem ersten Lauf) nichts: der erste Lauf legt sie nur.
    pub fn settle_follow(&mut self) {
        if self.follow.chan.is_some() && self.follow_due() {
            self.follow_pending();
        }
    }

    fn follow_texts(&mut self) -> Followed {
        let mut res = Followed::default();
        if self.follow.off || self.session.as_ref().and_then(|s| s.project()).is_none() || self.proposal_open() {
            return res;
        }
        // erst nach dem Loslassen
        if self.tool.drag.is_some() || self.tool.wdrag.is_some() {
            return res;
        }
        let have = self.follow.chan.is_some();
        if have && self.follow.gen == self.gen && self.follow.navs == self.navs {
            return res;
        }
        let edit = have && self.follow.navs == self.navs && self.can_undo();
        // vom Arbeiter vorausgerechnet (Tempo-Plan P2), sonst hier
        let ahead = self.ahead_for_now();
        let (inputs, reports) = match ahead {
            Some(a) => (a.inputs, Some((a.chan, a.labels))),
            None => (FollowInputs::load(self.need_cat()), None),
        };
        let FollowInputs { templates, cat, articles } = inputs;
        let Some((mut chan, mut labels)) = reports.or_else(|| self.text_reports(&articles, &templates)) else { return res };
        if edit {
            let mut changed = false;
            let mut names: Vec<String> = Vec::new();
            // Kennzeichen nach Blatt und Pfad (zuerst: Verweise und Beschriftungen zeigen danach die neuen Kennzeichen)
            if let Some(rep) = self.apply_tag_rule() {
                if !rep.renamed.is_empty() {
                    changed = true;
                    let shown: Vec<String> = rep.renamed.iter().take(2).map(|(a, b)| format!("{a} → {b}")).collect();
                    names.push(format!("Kennzeichen {}", shown.join(", ")));
                }
            }
            let rule = AksRule::default();
            let (auto, renames) = match self.follow.chan.as_ref() {
                Some(b) => (b.auto(&chan), b.renames(&chan)),
                None => (vec![], vec![]),
            };
            let mut fixes: Vec<TextFix> = auto.iter().filter_map(|i| chan.findings[*i].fix.as_ref()).flat_map(|f| f.1.clone()).collect();
            names.extend(fixes.iter().map(|f| f.text.lines().next().unwrap_or("").to_string()));
            // AKS am Gerät umbenannt: freie Texte mit der alten AKS folgen (Beschriftung im Prinzip …)
            if let Some(s) = self.session.as_ref() {
                for (old, new) in &renames {
                    let more = s.aks_text_fixes(old, new, &rule);
                    if !more.is_empty() {
                        names.push(format!("{old} → {new} ({} Text{})", more.len(), if more.len() == 1 { "" } else { "e" }));
                        fixes.extend(more);
                    }
                }
            }
            // Texte der Beschriftungsvorlagen (ein Feld, das oben schon gesetzt wird, bleibt dort)
            let lfix = self.follow.labels.as_ref().map(|b| b.auto(&labels)).unwrap_or_default();
            let lfix: Vec<TextFix> = lfix.into_iter().filter(|l| !fixes.iter().any(|f| f.page == l.page && f.obj == l.obj)).collect();
            if !lfix.is_empty() {
                names.push(if lfix.len() == 1 { format!("Beschriftung „{}“", lfix[0].text) } else { format!("{} Beschriftungen", lfix.len()) });
                fixes.extend(lfix);
            }
            if !fixes.is_empty() {
                if let Some(s) = self.session.as_mut() {
                    s.apply_text_fixes(&fixes);
                }
                changed = true;
            }
            // Querverweise: Kontaktspiegel und Verweislagen gleich nach dem Verschieben, nicht erst beim Speichern
            if let Some(s) = self.session.as_mut() {
                let n = s.refresh_cross_refs().unwrap_or(0) + s.refresh_contact_mirror().unwrap_or(0);
                if n > 0 {
                    changed = true;
                    names.push(format!("{n} Verweis{}", if n == 1 { "" } else { "e" }));
                }
            }
            // Berichte neu, wenn sich etwas geändert hat; danach sind sie aktuell, bis die Beschriftungen etwas ändern
            let mut stale = changed;
            if stale {
                if let Some((c, l)) = self.text_reports(&articles, &templates) {
                    chan = c;
                    labels = l;
                }
                stale = false;
            }
            // Textgruppen am Prinzip-Symbol und Datenpunkt-Kreise (Sidecar): vorher den Stand für Rückgängig merken
            let mut note: Option<String> = None;
            if self.kp.as_ref().is_some_and(|k| !k.plant.princ_labels.is_empty() || !k.plant.dp_marks.is_empty()) {
                self.mark_side();
                let ptpls = princ_templates();
                let mut side_changed = false;
                let wanted: HashMap<String, Vec<(String, String)>> = match (self.kp.as_ref(), cat.as_ref()) {
                    (Some(k), Some(c)) => k.plant.dp_marks.iter().map(|m| (m.aks.to_ascii_uppercase(), msproject::dpmarks::wanted(&k.plant, c, &m.aks))).collect(),
                    _ => HashMap::new(),
                };
                if let (Some(s), Some(kp)) = (self.session.as_mut(), self.kp.as_mut()) {
                    if !kp.plant.dp_marks.is_empty() {
                        let before = kp.plant.dp_marks.clone();
                        let rep = msproject::dpmarks::follow(s, &mut kp.plant.dp_marks, &wanted);
                        side_changed |= kp.plant.dp_marks != before;
                        changed |= rep.changed > 0;
                        stale |= rep.changed > 0;
                        note = rep.notes.first().cloned();
                    }
                    if !kp.plant.princ_labels.is_empty() {
                        let before = kp.plant.princ_labels.clone();
                        let mut labs = std::mem::take(&mut kp.plant.princ_labels);
                        let vals = princlabel::collect_values(s, &kp.plant, &chan, &articles, &labs, &renames);
                        let rep = princlabel::follow(s, &mut labs, &ptpls, &vals, &renames);
                        side_changed |= labs != before;
                        if rep.changed > 0 {
                            changed = true;
                            stale = true;
                            names.push("Beschriftung im Prinzipschema".into());
                        }
                        note = rep.notes.first().cloned().or(note);
                        // Verweistexte am Elektro-Gerät („/3.4“): ein Datensatz je verknüpftem Gerät, dann nachführen
                        let links = msproject::xrefs::links(s, &chan, &labs);
                        let before = kp.plant.elec_refs.clone();
                        let mut recs = std::mem::take(&mut kp.plant.elec_refs);
                        msproject::xrefs::sync_elec(s, &links, &mut recs);
                        let evals = msproject::xrefs::elec_values(s, &links);
                        let rep = princlabel::follow(s, &mut recs, &[msproject::xrefs::elec_template()], &evals, &[]);
                        side_changed |= recs != before;
                        kp.plant.elec_refs = recs;
                        if rep.changed > 0 {
                            changed = true;
                            stale = true;
                            names.push("Verweis ins Prinzip".into());
                        }
                        kp.plant.princ_labels = labs;
                    }
                }
                if side_changed {
                    if let Err(e) = crate::plant::io::save_kp(self) {
                        note = Some(e);
                    }
                }
            }
            if changed {
                self.touch_all();
                res.pages = self.all_page_nums();
            }
            if stale {
                if let Some((c, l)) = self.text_reports(&articles, &templates) {
                    chan = c;
                    labels = l;
                }
            }
            if changed {
                let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
                let more = if names.len() > 3 { format!(" und {} weitere", names.len() - 3) } else { String::new() };
                res.message = format!("Nachgeführt: {shown}{more}");
            }
            if let Some(n) = note {
                res.message = n;
            }
        }
        self.follow.chan = Some(ChanBaseline::new(&chan));
        self.follow.labels = Some(LabelBaseline::new(&labels));
        self.follow.gen = self.gen;
        self.follow.navs = self.navs;
        res
    }

    /// Wohin ein Verweistext Prinzip ↔ Elektro zeigt (Blatt, `Sym`). Leer, wenn das Objekt keiner ist.
    pub(crate) fn xref_text_targets(&mut self, page: i64, id: kxmodel::ElementId) -> Vec<(i64, kxmodel::PlacementId)> {
        let has = self.kp.as_ref().is_some_and(|k| !k.plant.princ_labels.is_empty());
        let is_text = self.session.as_ref().and_then(|s| s.model(page)).is_some_and(|m| m.texts.iter().any(|t| t.id == id && msproject::xrefs::is_place_text(&t.text)));
        if !has || !is_text {
            return vec![];
        }
        let Some(chan) = self.session.as_mut().and_then(|s| s.channel_report().ok()) else { return vec![] };
        let (Some(s), Some(kp)) = (self.session.as_ref(), self.kp.as_ref()) else { return vec![] };
        msproject::xrefs::text_targets(s, &chan, &kp.plant.princ_labels, &kp.plant.elec_refs, page, id)
    }

    /// Verweistexte Prinzip ↔ Elektro der Blätter `nums` mit Rahmen und Ziel (für die PDF-Links).
    pub(crate) fn xref_pdf_links(&mut self, nums: &[i64]) -> HashMap<i64, Vec<([f64; 4], i64, kxmodel::PlacementId)>> {
        let mut out = HashMap::new();
        if self.kp.as_ref().is_none_or(|k| k.plant.princ_labels.is_empty()) {
            return out;
        }
        let Some(chan) = self.session.as_mut().and_then(|s| s.channel_report().ok()) else { return out };
        let (Some(s), Some(kp)) = (self.session.as_ref(), self.kp.as_ref()) else { return out };
        for &n in nums {
            let v: Vec<([f64; 4], i64, kxmodel::PlacementId)> = msproject::xrefs::page_texts(s, &chan, &kp.plant.princ_labels, &kp.plant.elec_refs, n)
                .into_iter()
                .filter_map(|(i, (pg, sym))| {
                    let bb = s.doc(n)?.obj(i)?.bbox()?;
                    Some(([bb[0] - 1.0, bb[1] - 1.0, bb[2] + 1.0, bb[3] + 1.0], pg, sym))
                })
                .collect();
            if !v.is_empty() {
                out.insert(n, v);
            }
        }
        out
    }

    /// Nachlauf nach einem Auftrag der Oberfläche, der nicht über das Befehlsregister lief (Korrektur eines Befunds,
    /// Inspektor …): hat er etwas geändert, liegt das Ergebnis bereit ([`Workspace::take_followed`]) und `true` sagt der
    /// Hülle, dass sie die Oberfläche benachrichtigen soll.
    pub fn follow_pending(&mut self) -> bool {
        let f = self.follow_after();
        if f.pages.is_empty() {
            return false;
        }
        // ein Ergebnis, das die Oberfläche noch nicht geholt hat, bleibt: die Blätter beider Läufe neu laden
        let (mut changed, before) = self.followed.take().map(|o| (o.changed, o.message)).unwrap_or_default();
        for p in f.pages {
            if !changed.contains(&p) {
                changed.push(p);
            }
        }
        let message = if f.message.is_empty() { before } else { f.message };
        self.followed = Some(FollowOut { message, changed, gen: self.gen, flags: self.flags() });
        true
    }

    /// Das bereitliegende Ergebnis des letzten Nachlaufs (einmal).
    pub fn take_followed(&mut self) -> Option<FollowOut> {
        self.followed.take()
    }

    /// Stand des bereitliegenden Ergebnisses: ein neuer Wert heisst, die Oberfläche benachrichtigen.
    pub fn followed_gen(&self) -> Option<u64> {
        self.followed.as_ref().map(|f| f.gen)
    }

    /// Ist die Kennzeichnung nach Pfad eingeschaltet und noch nichts freigegeben, gilt sie jetzt (ohne eigenen Schritt).
    /// `None`: Regel aus oder eingefroren.
    pub(crate) fn apply_tag_rule(&mut self) -> Option<msformat::session::pathtags::PathTagReport> {
        if !self.tag_rule_live() {
            return None;
        }
        let fixed: std::collections::HashSet<kxmodel::DeviceId> = self.kp.as_ref().map(|k| k.fixed_tags.iter().copied().collect()).unwrap_or_default();
        let opts = self.tag_options();
        self.session.as_mut()?.apply_path_tags(&fixed, &opts).ok()
    }

    /// Nummerierungsart im Kopf `bmk` (erster Teil: `knn`, `bks`, `kbs`, `man` …), leer ohne Projekt.
    pub fn tag_mode(&self) -> String {
        self.session.as_ref().filter(|s| s.project().is_some()).map(|s| s.tag_format().mode).unwrap_or_default()
    }

    /// Muster der Pfadregel, wie es gilt: eigenes Muster aus dem Projekt, sonst nach dem Kopf (`kbs` = M1012), sonst
    /// Standard „{blatt}{bk}{pfad}“ (101M2).
    pub fn tag_pattern(&self) -> String {
        use msformat::session::pathtags::{mode_pattern, DEFAULT_PATTERN};
        self.kp
            .as_ref()
            .map(|k| k.tag_pattern.trim().to_string())
            .filter(|p| !p.is_empty())
            .or_else(|| mode_pattern(&self.tag_mode()).map(str::to_string))
            .unwrap_or_else(|| DEFAULT_PATTERN.to_string())
    }

    /// Wie die Pfadregel arbeitet (Muster, Index, Leisten, Kabel), aus Kopf und Projekt.
    pub fn tag_options(&self) -> msformat::session::pathtags::PathTagOptions {
        let k = self.kp.as_ref();
        msformat::session::pathtags::PathTagOptions {
            pattern: self.tag_pattern(),
            reorder: k.is_some_and(|k| k.tag_reorder),
            split_strips: k.is_some_and(|k| k.tag_split_strips),
            cables: !k.is_some_and(|k| k.tag_cables_serial),
        }
    }

    /// Regel „nach Pfad“ eingeschaltet? Ja, wenn der Kopf `bmk` es sagt (`bks…`/`kbs…`, wie EWF es schreibt) oder
    /// das Projekt aus einer älteren Fassung den Schalter `tag_rule = pfad` trägt.
    pub fn tag_rule_on(&self) -> bool {
        msformat::session::pathtags::mode_pattern(&self.tag_mode()).is_some() || self.kp.as_ref().is_some_and(|k| k.tag_rule == "pfad")
    }

    /// Eingeschaltet und nicht eingefroren: nach der Freigabe eines Revisionsindex nummeriert kloxy.ai nicht mehr selbst
    /// (die Schilder in der Anlage stimmen sonst nicht mehr mit dem Schema).
    pub fn tag_rule_live(&self) -> bool {
        self.tag_rule_on() && !self.tags_frozen()
    }

    /// Ist schon ein Stand freigegeben?
    pub fn tags_frozen(&self) -> bool {
        let r = self.revisions();
        r.available && !matches!(r.current_index.trim(), "" | "-" | "0")
    }

    /// Nachlauf von Hand anstossen (Tests): die Grundlage verwerfen und neu legen, ohne zu schreiben.
    pub fn follow_reset(&mut self) {
        self.follow.chan = None;
        self.follow.labels = None;
        self.follow_after();
    }
}

#[cfg(test)]
mod tests {
    use crate::workspace::Workspace;
    use std::path::PathBuf;

    fn sample_a3() -> Option<Workspace> {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        if !src.exists() {
            return None;
        }
        let dir = std::env::temp_dir().join(format!("sg-follow-{}-{}", std::process::id(), rand_tag()));
        copy_dir(&src, &dir.join("Schema_A3.ewf"));
        Some(Workspace::open(&dir.join("Schema_A3.ewf")))
    }

    fn rand_tag() -> u128 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    }

    fn copy_dir(a: &std::path::Path, b: &std::path::Path) {
        std::fs::create_dir_all(b).unwrap();
        for e in std::fs::read_dir(a).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                copy_dir(&p, &b.join(e.file_name()));
            } else {
                std::fs::copy(&p, b.join(e.file_name())).unwrap();
            }
        }
    }

    /// Ohne Änderung schreibt der Nachlauf nichts, und er bleibt schnell.
    #[test]
    fn follow_without_edit_changes_nothing() {
        let Some(mut w) = sample_a3() else { return };
        let r = w.follow_after();
        assert!(r.pages.is_empty(), "{r:?}");
        let g = w.gen;
        let t = std::time::Instant::now();
        let r = w.follow_after();
        assert!(r.pages.is_empty());
        assert_eq!(w.gen, g);
        assert!(t.elapsed().as_millis() < 5, "zweiter Lauf ohne Änderung muss sofort zurückkehren");
    }

    /// Texte auf einem Blatt, die mit `prefix` beginnen.
    fn texts(w: &Workspace, page: i64, prefix: &str) -> Vec<(kxmodel::ElementId, String)> {
        let d = w.session.as_ref().unwrap().doc(page).unwrap();
        d.objects.iter().zip(d.ids()).filter(|(o, _)| o.raw_kind() == "Text").filter_map(|(o, i)| o.text().filter(|t| t.starts_with(prefix)).map(|t| (kxmodel::ElementId::from_u32(i), t))).collect()
    }

    /// Text des Felds `kind` (`sKen`, `sLge` …) eines Symbols und seine Objektnummer.
    fn field(w: &Workspace, page: i64, sym: kxmodel::PlacementId, kind: &str) -> Option<(kxmodel::ElementId, String)> {
        let d = w.session.as_ref().unwrap().doc(page).unwrap();
        d.objects
            .iter()
            .zip(d.ids())
            .find(|(o, _)| o.raw_kind() == kind && o.raw_int("sym").map(msformat::devices::placement_id) == Some(sym))
            .map(|(o, i)| (kxmodel::ElementId::from_u32(i), o.text().unwrap_or_default()))
    }

    /// T1–T3: Prinzip-Symbol mit -M1 (ohne AKS) verknüpfen, nativ wie EWF: es wird Teilsymbol von -M1 und zeigt
    /// Kennzeichen und Lage in eigenen Feldern; am Gerät steht der Verweis ins Prinzip. Beide springen zur Gegenseite;
    /// nach dem Verschieben von -M1 zeigt das Prinzip die neue Spalte. Rückgängig nimmt alles zurück, Lösen auch.
    #[test]
    fn principle_symbol_linked_to_device_without_aks() {
        let Some(mut w) = sample_a3() else { return };
        let hlk = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/HLK-Technik.ewl");
        if !hlk.exists() {
            return;
        }
        let lib = msformat::library::Library::open(&hlk);
        let sensor_file = msformat::library::SymbolFile::load(&lib.find("KTB002").unwrap()).unwrap();
        let sensor = {
            let s = w.session.as_mut().unwrap();
            s.ensure_loaded(12).unwrap();
            let mut doc = s.doc(12).unwrap().clone();
            doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
            s.add_page_doc(50, doc, "Prinzip").unwrap();
            let r = s.place_symbol(50, &sensor_file, [300.0, 800.0], None).unwrap();
            let sym = s.doc(50).unwrap().objs(&r).into_iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).map(msformat::devices::placement_id).unwrap();
            w.select_ids(50, r);
            sym
        };
        w.sel_page = 50;
        w.touch_all();
        assert!(crate::plant::io::ensure_kp(&mut w));
        w.follow_after();
        let r = crate::commands::exec_arg(&mut w, "pr.link", Some("bmk=-M1"));
        assert!(r.ok, "{}", r.message);
        // M1 steht auf Blatt 11, Spalte 4; das Prinzip-Symbol auf Blatt 50
        let (m1, m1_lage) = {
            let s = w.session.as_ref().unwrap();
            let k = crate::plant::context::ken_for_tag(s, "-M1").unwrap();
            let d = msproject::xrefs::syms_of_ken(s, k)[0];
            (d, s.devices().placement(d).unwrap().location.clone())
        };
        // nativ: Teilsymbol von -M1 (Art LGer, sym, ken), Felder Kennzeichen und Lage, keine freien Texte
        {
            let s = w.session.as_ref().unwrap();
            let devs = s.devices();
            let p = devs.placement(sensor).unwrap();
            assert_eq!(p.master, Some(m1));
            assert_eq!((p.role, p.class, p.letter.as_str()), (kxmodel::Role::Linked, kxmodel::Class::Equipment, ""), "LGer");
        }
        assert_eq!(field(&w, 50, sensor, "sKen").map(|f| f.1), Some("-M1".to_string()));
        assert_eq!(field(&w, 50, sensor, "sLge").map(|f| f.1), Some(format!("/{m1_lage}")));
        assert!(texts(&w, 50, "-M1").is_empty(), "keine Textgruppe mehr: {:?}", texts(&w, 50, ""));
        let on_dev = texts(&w, 11, "/50.");
        assert_eq!(on_dev.len(), 1, "Verweis am Gerät fehlt: {:?}", texts(&w, 11, "/"));
        // Klick auf „/50.x“ am Gerät führt zum Prinzip-Symbol, Klick auf die Lage im Prinzip zum Gerät
        assert_eq!(w.xref_text_targets(11, on_dev[0].0), vec![(50, sensor)]);
        let lge = field(&w, 50, sensor, "sLge").unwrap().0;
        assert!(w.session.as_ref().unwrap().link_targets(50, lge).iter().any(|t| t.page == 11), "Sprung ins Elektro fehlt");
        // im PDF verlinkt (am Gerät; die Lage im Prinzip ist ein Verweisfeld wie bei Kontakten)
        let pdf = w.xref_pdf_links(&[11, 50]);
        assert!(pdf.get(&11).is_some_and(|v| !v.is_empty()), "{pdf:?}");
        // -M1 eine Spalte nach rechts: im Prinzip steht die neue Lage
        let (pg, objs) = {
            let s = w.session.as_mut().unwrap();
            s.locate(m1).unwrap()
        };
        w.checkpoint();
        w.session.as_mut().unwrap().move_objects(pg, &objs, 200.0, 0.0);
        w.touch(pg);
        w.follow_after();
        let moved = field(&w, 50, sensor, "sLge").unwrap().1;
        assert_ne!(moved, format!("/{m1_lage}"), "Prinzip muss die neue Spalte zeigen");
        assert_eq!(texts(&w, 11, "/50.").len(), 1, "Verweis am Gerät wandert mit");
        assert!(w.undo());
        w.follow_after();
        assert_eq!(field(&w, 50, sensor, "sLge").unwrap().1, format!("/{m1_lage}"));
        // lösen: Felder leer, kein Verweis am Gerät, Symbol bleibt LGer ohne Gerät
        let ids = {
            let s = w.session.as_ref().unwrap();
            let i = s.doc(50).unwrap().objects.iter().position(|o| o.raw_kind() == "Symb" && o.raw_int("sym").map(msformat::devices::placement_id) == Some(sensor)).unwrap();
            s.expand_groups(50, &[w.id_at(50, i)])
        };
        w.select_ids(50, ids);
        let r = crate::commands::exec_arg(&mut w, "pr.link", Some("aktion=entfernen"));
        assert!(r.ok, "{}", r.message);
        w.follow_after();
        assert_eq!(w.session.as_ref().unwrap().devices().placement(sensor).unwrap().master, None);
        assert_eq!(field(&w, 50, sensor, "sKen").map(|f| f.1), Some(String::new()));
        assert!(texts(&w, 11, "/50.").is_empty(), "Verweis am Gerät muss weg: {:?}", texts(&w, 11, "/"));
        assert!(w.undo());
        w.follow_after();
        assert_eq!(w.session.as_ref().unwrap().devices().placement(sensor).unwrap().master, Some(m1));
        assert_eq!(texts(&w, 11, "/50.").len(), 1);
    }

    /// T5: altes Prinzipblatt mit freiem Text „-M1“ neben dem Symbol: Vorschlag in der Prüfung, ein Klick verknüpft.
    #[test]
    fn free_tag_text_beside_principle_symbol_is_suggested() {
        let Some(mut w) = sample_a3() else { return };
        let hlk = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz/MacSchema_Data/Bibliotheken/HLK-Technik.ewl");
        if !hlk.exists() {
            return;
        }
        let lib = msformat::library::Library::open(&hlk);
        let f = msformat::library::SymbolFile::load(&lib.find("KTB002").unwrap()).unwrap();
        {
            let s = w.session.as_mut().unwrap();
            s.ensure_loaded(12).unwrap();
            let mut doc = s.doc(12).unwrap().clone();
            doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
            s.add_page_doc(50, doc, "Prinzip").unwrap();
            s.place_symbol(50, &f, [300.0, 800.0], None).unwrap();
            s.add_text(50, [330.0, 800.0], "-M1", 9.0).unwrap();
        }
        w.touch_all();
        assert!(crate::plant::io::ensure_kp(&mut w));
        // wie im Programm: der erste Auftrag nach dem Öffnen legt die Grundlage
        w.follow_pending();
        let r = w.chan_check().unwrap();
        let hit = r.items.iter().find(|f| f.rule == "Verknüpfung vorgeschlagen").unwrap_or_else(|| panic!("{:?}", r.items));
        let o = w.chan_fix(r.gen, Some(hit.idx));
        assert!(o.ok, "{}", o.message);
        // der Kern-Thread lässt nach jedem Auftrag den Nachlauf laufen
        assert!(w.follow_pending());
        assert!(w.take_followed().is_some_and(|f| f.changed.contains(&11)));
        assert_eq!(texts(&w, 11, "/50.").len(), 1, "nach dem Verknüpfen steht der Verweis am Gerät");
        let r = w.chan_check().unwrap();
        assert!(!r.items.iter().any(|f| f.rule == "Verknüpfung vorgeschlagen"), "{:?}", r.items);
    }

    fn has_tag(w: &Workspace, txt: &str) -> bool {
        w.session.as_ref().unwrap().project().unwrap().kens().any(|r| r.get_str("txt").is_some_and(|t| t.trim() == txt))
    }

    fn sym_with_tag(w: &mut Workspace, txt: &str) -> (i64, Vec<kxmodel::ElementId>) {
        let s = w.session.as_mut().unwrap();
        let k = crate::plant::context::ken_for_tag(s, txt).unwrap();
        let d = msproject::xrefs::syms_of_ken(s, k)[0];
        s.locate(d).unwrap()
    }

    /// Etappe 3: Kennzeichnung nach Blatt und Pfad einschalten, Rückgängig; Gerät verschieben ändert sein Kennzeichen;
    /// ein von Hand gesetztes bleibt.
    #[test]
    fn tag_rule_by_path_live() {
        let Some(mut w) = sample_a3() else { return };
        w.follow_pending();
        assert!(has_tag(&w, "M1"));
        let r = crate::commands::exec_arg(&mut w, "proj.tagrule", Some("pfad"));
        assert!(r.ok, "{}", r.message);
        assert!(has_tag(&w, "11M4") && !has_tag(&w, "M1"), "{}", r.message);
        assert!(w.undo());
        w.follow_pending();
        assert!(has_tag(&w, "M1") && !w.tag_rule_on());
        assert!(w.redo());
        w.follow_pending();
        assert!(has_tag(&w, "11M4") && w.tag_rule_on());
        // 11M4 eine Spalte nach rechts: 11M5
        let (pg, objs) = sym_with_tag(&mut w, "11M4");
        w.checkpoint();
        w.session.as_mut().unwrap().move_objects(pg, &objs, 200.0, 0.0);
        w.touch(pg);
        let f = w.follow_after();
        assert!(has_tag(&w, "11M5"), "{f:?}");
        // von Hand „M9“: bleibt auch nach dem Verschieben
        let (pg, objs) = sym_with_tag(&mut w, "11M5");
        w.select_ids(pg, objs);
        let r = crate::commands::exec_arg(&mut w, "dev.tag", Some("-M9"));
        assert!(r.ok, "{}", r.message);
        assert!(has_tag(&w, "M9"));
        let (pg, objs) = sym_with_tag(&mut w, "M9");
        w.checkpoint();
        w.session.as_mut().unwrap().move_objects(pg, &objs, -200.0, 0.0);
        w.touch(pg);
        w.follow_after();
        assert!(has_tag(&w, "M9"), "von Hand gesetzt bleibt");
        // „auto“: wieder nach Pfad
        let (pg, objs) = sym_with_tag(&mut w, "M9");
        w.select_ids(pg, objs);
        let r = crate::commands::exec_arg(&mut w, "dev.tag", Some("auto"));
        assert!(r.ok, "{}", r.message);
        assert!(has_tag(&w, "11M4"), "nach „auto“ wieder nach Pfad");
    }

    /// Ein Kontakt wandert in eine andere Spalte: der Kontaktspiegel seiner Spule zeigt gleich die neue Lage, und ein
    /// Rückgängig nimmt beides zurück.
    #[test]
    fn moved_contact_updates_mirror_in_same_undo_step() {
        let Some(mut w) = sample_a3() else { return };
        w.follow_after();
        // ein Kontakt mit Spule: Sym mit `sym` (Spule) und Kontaktart
        let (page, sym, coil) = {
            let devs = w.session.as_ref().unwrap().devices();
            let is_contact = |p: &kxmodel::PlacementInfo| matches!(p.class, kxmodel::Class::Switch | kxmodel::Class::Coil | kxmodel::Class::Protection);
            let c = devs.placements().iter().find(|p| p.role == kxmodel::Role::Linked && is_contact(p) && p.master.is_some()).expect("Kontakt im Beispiel");
            (c.page, c.id, c.master.unwrap())
        };
        // die sQue der Spule tragen kein `sym`: über die Gerätegruppe finden
        let mirror = |w: &mut Workspace| -> Vec<String> {
            let s = w.session.as_mut().unwrap();
            let (num, objs) = s.locate(coil).unwrap();
            let d = s.doc(num).unwrap();
            objs.iter().filter_map(|i| d.obj(*i)).filter(|o| o.raw_kind() == "sQue").filter_map(|o| o.text()).collect()
        };
        let before = mirror(&mut w);
        let (_, objs) = w.session.as_mut().unwrap().locate(sym).unwrap();
        w.checkpoint();
        w.session.as_mut().unwrap().move_objects(page, &objs, 400.0, 0.0);
        w.touch(page);
        let t0 = std::time::Instant::now();
        let r = w.follow_after();
        // T14: im optimierten Build unter 10 ms am Referenzprojekt (gemessen 8 ms), mit Luft für langsame Rechner
        #[cfg(not(debug_assertions))]
        assert!(t0.elapsed().as_millis() < 20, "Nachlauf zu langsam: {:?}", t0.elapsed());
        #[cfg(debug_assertions)]
        let _ = t0;
        let after = mirror(&mut w);
        assert_ne!(before, after, "Kontaktspiegel muss die neue Lage zeigen ({r:?})");
        assert!(w.undo());
        w.follow_after();
        assert_eq!(mirror(&mut w), before);
    }
}
