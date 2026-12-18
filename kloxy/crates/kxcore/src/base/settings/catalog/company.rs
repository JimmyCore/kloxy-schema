//! The company's settings: its profile (name, logo, form, templates) and the rules of its standard. They live in the
//! files of the company folder; a rule is checked against the company's values only.

use super::super::aks::AksSetting;
use super::super::def::{Area, Kind, Level, Meta, Preview, Scope, Touch};
use super::super::setting::{CompanyField, ProjectField, Setting};
use super::super::sheets::{dccs_of, forms_of, set_dccs, set_forms};
use super::opt;
use kxsdk::api::project::sidecar::Attribute;
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::{Standard, TextStyle};
use kxsdk::api::standard::sheet_layout::Aufbau;
use kxsdk::api::symbols::labels::{self, LabelTemplate};
use kxsdk::api::symbols::style::StyleMap;
use kxsdk::api::wiring::feeder::Bands;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A field of the company profile that always has a value.
macro_rules! profile_field {
    ($f:ident) => {
        Some(CompanyField::Profile { get: |p| Some(p.$f.clone()), set: |p, v| p.$f = v.unwrap_or_else(|| CompanyProfile::default().$f) })
    };
}

/// A field of the company standard that always has a value.
macro_rules! rule_field {
    ($f:ident) => {
        Some(CompanyField::Standard { get: |s| Some(s.$f.clone()), set: |s, v| s.$f = v.unwrap_or_else(|| Standard::default().$f) })
    };
}

const COMPANY_ONLY: &[Scope] = &[Scope::Company];

pub static COMPANY_ATTRIBUTES: Setting<Vec<Attribute>> = Setting {
    meta: Meta::firm("company.attributes", Area::Company, Level::Basis, "Firmentexte", "Name, Adresse, Telefon und Web der Firma für die Schriftfelder")
        .section("Firmentexte")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Firma", "Adresse", "Telefon", "Kontakt", "Anschrift"]),
    kind: Kind::Record { name: "attributes" },
    default: || CompanyProfile::default().attributes,
    user: None,
    company: profile_field!(attributes),
    project: None,
};

pub static COMPANY_LOGO_LINES: Setting<Vec<String>> = Setting {
    meta: Meta::firm("company.logo_lines", Area::Company, Level::Experte, "Textlogo", "Die Zeilen des Logos, wenn es kein Bild gibt")
        .section("Logo")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Logo", "Firmenname"]),
    kind: Kind::List,
    default: Vec::new,
    user: None,
    company: profile_field!(logo_lines),
    project: None,
};

pub static COMPANY_LOGO_SIZE: Setting<f64> = Setting {
    meta: Meta::firm("company.logo_size", Area::Company, Level::Experte, "Schriftgrösse des Logos", "Grösse des Textlogos").section("Logo").scopes(COMPANY_ONLY).unlockable().unit("pt"),
    kind: Kind::Number { min: 6.0, max: 200.0, presets: &[18.0, 24.0, 36.0], automatic: None },
    default: || CompanyProfile::default().logo_size,
    user: None,
    company: profile_field!(logo_size),
    project: None,
};

pub static COMPANY_LOGO_BOLD: Setting<bool> = Setting {
    meta: Meta::firm("company.logo_bold", Area::Company, Level::Experte, "Textlogo fett", "Das Textlogo in Fettschrift").section("Logo").scopes(COMPANY_ONLY).unlockable(),
    kind: Kind::Switch,
    default: || CompanyProfile::default().logo_bold,
    user: None,
    company: profile_field!(logo_bold),
    project: None,
};

pub static COMPANY_LOGO_IMAGE: Setting<String> = Setting {
    meta: Meta::firm("company.logo_image", Area::Company, Level::Basis, "Logo als Bild", "PNG-Datei im Firmenordner; hat Vorrang vor dem Textlogo")
        .section("Logo")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Logo", "Bild"]),
    kind: Kind::Path { folder: false },
    default: String::new,
    user: None,
    company: Some(CompanyField::Profile { get: |p| p.logo_image.clone(), set: |p, v| p.logo_image = v.filter(|f| !f.trim().is_empty()) }),
    project: None,
};

pub static SHEETS_FORM: Setting<PathBuf> = Setting {
    meta: Meta::firm("sheets.form", Area::Sheets, Level::Basis, "Standardformular", "Formular für neue Blätter (Schriftfeld und Rahmen)").scopes(COMPANY_ONLY).unlockable().synonyms(&[
        "Schriftfeld",
        "Vorlage",
        "Rahmen",
        "Titelblock",
    ]),
    kind: Kind::Path { folder: false },
    default: PathBuf::new,
    user: None,
    company: Some(CompanyField::Profile { get: |p| p.form.clone(), set: |p, v| p.form = v.filter(|f| !f.as_os_str().is_empty()) }),
    project: None,
};

pub static SHEETS_TYPE_FORMS: Setting<BTreeMap<String, PathBuf>> = Setting {
    meta: Meta::firm(
        "sheets.type_forms",
        Area::Sheets,
        Level::Basis,
        "Formular je Blattart",
        "Welches Formular ein neues Blatt einer Art bekommt (Deckblatt, Inhalt, Stromlauf, Klemmenplan …); ohne Eintrag gilt das Standardformular",
    )
    .scopes(COMPANY_ONLY)
    .unlockable()
    .synonyms(&["Formular", "Schriftfeld", "Blattart", "Deckblatt", "Vorlage"]),
    kind: Kind::Record { name: "sheet_type_forms" },
    default: BTreeMap::new,
    user: None,
    company: Some(CompanyField::Profile { get: |p| Some(forms_of(p)), set: set_forms }),
    project: None,
};

pub static SHEETS_TYPE_DCCS: Setting<BTreeMap<String, String>> = Setting {
    meta: Meta::firm(
        "sheets.type_dccs",
        Area::Sheets,
        Level::Experte,
        "Dokumentenart je Blattart",
        "Der Code der Dokumentenart (IEC 61355-1), den ein Blatt der Art vorschlägt; ohne Eintrag gilt der übliche",
    )
    .scopes(COMPANY_ONLY)
    .unlockable()
    .synonyms(&["DCC", "Dokumentart", "61355", "&EFS", "Blattart"]),
    kind: Kind::Record { name: "sheet_type_dccs" },
    default: BTreeMap::new,
    user: None,
    company: Some(CompanyField::Profile { get: |p| Some(dccs_of(p)), set: set_dccs }),
    project: None,
};

pub static COMPANY_AUTO_APPLY: Setting<bool> = Setting {
    meta: Meta::firm("company.auto_apply", Area::Company, Level::Experte, "Firmentexte beim Speichern setzen", "Logo und Firmentexte beim Speichern eines Schemas in die Blätter schreiben")
        .section("Firmentexte")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["automatisch"]),
    kind: Kind::Switch,
    default: || CompanyProfile::default().auto_apply,
    user: None,
    company: profile_field!(auto_apply),
    project: None,
};

pub static SYMBOLS_LABEL_TEMPLATES: Setting<Vec<LabelTemplate>> = Setting {
    meta: Meta::firm("symbols.label_templates", Area::Style, Level::Experte, "Beschriftungsvorlagen", "Welche Texte ein Symbol beim Setzen bekommt und wo sie stehen")
        .section("Beschriftung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Beschriftung", "Textgruppe", "Vorlage"]),
    kind: Kind::Record { name: "label_templates" },
    default: labels::starter_templates,
    user: None,
    company: Some(CompanyField::Profile { get: |p| p.labels.clone(), set: |p, v| p.labels = v }),
    project: None,
};

pub static PRINCIPLE_TEMPLATES: Setting<Vec<kxsdk::api::principle::label::PrincipleTemplate>> = Setting {
    meta: Meta::firm("principle.templates", Area::Style, Level::Experte, "Textgruppen im Prinzipschema", "Welche Texte ein Prinzipsymbol zeigt und in welcher Reihenfolge")
        .section("Prinzipschema")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Prinzipschema", "Beschriftung"]),
    kind: Kind::Record { name: "principle_templates" },
    default: kxsdk::api::principle::label::starter_templates,
    user: None,
    company: Some(CompanyField::Profile { get: |p| p.princ_templates.clone(), set: |p, v| p.princ_templates = v }),
    project: None,
};

// ------------------------------------------------------------------------------------------------ rules of the standard

pub static CHECKS_TEXTS: Setting<bool> = Setting {
    meta: Meta::firm("checks.texts", Area::Checks, Level::Experte, "Texte prüfen", "Schriftgrösse, Schrift und Fettschrift der Gerätetexte gegen die Vorgaben prüfen")
        .section("Zeichnung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Schrift", "Standardprüfung"]),
    kind: Kind::Switch,
    default: || Standard::default().check_texts,
    user: None,
    company: rule_field!(check_texts),
    project: None,
};

pub static CHECKS_WIRES: Setting<bool> = Setting {
    meta: Meta::firm("checks.wires", Area::Checks, Level::Experte, "Leitungen prüfen", "Strichstärke der Leitungen prüfen")
        .section("Zeichnung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Strichstärke", "Standardprüfung"]),
    kind: Kind::Switch,
    default: || Standard::default().check_wires,
    user: None,
    company: rule_field!(check_wires),
    project: None,
};

pub static CHECKS_GRID: Setting<bool> = Setting {
    meta: Meta::firm("checks.grid", Area::Checks, Level::Experte, "Raster prüfen", "Anschlusspunkte der Geräte auf dem Raster prüfen")
        .section("Zeichnung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Standardprüfung"]),
    kind: Kind::Switch,
    default: || Standard::default().check_grid,
    user: None,
    company: rule_field!(check_grid),
    project: None,
};

pub static CHECKS_TERMINALS: Setting<bool> = Setting {
    meta: Meta::firm("checks.terminals", Area::Checks, Level::Experte, "Klemmenlinie prüfen", "Klemmen auf einer Linie prüfen")
        .section("Zeichnung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Klemmen", "Standardprüfung"]),
    kind: Kind::Switch,
    default: || Standard::default().check_terminals,
    user: None,
    company: rule_field!(check_terminals),
    project: None,
};

pub static CHECKS_BANDS: Setting<bool> = Setting {
    meta: Meta::firm("checks.bands", Area::Checks, Level::Experte, "Bänder prüfen", "Kabel und Feldgeräte im festen Abstand unter der Klemmenlinie prüfen")
        .section("Zeichnung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Feldgeräte", "Kabel", "Standardprüfung"]),
    kind: Kind::Switch,
    default: || Standard::default().check_bands,
    user: None,
    company: rule_field!(check_bands),
    project: None,
};

pub static CHECKS_TAGS: Setting<bool> = Setting {
    meta: Meta::firm("checks.tags", Area::Checks, Level::Experte, "Kennzeichen prüfen", "Kennbuchstaben der Geräte gegen das gewählte Profil prüfen")
        .section("Zeichnung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["BMK", "Kennbuchstabe", "Standardprüfung"]),
    kind: Kind::Switch,
    default: || Standard::default().check_tags,
    user: None,
    company: rule_field!(check_tags),
    project: None,
};

pub static CHECKS_SYMBOLS: Setting<bool> = Setting {
    meta: Meta::firm("checks.symbols", Area::Checks, Level::Experte, "Symbolstil prüfen", "Alte Symbole gegen die der Firma tauschen, wenn die Anschlüsse gleich sind")
        .section("Zeichnung")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Symbole tauschen", "Standardprüfung"]),
    kind: Kind::Switch,
    default: || Standard::default().check_symbols,
    user: None,
    company: rule_field!(check_symbols),
    project: None,
};

pub static STANDARD_TEXTS: Setting<Vec<TextStyle>> = Setting {
    meta: Meta::firm("standard.texts", Area::Style, Level::Experte, "Textstile", "Sollwerte der Gerätetexte: Grösse, Schrift, Fettschrift je Textart")
        .section("Texte und Linien")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Schriftgrösse", "Schrift", "Font"]),
    kind: Kind::Record { name: "text_styles" },
    default: || Standard::default().texts,
    user: None,
    company: rule_field!(texts),
    project: None,
};

pub static NEW_SCHEMATIC_FORMAT: Setting<String> = Setting {
    meta: Meta::firm("standard.new_schematic_format", Area::Company, Level::Basis, "Format neuer Schemas", "Vorgabe für neue Schemas und das erste Schema eines Projekts").scopes(COMPANY_ONLY),
    kind: Kind::Choice { options: &[opt("kloxy", "KXS"), opt("ewf", "EWF")] },
    default: || Standard::default().new_schematic_format,
    user: None,
    company: rule_field!(new_schematic_format),
    project: None,
};

pub static STANDARD_WIRE_WIDTH: Setting<f64> = Setting {
    meta: Meta::firm("standard.wire_width", Area::Style, Level::Experte, "Strichstärke der Leitungen", "Mindestens 1 pt, sonst zählt EWF die Linie nicht als Leitung")
        .section("Texte und Linien")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .unit("pt")
        .preview(Preview::Wire)
        .synonyms(&["Linienbreite", "Leitungsstärke"]),
    kind: Kind::Number { min: 1.0, max: 10.0, presets: &[1.0, 1.5, 2.0], automatic: None },
    default: || Standard::default().wire_width,
    user: None,
    company: rule_field!(wire_width),
    project: None,
};

pub static STANDARD_PIN_GRID: Setting<f64> = Setting {
    meta: Meta::firm("standard.pin_grid", Area::Style, Level::Experte, "Raster der Anschlusspunkte", "Raster, auf dem die Anschlusspunkte der Geräte liegen")
        .section("Texte und Linien")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .unit("pt")
        .preview(Preview::Pins)
        .synonyms(&["Raster", "Anschlussraster"]),
    kind: Kind::Number { min: 1.0, max: 100.0, presets: &[5.0, 10.0, 20.0], automatic: None },
    default: || Standard::default().grid,
    user: None,
    company: rule_field!(grid),
    project: None,
};

pub static STANDARD_TERMINAL_TOLERANCE: Setting<f64> = Setting {
    meta: Meta::firm("standard.terminal_tolerance", Area::Style, Level::Experte, "Klemmentoleranz", "Grösster Versatz, der noch als neben der Linie gilt; mehr ist eine eigene Reihe")
        .section("Texte und Linien")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .unit("pt")
        .synonyms(&["Klemmen", "Versatz"]),
    kind: Kind::Number { min: 1.0, max: 200.0, presets: &[10.0, 20.0, 40.0], automatic: None },
    default: || Standard::default().terminal_tolerance,
    user: None,
    company: rule_field!(terminal_tolerance),
    project: None,
};

pub static STANDARD_BANDS: Setting<Bands> = Setting {
    meta: Meta::firm("standard.bands", Area::Style, Level::Experte, "Abstände der Feldbänder", "Abstand von Kabel und Feldgerät unter der Klemmenlinie")
        .section("Texte und Linien")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Feldbänder", "Kabelabstand", "Geräteabstand"]),
    kind: Kind::Record { name: "bands" },
    default: || Standard::default().bands,
    user: None,
    company: rule_field!(bands),
    project: None,
};

const PROFILES: &[super::super::def::Opt] = &[opt("din40719", "Einzelbuchstaben nach DIN 40719"), opt("81346-2009", "IEC 81346-2:2009"), opt("81346-2020", "IEC 81346-2:2020")];

pub static STANDARD_TAG_PROFILE: Setting<String> = Setting {
    meta: Meta::firm("standard.tag_profile", Area::Tagging, Level::Basis, "Kennbuchstaben", "Welche Tabelle der Kennbuchstaben für Betriebsmittel gilt; im Projekt stellt sie alle Kennzeichen um")
        .touches(Touch::Letters)
        .synonyms(&["BMK", "81346", "DIN 40719", "Kennzeichnung", "Profil"]),
    kind: Kind::Choice { options: PROFILES },
    default: || Standard::default().tag_profile,
    user: None,
    company: rule_field!(tag_profile),
    project: Some(ProjectField::Doc {
        get: |d| d.has_project().then(|| d.tag_profile()),
        set: |w, v| {
            let out = w.designation_apply(&v.unwrap_or_else(|| Standard::default().tag_profile));
            if out.ok {
                Ok(out.message)
            } else {
                Err(out.message)
            }
        },
    }),
};

pub static STANDARD_SYMBOL_MAP: Setting<Vec<StyleMap>> = Setting {
    meta: Meta::firm("standard.symbol_map", Area::Symbols, Level::Experte, "Symbole tauschen", "Welches alte Symbol durch welches der Firma ersetzt wird")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Symbolstil", "Zuordnung"]),
    kind: Kind::Record { name: "symbol_map" },
    default: || Standard::default().symbol_map,
    user: None,
    company: rule_field!(symbol_map),
    project: None,
};

pub static STANDARD_SYMBOL_ROLES: Setting<BTreeMap<String, String>> = Setting {
    meta: Meta::firm("standard.symbol_roles", Area::Symbols, Level::Experte, "Symbole je Rolle", "Welches Symbol die Firma für eine Rolle nimmt, wo es vom Standard abweicht")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Rolle", "Symbol"]),
    kind: Kind::Record { name: "symbol_roles" },
    default: BTreeMap::new,
    user: None,
    company: rule_field!(symbol_roles),
    project: None,
};

pub static STANDARD_SYMBOL_SCALES: Setting<BTreeMap<String, u32>> = Setting {
    meta: Meta::firm(
        "standard.symbol_scales",
        Area::Symbols,
        Level::Experte,
        "Grösse je Rolle",
        "In welcher Grösse ein Symbol der Rolle gesetzt wird (in % der Bibliothek), wo die Firma es grösser oder kleiner zeichnet",
    )
    .scopes(COMPANY_ONLY)
    .unlockable()
    .synonyms(&["Grösse", "Skalierung", "Rolle", "Symbol"]),
    kind: Kind::Record { name: "symbol_scales" },
    default: BTreeMap::new,
    user: None,
    company: rule_field!(symbol_scales),
    project: None,
};

pub static STANDARD_FOLDERS: Setting<Vec<String>> = Setting {
    meta: Meta::firm("standard.folders", Area::Sheets, Level::Experte, "Ordnerstruktur neuer Projekte", "Die Ordner, die ein neues Projekt bekommt")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Ordner", "Projektordner"]),
    kind: Kind::List,
    default: || Standard::default().folders,
    user: None,
    company: rule_field!(folders),
    project: None,
};

pub static STANDARD_LAYOUT: Setting<Aufbau> = Setting {
    meta: Meta::firm("standard.layout", Area::Sheets, Level::Experte, "Blattaufbau", "Höhe der Bänder auf dem Blatt, wo noch keine Stromlaufblätter da sind (aus einem guten Schema gelernt)")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Aufbau", "Bänder", "Schienen"]),
    kind: Kind::Record { name: "layout" },
    default: Aufbau::default,
    user: None,
    company: Some(CompanyField::Standard { get: |s| s.layout.clone(), set: |s, v| s.layout = v }),
    project: None,
};

pub static CATALOG_SIGNAL_KINDS: Setting<Vec<String>> = Setting {
    meta: Meta::firm("catalog.signal_kinds", Area::Automation, Level::Experte, "Signalarten im Katalog", "Die Signalarten, die das Produktformular zur Wahl anbietet; freier Text bleibt möglich")
        .section("Katalog")
        .scopes(COMPANY_ONLY)
        .unlockable()
        .synonyms(&["Signal", "Fühler", "Pt1000", "0-10 V", "Produkt"]),
    kind: Kind::List,
    default: || kxcatalog::SIGNALS.iter().map(|s| s.to_string()).collect(),
    user: None,
    company: Some(CompanyField::Own),
    project: None,
};

pub static CHANNELS_AKS: Setting<AksSetting> = Setting {
    meta: Meta::firm(
        "channels.aks",
        Area::Automation,
        Level::Experte,
        "AKS-Adressen",
        "Trennzeichen der Ebenen und die Codes der Datenpunkte mit der Kanalart, zu der sie gehören (MW, BM, SM, SB, SW)",
    )
    .section("Kanäle")
    .synonyms(&["AKS", "Datenpunkt", "Kanaltext", "Kennzeichen Kanton Bern", "MW", "Adresse"]),
    kind: Kind::Record { name: "aks" },
    default: AksSetting::default,
    user: None,
    company: Some(CompanyField::Own),
    project: Some(ProjectField::Own),
};
