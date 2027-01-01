//! Where the circles go, so that those of sets with something in common overlap by as much, and
//! where there is room for a text in what some of them share.

use std::f32::consts::{PI, TAU};

use super::Region;
use crate::mermaid::geometry::Point;

/// The radius of the largest circle.
const RADIUS: f32 = 130.0;
/// Between circles that have nothing in common.
const GAP: f32 = 14.0;

#[derive(Debug, Clone, Copy)]
pub struct Circle {
    pub center: Point,
    pub radius: f32,
}

pub fn circles(sets: &[Region], unions: &[Region]) -> Vec<Circle> {
    let largest = sets
        .iter()
        .map(|set| set.size)
        .fold(f32::MIN_POSITIVE, f32::max);
    let radii: Vec<f32> = sets
        .iter()
        .map(|set| RADIUS * (set.size / largest).sqrt().max(0.2))
        .collect();
    let count = sets.len();
    // how far apart two are when they overlap as said; `None` when they have nothing in common
    let mut wanted = vec![None; count * count];
    for union in unions {
        for &a in &union.sets {
            for &b in union.sets.iter().filter(|&&b| b > a) {
                let area = PI * RADIUS * RADIUS * union.size / largest;
                // what three share is in what two of them do
                let distance = distance(radii[a], radii[b], area);
                let wanted = &mut wanted[a * count + b];
                let is_said = union.sets.len() == 2;
                if is_said || wanted.is_none() {
                    *wanted = Some(distance);
                }
            }
        }
    }
    let ring = if count < 2 {
        0.0
    } else {
        RADIUS * (count as f32 / 3.0).max(0.8)
    };
    let mut centers: Vec<Point> = (0..count)
        .map(|index| {
            // two stand side by side, three with one at the top
            let start = if count == 2 {
                PI
            } else {
                -PI / 2.0 - TAU / count as f32
            };
            let angle = start + TAU * index as f32 / count as f32;
            Point::new(ring * angle.cos(), ring * angle.sin())
        })
        .collect();
    for _ in 0..400 {
        for a in 0..count {
            for b in a + 1..count {
                let (dx, dy) = (centers[b].x - centers[a].x, centers[b].y - centers[a].y);
                let now = dx.hypot(dy).max(0.01);
                let away = match wanted[a * count + b] {
                    Some(distance) => distance - now,
                    None => (radii[a] + radii[b] + GAP - now).max(0.0),
                };
                let (dx, dy) = (dx / now * away * 0.25, dy / now * away * 0.25);
                centers[a] = centers[a].moved(-dx, -dy);
                centers[b] = centers[b].moved(dx, dy);
            }
        }
    }
    let circles = centers.into_iter().zip(radii);
    circles
        .map(|(center, radius)| Circle { center, radius })
        .collect()
}

/// How far apart two circles are that share `area`.
fn distance(a: f32, b: f32, area: f32) -> f32 {
    let (mut near, mut far) = ((a - b).abs(), a + b);
    for _ in 0..30 {
        let middle = (near + far) / 2.0;
        if shared(a, b, middle) > area {
            near = middle;
        } else {
            far = middle;
        }
    }
    // some of each stays outside of the other, and enough is shared for a word
    let least = (a - b).abs() + 0.25 * a.min(b);
    far.clamp(least, (a + b) * 0.82)
}

/// The area two circles share when their centres are `distance` apart.
fn shared(a: f32, b: f32, distance: f32) -> f32 {
    if distance <= (a - b).abs() {
        return PI * a.min(b).powi(2);
    }
    let angle = |near: f32, far: f32| {
        let cosine = (distance * distance + near * near - far * far) / (2.0 * distance * near);
        cosine.clamp(-1.0, 1.0).acos()
    };
    let slice = |radius: f32, half: f32| radius * radius * (half - half.sin() * half.cos());
    slice(a, angle(a, b)) + slice(b, angle(b, a))
}

/// The point with the most room around it in what only the sets of `region` share, and how much
/// that is. Where others cover all of it, they are left out of account.
pub fn middle_of(region: &Region, circles: &[Circle]) -> (Point, f32) {
    const STEPS: i32 = 10;
    let Some(smallest) = region
        .sets
        .iter()
        .map(|&set| circles[set])
        .min_by(|a, b| a.radius.total_cmp(&b.radius))
    else {
        return (Point::default(), 0.0);
    };
    let room = |at: Point, circle: &Circle| {
        circle.radius - (at.x - circle.center.x).hypot(at.y - circle.center.y)
    };
    let (inside, outside): (Vec<_>, Vec<_>) =
        (0..circles.len()).partition(|index| region.sets.contains(index));
    // the room at a place, or `None` when it is no more than `least`
    let room_over = |least: f32, at: Point, is_alone: bool| {
        let others = if is_alone { &outside[..] } else { &[] };
        let inside = inside.iter().map(|&index| room(at, &circles[index]));
        let mut each = inside.chain(others.iter().map(|&index| -room(at, &circles[index])));
        each.try_fold(f32::MAX, |room, next| {
            (next > least).then_some(room.min(next))
        })
    };
    let mut best = (smallest.center, f32::MIN);
    for is_alone in [true, false] {
        // over all of it, and then closer and closer around the best place
        let mut step = smallest.radius / STEPS as f32;
        for _ in 0..3 {
            let middle = best.0;
            for row in -STEPS..=STEPS {
                for column in -STEPS..=STEPS {
                    let at = middle.moved(column as f32 * step, row as f32 * step);
                    // of two places as good, the one that is higher up stays
                    if let Some(room) = room_over(best.1 + 0.01, at, is_alone) {
                        best = (at, room);
                    }
                }
            }
            step /= 5.0;
        }
        if best.1 > 4.0 {
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(sets: &[usize], size: f32) -> Region {
        Region {
            sets: sets.to_vec(),
            label: String::new(),
            size,
            texts: Vec::new(),
            style: Default::default(),
        }
    }

    #[test]
    fn only_sets_with_something_in_common_overlap() {
        let sets = [region(&[0], 20.0), region(&[1], 10.0), region(&[2], 10.0)];
        let circles = circles(&sets, &[region(&[0, 1], 3.0)]);
        let apart = |a: usize, b: usize| {
            let (a, b): (Circle, Circle) = (circles[a], circles[b]);
            let distance = (a.center.x - b.center.x).hypot(a.center.y - b.center.y);
            distance - a.radius - b.radius
        };
        assert!(apart(0, 1) < -20.0);
        assert!(apart(0, 2) > 0.0 && apart(1, 2) > 0.0);
        let (at, room) = middle_of(&region(&[0, 1], 3.0), &circles);
        assert!(room > 10.0);
        for circle in &circles[..2] {
            assert!((at.x - circle.center.x).hypot(at.y - circle.center.y) < circle.radius);
        }
    }

    #[test]
    fn the_shared_area_is_as_asked() {
        let apart = distance(100.0, 80.0, 5000.0);
        assert!((shared(100.0, 80.0, apart) - 5000.0).abs() < 50.0);
    }
}
