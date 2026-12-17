//! Products as a BMEcat 2005 file (for a supplier or another program). Only what the catalog knows: article number
//! (else the type), designation, maker and type, price with its date, ETIM class and features. [`crate::etim::parse_bmecat`]
//! reads the file back.

use crate::model::Product;

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' => {}
            c => o.push(c),
        }
    }
    o
}

fn tag(out: &mut String, indent: &str, name: &str, value: &str) {
    if !value.trim().is_empty() {
        out.push_str(&format!("{indent}<{name}>{}</{name}>\n", esc(value.trim())));
    }
}

/// The products as BMEcat 2005. `company`: name in the header (`SUPPLIER_NAME`).
pub fn write(products: &[&Product], company: &str) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<BMECAT version=\"2005\" xmlns=\"http://www.bmecat.org/bmecat/2005\">\n");
    o.push_str("  <HEADER>\n    <CATALOG><LANGUAGE>deu</LANGUAGE><CATALOG_ID>kloxy</CATALOG_ID><CATALOG_VERSION>1.0</CATALOG_VERSION></CATALOG>\n");
    o.push_str(&format!("    <SUPPLIER><SUPPLIER_NAME>{}</SUPPLIER_NAME></SUPPLIER>\n  </HEADER>\n  <T_NEW_CATALOG>\n", esc(company)));
    for p in products {
        let pid = if p.article_no.trim().is_empty() { p.typ.trim() } else { p.article_no.trim() };
        if pid.is_empty() {
            continue;
        }
        o.push_str("    <PRODUCT>\n");
        tag(&mut o, "      ", "SUPPLIER_PID", pid);
        o.push_str("      <PRODUCT_DETAILS>\n");
        tag(&mut o, "        ", "DESCRIPTION_SHORT", if p.name.trim().is_empty() { p.typ.trim() } else { p.name.trim() });
        if !p.gtin.is_empty() {
            o.push_str(&format!(r#"        <INTERNATIONAL_PID type="gtin">{}</INTERNATIONAL_PID>"#, esc(&p.gtin)));
            o.push('\n');
        }
        tag(&mut o, "        ", "MANUFACTURER_AID", &p.order_number);
        tag(&mut o, "        ", "MANUFACTURER_NAME", &p.maker);
        tag(&mut o, "        ", "MANUFACTURER_TYPE_DESCR", &p.typ);
        tag(&mut o, "        ", "REMARKS", &p.note);
        o.push_str("      </PRODUCT_DETAILS>\n");
        if !p.etim.trim().is_empty() || !p.features.is_empty() {
            o.push_str("      <PRODUCT_FEATURES>\n        <REFERENCE_FEATURE_SYSTEM_NAME>ETIM-9.0</REFERENCE_FEATURE_SYSTEM_NAME>\n");
            tag(&mut o, "        ", "REFERENCE_FEATURE_GROUP_ID", &p.etim);
            for f in &p.features {
                o.push_str(&format!("        <FEATURE><FNAME>{}</FNAME><FVALUE>{}</FVALUE>", esc(&f.id), esc(&f.value)));
                if !f.unit.is_empty() {
                    o.push_str(&format!("<FUNIT>{}</FUNIT>", esc(&f.unit)));
                }
                o.push_str("</FEATURE>\n");
            }
            o.push_str("      </PRODUCT_FEATURES>\n");
        }
        if let Some(price) = p.price {
            o.push_str("      <PRODUCT_PRICE_DETAILS>\n");
            if !p.price_date.trim().is_empty() {
                o.push_str(&format!("        <DATETIME type=\"valid_start_date\"><DATE>{}</DATE></DATETIME>\n", esc(p.price_date.trim())));
            }
            o.push_str(&format!("        <PRODUCT_PRICE price_type=\"net_customer\"><PRICE_AMOUNT>{price:.2}</PRICE_AMOUNT><PRICE_CURRENCY>CHF</PRICE_CURRENCY></PRODUCT_PRICE>\n"));
            o.push_str("      </PRODUCT_PRICE_DETAILS>\n");
        }
        o.push_str("    </PRODUCT>\n");
    }
    o.push_str("  </T_NEW_CATALOG>\n</BMECAT>\n");
    o
}
