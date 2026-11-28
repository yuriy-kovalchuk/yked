/// The part of the buffer on screen: first visible line and first visible screen column.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub top: usize,
    pub left: usize,
}

impl Viewport {
    /// Scrolls just enough to keep (`line`, `screen_col`) inside a `width` x `height` area.
    pub fn follow(&mut self, line: usize, screen_col: usize, width: usize, height: usize) {
        self.top = scroll_to(self.top, line, height);
        self.left = scroll_to(self.left, screen_col, width);
    }
}

fn scroll_to(start: usize, target: usize, size: usize) -> usize {
    if size == 0 || target < start {
        target
    } else if target >= start + size {
        target + 1 - size
    } else {
        start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_put_while_the_cursor_is_visible() {
        let mut viewport = Viewport { top: 5, left: 0 };
        viewport.follow(10, 3, 80, 10);
        assert_eq!(viewport, Viewport { top: 5, left: 0 });
    }

    #[test]
    fn scrolls_the_minimum_to_reveal_the_cursor() {
        let mut viewport = Viewport { top: 5, left: 10 };
        viewport.follow(15, 2, 80, 10);
        assert_eq!(viewport, Viewport { top: 6, left: 2 });
        viewport.follow(0, 100, 80, 10);
        assert_eq!(viewport, Viewport { top: 0, left: 21 });
    }
}
