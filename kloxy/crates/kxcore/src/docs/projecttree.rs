//! The objects of the open project as one tree for the project window, and the links of each object in both
//! directions: what it refers to and what refers to it. From a plant its offers, orders, documents and parties are
//! one click away, from an offer its customer and plants.

use crate::workspace::Workspace;
use kxproject::{ObjectId, ObjectKind, Project, User};
use serde::Serialize;

/// The kinds the tree shows, in order; the window of each kind opens on its object.
const SHOWN: [ObjectKind; 7] = [ObjectKind::Plant, ObjectKind::Party, ObjectKind::Offer, ObjectKind::Order, ObjectKind::Document, ObjectKind::Issue, ObjectKind::Space];

/// An object as a row of the tree.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LinkRow {
    pub id: ObjectId,
    pub kind: &'static str,
    pub kind_label: &'static str,
    pub label: String,
}

/// The objects of one kind.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TreeGroup {
    pub kind: &'static str,
    pub label: &'static str,
    pub items: Vec<LinkRow>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ProjectTreeOut {
    pub has_project: bool,
    pub groups: Vec<TreeGroup>,
}

/// What an object refers to and what refers to it, among the kinds the tree shows.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ObjectLinks {
    pub to: Vec<LinkRow>,
    pub from: Vec<LinkRow>,
}

fn row(p: &Project, id: ObjectId) -> LinkRow {
    LinkRow { id, kind: id.kind().code(), kind_label: id.kind().label(), label: p.label(id) }
}

fn shown(id: ObjectId) -> bool {
    SHOWN.contains(&id.kind())
}

impl Workspace {
    /// The objects of the open project by kind.
    pub fn project_tree(&self) -> ProjectTreeOut {
        let Some(link) = &self.doc.project else { return ProjectTreeOut::default() };
        let p = &link.project;
        let all = p.objects().all();
        let groups = SHOWN
            .iter()
            .map(|k| TreeGroup { kind: k.code(), label: k.label(), items: all.iter().filter(|(id, _)| id.kind() == *k).map(|(id, _)| row(p, *id)).collect() })
            .filter(|g| !g.items.is_empty())
            .collect();
        ProjectTreeOut { has_project: true, groups }
    }

    /// The links of one object in both directions.
    pub fn object_links(&self, id: ObjectId) -> ObjectLinks {
        let Some(link) = &self.doc.project else { return ObjectLinks::default() };
        let p = &link.project;
        let Some(obj) = p.objects().get(id) else { return ObjectLinks::default() };
        let mut to: Vec<ObjectId> = obj.refs().into_iter().filter(|x| shown(*x)).collect();
        to.dedup();
        let from: Vec<ObjectId> = p
            .uses(id)
            .into_iter()
            .filter_map(|u| match u {
                User::Object(o) if shown(o) => Some(o),
                _ => None,
            })
            .collect();
        ObjectLinks { to: to.into_iter().map(|x| row(p, x)).collect(), from: from.into_iter().map(|x| row(p, x)).collect() }
    }
}
