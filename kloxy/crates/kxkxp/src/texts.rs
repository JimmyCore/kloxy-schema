//! The texts a drawing carries, by a key that stays with the text: a typical made from a drawing turns some of them into
//! placeholders, and placing it later sets the filled texts back by the same keys.

use crate::drawing::Drawing;
use crate::file::{Item, Part};

/// A text of a drawing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawnText {
    /// `t<id>` for a free text, `x<id>` for a device text outside its group, `d<device>.<part>` for a text of a device
    pub key: String,
    /// `text` for a free text, else the field of the device (`desc`, `type`, `text1` …)
    pub field: String,
    pub text: String,
}

/// The texts that are the company's to word: the tag of a device is numbered when it is placed, so it is not among them.
fn wordable(field: &str) -> bool {
    field != "tag"
}

impl Drawing {
    /// The texts of the drawing that are not empty, in drawing order.
    pub fn texts(&self) -> Vec<DrawnText> {
        let mut out = Vec::new();
        for item in &self.items {
            match item {
                Item::Text { id, text, .. } => out.push(DrawnText { key: format!("t{id}"), field: "text".into(), text: text.clone() }),
                Item::DeviceText { id, field, text, .. } if wordable(field) => out.push(DrawnText { key: format!("x{id}"), field: field.clone(), text: text.clone() }),
                Item::Device(d) => {
                    for part in &d.parts {
                        if let Part::Text { id, field, text, .. } = part {
                            if wordable(field) {
                                out.push(DrawnText { key: format!("d{}.{id}", d.id), field: field.clone(), text: text.clone() });
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        out.retain(|t| !t.text.trim().is_empty());
        out
    }

    /// Sets the text under `key`; false when the drawing has no such text.
    pub fn set_text(&mut self, key: &str, new: &str) -> bool {
        match self.items.iter_mut().find_map(|item| slot(item, key)) {
            Some(text) => {
                *text = new.to_string();
                true
            }
            None => false,
        }
    }
}

/// The text of `item` that has `key`.
fn slot<'a>(item: &'a mut Item, key: &str) -> Option<&'a mut String> {
    match item {
        Item::Text { id, text, .. } if format!("t{id}") == key => Some(text),
        Item::DeviceText { id, text, .. } if format!("x{id}") == key => Some(text),
        Item::Device(d) => {
            let device = d.id;
            d.parts.iter_mut().find_map(|p| match p {
                Part::Text { id, text, .. } if format!("d{device}.{id}") == key => Some(text),
                _ => None,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::TextLook;

    fn look() -> TextLook {
        serde_json::from_str(r##"{"size_pt": 8.0, "color": "#000000"}"##).unwrap()
    }

    fn drawing() -> Drawing {
        let device: Item = serde_json::from_value(serde_json::json!({
            "type": "device", "id": 10, "class": "equipment", "role": "main", "at": [0.0, 0.0],
            "parts": [
                {"part": "symbol", "id": 11},
                {"part": "text", "id": 12, "field": "tag", "text": "Q1", "look": look()},
                {"part": "text", "id": 13, "field": "desc", "text": "Pumpe Nord 0,75 kW", "look": look()}
            ]
        }))
        .unwrap();
        Drawing {
            items: vec![
                device,
                Item::Text { id: 20, at: [0.0, 0.0], text: "Heizgruppe".into(), look: look(), area: None, placement: None, user_lock: false },
                Item::DeviceText { id: 21, field: "type".into(), text: "Stratos".into(), at: None, look: look(), area: None, placement: None, user_lock: false },
                Item::Text { id: 22, at: [0.0, 0.0], text: "  ".into(), look: look(), area: None, placement: None, user_lock: false },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn the_texts_of_a_drawing_have_keys_that_stay() {
        let keys: Vec<(String, String, String)> = drawing().texts().into_iter().map(|t| (t.key, t.field, t.text)).collect();
        assert_eq!(
            keys,
            [
                ("d10.13".to_string(), "desc".to_string(), "Pumpe Nord 0,75 kW".to_string()),
                ("t20".to_string(), "text".to_string(), "Heizgruppe".to_string()),
                ("x21".to_string(), "type".to_string(), "Stratos".to_string()),
            ],
            "the tag and the empty text are not among them"
        );
    }

    #[test]
    fn a_text_is_set_by_its_key() {
        let mut d = drawing();
        assert!(d.set_text("d10.13", "Pumpe Süd 1,5 kW"));
        assert!(d.set_text("t20", "Kesselgruppe"));
        assert!(!d.set_text("t99", "nirgends"));
        let now: Vec<String> = d.texts().into_iter().map(|t| t.text).collect();
        assert_eq!(now, ["Pumpe Süd 1,5 kW", "Kesselgruppe", "Stratos"]);
    }
}
