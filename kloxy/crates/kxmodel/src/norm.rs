//! The rule catalogue: every check of a schematic is a typed rule with an id, the clause it comes from, a default
//! severity, a scope and the kind of fix it can offer. A check finds [`Finding`]s that name their rule, so a finding is
//! traced back to its clause and the catalogue is the one list of what the app can check.
//!
//! The rules run on the model (sheets, device register, potentials), so they work the same for every store. This module
//! holds what a rule is and the list of rules; the code that finds each rule's faults lives next to the data it reads.

use crate::ElementId;

/// How serious a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    /// The word the lists show.
    pub fn word(self) -> &'static str {
        match self {
            Severity::Error => "fehler",
            Severity::Warning => "warnung",
            Severity::Info => "hinweis",
        }
    }
}

/// What a rule needs to find a fault: one sheet alone or the whole project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Sheet,
    Project,
}

/// The check command a rule belongs to: its rules run together and their findings are listed together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum Group {
    Connections,
    Designations,
    Standard,
    Texts,
    Pipes,
    Attributes,
    Devices,
    /// forms and title blocks
    Forms,
}

impl Group {
    pub const ALL: [Group; 8] = [Group::Connections, Group::Designations, Group::Standard, Group::Texts, Group::Pipes, Group::Attributes, Group::Devices, Group::Forms];

    /// The command that runs the group.
    pub fn command(self) -> &'static str {
        match self {
            Group::Connections => "check.connections",
            Group::Designations => "check.designations",
            Group::Standard => "check.standard",
            Group::Texts => "check.texts",
            Group::Pipes => "check.pipes",
            Group::Attributes => "check.attributes",
            Group::Devices => "check.devices",
            Group::Forms => "check.forms",
        }
    }

    /// The rules of the group, in catalogue order.
    pub fn rules(self) -> impl Iterator<Item = &'static Rule> {
        RULES.iter().filter(move |r| r.group == self)
    }
}

/// Where a rule's clause is known from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// the text of the norm itself
    NormText,
    /// a secondary source (a guideline, a tool's manual, a client's specification) until the norm text is at hand
    Secondary(&'static str),
    /// a rule of the company standard or of a client
    Company(&'static str),
    /// a rule of the program: no norm asks for it, it keeps the drawing or the model sound
    Own(&'static str),
}

/// The clause a rule comes from: the document, the place in it and how it is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Clause {
    pub document: &'static str,
    pub clause: &'static str,
    pub source: Source,
}

/// What kind of fix a rule can offer for its findings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FixKind {
    /// set a text
    Retext,
    /// change the look of objects
    Restyle,
    /// move devices with their wires
    Move,
    /// swap symbols by the style assignment
    SwapSymbol,
    /// switch the designation letters to a profile
    SwitchProfile,
    /// put a reference text back
    ResetReference,
    /// delete a reference text
    DeleteReference,
    /// link a principle symbol to its device
    LinkReference,
}

/// A rule of the catalogue.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub id: RuleId,
    pub group: Group,
    /// the name lists show for its findings
    pub label: &'static str,
    /// what is checked, as a sentence
    pub what: &'static str,
    /// the severity its findings have unless the finding knows better
    pub severity: Severity,
    pub scope: Scope,
    pub clause: Clause,
    pub fix: Option<FixKind>,
}

impl Rule {
    /// Whether the clause says where the rule comes from.
    pub fn has_clause(&self) -> bool {
        !self.clause.document.trim().is_empty() && !self.clause.clause.trim().is_empty()
    }
}

macro_rules! catalogue {
    ($($id:ident { $group:ident, $label:expr, $what:expr, $sev:ident, $scope:ident, ($doc:expr, $cl:expr, $src:expr), $fix:expr }),* $(,)?) => {
        /// The id of a rule.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        pub enum RuleId {
            $($id),*
        }

        /// Every rule, in the fixed order findings of different rules are listed in.
        pub const RULES: &[Rule] = &[
            $(Rule {
                id: RuleId::$id,
                group: Group::$group,
                label: $label,
                what: $what,
                severity: Severity::$sev,
                scope: Scope::$scope,
                clause: Clause { document: $doc, clause: $cl, source: $src },
                fix: $fix,
            }),*
        ];
    };
}

const EPLAN: Source = Source::Secondary("Schema-Aufbau nach Norm: Prüfregeln (Vorbild: EPLAN-Prüfläufe)");
const IEC_61082: Source = Source::Secondary("ProfiCAD, Querverweise nach EN 61082-1; UZH GA-Pflichtenheft V2024-1");
const IEC_81346: Source = Source::Secondary("Schema-Aufbau nach Norm: Referenzkennzeichnung (IHK/PAL, K+S, UZH Kennzeichnungskonzept)");
const AKS: Source = Source::Secondary("Kanton Bern AKS GA/HLKSE (2024), UZH GA-Kennzeichnungskonzept V2024-1");
const STANDARD: Source = Source::Company("Firmenstandard: Regel der Prüfung");
const COLOURS: Source = Source::Secondary("Schema-Aufbau nach Norm: Aderfarben EN 60204-1, Leiterfarben IEC 60445");
const ISO_7200: Source = Source::Secondary("Schriftfeld nach ISO 7200: Eigentümer, Sachnummer, Titel, Dokumentart, Ersteller, Genehmiger, Ausgabedatum, Revision, Blattnummer");
const DOC_KINDS: Source = Source::Secondary("Schema-Aufbau nach Norm: Dokumentarten (DCC) nach IEC 61355, Blattfolge UZH GA-Pflichtenheft V2024-1");

catalogue! {
    // connections
    ConnWireNoLength { Connections, "Leitung ohne Länge", "Eine Leitung hat gleiche Anfangs- und Endpunkte", Warning, Sheet, ("kloxy", "Zeichnung: Leitung mit Länge", Source::Own("Leitungsstück ohne Länge verbindet nichts")), None },
    ConnBranchNoJunction { Connections, "Abzweig ohne Verbindungspunkt", "Eine Leitung endet auf einer anderen, ohne verbunden zu sein", Error, Sheet, ("IEC 61082-1", "Stromlaufplan: Leiterverbindungen", EPLAN), None },
    ConnOpenWireEnd { Connections, "Offenes Leitungsende", "Eine Leitung eines Netzes mit Anschlüssen endet im Leeren", Warning, Sheet, ("IEC 61082-1", "Stromlaufplan: Leiterverbindungen", EPLAN), None },
    ConnJunctionOffWire { Connections, "Verbindungspunkt ohne Leitung", "Ein Verbindungspunkt liegt auf keiner Leitung", Warning, Sheet, ("kloxy", "Zeichnung: Verbindungspunkt auf einer Leitung", Source::Own("Verbindungspunkt ohne Leitung verbindet nichts")), None },
    ConnJunctionSuperfluous { Connections, "Verbindungspunkt ohne Abzweig", "Ein Verbindungspunkt hat weniger als drei Leitungen", Info, Sheet, ("kloxy", "Zeichnung: Verbindungspunkt nur am Abzweig", Source::Own("überflüssiger Punkt")), None },
    ConnWiresOverlap { Connections, "Leitungen übereinander", "Zwei Leitungen liegen auf derselben Achse übereinander", Warning, Sheet, ("IEC 61082-1", "Stromlaufplan: Leiterverbindungen", EPLAN), None },
    ConnShortCircuit { Connections, "Kurzschluss", "Beide Anschlüsse eines Schaltwegs oder einer Spule liegen auf derselben Leitung", Error, Sheet, ("IEC 61082-1", "Stromlaufplan: Anschlüsse eines Geräts", EPLAN), None },
    ConnPinOpen { Connections, "Anschluss nicht angeschlossen", "Ein Anschluss eines sonst verdrahteten Geräts hat keine Leitung", Info, Sheet, ("IEC 61082-1", "Stromlaufplan: Anschlüsse eines Geräts", EPLAN), None },
    ConnPotentialClash { Connections, "Verschiedene Potentiale verbunden", "Verschiedene Quellpotentiale (L1 mit N, L1 mit L2, PE) liegen im selben Netz", Error, Project, ("IEC 60445", "Kennzeichnung der Leiter und Anschlüsse: L1, L2, L3, N, PE", EPLAN), None },
    ConnBreakUnpaired { Connections, "Unterbrechungsstelle ohne Gegenstück", "Eine Unterbrechungsstelle zeigt auf keine andere und wird von keiner angezeigt", Warning, Project, ("IEC 61082-1", "Stromlaufplan: Unterbrechungsstellen", IEC_61082), None },
    ConnCoreSeveral { Connections, "Ader mehrfach", "Eine Kabelader führt mehr als einen Leiter", Warning, Project, ("IEC 81346-2", "Kabel und Adern: eine Ader je Leiter", IEC_81346), None },
    ConnCoreCableGone { Connections, "Kabel fehlt", "Ein Leiter nennt eine Ader eines Kabels, das es nicht mehr gibt", Error, Project, ("kloxy", "Kabel: Ader am Leiter", Source::Own("Kabelader am Leiter")), None },
    ConnCoreUnknown { Connections, "Ader fehlt", "Ein Leiter nennt eine Ader, die sein Kabel nicht hat", Error, Project, ("kloxy", "Kabel: Ader am Leiter", Source::Own("Kabelader am Leiter")), None },
    ConnCoreFree { Connections, "Ader frei", "Eine Ader eines verwendeten Kabels führt nichts und ist keine Reserve", Info, Project, ("kloxy", "Kabel: belegte Adern", Source::Own("Kabelader am Leiter")), None },
    ConnColourPotential { Connections, "Leiterfarbe", "Die gewählte Farbe eines Leiters oder einer Ader passt nicht zum Potential (L1 braun, L2 schwarz, L3 grau, N blau, PE grün-gelb)", Warning, Project, ("IEC 60445", "Kennzeichnung der Leiter: Farben nach Potential", COLOURS), None },
    ConnNoCore { Connections, "Leiter ohne Ader", "Ein Leiter verbindet Geräte an verschiedenen Orten ohne Kabelader", Warning, Project, ("IEC 81346-1", "Ortskennzeichen: Verbindung zwischen Orten über ein Kabel", IEC_81346), None },
    // designations
    DesignationLetters { Designations, "Kennbuchstaben", "Die Kennbuchstaben eines Geräts folgen dem Profil des Projekts", Warning, Project, ("IEC 81346-2", "Kennbuchstaben der Objekte (DIN 40719 alt, 81346-2:2009 und :2020)", IEC_81346), Some(FixKind::SwitchProfile) },
    DocOrder { Designations, "Blattfolge", "Ein Blatt steht nicht in der Blattfolge des Profils (Deckblatt, Inhalt, Pläne, Listen)", Warning, Project, ("IEC 61355-1", "Dokumentarten: Reihenfolge der Dokumente", DOC_KINDS), None },
    DocKindMissing { Designations, "Dokumentart fehlt", "Eine Dokumentart, die das Profil verlangt, hat kein Blatt im Projekt", Warning, Project, ("IEC 61355-1", "Dokumentarten: Deckblatt, Inhaltsverzeichnis, Stromlaufplan, Listen", DOC_KINDS), None },
    DocTitleField { Forms, "Schriftfeld", "Ein Feld des Schriftfelds, das das Profil verlangt, ist leer", Warning, Sheet, ("kloxy", "Schriftfeld: Felder, die das Profil verlangt", Source::Own("Schriftfeld vollständig ausgefüllt")), None },
    FormTitleMissing { Forms, "Schriftfeld unvollständig", "Dem Schriftfeld des Formulars fehlt ein Feld, das ISO 7200 verlangt", Warning, Sheet, ("ISO 7200", "Datenfelder in Schriftfeldern: Pflichtfelder", ISO_7200), None },
    // company standard
    CompanyScript { Standard, "Firmenprüfung", "Ein Prüfskript aus dem Firmenordner liefert Befunde", Error, Project, ("Firmenstandard", "Prüfskript", STANDARD), None },
    StdText { Standard, "Texte", "Schriftgrösse, Schrift und Stil der Textarten entsprechen dem Firmenstandard", Warning, Sheet, ("Firmenstandard", "Texte", STANDARD), Some(FixKind::Restyle) },
    StdWire { Standard, "Leitungen", "Strichstärke der Leitungen entspricht dem Firmenstandard", Warning, Sheet, ("Firmenstandard", "Leitungen", STANDARD), Some(FixKind::Restyle) },
    StdGrid { Standard, "Raster", "Geräte liegen im Raster des Firmenstandards", Warning, Sheet, ("Firmenstandard", "Raster", STANDARD), Some(FixKind::Move) },
    StdTerminal { Standard, "Klemmen", "Klemmen liegen auf der Klemmenlinie des Firmenstandards", Warning, Sheet, ("Firmenstandard", "Klemmen", STANDARD), Some(FixKind::Move) },
    StdTag { Standard, "Kennzeichnung", "Die Kennbuchstaben folgen dem Profil des Firmenstandards", Warning, Project, ("Firmenstandard", "Kennzeichnung", STANDARD), Some(FixKind::SwitchProfile) },
    StdSymbol { Standard, "Symbolstil", "Symbole sind die des Firmenstandards (Zuordnung alt zu neu)", Warning, Sheet, ("Firmenstandard", "Symbolstil", STANDARD), Some(FixKind::SwapSymbol) },
    StdBand { Standard, "Feldabgänge", "Feldabgänge liegen in den Bändern des Firmenstandards", Warning, Sheet, ("Firmenstandard", "Feldabgänge", STANDARD), Some(FixKind::Move) },
    // channel texts and references
    TextWrongDevice { Texts, "Falsches Gerät", "Der Datenpunkt-Text eines Kanals nennt ein anderes Gerät als das angeschlossene", Warning, Project, ("VDI 3814", "AKS: Datenpunkt-Kennzeichnung am Gerät", AKS), Some(FixKind::Retext) },
    TextDuplicate { Texts, "Doppelt", "Zwei Kanäle tragen denselben Datenpunkt-Text", Warning, Project, ("VDI 3814", "AKS: Datenpunkt-Kennzeichnung eindeutig", AKS), Some(FixKind::Retext) },
    TextNoDevice { Texts, "Kein Gerät", "Ein Kanal hat einen Datenpunkt-Text, aber kein Gerät angeschlossen", Warning, Project, ("VDI 3814", "AKS: Datenpunkt-Kennzeichnung am Gerät", AKS), None },
    TextCodeMismatch { Texts, "Kürzel passt nicht", "Das Datenpunkt-Kürzel passt nicht zum Typ des Kanals", Warning, Project, ("VDI 3814", "AKS: Datenpunkt-Funktionen (A, B, R, S, X, Y, W, Z, T, U)", AKS), None },
    TextDeviceWithoutAks { Texts, "Gerät ohne AKS", "Das angeschlossene Gerät hat keine AKS, der Text bleibt ungeprüft", Info, Project, ("VDI 3814", "AKS: Anlagen- und Aggregat-Kennzeichen", AKS), Some(FixKind::Retext) },
    TextMissing { Texts, "Text fehlt", "Ein angeschlossenes Gerät mit AKS hat keinen Datenpunkt-Text am Kanal", Info, Project, ("VDI 3814", "AKS: Datenpunkt-Kennzeichnung am Gerät", AKS), Some(FixKind::Retext) },
    RefTypedOver { Texts, "Verweis geändert", "Ein Verweistext zwischen Prinzipschema und Elektro wurde von Hand überschrieben", Warning, Project, ("UZH GA-Pflichtenheft", "Prinzipschema und Elektroschema mit gleichem BMK", Source::Secondary("Schema-Aufbau nach Norm: CH-Praxis (UZH, Kanton Bern)")), Some(FixKind::ResetReference) },
    RefPlaceWrong { Texts, "Querverweis", "Der Verweis am Kontakt oder Teilsymbol zeigt nicht auf den Ort seines Hauptsymbols (Spule)", Warning, Project, ("IEC 61082-1", "Stromlaufplan: Querverweise zwischen Spule und Kontakten", IEC_61082), None },
    RefMirrorWrong { Texts, "Kontaktspiegel", "Der Kontaktspiegel einer Spule zeigt nicht alle ihre Kontakte an ihrem Ort", Warning, Project, ("IEC 61082-1", "Stromlaufplan: Kontaktspiegel unter der Spule", IEC_61082), None },
    RefOrphan { Texts, "Verweis ohne Gegenstück", "Ein Verweistext steht an einem Gerät, dessen Prinzip-Verknüpfung nicht mehr besteht", Warning, Project, ("UZH GA-Pflichtenheft", "Prinzipschema und Elektroschema mit gleichem BMK", Source::Secondary("Schema-Aufbau nach Norm: CH-Praxis (UZH, Kanton Bern)")), Some(FixKind::DeleteReference) },
    RefDeviceGone { Texts, "Verknüpftes Gerät fehlt", "Das verknüpfte Elektro-Gerät gibt es nicht mehr", Error, Project, ("UZH GA-Pflichtenheft", "Prinzipschema und Elektroschema mit gleichem BMK", Source::Secondary("Schema-Aufbau nach Norm: CH-Praxis (UZH, Kanton Bern)")), None },
    RefSuggest { Texts, "Verknüpfung vorgeschlagen", "Ein Prinzip-Symbol ohne Verknüpfung hat das Kennzeichen eines Geräts daneben", Info, Project, ("UZH GA-Pflichtenheft", "Prinzipschema und Elektroschema mit gleichem BMK", Source::Secondary("Schema-Aufbau nach Norm: CH-Praxis (UZH, Kanton Bern)")), Some(FixKind::LinkReference) },
    // pipe network
    PipeMixedMedia { Pipes, "Rohrnetz", "Verschiedene Medien in einem Strang", Error, Sheet, ("kloxy", "Prinzipschema: ein Medium je Strang", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipeNoMedium { Pipes, "Rohrnetz", "Ein Rohr an Anschlüssen hat kein Medium", Warning, Sheet, ("kloxy", "Prinzipschema: Medium am Rohr", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipePortMedium { Pipes, "Rohrnetz", "Ein Anschluss (Vorlauf, Zuluft …) liegt an einem Rohr der anderen Art", Warning, Sheet, ("kloxy", "Prinzipschema: Anschluss passt zum Medium", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipeOpenEnd { Pipes, "Rohrnetz", "Ein Rohr endet im Leeren", Warning, Sheet, ("kloxy", "Prinzipschema: Rohr endet an einem Anschluss", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipePortFree { Pipes, "Rohrnetz", "Ein Anschluss hat kein Rohr", Info, Sheet, ("kloxy", "Prinzipschema: Anschluss mit Rohr", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipeArrowOffPipe { Pipes, "Rohrnetz", "Ein Fliesspfeil liegt auf keinem Rohr", Info, Sheet, ("kloxy", "Prinzipschema: Fliesspfeil auf dem Rohr", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipeArrowWrongWay { Pipes, "Rohrnetz", "Ein Fliesspfeil zeigt vom Eintritt weg oder zum Austritt hin", Warning, Sheet, ("kloxy", "Prinzipschema: Fliessrichtung am Anschluss", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipeArrowsOpposed { Pipes, "Rohrnetz", "Fliesspfeile in einem Strang zeigen gegeneinander", Warning, Sheet, ("kloxy", "Prinzipschema: eine Fliessrichtung je Strang", Source::Own("Plausibilität des Rohrnetzes")), None },
    PipeAggregateNoPipe { Pipes, "Rohrnetz", "Ein gezeichnetes Aggregat hat keinen Rohranschluss", Warning, Project, ("kloxy", "Prinzipschema: Aggregat des Anlagenmodells mit Rohr", Source::Own("Abgleich mit dem Anlagenmodell")), None },
    PipePumpMedia { Pipes, "Rohrnetz", "Eine Pumpe hat an den Anschlüssen verschiedene Medien", Warning, Project, ("kloxy", "Prinzipschema: eine Pumpe fördert ein Medium", Source::Own("Abgleich mit dem Anlagenmodell")), None },
    // attributes
    AttrPotentialClash { Attributes, "Potentiale", "Verschiedene Potentiale (PE auf N, L1 auf N) im selben Netz nach den Attributen der Objekte", Error, Project, ("IEC 60445", "Kennzeichnung der Leiter und Anschlüsse: L1, L2, L3, N, PE", EPLAN), None },
    AttrVoltageMix { Attributes, "Spannungen", "Potentiale verschiedener Spannung im selben Netz", Error, Project, ("kloxy", "Attribute: eine Spannung je Netz", Source::Own("Spannung der Potentiale im selben Netz")), None },
    AttrSignalMismatch { Attributes, "Signale", "Ein Signal passt nicht an den Kanal, an den es angeschlossen ist", Error, Project, ("kloxy", "Attribute: Signal passt zum Kanal", Source::Own("Signalart des Kanals")), None },
    // devices
    DevShownTwice { Devices, "Anschluss doppelt", "Derselbe Anschluss eines Geräts ist auf mehr als einer Ansicht oder zweimal am selben Symbol gezeichnet", Warning, Project, ("IEC 61082-1", "Stromlaufplan: Anschluss eines Geräts einmal gezeichnet", EPLAN), None },
    DevTagTwice { Devices, "Kennzeichen doppelt", "Zwei Geräte oder Kabel tragen dasselbe Kennzeichen in derselben Anlage und am selben Ort", Error, Project, ("IEC 81346-1", "Referenzkennzeichnung: ein Objekt, ein Kennzeichen", IEC_81346), None },
    DevContactNoCoil { Devices, "Kontakt ohne Spule", "Ein Kontakt eines Schützes oder Relais hat keine Spule, zu der er gehört", Warning, Project, ("IEC 61082-1", "Stromlaufplan: Kontakt gehört zu seiner Spule", IEC_61082), None },
    DevChannelTwice { Devices, "Kanal doppelt", "Ein Kanal einer SPS-Karte ist mehr als einmal belegt (zwei Boxen auf einer Zeile, zwei Zeilen mit derselben Adresse)", Error, Project, ("kloxy", "SPS: ein Kanal, eine Belegung", Source::Own("Kanal der Karte")), None },
    DevLoose { Devices, "Teilsymbol lose", "Ein Teilsymbol gehört zu keinem Gerät", Warning, Project, ("kloxy", "Gerät: jedes Teilsymbol gehört zu einem Gerät", Source::Own("Teilsymbol ohne Gerät und ohne Kennzeichen")), None },
    WireVoltage { Devices, "Spannung", "Ein Potential liegt über der Spannung des Anschlusses, oder AC auf einem DC-Anschluss und umgekehrt", Warning, Project, ("kloxy", "Gerätetyp: Spannung des Anschlusses", Source::Own("Anschlussdaten des Artikels")), None },
    WireRole { Devices, "Anschlussrolle", "Ein Potential passt nicht zur Rolle des Anschlusses (L auf PE, PE auf N)", Warning, Project, ("kloxy", "Gerätetyp: Rolle des Anschlusses", Source::Own("Anschlussdaten des Artikels")), None },
    WireSignal { Devices, "Signal", "Ein Signal wird vom Anschluss nicht gelesen", Warning, Project, ("kloxy", "Gerätetyp: Signalart des Anschlusses", Source::Own("Anschlussdaten des Artikels")), None },
    WireContacts { Devices, "Kontakte", "Ein Anschluss ist gezeichnet, den der Typ des Geräts nicht hat", Warning, Project, ("Prüfläufe nach EPLAN", "Mehr Kontakte als der Artikel hat", EPLAN), None },
    WireOverload { Devices, "Überlast", "Eine Einspeisung oder Sicherung speist mehr, als sie leisten kann", Warning, Project, ("kloxy", "Gerätetyp: Nennstrom der Einspeisung oder Sicherung", Source::Own("Anschlussdaten des Artikels")), None },
    DevSeat { Devices, "Steckplatz", "Karten in Steckplätzen passen zur Station", Error, Project, ("kloxy", "Station: Karte im Steckplatz", Source::Own("Steckplätze der Station")), None },
    TwinOnlyHere { Devices, "Nur in KXS", "Ein Attribut, das das EWF-Schema eines Zwillings nicht behält", Info, Project, ("kloxy", "Zwilling: was das EWF-Format nicht speichert", Source::Own("Verlust beim Zurückschreiben")), None },
    TwinDiffers { Devices, "Anders im EWF-Schema", "Ein Wert unterscheidet sich im EWF-Schema des Zwillings", Info, Project, ("kloxy", "Zwilling: gleiche Werte in beiden Formaten", Source::Own("Verlust beim Zurückschreiben")), None },
    TwinRefused { Devices, "Vom EWF-Schema abgelehnt", "Das EWF-Schema des Zwillings nimmt einen Wert nicht an", Info, Project, ("kloxy", "Zwilling: was das EWF-Format ablehnt", Source::Own("Verlust beim Zurückschreiben")), None },
}

impl RuleId {
    /// The rule of the id.
    pub fn rule(self) -> &'static Rule {
        RULES.iter().find(|r| r.id == self).expect("every id has its rule in the catalogue")
    }

    /// The name lists show for its findings.
    pub fn label(self) -> &'static str {
        self.rule().label
    }

    /// The default severity.
    pub fn severity(self) -> Severity {
        self.rule().severity
    }
}

/// One result of a rule. `objs` are the elements concerned (to select) on `page`; `fix` is the label of the button that
/// repairs this finding, when it can be repaired.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Finding {
    pub rule: RuleId,
    pub severity: Severity,
    pub page: i64,
    pub objs: Vec<ElementId>,
    /// place on the page (marker)
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<String>,
}

impl Finding {
    /// A finding with the default severity of its rule and no fix.
    pub fn new(rule: RuleId, page: i64, objs: Vec<ElementId>, at: Option<[f64; 2]>, text: impl Into<String>) -> Finding {
        Finding { rule, severity: rule.severity(), page, objs, at, text: text.into(), fix: None }
    }

    /// The same finding with another severity than the rule's default.
    pub fn with_severity(mut self, severity: Severity) -> Finding {
        self.severity = severity;
        self
    }

    /// The same finding with the label of its repair.
    pub fn with_fix(mut self, label: impl Into<String>) -> Finding {
        self.fix = Some(label.into());
        self
    }
}

#[cfg(test)]
#[path = "norm_tests.rs"]
mod tests;
