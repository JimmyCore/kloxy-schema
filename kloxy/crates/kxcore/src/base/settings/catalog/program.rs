//! The settings of the person at the program: look, drawing comfort, folders, symbol libraries and AI tasks. They live in
//! the user's settings file and never change a drawing.

use super::super::def::{Area, Kind, Level, Meta, Preview};
use super::super::setting::{CompanyField, ProjectField, Setting};
use super::{automatic, opt, opt_w, user};
use kxmodel::placing::TerminalInsert;

const THEMES: &[super::super::def::Opt] = &[opt_w("0", "System", &["system"]), opt_w("1", "Hell", &["light"]), opt_w("2", "Dunkel", &["dark"])];

pub static UI_THEME_MODE: Setting<u8> = Setting {
    meta: Meta::user("ui.theme_mode", Area::Display, Level::Basis, "Darstellung", "Helle oder dunkle Oberfläche, oder wie das System")
        .section("Oberfläche")
        .synonyms(&["Theme", "Dunkelmodus", "hell", "dunkel"])
        .words(&["theme"]),
    kind: Kind::Choice { options: THEMES },
    default: || 2,
    user: user!(ui.theme_mode),
    company: None,
    project: None,
};

pub static UI_PAPER: Setting<u8> = Setting {
    meta: Meta::user("ui.paper", Area::Display, Level::Experte, "Blattfarbe", "Farbe des Blatts auf dem Bildschirm; Druck und Datei bleiben weiss")
        .section("Oberfläche")
        .synonyms(&["Papier", "Blatt hell", "Blatt dunkel"])
        .words(&["blatt", "papier"]),
    kind: Kind::Choice { options: &[opt_w("0", "Hell", &["weiss"]), opt("1", "Dunkel"), opt_w("2", "Wie die Oberfläche", &["wie", "oberflaeche", "oberfläche"])] },
    default: || 2,
    user: user!(ui.paper),
    company: None,
    project: None,
};

pub static UI_SCROLL: Setting<String> = Setting {
    meta: Meta::user("ui.scroll", Area::Display, Level::Experte, "Scrollen", "Mit dem Mausrad fliessend scrollen oder blattweise wechseln")
        .section("Oberfläche")
        .synonyms(&["Mausrad", "Blattwechsel", "scroll"])
        .words(&["scrollen", "scroll"]),
    kind: Kind::Choice { options: &[opt("fliessend", "Fliessend"), opt("seite", "Seite")] },
    default: || "fliessend".into(),
    user: user!(ui.scroll),
    company: None,
    project: None,
};

pub static UI_SCHEME: Setting<String> = Setting {
    meta: Meta::user("ui.scheme", Area::Display, Level::Experte, "Farbschema", "Farben der Oberfläche; Dracula ist immer dunkel")
        .section("Oberfläche")
        .synonyms(&["Farben", "Oberfläche", "Dracula", "Feldbus"])
        .words(&["farbschema", "schema"]),
    kind: Kind::Choice { options: &[opt("standard", "Standard"), opt("feldbus", "Feldbus"), opt("dracula", "Dracula")] },
    default: || "standard".into(),
    user: user!(ui.scheme),
    company: None,
    project: None,
};

pub static SHEET_GRID: Setting<f64> = Setting {
    meta: Meta::user("sheet.grid", Area::Drawing, Level::Basis, "Rasterweite", "Abstand zwischen zwei Rasterpunkten auf dem Blatt")
        .section("Raster und Fang")
        .synonyms(&["Rasterabstand", "grid spacing"])
        .words(&["raster", "rasterweite"])
        .preview(Preview::Grid)
        .unit("pt"),
    kind: Kind::Number { min: 0.5, max: 500.0, presets: &[2.5, 5.0, 10.0, 12.5, 20.0, 25.0, 50.0, 100.0], automatic: Some(automatic(0.0, "Wie das Blatt")) },
    default: || 0.0,
    user: user!(sheet.grid),
    company: None,
    project: None,
};

pub static SHEET_GRID_STYLE: Setting<String> = Setting {
    meta: Meta::user("sheet.grid_style", Area::Drawing, Level::Experte, "Rasterdarstellung", "Form der Rastermarken auf dem Blatt")
        .section("Raster und Fang")
        .synonyms(&["Rasterform", "Rasterstil", "grid style"])
        .words(&["rasterform", "rasterstil"])
        .preview(Preview::Grid),
    kind: Kind::Choice { options: &[opt("punkte", "Punkte"), opt("kreuze", "Kreuze"), opt("linien", "Linien")] },
    default: || "punkte".into(),
    user: user!(sheet.grid_style),
    company: None,
    project: None,
};

pub static SHEET_CROSSHAIR: Setting<String> = Setting {
    meta: Meta::user("sheet.crosshair", Area::Drawing, Level::Experte, "Fadenkreuz", "Grösse des Fadenkreuzes in den Zeichenwerkzeugen")
        .section("Raster und Fang")
        .synonyms(&["Zeiger", "crosshair"])
        .words(&["fadenkreuz"]),
    kind: Kind::Choice { options: &[opt("klein", "Klein"), opt("ganz", "Ganz"), opt("aus", "Aus")] },
    default: || "klein".into(),
    user: user!(sheet.crosshair),
    company: None,
    project: None,
};

pub static SHEET_SNAP_RADIUS: Setting<f64> = Setting {
    meta: Meta::user("sheet.snap_radius_px", Area::Drawing, Level::Experte, "Fangradius", "Abstand zum Zeiger, in dem Anschlüsse und Leitungen gefangen werden")
        .section("Raster und Fang")
        .synonyms(&["Fangtoleranz", "snap radius"])
        .words(&["fangradius"])
        .unit("px"),
    kind: Kind::Number { min: 4.0, max: 30.0, presets: &[6.0, 8.0, 10.0, 14.0, 20.0], automatic: None },
    default: || 10.0,
    user: user!(sheet.snap_radius_px),
    company: None,
    project: None,
};

macro_rules! switch {
    ($name:ident, $key:literal, $group:ident . $field:ident, $section:literal, $level:ident, $default:expr, $label:literal, $help:literal, [$($syn:literal),*], [$($word:literal),*]) => {
        pub static $name: Setting<bool> = Setting {
            meta: Meta::user($key, Area::Drawing, Level::$level, $label, $help).section($section).synonyms(&[$($syn),*]).words(&[$($word),*]),
            kind: Kind::Switch,
            default: || $default,
            user: user!($group.$field),
            company: None,
            project: None,
        };
    };
}

switch!(
    SHEET_LOCAL_GRID,
    "sheet.local_grid",
    sheet.local_grid,
    "Raster und Fang",
    Experte,
    true,
    "Rasterfleck am Fadenkreuz",
    "Kleine Rasterpunkte um das Fadenkreuz, solange das Raster ausgeblendet ist",
    ["Raster"],
    ["rasterfleck"]
);
switch!(
    SHEET_PIN_SNAP,
    "sheet.pin_snap",
    sheet.pin_snap,
    "Raster und Fang",
    Basis,
    true,
    "An Anschlüsse fangen",
    "Der Zeiger rastet an den Anschlüssen der Geräte ein; aus: nur Raster, Leitungsenden und Punkte",
    ["Fangen", "Anschlüsse", "snap"],
    ["anschluesse", "anschlüsse", "fangen"]
);
switch!(
    SHEET_AUTO_DOTS,
    "sheet.auto_dots",
    sheet.auto_dots,
    "Bearbeiten",
    Experte,
    true,
    "Verbindungspunkte automatisch",
    "Endet eine neue Leitung an einer anderen, wird ein Verbindungspunkt gesetzt",
    ["Knotenpunkt", "Punkt", "junction"],
    ["punkte", "verbindungspunkte"]
);
switch!(
    SHEET_TRACK,
    "sheet.track",
    sheet.track,
    "Raster und Fang",
    Experte,
    true,
    "Fangspur",
    "Der Zeiger folgt waagrechten und senkrechten Spuren von Anschlüssen und Leitungsenden (F11)",
    ["Spur", "Tracking", "F11"],
    ["spur"]
);
switch!(
    SHEET_SHOW_PATHS,
    "sheet.show_paths",
    sheet.show_paths,
    "Bearbeiten",
    Experte,
    false,
    "Pfade als Hilfslinien",
    "Die Spalten des Formulars (Pfadeinteilung) als Hilfslinien zeigen",
    ["Pfadraster", "Spalten"],
    ["pfade"]
);
switch!(
    SHEET_PINS_ALWAYS,
    "sheet.pins_always",
    sheet.pins_always,
    "Bearbeiten",
    Experte,
    false,
    "Anschlusspunkte immer zeigen",
    "Alle Anschlusspunkte der Geräte dauernd anzeigen",
    ["Anschlüsse zeigen"],
    ["anschlusspunkte"]
);
switch!(
    SHEET_RETAG,
    "sheet.retag",
    sheet.retag,
    "Bearbeiten",
    Experte,
    true,
    "Kopien neu kennzeichnen",
    "Kopierte Geräte neben dem Original bekommen das nächste freie Kennzeichen",
    ["Kennzeichen", "Kopieren", "BMK"],
    ["kennzeichen"]
);
switch!(
    SHEET_CROSSING_SELECT,
    "sheet.crossing_select",
    sheet.crossing_select,
    "Bearbeiten",
    Experte,
    false,
    "Kreuzende Auswahl von rechts nach links",
    "Ein Rahmen von rechts nach links wählt auch, was er nur berührt; sonst nur, was ganz darin liegt",
    ["Rahmen", "Kreuzend"],
    ["kreuzend", "rahmen"]
);
switch!(
    SHEET_ALIGN_GUIDES,
    "sheet.align_guides",
    sheet.align_guides,
    "Bearbeiten",
    Experte,
    true,
    "Hilfslinien beim Setzen und Schieben",
    "Linien zu gleicher Höhe oder Ausrichtung mit Anschlüssen anderer Geräte",
    ["Ausrichten", "Führungslinien"],
    ["hilfslinien", "ausrichten"]
);

macro_rules! path {
    ($name:ident, $key:literal, $field:ident, $level:ident, $label:literal, $help:literal, [$($syn:literal),*], [$($word:literal),*]) => {
        pub static $name: Setting<String> = Setting {
            meta: Meta::user($key, Area::Folders, Level::$level, $label, $help).synonyms(&[$($syn),*]).words(&[$($word),*]),
            kind: Kind::Path { folder: true },
            default: String::new,
            user: user!(paths.$field),
            company: None,
            project: None,
        };
    };
}

path!(PATHS_FORMS_DIR, "paths.forms_dir", forms_dir, Experte, "Ordner der Formulare", "Leer: Ordner «Formulare» neben der Symbolbibliothek", ["Formulare", "Rahmen"], ["formulare"]);
path!(PATHS_TEMPLATE_PROJECT, "paths.template_project", template_project, Experte, "Schemavorlage", "Schema, aus dem neue Schemas entstehen", ["Vorlage", "Template"], ["vorlage"]);
path!(
    PATHS_ARTICLES_DIR,
    "paths.articles_dir",
    articles_dir,
    Experte,
    "Ordner der Artikeldaten",
    "Leer: Ordner «Artikeldaten» neben der Symbolbibliothek",
    ["Artikel", "Herstellerdaten"],
    ["artikeldaten"]
);
path!(PATHS_CATALOG_DIR, "paths.catalog_dir", catalog_dir, Experte, "Ordner des Katalogs", "Leer: Ordner «Katalog» in der Firma", ["Katalog", "Aggregate"], ["katalog"]);
path!(PATHS_MEDIA_DIR, "paths.media_dir", media_dir, Experte, "Ordner der Medientabelle", "Leer: der Firmenordner", ["Medien"], ["medien"]);
path!(
    PATHS_COMPANY_DIR,
    "paths.company_dir",
    company_dir,
    Basis,
    "Firmenordner",
    "Ordner mit Profil, Standard, Makros und Netzen der Firma; leer: der Ordner im Benutzerprofil",
    ["Firma", "Standardordner", "Netzlaufwerk"],
    ["firma"]
);

pub static PATHS_LIBRARIES: Setting<Vec<String>> = Setting {
    meta: Meta::user("paths.libraries", Area::Libraries, Level::Experte, "Symbolbibliotheken", "Ordner mit Symbolbibliotheken (.ewl); die erste ist die Standardbibliothek")
        .synonyms(&["Bibliothek", "Symbole", "ewl"])
        .words(&["bibliothek"]),
    kind: Kind::List,
    default: Vec::new,
    user: user!(paths.libraries),
    company: None,
    project: None,
};

macro_rules! role {
    ($name:ident, $key:literal, $field:ident, $label:literal, $help:literal, [$($syn:literal),*]) => {
        pub static $name: Setting<bool> = Setting {
            meta: Meta::user($key, Area::Users, Level::Experte, $label, $help).synonyms(&[$($syn),*]),
            kind: Kind::Switch,
            default: || false,
            user: user!(paths.$field),
            company: None,
            project: None,
        };
    };
}

role!(
    PATHS_CATALOG_MANAGER,
    "paths.catalog_manager",
    catalog_manager,
    "Pflegt den Firmenkatalog",
    "Aggregate, Produkte und Artikel dieser Firma dürfen hier geändert werden",
    ["Katalogpfleger", "Katalog"]
);
role!(
    PATHS_STANDARD_MANAGER,
    "paths.standard_manager",
    standard_manager,
    "Pflegt den Firmenstandard",
    "Der Firmenstandard und seine Sperren dürfen hier geändert werden",
    ["Standardpfleger", "Standard"]
);

pub static PATHS_MANAGER_NAME: Setting<String> = Setting {
    meta: Meta::user("paths.manager_name", Area::Users, Level::Experte, "Name im Änderungsprotokoll", "Der Name, unter dem Änderungen am Firmenstandard im Protokoll stehen").synonyms(&[
        "Autor",
        "Standardpfleger",
        "Protokoll",
    ]),
    kind: Kind::Text,
    default: String::new,
    user: user!(paths.manager_name),
    company: None,
    project: None,
};

pub static SYMBOLS_LIBRARIES: Setting<Vec<kxsdk::symbols::libs::LibPref>> = Setting {
    meta: Meta::user("symbols.libraries", Area::Libraries, Level::Experte, "Reihenfolge der Bibliotheken", "Reihenfolge, Name und Ein oder Aus je Symbolbibliothek")
        .synonyms(&["Bibliotheken", "Symbolbibliothek"]),
    kind: Kind::Record { name: "symbol_libraries" },
    default: Vec::new,
    user: user!(symbols.libraries),
    company: None,
    project: None,
};

pub static SYMBOLS_SHOW_DUPLICATES: Setting<bool> = Setting {
    meta: Meta::user(
        "symbols.show_duplicates",
        Area::Libraries,
        Level::Experte,
        "Fremde Symbole mit eigener Fassung zeigen",
        "Auch Symbole fremder Bibliotheken anbieten, die eine eigene Fassung haben",
    )
    .synonyms(&["Duplikate"]),
    kind: Kind::Switch,
    default: || false,
    user: user!(symbols.show_duplicates),
    company: None,
    project: None,
};

pub static SYMBOLS_FAVS: Setting<Vec<String>> = Setting {
    meta: Meta::user("symbols.favs", Area::Libraries, Level::Experte, "Favoriten", "Symbole der Favoritenleiste").hidden(),
    kind: Kind::List,
    default: Vec::new,
    user: user!(symbols.favs),
    company: None,
    project: None,
};

pub static SYMBOLS_RECENT: Setting<Vec<String>> = Setting {
    meta: Meta::user("symbols.recent", Area::Libraries, Level::Experte, "Zuletzt gesetzt", "Die zuletzt gesetzten Symbole").hidden(),
    kind: Kind::List,
    default: Vec::new,
    user: user!(symbols.recent),
    company: None,
    project: None,
};

pub static SYMBOLS_USES: Setting<std::collections::BTreeMap<String, u32>> = Setting {
    meta: Meta::user("symbols.uses", Area::Libraries, Level::Experte, "Häufigkeit der Symbole", "Wie oft ein Symbol gesetzt wurde").hidden(),
    kind: Kind::Record { name: "symbol_uses" },
    default: Default::default,
    user: user!(symbols.uses),
    company: None,
    project: None,
};

pub static TASKS_MODE: Setting<String> = Setting {
    meta: Meta::user("tasks.mode", Area::Ai, Level::Basis, "Modus neuer Aufträge", "Wie die KI neue Aufträge angeht: fragen, planen, mit Freigabe oder automatisch")
        .section("Aufträge")
        .synonyms(&["Agent", "Auftrag", "Freigabe"]),
    kind: Kind::Choice { options: &[opt("fragen", "Fragen"), opt("planen", "Planen"), opt("freigabe", "Mit Freigabe"), opt("automatisch", "Automatisch")] },
    default: || "freigabe".into(),
    user: user!(tasks.mode),
    company: None,
    project: None,
};

pub static TASKS_PLAN_MULTI: Setting<bool> = Setting {
    meta: Meta::user("tasks.plan_multi", Area::Ai, Level::Experte, "Plan bei mehreren Blättern freigeben", "Berührt ein Auftrag mehr als ein Blatt, wird zuerst der Plan freigegeben")
        .section("Aufträge")
        .synonyms(&["Plan"]),
    kind: Kind::Switch,
    default: || true,
    user: user!(tasks.plan_multi),
    company: None,
    project: None,
};

pub static TASKS_ALLOW_AUTO: Setting<bool> = Setting {
    meta: Meta::user("tasks.allow_auto", Area::Ai, Level::Experte, "Automatischen Modus erlauben", "Der automatische Modus übernimmt selbst, wenn die Prüfung besteht")
        .section("Aufträge")
        .synonyms(&["automatisch"]),
    kind: Kind::Switch,
    default: || true,
    user: user!(tasks.allow_auto),
    company: None,
    project: None,
};

pub static TASKS_COST_LIMIT: Setting<f64> = Setting {
    meta: Meta::user("tasks.cost_limit", Area::Ai, Level::Basis, "Kostengrenze je Auftrag", "Höchste Kosten eines Auftrags in Dollar; 0 ohne Grenze")
        .section("Aufträge")
        .synonyms(&["Kosten", "Limit", "Budget"])
        .unit("$"),
    kind: Kind::Number { min: 0.0, max: 1000.0, presets: &[0.0, 1.0, 2.0, 5.0, 10.0], automatic: None },
    default: || 2.0,
    user: user!(tasks.cost_limit),
    company: None,
    project: None,
};

pub static TASKS_DAY_LIMIT: Setting<f64> = Setting {
    meta: Meta::user("tasks.day_limit", Area::Ai, Level::Experte, "Tagesgrenze", "Höchste Kosten aller Aufträge pro Tag in Dollar; 0 ohne Grenze")
        .section("Aufträge")
        .synonyms(&["Kosten", "Limit", "Budget"])
        .unit("$"),
    kind: Kind::Number { min: 0.0, max: 10000.0, presets: &[0.0, 10.0, 20.0, 50.0], automatic: None },
    default: || 0.0,
    user: user!(tasks.day_limit),
    company: None,
    project: None,
};

pub static TASKS_NOTIFY: Setting<bool> = Setting {
    meta: Meta::user("tasks.notify", Area::Ai, Level::Experte, "Meldung bei fertigem Auftrag", "Windows-Meldung, wenn ein Auftrag fertig ist oder etwas braucht und das Fenster nicht vorn ist")
        .section("Aufträge")
        .synonyms(&["Benachrichtigung", "Notification"]),
    kind: Kind::Switch,
    default: || true,
    user: user!(tasks.notify),
    company: None,
    project: None,
};

pub static NUMBERING_TERMINAL_INSERT: Setting<TerminalInsert> = Setting {
    meta: Meta::firm("numbering.terminal_insert", Area::Tagging, Level::Experte, "Eingefügte Klemme", "Nummer einer neuen Klemme zwischen zwei Klemmen derselben Leiste").synonyms(&[
        "Klemmennummer",
        "Zwischennummer",
        "terminal numbering",
    ]),
    kind: Kind::Choice { options: &[opt("next", "Nächste freie Nummer"), opt("between", "Zwischennummer (4.1)")] },
    default: || TerminalInsert::Next,
    user: None,
    company: Some(CompanyField::Standard { get: |s| s.terminal_insert, set: |s, v| s.terminal_insert = v }),
    project: Some(ProjectField::Doc { get: |d| d.numbering_project_value(), set: |w, v| w.set_numbering_project_value(v) }),
};
