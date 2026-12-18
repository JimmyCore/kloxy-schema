//! Portable, read-only HMI assets. The same element IDs are used in SVG, bindings and test reports.
use kxproject::commissioning::Protocol;
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize)]
pub struct Network {
    pub page: i64,
    pub medium: String,
    pub arrows: Vec<([f64; 2], [f64; 2])>,
    pub aggregates: Vec<String>,
    pub symbol: i64,
    pub electrical: Vec<(i64, i64)>,
}

#[derive(Serialize)]
pub struct Board {
    pub protocol: Protocol,
    pub networks: Vec<Network>,
    pub bindings: Vec<Value>,
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

impl Board {
    pub fn files(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut files = Vec::new();
        let mut faces = Vec::new();
        for (i, chunk) in self.bindings.chunks(12).enumerate() {
            let name = format!("anlage-{}.svg", i + 1);
            let mut svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 720" font-family="Arial" fill="#123248"><rect width="1280" height="720" fill="#edf3f6"/><text x="36" y="52" font-size="26">{} · {}</text>"##,
                xml(&self.protocol.code),
                xml(&self.protocol.name)
            );
            for (j, b) in chunk.iter().enumerate() {
                let value = |k: &str| xml(b[k].as_str().unwrap_or_default());
                let id = value("id");
                let title = value("name");
                let detail = value("detail");
                let kind = value("kind");
                let x = 32 + 410 * (j % 3);
                let y = 84 + 154 * (j / 3);
                svg.push_str(&format!(r##"<g id="{id}" transform="translate({x} {y})"><title>{title} · {detail}</title><rect width="390" height="138" rx="8" fill="white"/><rect width="7" height="138" fill="#187d7b" id="{id}-status"/><text x="22" y="28" font-size="14">{kind}</text><svg x="22" y="40" width="350" height="54"><text y="18" font-size="18">{title}</text><text y="43" font-size="14">{detail}</text></svg><text id="{id}-value" x="22" y="120" font-size="20">–</text></g>"##));
                faces.push(json!({"svg":name,"element":b["id"],"binding":b,"status":format!("{id}-status"),"value":format!("{id}-value")}));
            }
            svg.push_str("</svg>");
            files.push((name, svg.into_bytes()));
        }
        if faces.is_empty() {
            return Err("Anlage ohne Datenpunkte oder Funktionen.".into());
        }
        let manifest = json!({"version":1,"plant":self.protocol.plant,"code":self.protocol.code,"faceplates":faces,"networks":self.networks,
            "states":{"normal":"#187d7b","alarm":"#c33434","offline":"#808890","manual":"#e59c22"}});
        files.push(("bindings.json".into(), serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?));
        Ok(files)
    }
}
