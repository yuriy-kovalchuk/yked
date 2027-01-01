//! Cutting a rectangle into parts as large as their values and as square as can be
//! ("Squarified Treemaps" by Bruls, Huizing and van Wijk).

use crate::mermaid::geometry::Rect;

/// The part of `room` for each of `values`, in their order.
pub fn squares(values: &[f64], room: Rect) -> Vec<Rect> {
    let mut parts = vec![Rect::new(room.x, room.y, 0.0, 0.0); values.len()];
    let total: f64 = values.iter().sum();
    let area = f64::from(room.width) * f64::from(room.height);
    if total <= 0.0 || area <= 0.0 {
        return parts;
    }
    // the largest first
    let mut order: Vec<usize> = (0..values.len()).filter(|&at| values[at] > 0.0).collect();
    order.sort_by(|&a, &b| values[b].total_cmp(&values[a]));
    let areas: Vec<f64> = order.iter().map(|&at| values[at] / total * area).collect();
    let mut left = room;
    let mut first = 0;
    while first < areas.len() {
        let side = f64::from(left.width.min(left.height)).max(1e-6);
        let mut sum = areas[first];
        let mut end = first + 1;
        // one more goes into the row as long as that makes its worst part no longer
        while end < areas.len() {
            let more = sum + areas[end];
            let now = longest(areas[first], areas[end - 1], sum, side);
            if longest(areas[first], areas[end], more, side) > now {
                break;
            }
            sum = more;
            end += 1;
        }
        let depth = (sum / side) as f32;
        let is_wide = left.width >= left.height;
        let mut at = 0.0;
        for index in first..end {
            let length = (areas[index] / sum * side) as f32;
            parts[order[index]] = if is_wide {
                Rect::new(left.x, left.y + at, depth, length)
            } else {
                Rect::new(left.x + at, left.y, length, depth)
            };
            at += length;
        }
        left = if is_wide {
            Rect::new(
                left.x + depth,
                left.y,
                (left.width - depth).max(0.0),
                left.height,
            )
        } else {
            Rect::new(
                left.x,
                left.y + depth,
                left.width,
                (left.height - depth).max(0.0),
            )
        };
        first = end;
    }
    parts
}

/// How many times longer than wide the worst part of a row is, by its largest and smallest.
fn longest(largest: f64, smallest: f64, sum: f64, side: f64) -> f64 {
    let (side, sum) = (side * side, sum * sum);
    (side * largest / sum).max(sum / (side * smallest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_have_the_area_of_their_value_and_fill_the_room() {
        let room = Rect::new(10.0, 20.0, 600.0, 400.0);
        let values = [2.0, 6.0, 0.0, 1.0, 4.0, 3.0, 2.0, 6.0];
        let parts = squares(&values, room);
        let total: f64 = values.iter().sum();
        for (value, part) in values.iter().zip(&parts) {
            let expected = (value / total) as f32 * 240_000.0;
            assert!(
                (part.width * part.height - expected).abs() < 5.0,
                "{part:?}"
            );
            assert!(part.right() <= room.right() + 0.1 && part.bottom() <= room.bottom() + 0.1);
            let ratio = part.width.max(part.height) / part.width.min(part.height).max(1e-3);
            assert!(*value == 0.0 || ratio < 3.0, "{part:?}");
        }
        assert_eq!(squares(&[0.0], room)[0].width, 0.0);
    }
}
