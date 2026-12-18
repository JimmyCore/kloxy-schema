//! Function list projections shared by preview and issue output.
use crate::blocks::{FunctionList, Layout};
use kxproject::functions::{Chapter, Function, Point};
use serde::Serialize;

#[derive(Serialize)]
pub struct Table {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl FunctionList {
    pub fn table(&self, ch: &Chapter) -> Table {
        let mut rows = vec![];
        let mut headers = vec!["Datenpunkt".to_owned()];
        let functions: Vec<_> = ch.description.functions.iter().filter(|f| self.kinds.contains(&f.kind)).collect();
        let point = |f: &Function| ch.points.iter().find(|p| Some(p.id) == f.point);
        match self.layout {
            Layout::Details => {
                headers.extend(["Art", "Schlüssel", "Funktion", "Wert", "Priorität"].map(String::from));
                for f in functions {
                    rows.push(vec![point(f).map_or_else(|| "–".into(), |p| p.key.clone()), f.kind.label().into(), f.key.clone(), f.text.clone(), f.value.clone(), f.priority.clone()]);
                }
            }
            Layout::Matrix | Layout::Points => {
                let matrix = matches!(self.layout, Layout::Matrix);
                headers.extend(["Bezeichnung", "E/A"].map(String::from));
                if matrix {
                    headers.extend(self.kinds.iter().map(|k| k.label().to_string()));
                } else {
                    headers.extend(["Signal", "BACnet-Instanz", "Alarmklasse", "Funktionen"].map(String::from));
                }
                let mut append = |p: Option<&Point>, bound: Vec<&Function>| {
                    let mut row = vec![p.map_or_else(|| "Ohne Bindung".into(), |p| p.key.clone()), p.map(|p| p.text.clone()).unwrap_or_default(), p.map(|p| p.io.clone()).unwrap_or_default()];
                    if matrix {
                        row.extend(self.kinds.iter().map(|k| bound.iter().filter(|f| f.kind == *k).map(|f| f.key.as_str()).collect::<Vec<_>>().join(", ")));
                    } else {
                        row.push(p.map(|p| p.signal.clone()).unwrap_or_default());
                        row.push(p.filter(|p| p.bacnet_instance > 0).map(|p| p.bacnet_instance.to_string()).unwrap_or_default());
                        row.push(p.map(|p| p.alarm_class.clone()).unwrap_or_default());
                        row.push(bound.iter().map(|f| format!("{} · {}", f.key, f.text)).collect::<Vec<_>>().join(", "));
                    }
                    rows.push(row);
                };
                for p in &ch.points {
                    append(Some(p), functions.iter().copied().filter(|f| f.point == Some(p.id)).collect());
                }
                let free: Vec<_> = functions.into_iter().filter(|f| point(f).is_none()).collect();
                if !free.is_empty() {
                    append(None, free);
                }
            }
        }
        Table { title: self.title.clone(), headers, rows }
    }
}
