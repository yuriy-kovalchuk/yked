//! The shapes Mermaid has for boxes. Each is a row of [`SHAPES`]: the names Mermaid has for it,
//! how large it is around a label, and its outline at a size.

use std::fmt::Write;

use crate::mermaid::geometry::{Point, Size};

pub struct Shape {
    names: &'static [&'static str],
    /// The size it needs around a label.
    fit: fn(Size) -> Size,
    /// Its outline, given half its width and half its height; its middle is at 0, 0.
    outline: fn(f32, f32) -> Outline,
}

impl std::fmt::Debug for Shape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.names[0])
    }
}

impl Shape {
    /// The shape Mermaid calls `name`.
    pub fn named(name: &str) -> Option<&'static Self> {
        SHAPES.iter().find(|shape| shape.names.contains(&name))
    }

    pub fn size_around(&self, label: Size) -> Size {
        (self.fit)(label)
    }

    pub fn outline(&self, size: Size) -> Outline {
        (self.outline)(size.width / 2.0, size.height / 2.0)
    }

    /// Whether it is a sign that shows no text, as a bar or a dot.
    pub fn is_wordless(&self) -> bool {
        (self.fit)(Size::new(500.0, 500.0)).width < 500.0
    }
}

/// How a part of an outline is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paint {
    /// Filled, with a line around it.
    Filled,
    /// Only a line.
    Line,
    /// Filled with the line's colour.
    Solid,
}

/// A shape to draw: its parts in SVG's path language, and the corners links stop at.
#[derive(Debug, Default)]
pub struct Outline {
    pub parts: Vec<(Paint, String)>,
    pub border: Vec<Point>,
    /// How far below its middle the label stands.
    pub label_shift: f32,
}

impl Outline {
    fn polygon(corners: &[(f32, f32)]) -> Self {
        Self::curved(corners, closed(corners))
    }

    /// Drawn as `path`, which the corners come near enough to.
    fn curved(corners: &[(f32, f32)], path: String) -> Self {
        Self {
            parts: vec![(Paint::Filled, path)],
            border: corners.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            label_shift: 0.0,
        }
    }

    fn ellipse(w: f32, h: f32) -> Self {
        let corners: Vec<(f32, f32)> = (0..32)
            .map(|step| (step as f32 * std::f32::consts::TAU / 32.0).sin_cos())
            .map(|(sin, cos)| (w * cos, h * sin))
            .collect();
        Self::curved(&corners, round(w, h))
    }

    fn and(mut self, paint: Paint, path: String) -> Self {
        self.parts.push((paint, path));
        self
    }

    /// With copies of itself behind it, up and to the right.
    fn stacked(mut self) -> Self {
        let (_, front) = self.parts[0].clone();
        // every step after the start is relative, so moving the start moves all of it
        let moved = |step: f32| front.replacen('M', &format!("M{step} -{step}m"), 1);
        self.parts = vec![
            (Paint::Filled, moved(10.0)),
            (Paint::Filled, moved(5.0)),
            (Paint::Filled, front),
        ];
        self
    }

    fn shifted(mut self, down: f32) -> Self {
        self.label_shift = down;
        self
    }
}

/// A closed path through `corners`, in steps from one to the next.
fn closed(corners: &[(f32, f32)]) -> String {
    let mut path = String::new();
    let mut last = (0.0, 0.0);
    for (index, &(x, y)) in corners.iter().enumerate() {
        let command = if index == 0 { 'M' } else { 'l' };
        let _ = write!(path, "{command}{:.1} {:.1}", x - last.0, y - last.1);
        last = (x, y);
    }
    path + "z"
}

fn line(points: &[(f32, f32)]) -> String {
    closed(points).trim_end_matches('z').to_string()
}

fn round(w: f32, h: f32) -> String {
    format!(
        "M{w:.1} 0a{w:.1} {h:.1} 0 1 1 {0:.1} 0a{w:.1} {h:.1} 0 1 1 {1:.1} 0z",
        -2.0 * w,
        2.0 * w
    )
}

fn corners(w: f32, h: f32) -> [(f32, f32); 4] {
    [(-w, -h), (w, -h), (w, h), (-w, h)]
}

fn rectangle(w: f32, h: f32) -> Outline {
    Outline::polygon(&corners(w, h))
}

/// A page whose lower edge is a wave.
fn page(w: f32, h: f32) -> Outline {
    let path = format!(
        "M{:.1} {:.1}h{:.1}v{:.1}q{:.1} -12 {5:.1} 0t{5:.1} 0z",
        -w,
        -h,
        2.0 * w,
        2.0 * h - 6.0,
        -w / 2.0,
        -w,
    );
    Outline::curved(&corners(w, h - 4.0), path).shifted(-3.0)
}

const PADDING: Size = Size::new(30.0, 22.0);

/// The radius of a person's head.
const HEAD: f32 = 16.0;

fn padded(label: Size, width: f32, height: f32) -> Size {
    let width = (label.width + PADDING.width + width).max(44.0);
    Size::new(width, label.height.max(21.0) + PADDING.height + height)
}

fn plain(label: Size) -> Size {
    padded(label, 0.0, 0.0)
}

fn wide(label: Size) -> Size {
    padded(label, 20.0, 0.0)
}

/// Sides that lean in by half the height.
fn leaning(label: Size) -> Size {
    padded(label, label.height + 14.0, 0.0)
}

fn tall(label: Size) -> Size {
    padded(label, 0.0, 14.0)
}

fn circled(label: Size) -> Size {
    let across = label.width.hypot(label.height).max(24.0) + 16.0;
    Size::new(across, across)
}

/// A rhombus flatter than a square one, that still has the label inside it.
fn rhombus(label: Size) -> Size {
    let width = label.width + 10.0 + 2.2 * (label.height + 10.0);
    Size::new(width, width / 2.2)
}

fn triangular(label: Size) -> Size {
    let width = label.width + 1.6 * label.height + 30.0;
    Size::new(width, label.height + 20.0 + label.width * 0.45)
}

/// How far a shape's side leans.
fn lean(h: f32) -> f32 {
    (h * 0.6).min(18.0)
}

pub static SHAPES: [Shape; 53] = [
    Shape {
        names: &["rect", "proc", "process", "rectangle"],
        fit: plain,
        outline: rectangle,
    },
    Shape {
        names: &["rounded", "event"],
        fit: plain,
        outline: |w, h| {
            let path = format!(
                "M{:.1} {:.1}h{:.1}a8 8 0 0 1 8 8v{:.1}a8 8 0 0 1 -8 8h{:.1}a8 8 0 0 1 -8 -8v{:.1}a8 8 0 0 1 8 -8z",
                8.0 - w,
                -h,
                2.0 * w - 16.0,
                2.0 * h - 16.0,
                16.0 - 2.0 * w,
                16.0 - 2.0 * h,
            );
            Outline::curved(&corners(w, h), path)
        },
    },
    Shape {
        names: &["stadium", "pill", "terminal"],
        fit: wide,
        outline: |w, h| {
            let path = format!(
                "M{:.1} {:.1}h{:.1}a{h:.1} {h:.1} 0 0 1 0 {:.1}h{:.1}a{h:.1} {h:.1} 0 0 1 0 {:.1}z",
                h - w,
                -h,
                2.0 * (w - h),
                2.0 * h,
                2.0 * (h - w),
                -2.0 * h,
            );
            let (a, b) = (h * 0.3, h * 0.7);
            let side = [(w - h, -h), (w - a, -b), (w, 0.0), (w - a, b), (w - h, h)];
            let back = side.iter().rev().map(|&(x, y)| (-x, y));
            let corners: Vec<(f32, f32)> = side.iter().copied().chain(back).collect();
            Outline::curved(&corners, path)
        },
    },
    Shape {
        names: &[
            "fr-rect",
            "subproc",
            "subprocess",
            "subroutine",
            "framed-rectangle",
        ],
        fit: wide,
        outline: |w, h| {
            let (a, b) = (8.0 - w, w - 8.0);
            rectangle(w, h)
                .and(Paint::Line, line(&[(a, -h), (a, h)]))
                .and(Paint::Line, line(&[(b, -h), (b, h)]))
        },
    },
    Shape {
        names: &["cyl", "db", "database", "cylinder"],
        fit: tall,
        outline: |w, h| cylinder(w, h, false),
    },
    Shape {
        names: &["lin-cyl", "disk", "lined-cylinder"],
        fit: |label| padded(label, 0.0, 26.0),
        outline: |w, h| cylinder(w, h, true),
    },
    Shape {
        names: &["das", "h-cyl", "horizontal-cylinder"],
        fit: wide,
        outline: |w, h| {
            let side = w - 7.0;
            let path = format!(
                "M{side:.1} {:.1}a7 {h:.1} 0 0 1 0 {1:.1}h{2:.1}a7 {h:.1} 0 0 1 0 -{1:.1}z",
                -h,
                2.0 * h,
                -2.0 * side,
            );
            let rim = format!("M{side:.1} {:.1}a7 {h:.1} 0 0 0 0 {:.1}", -h, 2.0 * h);
            Outline::curved(&corners(w, h), path).and(Paint::Line, rim)
        },
    },
    Shape {
        names: &["circle", "circ"],
        fit: circled,
        outline: Outline::ellipse,
    },
    Shape {
        names: &["ellipse"],
        fit: |label| Size::new(label.width * 1.25 + 34.0, label.height * 1.3 + 22.0),
        outline: Outline::ellipse,
    },
    Shape {
        names: &["dbl-circ", "double-circle"],
        fit: |label| {
            let inner = circled(label).width + 10.0;
            Size::new(inner, inner)
        },
        outline: |w, h| Outline::ellipse(w, h).and(Paint::Line, round(w - 5.0, h - 5.0)),
    },
    Shape {
        names: &["odd"],
        fit: wide,
        outline: |w, h| Outline::polygon(&[(-w, -h), (w, -h), (w, h), (-w, h), (lean(h) - w, 0.0)]),
    },
    Shape {
        names: &["diam", "decision", "diamond", "question"],
        fit: rhombus,
        outline: |w, h| Outline::polygon(&[(0.0, -h), (w, 0.0), (0.0, h), (-w, 0.0)]),
    },
    Shape {
        names: &["hex", "hexagon", "prepare"],
        fit: wide,
        outline: |w, h| {
            let x = w - lean(h);
            Outline::polygon(&[(-x, -h), (x, -h), (w, 0.0), (x, h), (-x, h), (-w, 0.0)])
        },
    },
    Shape {
        names: &["lean-r", "in-out", "lean-right"],
        fit: leaning,
        outline: |w, h| {
            let x = w - 2.0 * lean(h);
            Outline::polygon(&[(-x, -h), (w, -h), (x, h), (-w, h)])
        },
    },
    Shape {
        names: &["lean-l", "out-in", "lean-left"],
        fit: leaning,
        outline: |w, h| {
            let x = w - 2.0 * lean(h);
            Outline::polygon(&[(-w, -h), (x, -h), (w, h), (-x, h)])
        },
    },
    Shape {
        names: &["trap-b", "priority", "trapezoid", "trapezoid-bottom"],
        fit: leaning,
        outline: |w, h| {
            let x = w - 2.0 * lean(h);
            Outline::polygon(&[(-x, -h), (x, -h), (w, h), (-w, h)])
        },
    },
    Shape {
        names: &["trap-t", "manual", "inv-trapezoid", "trapezoid-top"],
        fit: leaning,
        outline: |w, h| {
            let x = w - 2.0 * lean(h);
            Outline::polygon(&[(-w, -h), (w, -h), (x, h), (-x, h)])
        },
    },
    Shape {
        names: &["text"],
        fit: |label| Size::new(label.width + 10.0, label.height + 10.0),
        outline: |w, h| Outline {
            parts: Vec::new(),
            ..rectangle(w, h)
        },
    },
    Shape {
        names: &["notch-rect", "card", "notched-rectangle"],
        fit: plain,
        outline: |w, h| {
            let notch = [(12.0 - w, -h), (w, -h), (w, h), (-w, h), (-w, 12.0 - h)];
            Outline::polygon(&notch)
        },
    },
    Shape {
        names: &[
            "lin-rect",
            "lin-proc",
            "lined-process",
            "lined-rectangle",
            "shaded-process",
        ],
        fit: wide,
        outline: |w, h| rectangle(w, h).and(Paint::Line, line(&[(8.0 - w, -h), (8.0 - w, h)])),
    },
    Shape {
        names: &[
            "div-rect",
            "div-proc",
            "divided-process",
            "divided-rectangle",
        ],
        fit: tall,
        outline: |w, h| {
            let y = 12.0 - h;
            rectangle(w, h)
                .and(Paint::Line, line(&[(-w, y), (w, y)]))
                .shifted(5.0)
        },
    },
    Shape {
        names: &["win-pane", "internal-storage", "window-pane"],
        fit: |label| padded(label, 14.0, 14.0),
        outline: |w, h| {
            let (x, y) = (10.0 - w, 10.0 - h);
            rectangle(w, h)
                .and(Paint::Line, line(&[(x, -h), (x, h)]))
                .and(Paint::Line, line(&[(-w, y), (w, y)]))
                .shifted(5.0)
        },
    },
    Shape {
        names: &["tag-rect", "tag-proc", "tagged-process", "tagged-rectangle"],
        fit: plain,
        outline: |w, h| {
            let tag = [(w, h - 14.0), (w - 14.0, h)];
            rectangle(w, h).and(Paint::Line, line(&tag))
        },
    },
    Shape {
        names: &["st-rect", "procs", "processes", "stacked-rectangle"],
        fit: plain,
        outline: |w, h| rectangle(w, h).stacked(),
    },
    Shape {
        names: &["datastore", "data-store"],
        fit: plain,
        outline: |w, h| {
            let fill = closed(&corners(w, h));
            Outline {
                parts: vec![
                    (Paint::Line, line(&[(-w, -h), (w, -h)])),
                    (Paint::Line, line(&[(-w, h), (w, h)])),
                ],
                ..Outline::curved(&corners(w, h), fill)
            }
        },
    },
    Shape {
        names: &["doc", "document"],
        fit: tall,
        outline: page,
    },
    Shape {
        names: &["docs", "documents", "st-doc", "stacked-document"],
        fit: tall,
        outline: |w, h| page(w, h).stacked(),
    },
    Shape {
        names: &["lin-doc", "lined-document"],
        fit: |label| padded(label, 20.0, 14.0),
        outline: |w, h| page(w, h).and(Paint::Line, line(&[(8.0 - w, -h), (8.0 - w, h - 9.0)])),
    },
    Shape {
        names: &["tag-doc", "tagged-document"],
        fit: tall,
        outline: |w, h| {
            let tag = [(w, h - 20.0), (w - 16.0, h - 8.0)];
            page(w, h).and(Paint::Line, line(&tag))
        },
    },
    Shape {
        names: &["flag", "paper-tape"],
        fit: |label| padded(label, 0.0, 20.0),
        outline: |w, h| {
            let path = format!(
                "M{:.1} {:.1}q{2:.1} 12 {w:.1} 0t{w:.1} 0v{3:.1}q{4:.1} -12 {5:.1} 0t{5:.1} 0z",
                -w,
                6.0 - h,
                w / 2.0,
                2.0 * h - 12.0,
                -w / 2.0,
                -w,
            );
            Outline::curved(&corners(w, h - 6.0), path)
        },
    },
    Shape {
        names: &["delay", "half-rounded-rectangle"],
        fit: wide,
        outline: |w, h| {
            let path = format!(
                "M{:.1} {:.1}h{:.1}a{h:.1} {h:.1} 0 0 1 0 {:.1}h{:.1}z",
                -w,
                -h,
                2.0 * w - h,
                2.0 * h,
                h - 2.0 * w,
            );
            let (a, b) = (h * 0.3, h * 0.7);
            let round = [(w - h, -h), (w - a, -b), (w, 0.0), (w - a, b), (w - h, h)];
            let corners: Vec<(f32, f32)> = [(-w, -h)]
                .into_iter()
                .chain(round)
                .chain([(-w, h)])
                .collect();
            Outline::curved(&corners, path)
        },
    },
    Shape {
        names: &["curv-trap", "curved-trapezoid", "display"],
        fit: leaning,
        outline: |w, h| {
            let point = (h * 0.7).min(w);
            let path = format!(
                "M{:.1} 0l{point:.1} {:.1}h{2:.1}q{3:.1} {h:.1} 0 {4:.1}h-{2:.1}z",
                -w,
                -h,
                2.0 * (w - point),
                2.0 * point,
                2.0 * h,
            );
            let x = w - point;
            let corners = [(-w, 0.0), (-x, -h), (x, -h), (w, 0.0), (x, h), (-x, h)];
            Outline::curved(&corners, path)
        },
    },
    Shape {
        names: &["bow-rect", "bow-tie-rectangle", "stored-data"],
        fit: wide,
        outline: |w, h| {
            let path = format!(
                "M{:.1} {:.1}h{:.1}q-14 {h:.1} 0 {3:.1}h-{2:.1}q-14 -{h:.1} 0 -{3:.1}z",
                7.0 - w,
                -h,
                2.0 * w - 7.0,
                2.0 * h,
            );
            Outline::curved(&corners(w - 2.0, h), path)
        },
    },
    Shape {
        names: &["sl-rect", "manual-input", "sloped-rectangle"],
        fit: tall,
        outline: |w, h| Outline::polygon(&[(-w, 14.0 - h), (w, -h), (w, h), (-w, h)]).shifted(5.0),
    },
    Shape {
        names: &["notch-pent", "loop-limit", "notched-pentagon"],
        fit: wide,
        outline: |w, h| {
            let (x, y) = (w - 14.0, 12.0 - h);
            Outline::polygon(&[(-x, -h), (x, -h), (w, y), (w, h), (-w, h), (-w, y)])
        },
    },
    Shape {
        names: &["tri", "extract", "triangle"],
        fit: triangular,
        outline: |w, h| {
            Outline::polygon(&[(0.0, -h), (w, h), (-w, h)]).shifted((h - 18.0).max(0.0))
        },
    },
    Shape {
        names: &["flip-tri", "manual-file", "flipped-triangle"],
        fit: triangular,
        outline: |w, h| {
            Outline::polygon(&[(-w, -h), (w, -h), (0.0, h)]).shifted((18.0 - h).min(0.0))
        },
    },
    Shape {
        names: &["comment", "brace", "brace-l"],
        fit: wide,
        outline: |w, h| Outline {
            parts: vec![(Paint::Line, brace(-w, h, 1.0))],
            ..rectangle(w, h)
        },
    },
    Shape {
        names: &["brace-r"],
        fit: wide,
        outline: |w, h| Outline {
            parts: vec![(Paint::Line, brace(w, h, -1.0))],
            ..rectangle(w, h)
        },
    },
    Shape {
        names: &["braces"],
        fit: wide,
        outline: |w, h| Outline {
            parts: vec![
                (Paint::Line, brace(-w, h, 1.0)),
                (Paint::Line, brace(w, h, -1.0)),
            ],
            ..rectangle(w, h)
        },
    },
    Shape {
        names: &["cloud"],
        fit: |label| padded(label, 24.0, 24.0),
        outline: |w, h| {
            let (x, y) = (w * 0.5, h * 0.72);
            let (a, b) = (w * 0.3, h * 0.36);
            let path = format!(
                "M{:.1} {y:.1}a{b:.1} {b:.1} 0 0 1 0 -{4:.1}a{a:.1} {b:.1} 0 0 1 {x:.1} -{b:.1}\
                 a{a:.1} {b:.1} 0 0 1 {1:.1} {2:.1}a{b:.1} {b:.1} 0 0 1 {3:.1} {4:.1}z",
                -x - a * 0.5,
                x + a * 0.5,
                b * 0.6,
                a * 0.5,
                2.0 * y - b * 1.0,
            );
            Outline::curved(&corners(w * 0.85, h * 0.8), path)
        },
    },
    Shape {
        names: &["bang"],
        fit: |label| padded(label, 0.45 * label.width, 30.0),
        outline: |w, h| {
            const POINTS: usize = 20;
            let corners: Vec<(f32, f32)> = (0..2 * POINTS)
                .map(|corner| {
                    let angle = corner as f32 * std::f32::consts::PI / POINTS as f32;
                    let out = if corner % 2 == 0 { 1.0 } else { 0.86 };
                    (w * out * angle.cos(), h * out * angle.sin())
                })
                .collect();
            Outline::polygon(&corners)
        },
    },
    // signs without words
    Shape {
        names: &["sm-circ", "small-circle", "start"],
        fit: |_| Size::new(16.0, 16.0),
        outline: |w, h| {
            let dot = (Paint::Solid, round(w, h));
            Outline {
                parts: vec![dot],
                ..Outline::ellipse(w, h)
            }
        },
    },
    Shape {
        names: &["f-circ", "filled-circle", "junction"],
        fit: |_| Size::new(14.0, 14.0),
        outline: |w, h| {
            let dot = (Paint::Solid, round(w, h));
            Outline {
                parts: vec![dot],
                ..Outline::ellipse(w, h)
            }
        },
    },
    Shape {
        names: &["fr-circ", "framed-circle", "stop"],
        fit: |_| Size::new(20.0, 20.0),
        outline: |w, h| Outline::ellipse(w, h).and(Paint::Solid, round(w - 4.0, h - 4.0)),
    },
    Shape {
        names: &["cross-circ", "summary", "crossed-circle"],
        fit: |_| Size::new(36.0, 36.0),
        outline: |w, h| {
            let (x, y) = (w * 0.707, h * 0.707);
            Outline::ellipse(w, h)
                .and(Paint::Line, line(&[(-x, -y), (x, y)]))
                .and(Paint::Line, line(&[(-x, y), (x, -y)]))
        },
    },
    Shape {
        names: &["business-ellipse"],
        fit: |label| Size::new(label.width * 1.25 + 54.0, label.height * 1.3 + 22.0),
        outline: |w, h| {
            // across its right end
            let slash = line(&[(w * 0.6, h * 0.8), (w * 0.85, -h * 0.527)]);
            Outline::ellipse(w, h).and(Paint::Line, slash)
        },
    },
    Shape {
        // a body with a head over it
        names: &["person"],
        fit: |label| padded(label, 0.0, 2.0 * HEAD),
        outline: |w, h| {
            let top = HEAD - h;
            let (across, down) = (2.0 * w - 20.0, h - top - 20.0);
            let body = format!(
                "M{:.1} {top:.1}h{across:.1}a10 10 0 0 1 10 10v{down:.1}a10 10 0 0 1 -10 10\
                 h-{across:.1}a10 10 0 0 1 -10 -10v-{down:.1}a10 10 0 0 1 10 -10z",
                10.0 - w,
            );
            let head = format!(
                "M-{HEAD} {top:.1}a{HEAD} {HEAD} 0 1 1 {0} 0a{HEAD} {HEAD} 0 1 1 -{0} 0z",
                2.0 * HEAD,
            );
            let corners = [
                (-w, top),
                (-HEAD, top),
                (-HEAD, -h),
                (HEAD, -h),
                (HEAD, top),
                (w, top),
                (w, h),
                (-w, h),
            ];
            Outline::curved(&corners, body)
                .and(Paint::Filled, head)
                .shifted(HEAD)
        },
    },
    Shape {
        names: &["choice"],
        fit: |_| Size::new(32.0, 32.0),
        outline: |w, h| Outline::polygon(&[(0.0, -h), (w, 0.0), (0.0, h), (-w, 0.0)]),
    },
    Shape {
        names: &["fork", "join"],
        fit: |_| Size::new(80.0, 10.0),
        outline: |w, h| Outline {
            parts: vec![(Paint::Solid, closed(&corners(w, h)))],
            ..rectangle(w, h)
        },
    },
    Shape {
        names: &["upright-bar"],
        fit: |_| Size::new(10.0, 80.0),
        outline: |w, h| Outline {
            parts: vec![(Paint::Solid, closed(&corners(w, h)))],
            ..rectangle(w, h)
        },
    },
    Shape {
        names: &["hourglass", "collate"],
        fit: |_| Size::new(36.0, 40.0),
        outline: |w, h| {
            let path = closed(&[(-w, -h), (w, -h), (-w, h), (w, h)]);
            Outline::curved(&corners(w, h), path)
        },
    },
    Shape {
        names: &["bolt", "com-link", "lightning-bolt"],
        fit: |_| Size::new(34.0, 52.0),
        outline: |w, h| {
            let bolt = [
                (w * 0.5, -h),
                (-w, h * 0.15),
                (-w * 0.1, h * 0.15),
                (-w * 0.5, h),
                (w, -h * 0.15),
                (w * 0.1, -h * 0.15),
            ];
            Outline::curved(&corners(w * 0.6, h), closed(&bolt))
        },
    },
];

fn cylinder(w: f32, h: f32, is_lined: bool) -> Outline {
    let lid = 7.0;
    let (top, side) = (lid - h, 2.0 * (h - lid));
    let path = format!(
        "M{0:.1} {top:.1}a{w:.1} {lid} 0 0 1 {1:.1} 0v{side:.1}a{w:.1} {lid} 0 0 1 -{1:.1} 0z",
        -w,
        2.0 * w,
    );
    let rim = |y: f32| format!("M{:.1} {y:.1}a{w:.1} {lid} 0 0 0 {:.1} 0", -w, 2.0 * w);
    let outline = Outline::curved(&corners(w, h), path).and(Paint::Line, rim(top));
    if is_lined {
        return outline.and(Paint::Line, rim(top + 9.0)).shifted(10.0);
    }
    outline.shifted(6.0)
}

/// A curly brace at `x` whose point is on the side away from `inwards`.
fn brace(x: f32, h: f32, inwards: f32) -> String {
    let (curl, side) = (5.0 * inwards, h - 10.0);
    format!(
        "M{:.1} {:.1}q{2} 0 {2} 5v{side:.1}q0 5 {2} 5q{curl} 0 {curl} 5v{side:.1}q0 5 {curl} 5",
        x + 2.0 * curl,
        -h,
        -curl,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_has_its_label_inside_it() {
        let label = Size::new(90.0, 21.0);
        for shape in &SHAPES {
            let size = shape.size_around(label);
            let outline = shape.outline(size);
            assert!(outline.border.len() >= 3, "{shape:?}");
            let is_drawn = !outline.parts.is_empty();
            assert_eq!(is_drawn, shape.names[0] != "text", "{shape:?}");
            if !shape.is_wordless() {
                assert!(
                    size.width >= label.width && size.height >= label.height,
                    "{shape:?}"
                );
            }
        }
    }

    #[test]
    fn no_name_stands_for_two_shapes() {
        let mut names: Vec<&str> = SHAPES.iter().flat_map(|s| s.names).copied().collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
