//! Werkzeuge als Zustandsautomaten (Entscheid E4). Eingabe: Zeiger in Blattkoordinaten; Ausgabe: Änderung
//! und/oder Überlagerung (Vorschau, Fangpunkt, Aufziehrahmen). Die Oberfläche zeichnet nur, was hier herauskommt.

use crate::base::geometry::{hit_near, in_rect, snap_grid};
use crate::workspace::Workspace;
use msformat::draw::P;
use msformat::session::default_line_style;
use msformat::session::wireedit::WireEdit;
use msproject::geom::device_frames;
use msproject::linemode::{self, LineMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    #[default]
    Select,
    Line,
    Point,
    /// Symbol setzen (Id des Symbols steht im Zustand)
    Place,
    /// Feldabgang setzen (Name des Feldgeräts steht im Zustand)
    Feeder,
    /// Text setzen (Klick wählt die Stelle, die Oberfläche fragt den Text)
    Text,
    /// Klemmen auf Leitungen setzen
    Terminal,
    /// Mehrfachleitung: Anschlüsse markieren, parallele Leitungen setzen
    Multi,
    /// Paket (Abgang, Motorabgang …) unter die Schienen setzen
    Kit,
    /// Verschieben: Basispunkt, Zielpunkt
    Move,
    /// Formen: Rechteck, Oval, Bogen, Vieleck, Kurve, Pfeil
    Shape,
    /// Reihe: Auswahl mehrfach im gleichen Abstand einfügen
    Array,
    /// Rohr: Medium wählen, Anfang und Ende klicken (Zustand in `ToolState::pipe`)
    Pipe,
    /// Typical (Gruppe aus Aggregaten und Rohren) mit Vorschau setzen (Kennung in `ToolState::typical`)
    Typical,
}

/// Zustand der Werkzeuge: aktives Werkzeug, Einstellungen, laufender Vorgang.
pub struct ToolState {
    /// SPS-Kanal oder Kartenübersicht, die das nächste gesetzte Symbol beschriftet (`plc.place`)
    pub plc_bind: Option<crate::plant::plc::PlcBind>,
    pub tool: Tool,
    pub line_mode: LineMode,
    pub grid_snap: bool,
    /// Fang-Spur (F11)
    pub track: bool,
    /// Raster im Bild zeigen (F7)
    pub show_grid: bool,
    /// Paket des Paket-Werkzeugs (Index in `insert::kits()`)
    pub kit: Option<usize>,
    /// Autoconnect: offene Vorschläge
    pub auto: Option<crate::draw::autoconnect::AutoLinks>,
    /// zuletzt angeklicktes gesperrtes Objekt: Blatt, Stand, Objekt
    pub locked_click: Option<(i64, u64, kxmodel::ElementId)>,
    flip: bool,
    pub(crate) drag: Option<Drag>,
    rubber: Option<(i64, P, P)>,
    /// laufende Leitung: Blatt und letzter Punkt
    pub(crate) line_from: Option<(i64, P)>,
    /// Anfang der laufenden Leitung (Blatt, Punkt): in der Vorschau ein Ring
    pub(crate) line_begin: Option<(i64, P)>,
    /// Stil der laufenden Leitung, wenn sie am Ende oder Abzweig einer bestehenden begann (sonst der Standardstil)
    pub(crate) line_style: Option<msformat::style::Style>,
    /// gesetzte Stücke der laufenden Leitung für den Rückschritt: Blatt, Punkt davor, Nummer des Rückgängig-Schritts
    pub(crate) line_trail: Vec<(i64, P, u64)>,
    /// die letzten zwei Klicks der laufenden Leitung: Zeigerort (roh) und Nummer des Rückgängig-Schritts, den der Klick angelegt hat (0 = keiner);
    /// ein Doppelklick nimmt damit den Punkt seines zweiten Klicks zurück
    pub(crate) line_downs: Vec<(P, u64)>,
    /// Symbol, das das Platzier-Werkzeug setzt
    pub place: Option<String>,
    /// Artikeltyp, den jedes gesetzte Gerät bekommt («Gerät setzen aus Artikel»)
    pub(crate) place_typ: Option<(String, crate::articles::ArtSources)>,
    /// Feldgerät, das der Feldabgang setzt
    pub feeder: Option<String>,
    /// Klemmen-Werkzeug: gewählte Leiste (Kennzeichen, z.B. „-X2“) und ob ihre erste Klemme in diesem Werkzeuglauf schon steht
    pub(crate) term_strip: Option<String>,
    pub(crate) term_started: bool,
    /// zuletzt gesetztes Symbol: Blatt, Einfügepunkt, Stand danach (ein zweiter Klick an derselben Stelle ohne Änderung dazwischen,
    /// etwa ein Doppelklick, setzt kein zweites Gerät darauf)
    pub(crate) place_last: Option<PlaceLast>,
    /// Symbole dieses Feldgeräts aus der Bibliothek (einmal je Gerät gesucht, nicht je Bewegung)
    pub(crate) feeder_paths: Option<(String, std::rc::Rc<msproject::feldabgang::FieldPaths>)>,
    /// Aggregat-Kette: der nächste Feldabgang wird Gerät dieses Prinzip-Symbols (`pr.chain`)
    pub(crate) chain: Option<crate::plant::chain::ChainSrc>,
    /// Stelle, an der der nächste Text eingefügt wird
    pub text_at: Option<(i64, P)>,
    /// Mehrfachleitung: markierte Anschlüsse und Aufziehrahmen
    pub multi: Vec<P>,
    pub multi_band: Option<(i64, P)>,
    /// laufendes Ziehen an einer Leitung
    pub wdrag: Option<crate::draw::wires::WireDrag>,
    /// Form-Art, erster Punkt (Blatt) und die Punkte eines Vielecks
    pub shape: &'static str,
    pub shape_start: Option<(i64, P)>,
    pub poly: Vec<P>,
    /// laufende Reihe
    pub array: Option<crate::draw::array::ArrayState>,
    /// Rohr-Werkzeug: Medium, Optionen und der gesetzte Anfang
    pub pipe: Option<crate::plant::principle::PipeTool>,
    /// Kennung des Typicals, das das Typical-Werkzeug setzt
    pub typical: Option<String>,
    /// Symbol-Werkzeug: Drehung in Vierteln (0 bis 3) und Spiegelung des schwebenden Symbols
    pub place_rot: u8,
    pub place_mirror: bool,
    /// Symbol in der Stellung (Anschlüsse, Rahmen), Kennzeichen-Vorschau und Verbindungsvorschläge (siehe `draw::place`)
    pub(crate) place_geom: Option<std::rc::Rc<crate::draw::place::PlaceGeom>>,
    pub(crate) place_tag: Option<(i64, u64, String, String)>,
    pub(crate) place_auto: Option<(P, Vec<[f64; 4]>)>,
    /// der Zeiger ruht (Meldung „dwell“ der Oberfläche) in dieser Eingabe
    pub(crate) place_settled: bool,
    /// getippte Länge der laufenden Leitung und letzte Zeigerstelle
    pub line_len: String,
    pub line_cursor: P,
    /// Art des letzten Fangpunkts dieser Eingabe (`snap_point` und `snap_track` setzen sie; `input` meldet sie)
    pub(crate) snap_kind: std::cell::Cell<crate::draw::snap::SnapKind>,
    /// Alt gehalten (nur während einer Eingabe): der Fang ist aus, der Zeiger bleibt frei
    pub(crate) snap_free: std::cell::Cell<bool>,
    /// diese Objekte sind kein Fangziel (die Leitungen und Punkte am Ende oder Knick, der gerade gezogen wird)
    pub(crate) snap_skip_obj: std::cell::RefCell<Vec<kxmodel::ElementId>>,
    /// Magnet: der zuletzt gepackte Fangpunkt (verworfen bei Werkzeugwechsel, Abbruch, anderem Blatt, Stand oder Zoom)
    pub(crate) snap_hold: std::cell::Cell<Option<crate::draw::snap::Hold>>,
    /// Erworbene Spurpunkte (Blatt, Punkt): der Zeiger ruhte darauf; von dort laufen Spuren
    pub(crate) acquired: Vec<(i64, P)>,
}

impl Default for ToolState {
    fn default() -> Self {
        ToolState {
            plc_bind: None,
            tool: Tool::Select,
            line_mode: LineMode::Ortho,
            grid_snap: true,
            track: crate::base::settings::track(),
            show_grid: false,
            kit: None,
            auto: None,
            locked_click: None,
            flip: false,
            drag: None,
            rubber: None,
            line_from: None,
            line_begin: None,
            line_style: None,
            line_trail: vec![],
            line_downs: vec![],
            place: None,
            place_typ: None,
            feeder: None,
            term_strip: None,
            term_started: false,
            place_last: None,
            feeder_paths: None,
            chain: None,
            text_at: None,
            multi: vec![],
            multi_band: None,
            wdrag: None,
            shape: "Rect",
            shape_start: None,
            poly: vec![],
            array: None,
            pipe: None,
            typical: None,
            place_rot: 0,
            place_mirror: false,
            place_geom: None,
            place_tag: None,
            place_auto: None,
            place_settled: false,
            line_len: String::new(),
            line_cursor: [0.0, 0.0],
            snap_kind: Default::default(),
            snap_free: Default::default(),
            snap_skip_obj: Default::default(),
            snap_hold: Default::default(),
            acquired: vec![],
        }
    }
}

impl ToolState {
    pub(crate) fn cancel(&mut self) {
        self.plc_bind = None;
        self.place_typ = None;
        self.drag = None;
        self.rubber = None;
        self.line_from = None;
        self.line_begin = None;
        self.line_style = None;
        self.line_trail.clear();
        self.line_downs.clear();
        self.text_at = None;
        self.multi.clear();
        self.multi_band = None;
        self.wdrag = None;
        self.shape_start = None;
        self.poly.clear();
        self.array = None;
        self.line_len.clear();
        self.auto = None;
        self.place_auto = None;
        self.snap_hold.set(None);
        self.acquired.clear();
        if let Some(p) = self.pipe.as_mut() {
            p.from = None;
        }
    }
}

/// Zuletzt gesetztes Symbol: Blatt, Einfügepunkt, Stand danach und (Symbol, Drehung, Spiegelung).
pub(crate) type PlaceLast = (i64, P, u64, (String, u8, bool));

pub(crate) struct Drag {
    pub(crate) page: i64,
    pub(crate) start: P,
    pub(crate) moved: Vec<kxmodel::ElementId>,
    pub(crate) d: P,
    /// Bezugspunkt der Auswahl (erster Anschluss, sonst linke untere Ecke): er landet beim Ziehen auf dem Raster
    pub(crate) anchor: Option<P>,
    /// Der Zeiger hat sich weiter als die Fangtoleranz vom Start entfernt: erst dann bewegt sich die Auswahl
    pub(crate) active: bool,
    /// Start und Zeigerstelle sind schon gefangen (Verschieben-Werkzeug): der Versatz ist genau ihr Abstand, ohne zweites Runden
    pub(crate) exact: bool,
    /// Anschlüsse und Rahmen der Auswahl an der alten Stelle (Hilfslinien beim Verschieben, siehe `draw::align`)
    pub(crate) pins: Vec<P>,
    pub(crate) frame: Option<[f64; 4]>,
}

#[derive(Deserialize, Debug)]
pub struct InputEv {
    /// "move", "down", "up", "cancel", "flip"
    pub kind: String,
    pub page: i64,
    pub x: f64,
    pub y: f64,
    /// Fangabstand in Blatteinheiten (hängt vom Zoom ab)
    pub tol: f64,
    #[serde(default)]
    pub shift: bool,
    /// Alt gehalten: Fang kurz aus (Etappe 2)
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub ctrl: bool,
}

#[derive(Serialize, Default)]
pub struct DragOut {
    pub d: P,
    /// Objekte, die die Grundebene während des Ziehens weglässt
    pub hidden: Vec<kxmodel::ElementId>,
    pub change: Vec<(kxmodel::ElementId, [f64; 4])>,
    /// neue Leitungsstücke mit dem Objekt, dessen Stil sie übernehmen (keins: `null`)
    pub add: Vec<([f64; 4], Option<kxmodel::ElementId>)>,
    pub dots: Vec<(kxmodel::ElementId, P)>,
    /// Leitungsbearbeitung: die gewählten Stücke nicht mitziehen (der Plan ersetzt sie)
    pub wire: bool,
}

impl DragOut {
    /// Vorschau aus einem Plan der Sitzung; `moved` sind die mitgezogenen Objekte.
    pub(crate) fn of_plan(d: P, moved: &[kxmodel::ElementId], plan: &WireEdit, wire: bool) -> DragOut {
        let mut hidden: BTreeSet<kxmodel::ElementId> = moved.iter().copied().collect();
        hidden.extend(plan.change.iter().map(|c| c.0));
        hidden.extend(plan.remove.iter().copied());
        hidden.extend(plan.dots.iter().map(|c| c.0));
        let add = plan.add.iter().enumerate().map(|(k, seg)| (*seg, plan.add_from.get(k).copied().or(plan.style_from))).collect();
        DragOut { d, hidden: hidden.into_iter().collect(), change: plan.change.clone(), add, dots: plan.dots.clone(), wire }
    }
}

#[derive(Serialize, Default)]
pub struct InputOut {
    pub page: i64,
    pub hover: Vec<kxmodel::ElementId>,
    pub selection: Vec<kxmodel::ElementId>,
    /// Blatt der Auswahl (nicht unbedingt das Blatt unter dem Zeiger, `page`)
    pub sel_page: i64,
    pub drag: Option<DragOut>,
    /// Aufziehrahmen (x0, y0, x1, y1); `crossing` = von rechts nach links (berührt genügt)
    pub rubber: Option<([f64; 4], bool)>,
    /// Vorschau der Leitung als Stücke
    pub preview: Vec<[f64; 4]>,
    /// Fangpunkt unter dem Zeiger
    pub snap: Option<P>,
    /// Erworbene Spurpunkte auf diesem Blatt (kleines Kreuz im Bild)
    pub acquired: Vec<P>,
    /// Art des Fangpunkts (Anschluss, Leitungsende, auf Leitung, Schnittpunkt, Spur, Raster, frei)
    pub snap_kind: Option<crate::draw::snap::SnapKind>,
    /// Symbol-Werkzeug: was ein Klick jetzt täte (Einfügepunkt, Einbinden, Anschlüsse, Kennzeichen), siehe `draw::place`
    pub place_plan: Option<crate::draw::place::PlacePlan>,
    /// Feldabgang-Werkzeug: Lage des Geräts und der Klemmen, die ein Klick setzte (Leitungen in `preview`)
    pub feeder: Option<crate::draw::tools_place::FeederPreview>,
    /// Fang-Spur: Hilfslinien vom Bezugspunkt zum Zeiger
    pub tracks: Vec<[f64; 4]>,
    /// Hilfslinien beim Setzen und Verschieben von Geräten: gleiche Höhe, gleiche Flucht, Mitte eines Pfads (siehe `draw::align`)
    pub guides: Vec<[f64; 4]>,
    /// Autoconnect: vorgeschlagene Leitungen (Blatt in `auto_page`)
    pub auto_links: Vec<[f64; 4]>,
    pub auto_page: i64,
    /// Text-Werkzeug: die Oberfläche soll den Text erfragen (Blatt steht in `page`)
    pub ask_text: Option<P>,
    /// Mehrfachleitung: markierte Anschlüsse
    pub marks: Vec<P>,
    /// Griffe der gewählten Leitungen: Punkt und Art (0 Ende oder Knick, 1 Mitte)
    pub handles: Vec<(P, u8)>,
    /// Griff unter dem Zeiger (ein Klick packt ihn)
    pub grip_hover: Option<P>,
    /// Anhaltspunkte der gewählten Geräte: Punkt und Art (0 Anschluss, 1 Rahmenecke), siehe `draw::feedback`
    pub grips: Vec<(P, u8)>,
    /// Zeiger im Auswahl-Werkzeug: `move` (lässt sich ziehen), `grip` (Griff einer Leitung), `slide-x`/`slide-y` (Stück seitlich),
    /// `link` (Feld des Schriftfelds), `locked` (gesperrt); leer: Pfeil
    pub cursor: Option<&'static str>,
    /// Feld des Schriftfelds unter dem Zeiger (Hervorhebung), siehe `draw::feedback::FormField`
    pub field: Option<crate::draw::feedback::FormField>,
    /// ein Klick auf ein Feld des Schriftfelds: dieser Befehl öffnet die Angabe (Blatt-Eigenschaften, Projektdaten, Firmenprofil)
    pub open_cmd: Option<&'static str>,
    /// ein Klick auf ein Feld, das sich direkt ändern lässt: die Oberfläche öffnet ein Eingabefeld darüber (`form.field`)
    pub edit_field: Option<crate::draw::feedback::FormField>,
    /// Reihe: Schritt und Anzahl der Kopien
    pub array: Option<(P, usize)>,
    /// Doppelklick auf einen freien Text: Objekt und Text, die Oberfläche öffnet den Änderungsdialog
    pub edit_text: Option<(kxmodel::ElementId, String)>,
    /// Doppelklick oder Strg+Klick auf einen Verweis: wohin die Ansicht springt (siehe `xlink`)
    pub goto: Option<crate::draw::xlink::Goto>,
    /// Text neben dem Zeiger: Länge und Winkel der Leitung oder die getippte Länge
    pub hint: Option<String>,
    /// Leitungswerkzeug: Marken der Vorschau (Start, Verbindungspunkt, Ende am Anschluss, Kreuzung), siehe `draw::linetool`
    pub line_marks: Vec<crate::draw::linetool::LineMark>,
    /// Auswahl-Werkzeug: Enden der Leitung und Anschlüsse des Geräts unter dem Zeiger (offen oder belegt) und eine Zeile Auskunft
    pub hover_marks: Vec<crate::draw::linetool::LineMark>,
    pub hover_text: Option<String>,
    /// die Vorschau reicht über die Seite hinaus: ein Klick oder Loslassen würde abgelehnt (Regel `OffSheet`, siehe `draw::bounds`)
    pub off_sheet: bool,
    /// nach einer Änderung: neuer Stand
    pub committed: Option<u64>,
    pub message: String,
    pub core_us: u64,
    pub flags: Option<crate::workspace::Flags>,
}

/// Leitungen, die einem verschobenen Gerät folgen (wie `msedit::sheet::wireui::follow_route`).
pub fn follow_route(a: P, c: P, axis: bool) -> Vec<P> {
    if axis {
        linemode::route(LineMode::Ortho, false, a, c, &[], 10.0)
    } else {
        vec![a, c]
    }
}

impl Workspace {
    pub fn tool(&self) -> Tool {
        self.tool.tool
    }

    pub fn set_tool(&mut self, t: Tool) {
        self.tool.cancel();
        self.tool.pipe = None;
        self.tool.typical = None;
        self.tool.tool = t;
    }

    pub fn line_mode(&self) -> LineMode {
        self.tool.line_mode
    }

    pub fn set_line_mode(&mut self, m: LineMode) {
        self.tool.line_mode = m;
    }

    pub fn grid_snap(&self) -> bool {
        self.tool.grid_snap
    }

    pub fn show_grid(&self) -> bool {
        self.tool.show_grid
    }

    pub fn set_show_grid(&mut self, on: bool) {
        self.tool.show_grid = on;
    }

    pub fn track(&self) -> bool {
        self.tool.track
    }

    pub fn set_track(&mut self, on: bool) {
        self.tool.track = on;
    }

    pub fn set_grid_snap(&mut self, on: bool) {
        self.tool.grid_snap = on;
    }

    /// Eine Eingabe des Zeigers mit Nachlauf gleich danach (Tests, Skripte). Gibt Überlagerung und gegebenenfalls den
    /// neuen Stand zurück. Die Oberfläche nimmt [`input_answer`](Self::input_answer).
    pub fn input(&mut self, ev: InputEv) -> InputOut {
        let t = Instant::now();
        let mut out = self.input_ruled(ev);
        let f = self.follow_after();
        if !f.pages.is_empty() {
            out.committed = Some(self.gen);
            out.flags = Some(self.flags());
        }
        // wie bei Befehlen (`exec_arg`): was nachgeführt wurde, steht hinter der Meldung des Werkzeugs (die Kennzeichen
        // darin sind die vor der Pfadregel)
        if !f.message.is_empty() {
            out.message = if out.message.is_empty() { f.message } else { format!("{} {}", out.message, f.message) };
        }
        out.core_us = t.elapsed().as_micros() as u64;
        out
    }

    /// Eine Eingabe des Zeigers ohne Nachlauf danach (Tempo-Plan P3): die Antwort auf das Loslassen wartet nicht auf
    /// verknüpfte Texte und Verweise, der Kern-Thread holt sie nach (`plant::follow`). Steht noch ein Nachlauf aus, läuft
    /// er vor jeder Eingabe ausser Bewegungen. `core_us` zählt alles bis zur Antwort.
    pub fn input_answer(&mut self, ev: InputEv) -> InputOut {
        let t = Instant::now();
        if !matches!(ev.kind.as_str(), "move" | "leave" | "dwell") {
            self.settle_follow();
        }
        let mut out = self.input_ruled(ev);
        out.core_us = t.elapsed().as_micros() as u64;
        out
    }

    /// Eine Eingabe unter den Regeln (Etappe E2.3c-2), für beide Wege (`input` und `input_answer`, den der Oberfläche):
    /// eine Eingabe, die eine Regel verletzt (Sperre, neben dem Blatt), ist ganz zurückgenommen, die Fachmeldung steht in
    /// der Antwort. Bewegungen legen keinen Schritt an, dort kostet die Prüfung nur den Zeiger auf die Blätter.
    fn input_ruled(&mut self, ev: InputEv) -> InputOut {
        let (page, tol) = (ev.page, ev.tol);
        let guard = self.rule_guard();
        let mut out = self.input_core(ev);
        if let Some(msg) = self.enforce(guard) {
            out.message = msg;
            out.committed = Some(self.gen);
            out.selection = self.sel_ids();
            out.flags = Some(self.flags());
            // Griffe und Anhaltspunkte wieder an der alten Stelle (nicht dort, wo der abgelehnte Schritt sie hatte)
            out.off_sheet = false;
            out.drag = None;
            // der Hover galt dem abgelehnten Stand; die nächste Bewegung bestimmt ihn neu
            out.hover.clear();
            out.hover_marks.clear();
            out.hover_text = None;
            (out.handles, out.grips) = if self.tool.tool == Tool::Select && self.sel_page == page { (self.wire_handles(tol), self.selection_grips(page)) } else { (vec![], vec![]) };
        }
        out
    }

    /// Wie [`input_answer`](Self::input_answer), für die Brücke: unveränderte grosse Felder leer (`draw::wire::InputWire`).
    /// `have` ist die Nummer der letzten Antwort, die die Oberfläche bekommen hat.
    pub fn input_wire(&mut self, ev: InputEv, have: u64) -> crate::draw::wire::InputWire {
        let out = self.input_answer(ev);
        self.input_sent.wire(out, have)
    }

    fn input_core(&mut self, ev: InputEv) -> InputOut {
        let t = Instant::now();
        let mut out = InputOut { page: ev.page, sel_page: self.sel_page, ..Default::default() };
        if self.session.is_none() {
            return out;
        }
        // nicht-endliche Koordinaten (NaN, inf) kommen nie ins Dokument: Eingabe abweisen, der laufende Vorgang bleibt
        // und keine absurd grossen (Blattkoordinaten bleiben weit unter 1e9; beim Ziehen liefen sie sonst über, das Dokument bekäme Unendliches)
        if !crate::base::num::all_finite(&[ev.x, ev.y, ev.tol]) || ev.x.abs() > 1e9 || ev.y.abs() > 1e9 {
            self.set_message("Ungültige Zeigerposition (keine endliche Zahl): Eingabe abgewiesen.");
            out.message = self.take_message();
            out.flags = Some(self.flags());
            out.core_us = t.elapsed().as_micros() as u64;
            return out;
        }
        self.prune_acquired();
        // „dwell“: der Zeiger ruht (Oberfläche, nach etwa 300 ms). Der Punkt darunter wird als Spurpunkt erworben, sonst wie „move“.
        let ev = if ev.kind == "dwell" {
            self.tool.snap_free.set(ev.alt);
            if self.tool.tool == Tool::Place {
                self.tool.place_settled = true;
            } else if self.tool.tool != Tool::Select {
                self.acquire_point(ev.page, [ev.x, ev.y], ev.tol);
            }
            InputEv { kind: "move".into(), ..ev }
        } else {
            ev
        };
        self.tool.snap_kind.set(Default::default());
        self.tool.snap_free.set(ev.alt);
        match self.tool.tool {
            Tool::Select => self.input_select(&ev, &mut out),
            Tool::Line => self.input_line(&ev, &mut out),
            Tool::Point => self.input_point(&ev, &mut out),
            Tool::Place => self.input_place(&ev, &mut out),
            Tool::Feeder => self.input_feeder(&ev, &mut out),
            Tool::Text => self.input_text(&ev, &mut out),
            Tool::Terminal => self.input_terminal(&ev, &mut out),
            Tool::Shape => self.input_shape(&ev, &mut out),
            Tool::Array => self.input_array(&ev, &mut out),
            Tool::Kit => self.input_kit(&ev, &mut out),
            Tool::Move => self.input_move(&ev, &mut out),
            Tool::Pipe => self.input_pipe(&ev, &mut out),
            Tool::Typical => self.input_typical(&ev, &mut out),
            Tool::Multi => {
                self.input_multi(&ev, &mut out);
                out.marks = self.tool.multi.clone();
            }
        }
        self.tool.snap_free.set(false);
        self.tool.place_settled = false;
        if out.snap.is_some() {
            out.snap_kind = Some(self.tool.snap_kind.get());
        }
        if self.tool.tool != Tool::Select {
            out.acquired = self.tool.acquired.iter().filter(|a| a.0 == ev.page).map(|a| a.1).collect();
        }
        // die Auswahl immer mit ihrem eigenen Blatt: über einem anderen Blatt bleibt sie, wo sie ist
        out.selection = self.sel_ids();
        out.sel_page = self.sel_page;
        if self.tool.tool == Tool::Select && self.sel_page == ev.page {
            out.handles = self.wire_handles(ev.tol);
            out.grips = self.selection_grips(ev.page);
        }
        // nach dem Loslassen: Hover und Zeiger an der Stelle gleich neu
        if self.tool.tool == Tool::Select && ev.kind == "up" {
            self.hover_after(&ev, &mut out);
        }
        // Zeiger beim Ziehen: die Auswahl verschiebt sich, ein Griff wird gezogen
        if self.tool.tool == Tool::Select && out.cursor.is_none() {
            if self.tool.wdrag.is_some() {
                out.cursor = Some("grip");
            } else if self.tool.drag.is_some() {
                out.cursor = Some("move");
            }
        }
        if let Some((p, l)) = self.auto_links() {
            out.auto_links = l;
            out.auto_page = p;
        }
        // die Vorschau zeigt schon vor dem Klick, was die Regel ablehnte (nichts neben dem Blatt)
        if out.drag.is_some() || out.place_plan.is_some() || !out.preview.is_empty() {
            out.off_sheet = self.preview_off_sheet(&out);
        }
        out.goto = self.take_goto();
        out.message = self.take_message();
        out.flags = Some(self.flags());
        out.core_us = t.elapsed().as_micros() as u64;
        out
    }

    // ---------------------------------------------------------------- Auswahl

    pub(crate) fn expand(&self, page: i64, ids: &[kxmodel::ElementId]) -> Vec<kxmodel::ElementId> {
        let v = self.session.as_ref().map(|s| s.expand_groups(page, ids)).unwrap_or_default();
        crate::plant::plcnatdraw::with_rows(self, page, v)
    }

    pub(crate) fn input_select(&mut self, ev: &InputEv, out: &mut InputOut) {
        let p = [ev.x, ev.y];
        match ev.kind.as_str() {
            "double" => {
                // SPS-Kanal-Box: Kanal wählen (Liste aller Karten), statt dem Verweis zu folgen
                if crate::plant::plcdraw::pick_box_at(self, ev) {
                    out.open_cmd = Some("plc.pick");
                } else if !self.follow_at(ev, false) && !self.edit_text_at(ev, out) {
                    self.wire_double(ev, out);
                }
            }
            // Strg+Klick: dem Verweis des Geräts folgen, sonst wie ein gewöhnlicher Klick
            "follow" => {
                if !self.follow_at(ev, true) {
                    for kind in ["down", "up"] {
                        let e = InputEv { kind: kind.into(), page: ev.page, x: ev.x, y: ev.y, tol: ev.tol, shift: ev.shift, alt: ev.alt, ctrl: ev.ctrl };
                        self.input_select(&e, out);
                    }
                }
            }
            "move" => {
                if self.tool.wdrag.is_some() {
                    self.wire_drag_move(ev, out);
                } else if let Some(dr) = &self.tool.drag {
                    let (grid, zero) = self.grid_of(dr.page);
                    let raw = [p[0] - dr.start[0], p[1] - dr.start[1]];
                    // erst nach mehr als der Fangtoleranz bewegt sich die Auswahl (ein Zittern beim Klicken verschiebt nichts)
                    let exceeded = dr.active || raw[0].hypot(raw[1]) > ev.tol;
                    let r6 = |v: f64| (v * 1e6).round() / 1e6;
                    let d = if !exceeded {
                        [0.0, 0.0]
                    } else if dr.exact || !self.snapping() {
                        raw
                    } else if let Some(a) = dr.anchor {
                        // absolut: der Bezugspunkt landet auf dem Raster, auch wenn die Auswahl schief lag
                        let t = snap_grid([a[0] + raw[0], a[1] + raw[1]], zero, grid);
                        [r6(t[0] - a[0]), r6(t[1] - a[1])]
                    } else {
                        [(raw[0] / grid).round() * grid, (raw[1] / grid).round() * grid]
                    };
                    let (page, moved) = (dr.page, dr.moved.clone());
                    // Hilfslinien: gleiche Höhe oder Flucht wie Anschlüsse anderer Geräte, Mitte eines Pfads (zieht nur ohne Alt)
                    let mut d = d;
                    if exceeded && !dr.pins.is_empty() {
                        let pins: Vec<P> = dr.pins.iter().map(|q| [q[0] + d[0], q[1] + d[1]]).collect();
                        let frame = dr.frame.map(|f| [f[0] + d[0], f[1] + d[1], f[2] + d[0], f[3] + d[1]]);
                        // ein gefangener Zielpunkt (Verschieben-Werkzeug) bleibt, wo er ist, und ein grosser Block (mehr als ein paar
                        // Geräte) folgt dem Raster: dort nur Linien zeigen, nicht ziehen
                        let own = crate::draw::align::own_set(&dr.pins);
                        let pull = !dr.exact && dr.pins.len() <= crate::draw::align::PULL_MAX_PINS;
                        let al = self.align_guides(page, &pins, frame, &own, ev.tol, pull, [raw[0] - d[0], raw[1] - d[1]]);
                        d = [r6(d[0] + al.shift[0]), r6(d[1] + al.shift[1])];
                        out.guides = al.guides;
                    }
                    let s = self.session.as_ref().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                    let plan = s.plan_move_attached(page, &moved, d, &follow_route);
                    out.drag = Some(DragOut::of_plan(d, &moved, &plan, false));
                    out.page = page;
                    if let Some(dr) = &mut self.tool.drag {
                        dr.d = d;
                        dr.active |= exceeded;
                    }
                } else if let Some((page, a, _)) = self.tool.rubber {
                    self.tool.rubber = Some((page, a, p));
                    out.page = page;
                    out.rubber = Some(([a[0], a[1], p[0], p[1]], p[0] < a[0] && crate::base::settings::crossing_select()));
                } else {
                    // der Hover zeigt, was ein Klick packte (`pick`), mit dem passenden Zeiger (siehe `draw::feedback`)
                    self.select_hover(ev, out);
                }
            }
            "down" => {
                if !ev.shift && self.wire_grab(ev) {
                    out.page = ev.page;
                    return;
                }
                let (items, grid) = self.page_hits(ev.page);
                // dieselbe Wahl wie der Hover und der Leitungsgriff (`pick`)
                let found = self.pick(ev.page, p, ev.tol).map(|x| x.0);
                let is_line = |w: &Self, o: kxmodel::ElementId| w.session.as_ref().and_then(|s| s.model(ev.page)).is_some_and(|m| m.is_line(o));
                match found {
                    Some(o) => {
                        // eine Leitung: der ganze Zug wie beim gewöhnlichen Klick (`wire_grab`), auch mit Umschalt
                        let group = if is_line(self, o) { self.session.as_ref().map(|s| s.wire_chain(ev.page, o)).unwrap_or_else(|| vec![o]) } else { self.expand(ev.page, &[o]) };
                        // ohne Umschalt genügt das getroffene Objekt: eine gemischte Auswahl (Gerät und ein Stück eines Zugs) bleibt
                        // beim Ziehen ganz; mit Umschalt schaltet die ganze Gruppe um
                        let already = self.sel_page == ev.page && if ev.shift { group.iter().all(|i| self.selection.contains(i)) } else { self.selection.contains(&o) };
                        if ev.shift {
                            let mut cur = if self.sel_page == ev.page { self.sel_ids() } else { Vec::new() };
                            if already {
                                cur.retain(|i| !group.contains(i));
                            } else {
                                for g in group {
                                    if !cur.contains(&g) {
                                        cur.push(g);
                                    }
                                }
                            }
                            self.select_ids(ev.page, cur);
                            self.tool.drag = None;
                        } else {
                            if !already {
                                self.select_ids(ev.page, group);
                            }
                            let sel = self.sel_ids();
                            let anchor = self.drag_anchor(ev.page, &sel);
                            let (pins, frame) = self.drag_pins(ev.page, &sel);
                            self.tool.drag = Some(Drag { page: ev.page, start: p, moved: sel, d: [0.0, 0.0], anchor, active: false, exact: false, pins, frame });
                        }
                    }
                    None => {
                        // ein vom Nutzer gesperrtes Objekt getroffen: merken, damit „Entsperren“ weiss, welches
                        let locked = self.locked_set(ev.page);
                        let touched = if locked.is_empty() {
                            None
                        } else {
                            let ok = |o: kxmodel::ElementId| locked.contains(&o);
                            hit_near(&items, &grid, p, ev.tol, ok)
                        };
                        self.tool.locked_click = touched.map(|o| (ev.page, self.gen, o));
                        if touched.is_some() {
                            self.set_message("Gesperrt, Entsperren: Strg+Umschalt+L");
                        }
                        if !ev.shift {
                            self.selection.clear();
                        }
                        self.tool.drag = None;
                        self.tool.rubber = Some((ev.page, p, p));
                        self.sel_page = ev.page;
                    }
                }
            }
            "up" => {
                if self.tool.wdrag.is_some() {
                    self.wire_drag_end(out);
                } else if let Some(dr) = self.tool.drag.take() {
                    out.page = dr.page;
                    if dr.d[0].abs() > 1e-9 || dr.d[1].abs() > 1e-9 {
                        self.checkpoint();
                        let s = self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                        s.move_with_wires(dr.page, &dr.moved, dr.d, &follow_route, true);
                        // die Kennungen bleiben beim Verschieben: die Auswahl auch
                        self.select_ids(dr.page, dr.moved.iter().copied());
                        self.touch(dr.page);
                        out.committed = Some(self.gen);
                        self.propose_autoconnect(dr.page);
                    }
                } else if let Some((page, a, b)) = self.tool.rubber.take() {
                    out.page = page;
                    let r = [a[0], a[1], b[0], b[1]];
                    // ein Klick (kein Rahmen) auf ein Feld des Schriftfelds öffnet seine Angabe
                    if (r[2] - r[0]).abs() <= ev.tol && (r[3] - r[1]).abs() <= ev.tol && !ev.shift {
                        if let Some(f) = self.form_field_at(page, b, ev.tol) {
                            // direkt am Feld ändern, wo es geht; sonst den Dialog öffnen
                            if f.editable {
                                out.edit_field = Some(f);
                            } else {
                                out.open_cmd = Some(f.cmd);
                            }
                        }
                    }
                    if (r[2] - r[0]).abs() > ev.tol && (r[3] - r[1]).abs() > ev.tol {
                        let items = self.page_items(page);
                        let ids = {
                            let ok = self.selectable(page);
                            // nur ganz Umschlossenes: eine Leitung, die durch den Rahmen läuft, bleibt ungewählt (Punkte und Geräte
                            // auf ihr lassen sich so allein wählen). Mit der Einstellung „kreuzend“ wie AutoCAD: von rechts nach links
                            // alles Berührte
                            let crossing = b[0] < a[0] && crate::base::settings::crossing_select();
                            in_rect(&items, r, !crossing, &ok)
                        };
                        let ids = self.expand(page, &ids);
                        if ev.shift {
                            let mut cur = if self.sel_page == page { self.sel_ids() } else { Vec::new() };
                            cur.extend(ids);
                            self.select_ids(page, cur);
                        } else {
                            self.select_ids(page, ids);
                        }
                    }
                }
            }
            _ => self.tool.cancel(),
        }
    }

    // ---------------------------------------------------------------- Leitung

    /// Weg von `a` nach `c` im gewählten Modus als Stücke.
    fn wire_route(&mut self, page: i64, a: P, c: P) -> Vec<P> {
        let (grid, _) = self.grid_of(page);
        let mode = self.tool.line_mode;
        let obstacles = if mode == LineMode::Auto {
            let items = self.page_items(page);
            self.session.as_ref().and_then(|s| s.model(page)).map(|m| device_frames(&m, &items)).unwrap_or_default()
        } else {
            vec![]
        };
        linemode::route(mode, self.tool.flip, a, c, &obstacles, grid)
    }

    fn input_line(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            "move" => {
                let from = self.tool.line_from.filter(|f| f.0 == ev.page).map(|f| f.1);
                let (c, on_pin, tr) = self.snap_track(ev.page, raw, ev.tol, from);
                out.tracks = tr;
                out.snap = Some(c);
                // Anschlüsse des Geräts nahe dem Zeiger, bevor der Fang einen packt (Alt: frei, dann nicht)
                if !ev.alt {
                    out.hover_marks = self.device_pins_near(ev.page, raw, ev.tol);
                }
                if let Some((page, a)) = self.tool.line_from {
                    if page == ev.page {
                        let path = self.wire_route(page, a, c);
                        let segs = segments_of(&path);
                        // Marken: Start, Verbindungspunkte, Kreuzungen, Ende am Anschluss (dieselbe Regel wie das Zeichnen)
                        out.line_marks = self.line_marks(page, &segs, on_pin);
                        out.preview = segs;
                        self.tool.line_cursor = raw;
                        out.hint = Some(if self.tool.line_len.is_empty() {
                            let n = path.len();
                            if n >= 2 {
                                let (len, ang) = linemode::length_angle(path[n - 2], path[n - 1]);
                                format!("{} pt, {}°", msformat::num::fmt_num((len * 10.0).round() / 10.0), msformat::num::fmt_num((ang * 10.0).round() / 10.0))
                            } else {
                                String::new()
                            }
                        } else {
                            format!("Länge {}▏ pt, Enter", self.tool.line_len)
                        });
                    }
                }
            }
            "flip" => self.tool.flip = !self.tool.flip,
            // Ziffer (0 bis 9), 10 = Komma, 11 = Rückschritt: Länge der laufenden Leitung tippen; ohne getippte Länge nimmt der
            // Rückschritt das letzte Stück der Leitung zurück
            "digit" => {
                let Some((page, _)) = self.tool.line_from else { return };
                match ev.x as u8 {
                    d @ 0..=9 => {
                        if self.tool.line_len.len() < 8 {
                            self.tool.line_len.push((b'0' + d) as char);
                        }
                    }
                    10 => {
                        if !self.tool.line_len.contains('.') {
                            if self.tool.line_len.is_empty() {
                                self.tool.line_len.push('0');
                            }
                            self.tool.line_len.push('.');
                        }
                    }
                    _ if self.tool.line_len.is_empty() => {
                        self.line_back(out);
                        self.idle_marks(out);
                        return;
                    }
                    _ => {
                        self.tool.line_len.pop();
                    }
                }
                let cur = self.tool.line_cursor;
                out.snap = Some(self.snap_point(page, cur, ev.tol).0);
                out.hint = Some(if self.tool.line_len.is_empty() { String::new() } else { format!("Länge {}▏ pt, Enter", self.tool.line_len) });
                out.page = page;
            }
            // Rückschritt als eigene Eingabe (Befehl): das letzte Stück zurücknehmen
            "back" => {
                self.tool.line_len.clear();
                self.line_back(out);
            }
            // Doppelklick beendet die Leitung: der zweite Klick hat keinen Punkt gesetzt (gleicher Ort), jetzt endet sie
            "double" => {
                if let Some((page, _)) = self.tool.line_from {
                    out.page = page;
                    self.tool.line_len.clear();
                    self.drop_double_piece(ev.tol, out);
                    self.end_line();
                    self.set_message("Leitung beendet");
                }
            }
            // Enter: getippte Länge zeichnen, sonst die Leitung beenden
            "finish" => {
                let Some((page, a)) = self.tool.line_from else { return };
                out.page = page;
                if self.tool.line_len.is_empty() {
                    self.end_line();
                    self.set_message("Leitung beendet");
                } else {
                    self.line_by_length(page, a, out);
                }
            }
            "down" => {
                let from = self.tool.line_from.filter(|f| f.0 == ev.page).map(|f| f.1);
                let (c, on_pin, _) = self.snap_track(ev.page, raw, ev.tol, from);
                if !ev.alt {
                    out.hover_marks = self.device_pins_near(ev.page, raw, ev.tol);
                }
                let kind = self.tool.snap_kind.get();
                match self.tool.line_from {
                    Some((page, a)) if page == ev.page => {
                        let path = self.wire_route(page, a, c);
                        let segs = segments_of(&path);
                        if segs.is_empty() {
                            self.note_down(raw, 0);
                            return;
                        }
                        self.checkpoint();
                        // eine Fortsetzung am Ende oder Abzweig einer bestehenden Leitung hat deren Stil
                        let style = self.tool.line_style.clone().unwrap_or_else(default_line_style);
                        let dots = crate::base::settings::auto_dots();
                        let s = self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                        for seg in &segs {
                            if dots {
                                s.add_wire(page, [seg[0], seg[1]], [seg[2], seg[3]], &style);
                            } else {
                                s.add_line(page, [seg[0], seg[1]], [seg[2], seg[3]], &style);
                            }
                        }
                        self.touch(page);
                        out.committed = Some(self.gen);
                        self.tool.line_trail.push((page, a, self.step_mark()));
                        // Ende am Anschluss beendet die Leitung, sonst geht es vom Endpunkt weiter
                        if on_pin {
                            self.end_line();
                        } else {
                            self.tool.line_from = Some((page, c));
                            let id = self.step_mark();
                            self.note_down(raw, id);
                        }
                        self.set_message(if on_pin { "Leitung am Anschluss beendet" } else { "Nächsten Punkt angeben oder Esc" });
                    }
                    _ => {
                        self.tool.line_from = Some((ev.page, c));
                        self.tool.line_begin = Some((ev.page, c));
                        self.tool.line_style = self.wire_style_at(ev.page, c, kind);
                        self.tool.line_trail.clear();
                        self.tool.line_downs.clear();
                        self.note_down(raw, 0);
                        self.set_message("Nächsten Punkt angeben (Tab: Knick wechseln, Backspace: zurück, Esc: beenden)");
                    }
                }
                out.snap = Some(c);
            }
            "cancel" => {
                self.tool.line_len.clear();
                self.end_line();
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
        // ausser bei der Bewegung (dort gehören die Marken zur Vorschau) steht der Anfang der laufenden Leitung als Ring
        if ev.kind != "move" {
            self.idle_marks(out);
        }
    }

    /// Marken ohne Vorschau: der Anfang der laufenden Leitung.
    fn idle_marks(&self, out: &mut InputOut) {
        if let Some((page, _)) = self.tool.line_from {
            out.line_marks = self.line_marks(page, &[], false);
        }
    }
}

/// Die Stücke eines Weges (ohne Stücke der Länge null).
fn segments_of(path: &[P]) -> Vec<[f64; 4]> {
    path.windows(2).filter(|w| !msproject::geom::same(w[0], w[1])).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]).collect()
}
