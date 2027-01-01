//! The order of the vertices in each rank, so that few lines cross: each is moved to the middle
//! of those it is joined to in the rank before, over and over, down and up, and the best order
//! met is kept. What is in a group stays side by side, and groups keep one order in all ranks.

use std::cmp::Ordering;

use super::{Chain, Vertex};

/// Times down and up.
const SWEEPS: usize = 12;

/// The vertices of each rank from left to right.
pub type Ranks = Vec<Vec<usize>>;

/// Of `lanes`, which are groups, each stays right of the one before it.
pub fn order(vertices: &[Vertex], chains: &[Chain], groups: usize, lanes: &[usize]) -> Ranks {
    let mut near: [Vec<Vec<usize>>; 2] = [vec![Vec::new(); vertices.len()], Vec::new()];
    near[1] = near[0].clone();
    let [above, below] = &mut near;
    for pair in chains.iter().flat_map(|chain| chain.vertices.windows(2)) {
        if pair[0] != pair[1] {
            below[pair[0]].push(pair[1]);
            above[pair[1]].push(pair[0]);
        }
    }
    let mut state = State {
        vertices,
        above,
        below,
        place: vec![0.0; vertices.len()],
        group_place: vec![0.0; groups],
        lanes,
    };
    let mut ranks = state.first();
    let mut best = ranks.clone();
    let mut fewest = state.crossings(&ranks);
    for sweep in 0..SWEEPS {
        if fewest == 0 {
            break;
        }
        state.sweep(&mut ranks, sweep % 2 == 0);
        state.untangle(&mut ranks);
        let crossings = state.crossings(&ranks);
        if crossings < fewest {
            fewest = crossings;
            best.clone_from(&ranks);
        }
    }
    best
}

struct State<'a> {
    vertices: &'a [Vertex],
    /// What each vertex is joined to in the rank above, and below.
    above: &'a [Vec<usize>],
    below: &'a [Vec<usize>],
    /// Each vertex's place in its rank, counted from the rank's middle so ranks compare.
    place: Vec<f32>,
    group_place: Vec<f32>,
    lanes: &'a [usize],
}

impl State<'_> {
    /// The order the vertices are met in, walking down from each: a tree comes out without a
    /// line crossing another.
    fn first(&mut self) -> Ranks {
        let count = self.vertices.len();
        let mut seen = vec![false; count];
        let mut met = Vec::with_capacity(count);
        let tops = (0..count).filter(|&v| self.above[v].is_empty());
        for root in tops.chain(0..count) {
            let mut stack = vec![root];
            while let Some(vertex) = stack.pop() {
                if !std::mem::replace(&mut seen[vertex], true) {
                    met.push(vertex);
                    stack.extend(self.below[vertex].iter().rev());
                }
            }
        }
        for (at, &vertex) in met.iter().enumerate() {
            self.place[vertex] = at as f32;
        }
        self.place_groups();
        let last = self.vertices.iter().map(|v| v.rank).max().unwrap_or(0);
        let mut ranks: Ranks = vec![Vec::new(); last + 1];
        for vertex in met {
            ranks[self.vertices[vertex].rank].push(vertex);
        }
        let keys = self.place.clone();
        for rank in &mut ranks {
            self.sort(rank, &keys);
        }
        self.count_places(&ranks);
        ranks
    }

    /// One way through the ranks, each ordered by the one before it.
    fn sweep(&mut self, ranks: &mut Ranks, is_down: bool) {
        self.place_groups();
        let mut keys = self.place.clone();
        let count = ranks.len();
        for step in 0..count {
            let rank = if is_down { step } else { count - 1 - step };
            for &vertex in &ranks[rank] {
                let near = if is_down { self.above } else { self.below };
                keys[vertex] = self.middle(&near[vertex]).unwrap_or(self.place[vertex]);
            }
            let mut row = std::mem::take(&mut ranks[rank]);
            self.sort(&mut row, &keys);
            self.count_places(std::slice::from_ref(&row));
            ranks[rank] = row;
        }
    }

    /// Swaps neighbours of one group while that leaves fewer lines crossing.
    fn untangle(&mut self, ranks: &mut Ranks) {
        for row in ranks.iter_mut() {
            for _ in 0..4 {
                let mut has_swapped = false;
                for at in 1..row.len() {
                    let (a, b) = (row[at - 1], row[at]);
                    if self.vertices[a].groups != self.vertices[b].groups {
                        continue;
                    }
                    let crossings = |left: usize, right: usize| {
                        self.crossed(&self.above[left], &self.above[right])
                            + self.crossed(&self.below[left], &self.below[right])
                    };
                    if crossings(b, a) < crossings(a, b) {
                        row.swap(at - 1, at);
                        self.place.swap(a, b);
                        has_swapped = true;
                    }
                }
                if !has_swapped {
                    break;
                }
            }
        }
    }

    /// How many of the lines from a vertex to `left` cross those from its right neighbour.
    fn crossed(&self, left: &[usize], right: &[usize]) -> usize {
        left.iter()
            .map(|&l| {
                right
                    .iter()
                    .filter(|&&r| self.place[r] < self.place[l])
                    .count()
            })
            .sum()
    }

    /// The middle of the places of `near`: of an even number, between the middle two.
    fn middle(&self, near: &[usize]) -> Option<f32> {
        let mut places: Vec<f32> = near.iter().map(|&v| self.place[v]).collect();
        places.sort_by(f32::total_cmp);
        let half = places.len() / 2;
        match places.len() {
            0 => None,
            count if count % 2 == 1 => Some(places[half]),
            _ => Some((places[half - 1] + places[half]) / 2.0),
        }
    }

    /// Each group at the middle of its vertices.
    fn place_groups(&mut self) {
        let mut sums = vec![(0.0, 0); self.group_place.len()];
        for (vertex, place) in self.vertices.iter().zip(&self.place) {
            for &group in &vertex.groups {
                sums[group].0 += place;
                sums[group].1 += 1;
            }
        }
        for (place, (sum, count)) in self.group_place.iter_mut().zip(sums) {
            *place = sum / count.max(1) as f32;
        }
        let mut places: Vec<f32> = self.lanes.iter().map(|&l| self.group_place[l]).collect();
        places.sort_by(f32::total_cmp);
        for (&lane, place) in self.lanes.iter().zip(places) {
            self.group_place[lane] = place;
        }
    }

    fn count_places(&mut self, rows: &[Vec<usize>]) {
        for row in rows {
            let middle = (row.len() as f32 - 1.0) / 2.0;
            for (at, &vertex) in row.iter().enumerate() {
                self.place[vertex] = at as f32 - middle;
            }
        }
    }

    /// Sorts a rank by `keys`, what is in a group together at the group's own place.
    fn sort(&self, row: &mut [usize], keys: &[f32]) {
        row.sort_by(|&a, &b| {
            let (in_a, in_b) = (&self.vertices[a].groups, &self.vertices[b].groups);
            let shared = in_a.iter().zip(in_b).take_while(|(x, y)| x == y).count();
            let (group_a, group_b) = (in_a.get(shared), in_b.get(shared));
            let key = |group: Option<&usize>, vertex: usize| {
                group.map_or(keys[vertex], |&group| self.group_place[group])
            };
            // of the same place, one and the same side of a group for all: by the group
            let tie = match (group_a, group_b) {
                (Some(a), Some(b)) => a.cmp(b),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => self.place[a].total_cmp(&self.place[b]),
            };
            key(group_a, a).total_cmp(&key(group_b, b)).then(tie)
        });
    }

    fn crossings(&self, ranks: &Ranks) -> usize {
        let mut count = 0;
        for row in ranks {
            let mut ends: Vec<f32> = Vec::new();
            for &vertex in row {
                let mut places: Vec<f32> =
                    self.below[vertex].iter().map(|&v| self.place[v]).collect();
                places.sort_by(f32::total_cmp);
                let crossed = places
                    .iter()
                    .map(|place| ends.len() - ends.partition_point(|end| end <= place));
                count += crossed.sum::<usize>();
                for place in places {
                    let at = ends.partition_point(|end| *end <= place);
                    ends.insert(at, place);
                }
            }
        }
        count
    }
}
