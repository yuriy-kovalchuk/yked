//! What a diagram says about looks: `classDef`, `class` and `style`, which may come before or
//! after the things they name.

use std::collections::HashMap;
use std::rc::Rc;

use crate::mermaid::source::unquoted;
use crate::mermaid::svg::Style;

/// How many classes a thing can have.
const MAX_CLASSES: usize = 50;

#[derive(Debug, Default)]
pub struct Styles {
    classes: HashMap<String, Rc<Style>>,
    /// The classes each thing has.
    given: HashMap<String, Vec<Rc<str>>>,
    /// What `style` says of each.
    own: HashMap<String, Vec<Rc<Style>>>,
}

impl Styles {
    /// `classDef hot,warm fill:#f00`
    pub fn define(&mut self, text: &str) {
        let (names, style) = text.split_once([' ', '\t']).unwrap_or((text, ""));
        let style = Rc::new(Style::read(style));
        for name in names.split(',') {
            self.classes.insert(name.trim().to_string(), style.clone());
        }
    }

    /// `class A,B hot`
    pub fn classify(&mut self, text: &str) {
        let (ids, class) = text.trim().rsplit_once([' ', '\t']).unwrap_or((text, ""));
        let classes = classes_in(class);
        for id in ids.split(',') {
            self.add(unquoted(id.trim()), &classes);
        }
    }

    /// `A:::hot`
    pub fn give(&mut self, id: &str, class: &str) {
        self.add(id, &classes_in(class));
    }

    fn add(&mut self, id: &str, classes: &[Rc<str>]) {
        let given = self.given.entry(id.to_string()).or_default();
        for class in classes {
            // one given again goes over those given since
            given.retain(|other| other != class);
            if given.len() < MAX_CLASSES {
                given.push(class.clone());
            }
        }
    }

    /// `style A,B fill:#f00`
    pub fn style(&mut self, text: &str) {
        let (ids, style) = text.split_once([' ', '\t']).unwrap_or((text, ""));
        let style = Rc::new(Style::read(style));
        for id in ids.split(',') {
            let own = self.own.entry(unquoted(id.trim()).to_string());
            own.or_default().push(style.clone());
        }
    }

    /// Gives `id` a style of its own, over what it has.
    pub fn dress(&mut self, id: &str, style: Style) {
        let own = self.own.entry(id.to_string());
        own.or_default().push(Rc::new(style));
    }

    /// All that is said of `id`: the default class, its classes, and its own style over them.
    pub fn of(&self, id: &str) -> Style {
        let given = self.given.get(id).into_iter().flatten();
        let named = given.filter_map(|class| self.classes.get(&**class));
        let own = self.own.get(id).into_iter().flatten();
        self.classes
            .get("default")
            .into_iter()
            .chain(named)
            .chain(own)
            .fold(Style::default(), |style, over| style.with(over))
    }
}

/// The names in `hot,warm`.
fn classes_in(text: &str) -> Vec<Rc<str>> {
    let names = text.split(',').take(MAX_CLASSES);
    names.map(|name| name.trim().into()).collect()
}
