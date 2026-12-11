//! Companies and people from files: vCard (`.vcf`, from Outlook or a phone), CSV and Excel with a header row. The
//! result is a book without keys, taken in with [`super::AddressBook::merge`].

use super::{AddressBook, BookCompany, BookPerson};
use crate::{Address, Company};

/// Reads a file by its name: `.vcf` as vCard, everything else as a table (CSV, TSV, Excel; the first sheet with a
/// header the import knows).
pub fn read_file(name: &str, bytes: &[u8]) -> Result<AddressBook, String> {
    if name.to_lowercase().ends_with(".vcf") {
        let book = from_vcard(&kxcatalog::import::decode_text(bytes));
        return if book.companies.is_empty() { Err("In der Datei steht keine vCard (BEGIN:VCARD).".into()) } else { Ok(book) };
    }
    let sheets = kxcatalog::import::read_sheets(name, bytes)?;
    let mut last = None;
    for s in &sheets {
        match from_rows(&s.rows) {
            Ok(b) => return Ok(b),
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap_or_else(|| "Die Datei ist leer.".into()))
}

/// vCards (2.1, 3.0, 4.0): one company per organisation (`ORG`), its people from `FN`/`N`; a card without `ORG` is a
/// company of its own (a single trader).
pub fn from_vcard(text: &str) -> AddressBook {
    let mut book = AddressBook::default();
    for card in cards(text) {
        let get = |k: &str| card.iter().find(|p| p.name == k).map(|p| p.value.clone()).unwrap_or_default();
        let org = get("ORG").split(';').next().unwrap_or_default().trim().to_string();
        let name = {
            let fn_ = get("FN");
            if fn_.trim().is_empty() {
                // N: family;given;additional;prefix;suffix
                let n = get("N");
                let n: Vec<&str> = n.split(';').map(str::trim).collect();
                [n.get(1).copied().unwrap_or(""), n.first().copied().unwrap_or("")].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ")
            } else {
                fn_.trim().to_string()
            }
        };
        if org.is_empty() && name.is_empty() {
            continue;
        }
        let mail = work_first(&card, "EMAIL").unwrap_or_default();
        let phone = work_first(&card, "TEL").unwrap_or_default();
        let person = BookPerson { name: name.clone(), function: get("TITLE").trim().to_string(), email: mail.clone(), phone: phone.clone(), ..BookPerson::default() };
        let address = work_first(&card, "ADR").map(|a| adr(&a)).unwrap_or_default();
        let company_name = if org.is_empty() { name.clone() } else { org };
        let i = match book.companies.iter().position(|c| c.company.name.eq_ignore_ascii_case(&company_name)) {
            Some(i) => i,
            None => {
                let web = get("URL").trim().to_string();
                // without an organisation the card is the company: its phone and e-mail are the company's
                let (cphone, cmail) = if card.iter().any(|p| p.name == "ORG") { (String::new(), String::new()) } else { (phone.clone(), mail.clone()) };
                book.companies.push(BookCompany { company: Company { name: company_name, address, web, phone: cphone, email: cmail, ..Company::default() }, ..BookCompany::default() });
                book.companies.len() - 1
            }
        };
        if !name.is_empty() && !book.companies[i].people.iter().any(|p| p.name == name) {
            book.companies[i].people.push(person);
        }
    }
    book
}

/// One property of a vCard: name and parameters in capitals (`TEL`, `TYPE=WORK,VOICE`), the value unescaped.
struct Prop {
    name: String,
    params: String,
    value: String,
}

/// The value of property `key`: the one marked as work first, else the first.
fn work_first(card: &[Prop], key: &str) -> Option<String> {
    let all: Vec<&Prop> = card.iter().filter(|p| p.name == key && !p.value.trim().is_empty()).collect();
    all.iter().find(|p| p.params.contains("WORK")).or(all.first()).map(|p| p.value.trim().to_string())
}

/// `ADR`: post box;extended;street;place;region;postcode;country.
fn adr(v: &str) -> Address {
    let p: Vec<&str> = v.split(';').map(str::trim).collect();
    let at = |i: usize| p.get(i).copied().unwrap_or("").to_string();
    Address { street: at(2), place: at(3), region: at(4), postcode: at(5), country: country_code(&at(6)) }
}

/// `Schweiz`, `Switzerland`, `CH` → `CH`; unknown names stay.
pub(crate) fn country_code(s: &str) -> String {
    match s.trim().to_lowercase().as_str() {
        "schweiz" | "switzerland" | "suisse" | "svizzera" | "ch" => "CH".into(),
        "deutschland" | "germany" | "de" => "DE".into(),
        "österreich" | "austria" | "at" => "AT".into(),
        "liechtenstein" | "li" => "LI".into(),
        "frankreich" | "france" | "fr" => "FR".into(),
        "italien" | "italy" | "italia" | "it" => "IT".into(),
        _ => s.trim().to_string(),
    }
}

/// The cards of a vCard file, lines unfolded.
fn cards(text: &str) -> Vec<Vec<Prop>> {
    // unfold: a line starting with a space or tab continues the one before
    let mut lines: Vec<String> = Vec::new();
    for l in text.replace("\r\n", "\n").split('\n') {
        match l.strip_prefix(' ').or_else(|| l.strip_prefix('\t')) {
            Some(rest) if !lines.is_empty() => lines.last_mut().expect("not empty").push_str(rest),
            _ => lines.push(l.to_string()),
        }
    }
    let mut out = Vec::new();
    let mut card: Option<Vec<Prop>> = None;
    for l in lines {
        let Some((head, value)) = l.split_once(':') else { continue };
        // `item1.TEL;TYPE=WORK` → `TEL`
        let (name, params) = head.split_once(';').unwrap_or((head, ""));
        let name = name.rsplit('.').next().unwrap_or("").trim().to_uppercase();
        match (name.as_str(), value.trim().to_uppercase().as_str()) {
            ("BEGIN", "VCARD") => card = Some(Vec::new()),
            ("END", "VCARD") => out.extend(card.take()),
            _ => {
                if let Some(c) = card.as_mut() {
                    c.push(Prop { name, params: params.to_uppercase(), value: unescape(value) });
                }
            }
        }
    }
    out
}

fn unescape(v: &str) -> String {
    v.replace("\\n", "\n").replace("\\N", "\n").replace("\\,", ",").replace("\\;", "\u{1}").replace("\\\\", "\\").replace('\u{1}', "\\;")
}

/// The columns the table import knows, by the header names it accepts (case and spaces ignored).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Col {
    Name,
    LegalForm,
    Uid,
    Street,
    Postcode,
    Place,
    Region,
    Country,
    Phone,
    Email,
    Web,
    Iban,
    Erp,
    Person,
    Function,
    PersonEmail,
    PersonPhone,
}

const HEADERS: &[(Col, &[&str])] = &[
    (Col::Name, &["firma", "firmenname", "name", "company", "unternehmen", "organisation", "organization"]),
    (Col::LegalForm, &["rechtsform", "legalform"]),
    (Col::Uid, &["uid", "uid-nr", "uid-nummer", "mwst-nr", "mwst", "ust-id", "vat"]),
    (Col::Street, &["strasse", "straße", "adresse", "street", "address"]),
    (Col::Postcode, &["plz", "postleitzahl", "zip", "postcode"]),
    (Col::Place, &["ort", "stadt", "city", "place"]),
    (Col::Region, &["kanton", "region", "bundesland", "state"]),
    (Col::Country, &["land", "country"]),
    (Col::Phone, &["telefon", "tel", "phone", "telefonfirma"]),
    (Col::Email, &["e-mail", "email", "mail"]),
    (Col::Web, &["web", "internet", "website", "homepage", "url"]),
    (Col::Iban, &["iban"]),
    (Col::Erp, &["kundennummer", "kundennr", "lieferantennummer", "erp", "erp-nummer", "debitor", "kreditor"]),
    (Col::Person, &["kontakt", "kontaktperson", "ansprechperson", "person", "contact"]),
    (Col::Function, &["funktion", "function", "position", "rolle"]),
    (Col::PersonEmail, &["kontakt e-mail", "kontakt-e-mail", "e-mail kontakt", "contact email"]),
    (Col::PersonPhone, &["kontakt telefon", "kontakt-telefon", "mobile", "mobil", "natel", "telefon kontakt"]),
];

fn col_of(header: &str) -> Option<Col> {
    let h = header.trim().to_lowercase().replace(['_', '.'], " ");
    let h = h.split_whitespace().collect::<Vec<_>>().join(" ");
    HEADERS.iter().find(|(_, names)| names.contains(&h.as_str())).map(|(c, _)| *c)
}

/// Rows of a table: the header is the first of the top ten rows with a column for the company's name; one row per
/// company, or per person of a company (rows with the same company name are one company).
pub fn from_rows(rows: &[Vec<String>]) -> Result<AddressBook, String> {
    let header = rows
        .iter()
        .take(10)
        .position(|r| r.iter().any(|h| col_of(h) == Some(Col::Name)))
        .ok_or_else(|| "Keine Spalte für den Firmennamen gefunden (Kopfzeile mit «Firma» oder «Name»; dazu z. B. Strasse, PLZ, Ort, Telefon, E-Mail, Kontakt).".to_string())?;
    let cols: Vec<Option<Col>> = rows[header].iter().map(|h| col_of(h)).collect();
    let mut book = AddressBook::default();
    for r in &rows[header + 1..] {
        let get = |c: Col| cols.iter().position(|x| *x == Some(c)).and_then(|i| r.get(i)).map(|v| v.trim().to_string()).unwrap_or_default();
        let name = get(Col::Name);
        if name.is_empty() {
            continue;
        }
        let company = Company {
            name: name.clone(),
            legal_form: get(Col::LegalForm),
            uid: get(Col::Uid),
            address: Address { street: get(Col::Street), postcode: get(Col::Postcode), place: get(Col::Place), region: get(Col::Region), country: country_code(&get(Col::Country)) },
            phone: get(Col::Phone),
            email: get(Col::Email),
            web: get(Col::Web),
            iban: get(Col::Iban),
            erp_number: get(Col::Erp),
            master_key: String::new(),
        };
        let i = match book.companies.iter().position(|c| c.company.name.eq_ignore_ascii_case(&name)) {
            Some(i) => {
                super::fill(&mut book.companies[i].company, &company);
                i
            }
            None => {
                book.companies.push(BookCompany { company, ..BookCompany::default() });
                book.companies.len() - 1
            }
        };
        let person = get(Col::Person);
        if !person.is_empty() && !book.companies[i].people.iter().any(|p| p.name == person) {
            book.companies[i].people.push(BookPerson { name: person, function: get(Col::Function), email: get(Col::PersonEmail), phone: get(Col::PersonPhone), ..BookPerson::default() });
        }
    }
    if book.companies.is_empty() {
        return Err("Unter der Kopfzeile steht keine Firma.".into());
    }
    Ok(book)
}
