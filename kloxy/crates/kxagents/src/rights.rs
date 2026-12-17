//! What a task may do with a tool: the agent's permissions, the kind of work of the task, the area of a subtask and
//! the role of the person signed in. The tool list the model sees and every call (direct, from a script, from a
//! subtask) are decided by the same check.

use crate::agents::{Perms, Work};
use kxsdk::api::tools::registry::{Info, Need, Team, Topic};

/// The rights of one task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rights {
    pub perms: Perms,
    /// narrowed by the lead's task for a subtask
    pub work: Work,
    /// a subtask with an area of its own: only tools its helpers may take
    pub helper: bool,
    /// the person signed in keeps the company catalogue
    pub catalogue: bool,
}

impl Rights {
    /// Rights of an agent alone, for a person who may change the catalogue.
    pub fn of(perms: Perms, work: Work) -> Rights {
        Rights { perms, work, helper: false, catalogue: true }
    }

    /// `Ok` when the task may take the tool, else why not (for the model, German).
    pub fn check(&self, i: &Info) -> Result<(), String> {
        let p = &self.perms;
        if !i.need.met(p.read, p.draw, p.tag) {
            let right = match i.need {
                Need::Read => "Lesen",
                Need::DrawOrTag => "Zeichnen oder Kennzeichnen",
                _ => "Zeichnen",
            };
            return Err(format!("«{}» braucht das Recht „{right}“, das dieser Agent nicht hat.", i.word));
        }
        if self.work == Work::Engineering && i.topic != Topic::Engineering {
            let what = match i.topic {
                Topic::Commercial => "Artikelstamm, Preise und Offerten",
                _ => "Symbolbibliotheken und Gerätetypen",
            };
            return Err(format!("«{}» gehört nicht zu diesem Auftrag: {what} bearbeitet ein anderer Agent.", i.word));
        }
        if self.helper && i.team == Team::No {
            return Err(format!(
                "«{}» nimmt nur der Auftraggeber: mit eigenem Bereich darfst du nur lesen und hinzufügen. Löschen, Verschieben, Befehle und neue Blätter macht der Auftraggeber; schreib es in deinen Bericht.",
                i.word
            ));
        }
        if i.catalogue && !self.catalogue {
            return Err(format!("«{}» ändert den Firmenkatalog; dem angemeldeten Nutzer fehlt dafür die Rolle „Katalog“.", i.word));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxsdk::api::tools::registry::Reach;

    fn info(need: Need, topic: Topic, team: Team, catalogue: bool) -> Info {
        Info { name: "t", need, word: "Werkzeug", team, reach: Reach::Sheet, topic, catalogue }
    }

    #[test]
    fn each_limit_says_what_is_missing() {
        let drawer = Perms { draw: true, ..Perms::default() };
        let all = Rights::of(drawer, Work::All);
        assert!(all.check(&info(Need::Draw, Topic::Commercial, Team::No, true)).is_ok());
        let tagger = Rights::of(Perms { tag: true, ..Perms::default() }, Work::All);
        assert!(tagger.check(&info(Need::Draw, Topic::Engineering, Team::Add, false)).unwrap_err().contains("„Zeichnen“"));
        let engineering = Rights::of(drawer, Work::Engineering);
        assert!(engineering.check(&info(Need::Read, Topic::Commercial, Team::No, false)).unwrap_err().contains("Offerten"));
        assert!(engineering.check(&info(Need::Draw, Topic::Engineering, Team::No, false)).is_ok());
        let helper = Rights { helper: true, ..all };
        assert!(helper.check(&info(Need::Draw, Topic::Engineering, Team::No, false)).unwrap_err().contains("Auftraggeber"));
        assert!(helper.check(&info(Need::Draw, Topic::Engineering, Team::Add, false)).is_ok());
        let guest = Rights { catalogue: false, ..all };
        assert!(guest.check(&info(Need::Draw, Topic::Commercial, Team::No, true)).unwrap_err().contains("„Katalog“"));
        assert!(guest.check(&info(Need::Draw, Topic::Commercial, Team::No, false)).is_ok());
    }
}
