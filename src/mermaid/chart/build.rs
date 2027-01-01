//! Putting a [`Chart`] together from a text that names things in any order: a box is there from
//! its first mention, and a name can turn out to be a group's.

use std::collections::HashMap;

use super::grid::{Grid, Place};
use super::styles::Styles;
use super::{Chart, Direction, Figure, Group, Link, MAX_DEPTH, MAX_LINKS, MAX_NODES, Target};
use crate::mermaid::Error;
use crate::mermaid::label::Label;
use crate::mermaid::source::Cursor;
use crate::mermaid::svg::Style;

/// What is known of a box while the text is read.
pub trait Draft: Default {
    type Node: Figure;

    /// The box it became.
    fn node(self, id: &str, style: Style, group: Option<usize>) -> Self::Node;

    /// The title it gives the group that has its name.
    fn title(&self) -> Option<Label> {
        None
    }
}

struct Item<T> {
    id: String,
    draft: T,
    group: Option<usize>,
}

pub struct Builder<T> {
    pub title: Option<String>,
    pub styles: Styles,
    pub grid: Option<Grid>,
    direction: Direction,
    items: Vec<Item<T>>,
    item_named: HashMap<String, usize>,
    /// Their ends are indexes of `items` until the chart is finished.
    links: Vec<Link>,
    groups: Vec<Group>,
    group_ids: Vec<String>,
    group_named: HashMap<String, usize>,
    /// The groups the text is in, the innermost last.
    open: Vec<usize>,
}

impl<T: Draft> Builder<T> {
    pub fn new() -> Self {
        Self {
            title: None,
            styles: Styles::default(),
            grid: None,
            direction: Direction::default(),
            items: Vec::new(),
            item_named: HashMap::new(),
            links: Vec::new(),
            groups: Vec::new(),
            group_ids: Vec::new(),
            group_named: HashMap::new(),
            open: Vec::new(),
        }
    }

    /// Reads a statement that most charts have: which way it goes, how things look, and the texts
    /// for who can't see it. Whether one came next.
    pub fn reads_common(&mut self, cursor: &mut Cursor) -> bool {
        match cursor.keyword(&["direction", "classDef", "class", "style"]) {
            Some("direction") => self.turn(cursor.directive()),
            Some("classDef") => self.styles.define(cursor.directive()),
            Some("class") => self.styles.classify(cursor.directive()),
            Some(_) => self.styles.style(cursor.directive()),
            None => return cursor.skips_description(),
        }
        true
    }

    /// The box called `id`. It is in the first group that names it.
    pub fn item(&mut self, id: &str) -> usize {
        let index = *self.item_named.entry(id.to_string()).or_insert_with(|| {
            self.items.push(Item {
                id: id.to_string(),
                draft: T::default(),
                group: None,
            });
            self.items.len() - 1
        });
        if let Some(&group) = self.open.last() {
            self.items[index].group.get_or_insert(group);
        }
        index
    }

    /// A box without a name, as a note is.
    pub fn nameless(&mut self, draft: T) -> usize {
        let index = self.item(&format!("\0{}", self.items.len()));
        self.items[index].draft = draft;
        index
    }

    pub fn draft(&mut self, item: usize) -> &mut T {
        &mut self.items[item].draft
    }

    pub fn id(&self, item: usize) -> &str {
        &self.items[item].id
    }

    /// Every box, with the direction of what it is in.
    pub fn drafts(&mut self) -> impl Iterator<Item = (&mut T, Direction)> {
        let (groups, direction) = (&self.groups, self.direction);
        self.items.iter_mut().map(move |item| {
            let mut around = std::iter::successors(item.group, |&group| groups[group].parent);
            let own = around.find_map(|group| groups[group].direction);
            (&mut item.draft, own.unwrap_or(direction))
        })
    }

    /// Goes into the group called `id`, a new one or one there is.
    pub fn enter(&mut self, id: &str, title: Label) -> usize {
        let parent = self.open.last().copied();
        let index = *self.group_named.entry(id.to_string()).or_insert_with(|| {
            self.groups.push(Group {
                title,
                parent,
                ..Group::default()
            });
            self.group_ids.push(id.to_string());
            self.groups.len() - 1
        });
        self.open.push(index);
        index
    }

    /// Goes out of the innermost group; whether there was one.
    pub fn leave(&mut self) -> bool {
        self.open.pop().is_some()
    }

    pub fn innermost(&self) -> Option<usize> {
        self.open.last().copied()
    }

    pub fn group_named(&self, id: &str) -> Option<usize> {
        self.group_named.get(id).copied()
    }

    pub fn group(&mut self, group: usize) -> &mut Group {
        &mut self.groups[group]
    }

    /// `direction LR`, which is the innermost group's.
    pub fn turn(&mut self, name: &str) {
        let direction = Direction::named(name.trim());
        match self.open.last() {
            Some(&group) => self.groups[group].direction = direction,
            None => self.direction = direction.unwrap_or(self.direction),
        }
    }

    /// Joins two boxes, by their index.
    pub fn link(&mut self, link: Link) {
        self.links.push(link);
    }

    /// An error once there is more than is worth laying out.
    pub fn check(&self) -> Result<(), Error> {
        let is_deep = self.open.len() > MAX_DEPTH;
        if is_deep
            || self.items.len() + self.groups.len() > MAX_NODES
            || self.links.len() > MAX_LINKS
        {
            return Err(Error::TooLarge);
        }
        Ok(())
    }

    pub fn finish(mut self) -> Chart<T::Node> {
        let mut chart = Chart {
            title: self.title,
            direction: self.direction,
            ..Chart::default()
        };
        let mut targets = Vec::new();
        // a layout by name needs the names after the boxes are made
        let ids: Vec<String> = match &self.grid {
            Some(_) => self.items.iter().map(|item| item.id.clone()).collect(),
            None => Vec::new(),
        };
        for item in self.items {
            if let Some(&group) = self.group_named.get(&item.id) {
                if let Some(title) = item.draft.title() {
                    self.groups[group].title = title;
                }
                targets.push(Target::Group(group));
                continue;
            }
            targets.push(Target::Node(chart.nodes.len()));
            let style = self.styles.of(&item.id);
            chart
                .nodes
                .push(item.draft.node(&item.id, style, item.group));
        }
        for (group, id) in self.groups.iter_mut().zip(&self.group_ids) {
            group.style = self.styles.of(id);
        }
        let target = |end: Target| match end {
            Target::Node(item) => targets[item],
            group => group,
        };
        for link in &mut self.links {
            (link.from, link.to) = (target(link.from), target(link.to));
        }
        if let Some(grid) = &mut self.grid {
            for (&target, id) in targets.iter().zip(&ids) {
                if matches!(target, Target::Node(_)) {
                    grid.place(target, id, Place::default());
                }
            }
            for (index, id) in self.group_ids.iter().enumerate() {
                grid.place(Target::Group(index), id, Place::default());
            }
        }
        chart.grid = self.grid;
        chart.links = self.links;
        chart.groups = self.groups;
        chart
    }
}
