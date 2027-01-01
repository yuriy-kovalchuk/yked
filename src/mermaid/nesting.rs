//! What a line of text is in, when its indentation tells.

/// The lines the text is in at some place, with their indentation.
#[derive(Debug, Default)]
pub struct Nesting {
    open: Vec<(usize, usize)>,
}

impl Nesting {
    /// Goes to the line of `item`, and gives the item it is in: the last one that is indented
    /// less.
    pub fn place(&mut self, indent: usize, item: usize) -> Option<usize> {
        while self.open.last().is_some_and(|&(other, _)| other >= indent) {
            self.open.pop();
        }
        let parent = self.open.last().map(|&(_, parent)| parent);
        self.open.push((indent, item));
        parent
    }

    /// How many items the last one placed is in.
    pub fn depth(&self) -> usize {
        self.open.len().saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_in_the_last_one_with_less_before_it() {
        let mut nesting = Nesting::default();
        let lines = [0, 4, 8, 6, 4, 0];
        let placed: Vec<_> = (0..)
            .zip(lines)
            .map(|(item, indent)| (nesting.place(indent, item), nesting.depth()))
            .collect();
        let expected = [
            (None, 0),
            (Some(0), 1),
            (Some(1), 2),
            (Some(1), 2),
            (Some(0), 1),
            (None, 0),
        ];
        assert_eq!(placed, expected);
    }
}
