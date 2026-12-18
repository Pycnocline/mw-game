pub use crate::page::parse_page;
use crate::{Goal, Quest};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageMeta {
    pub id: String,
    pub title: String,
    pub items: Vec<String>,
    pub mechanisms: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Component {
    Item(String),
    Recipe(String),
    Structure(String),
    OrderExample(String),
}

pub struct Universe<'a> {
    pub items: &'a dyn Fn(&str) -> bool,
    pub recipes: &'a dyn Fn(&str) -> bool,
    pub structures: &'a dyn Fn(&str) -> bool,
    pub orders: &'a dyn Fn(&str) -> bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideError {
    pub path: String,
    pub missing: String,
    pub kind: &'static str,
}

pub fn check_pages(pages: &[(String, PageMeta, Vec<Component>)], u: &Universe) -> Vec<GuideError> {
    let mut errors = Vec::new();
    for (path, meta, components) in pages {
        let mut check = |key: &str, kind, known: &dyn Fn(&str) -> bool| {
            if !known(key) {
                errors.push(GuideError {
                    path: path.clone(),
                    missing: key.into(),
                    kind,
                });
            }
        };
        for key in &meta.items {
            check(key, "item", u.items);
        }
        for c in components {
            match c {
                Component::Item(k) => check(k, "item", u.items),
                Component::Recipe(k) => check(k, "recipe", u.recipes),
                Component::Structure(k) => check(k, "structure", u.structures),
                Component::OrderExample(k) => check(k, "order", u.orders),
            }
        }
    }
    errors
}

fn covers(page: &PageMeta, item: &str) -> bool {
    page.items.iter().any(|k| k == item)
}
pub fn uncovered(devices: &[&str], pages: &[(String, PageMeta, Vec<Component>)]) -> Vec<String> {
    devices
        .iter()
        .filter(|item| !pages.iter().any(|(_, m, _)| covers(m, item)))
        .map(|&id| id.into())
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Help {
    Guide(String),
    Recipe(String),
    Quest(String),
    None,
}

pub fn help_for(
    item: &str,
    pages: &[PageMeta],
    recipes: &dyn Fn(&str) -> bool,
    quests: &[Quest],
) -> Help {
    if let Some(p) = pages.iter().find(|p| covers(p, item)) {
        return Help::Guide(p.id.clone());
    }
    if recipes(item) {
        return Help::Recipe(item.into());
    }
    for q in quests {
        match &q.goal {
            Goal::Obtain(k) | Goal::Place(k) | Goal::Deliver { item: k, .. } | Goal::Form(k)
                if k == item =>
            {
                return Help::Quest(q.id.clone())
            }
            _ => {}
        }
    }
    Help::None
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nav {
    stack: Vec<Help>,
}
impl Nav {
    pub fn open(&mut self, h: Help) {
        if h != Help::None {
            self.stack.push(h);
        }
    }
    pub fn back(&mut self) -> Option<Help> {
        self.stack.pop();
        self.stack.last().cloned()
    }
}
