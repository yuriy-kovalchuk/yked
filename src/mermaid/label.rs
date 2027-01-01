//! A label: its lines, which of its words are bold or slanted, and the room it takes.

use unicode_width::UnicodeWidthChar;

use super::geometry::Size;

pub const FONT_SIZE: f32 = 16.0;
pub const LINE_HEIGHT: f32 = 21.0;

/// A longer label is broken between words, as Mermaid does.
pub const WRAP_WIDTH: f32 = 240.0;

/// The widths of `' '` to `'~'` in Arial (and Liberation Sans, which copies them), in
/// hundredths of the font's size.
const WIDTHS: [u8; 95] = [
    28, 28, 36, 56, 56, 89, 67, 19, 33, 33, 39, 58, 28, 33, 28, 28, 56, 56, 56, 56, 56, 56, 56, 56,
    56, 56, 28, 28, 58, 58, 58, 56, 102, 67, 67, 72, 72, 67, 61, 78, 72, 28, 50, 67, 56, 83, 72,
    78, 67, 78, 72, 67, 61, 72, 67, 94, 67, 67, 61, 28, 28, 28, 47, 56, 33, 56, 56, 50, 56, 56, 28,
    56, 56, 22, 22, 50, 22, 83, 56, 56, 56, 56, 33, 50, 28, 56, 50, 72, 50, 50, 50, 33, 26, 33, 58,
];

/// Text of one look.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Label {
    pub lines: Vec<Vec<Run>>,
    pub size: Size,
}

impl Label {
    /// Reads `raw` as Mermaid does: `<br/>` and line ends break it, `#quot;` and `#9829;` are
    /// characters, and text in backquotes is Markdown. Lines wider than `wrap` are broken.
    pub fn new(raw: &str, wrap: f32) -> Self {
        let raw = raw.trim();
        let markdown = raw
            .strip_prefix('`')
            .and_then(|rest| rest.strip_suffix('`'));
        let text = plain_breaks(markdown.unwrap_or(raw));
        let mut look = Run::default();
        let mut lines = Vec::new();
        for line in text.lines() {
            let runs = runs_of(line.trim(), markdown.is_some(), &mut look);
            lines.extend(wrapped(runs, wrap));
        }
        while lines.last().is_some_and(Vec::is_empty) {
            lines.pop();
        }
        Self::of(lines)
    }

    /// `text` as it is, on one line.
    pub fn plain(text: &str) -> Self {
        let run = Run {
            text: text.to_string(),
            ..Run::default()
        };
        Self::of(if text.is_empty() {
            vec![]
        } else {
            vec![vec![run]]
        })
    }

    fn of(lines: Vec<Vec<Run>>) -> Self {
        let width = lines.iter().map(|line| width_of(line)).fold(0.0, f32::max);
        let size = Size::new(width, lines.len() as f32 * LINE_HEIGHT);
        Self { lines, size }
    }

    /// With all of its words changed by `look`.
    pub fn in_look(mut self, look: impl Fn(&mut Run)) -> Self {
        self.lines.iter_mut().flatten().for_each(look);
        Self::of(self.lines)
    }

    pub fn bold(self) -> Self {
        self.in_look(|run| run.bold = true)
    }

    /// This one and `right` on its first line, with a space between them.
    pub fn beside(mut self, right: Self) -> Self {
        let mut lines = right.lines.into_iter();
        if let (Some(last), Some(first)) = (self.lines.last_mut(), lines.next()) {
            if let Some(run) = last.last_mut() {
                run.text.push(' ');
            }
            last.extend(first);
        }
        self.lines.extend(lines);
        Self::of(self.lines)
    }

    /// `self` with the lines of `below` under its own.
    pub fn over(mut self, below: Self) -> Self {
        self.lines.extend(below.lines);
        self.size.width = self.size.width.max(below.size.width);
        self.size.height = self.lines.len() as f32 * LINE_HEIGHT;
        self
    }

    /// Its first line, cut to fit in `room`, with a sign that there is more.
    pub fn shortened(mut self, room: f32) -> Self {
        if self.size.width <= room && self.lines.len() < 2 {
            return self;
        }
        self.lines.truncate(1);
        let mut left = room - text_width("…", false);
        if left < 0.0 {
            return Self::default();
        }
        for run in self.lines.iter_mut().flatten() {
            let end = run.text.char_indices().find(|&(at, c)| {
                left -= text_width(&run.text[at..at + c.len_utf8()], run.bold);
                left < 0.0
            });
            run.text.truncate(end.map_or(run.text.len(), |(at, _)| at));
        }
        if let Some(run) = self.lines.iter_mut().flatten().next_back() {
            run.text.push('…');
        }
        Self::of(self.lines)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// `text` with the types Mermaid writes `List~int~` as `List<int>`. Tildes that are no pairs stay
/// as they are.
pub fn generics(text: &str) -> String {
    let mut signs: Vec<char> = text.chars().collect();
    // the tildes before a type that has not ended
    let mut open = Vec::new();
    for (index, (at, c)) in text.char_indices().enumerate() {
        match c {
            '~' if opens(&text[at..]) => open.push(index),
            '~' => {
                if let Some(start) = open.pop() {
                    (signs[start], signs[index]) = ('<', '>');
                }
            }
            '\n' => open.clear(),
            _ => {}
        }
    }
    signs.into_iter().collect()
}

/// Whether the tilde `text` starts with is before a type, and not after one.
fn opens(text: &str) -> bool {
    let next = text[1..].chars().next();
    next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '[' | '(' | '?'))
}

/// Where the type between tildes that `text` starts with ends.
pub fn generics_end(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '~' if opens(&text[at..]) => depth += 1,
            '~' if depth > 0 => depth -= 1,
            '\n' | ';' => return None,
            _ => {}
        }
        if depth == 0 {
            return (at > 0).then_some(at + 1);
        }
    }
    None
}

/// The room `text` takes on one line.
pub fn text_width(text: &str, bold: bool) -> f32 {
    let hundredths: f32 = text
        .chars()
        .map(|c| match (c as usize).checked_sub(32) {
            Some(index) if index < WIDTHS.len() => f32::from(WIDTHS[index]),
            // arrows, signs and symbols
            _ if matches!(c, '\u{2190}'..'\u{2c00}') => 95.0,
            _ => c.width().unwrap_or(0) as f32 * 55.0,
        })
        .sum();
    hundredths / 100.0 * FONT_SIZE * if bold { 1.07 } else { 1.0 }
}

fn width_of(line: &[Run]) -> f32 {
    line.iter().map(|run| text_width(&run.text, run.bold)).sum()
}

/// `raw` with its HTML line breaks as line ends, and without what a picture can't show: the
/// names of icon fonts' icons (`fa:fa-car`), unless they are all it says.
fn plain_breaks(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tag = &rest[at..];
        match html_tag(tag) {
            Some((name, length)) if name.trim_matches('/').eq_ignore_ascii_case("br") => {
                out.push('\n');
                rest = &tag[length..];
            }
            _ => {
                out.push('<');
                rest = &tag[1..];
            }
        }
    }
    out.push_str(rest);
    let lines: Vec<String> = out
        .replace("\\n", "\n")
        .lines()
        .map(without_icons)
        .collect();
    lines.join("\n")
}

fn without_icons(line: &str) -> String {
    let is_icon = |word: &&str| {
        let prefix = word.split(':').next().unwrap_or_default();
        matches!(prefix, "fa" | "fab" | "fas" | "far" | "fal" | "fad" | "fak")
            && word.contains(":fa-")
    };
    if !line.contains(":fa-") {
        return line.to_string();
    }
    let words: Vec<&str> = line.split(' ').filter(|word| !is_icon(word)).collect();
    let words = words.join(" ");
    match line.trim().split_once(":fa-") {
        Some((_, icon)) if words.trim().is_empty() => icon.to_string(),
        _ => words,
    }
}

/// The runs of one line. `look` goes on from the line before: emphasis may span lines.
fn runs_of(line: &str, is_markdown: bool, look: &mut Run) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut push = |c: char, look: &Run| match runs.last_mut() {
        Some(last) if (last.bold, last.italic) == (look.bold, look.italic) => last.text.push(c),
        _ => runs.push(Run {
            text: c.to_string(),
            ..look.clone()
        }),
    };
    let mut rest = line;
    let mut before = ' ';
    while let Some(c) = rest.chars().next() {
        let mut taken = c.len_utf8();
        // `one_two` has no emphasis in it
        let goes_on = || {
            let after = rest.trim_start_matches('_').chars().next();
            after.is_some_and(char::is_alphanumeric)
        };
        let is_in_word = c == '_' && before.is_alphanumeric() && goes_on();
        if let Some((tag, length)) = html_tag(rest).filter(|(tag, _)| is_known(tag)) {
            match tag {
                "b" | "strong" => look.bold = true,
                "/b" | "/strong" => look.bold = false,
                "i" | "em" => look.italic = true,
                "/i" | "/em" => look.italic = false,
                _ => {}
            }
            taken = length;
        } else if let Some((entity, length)) = entity(rest) {
            push(entity, look);
            taken = length;
        } else if is_in_word {
            taken = rest.len() - rest.trim_start_matches('_').len();
            rest[..taken].chars().for_each(|c| push(c, look));
        } else if is_markdown && (rest.starts_with("**") || rest.starts_with("__")) {
            look.bold = !look.bold;
            taken = 2;
        } else if is_markdown && matches!(c, '*' | '_') {
            look.italic = !look.italic;
        } else {
            push(c, look);
        }
        before = rest[..taken].chars().next_back().unwrap_or(' ');
        rest = &rest[taken..];
    }
    runs
}

/// Where the first `wanted` in `text` is, if it is no further than `limit`.
fn find_near(text: &str, wanted: char, limit: usize) -> Option<usize> {
    let near = text.char_indices().take_while(|&(at, _)| at <= limit);
    near.into_iter()
        .find(|&(_, c)| c == wanted)
        .map(|(at, _)| at)
}

/// The HTML tag `text` starts with: its name (with the `/` of a closing one) and its length.
fn html_tag(text: &str) -> Option<(&str, usize)> {
    let inner = text.strip_prefix('<')?;
    let end = find_near(inner, '>', 200)?;
    let name = inner[..end].split([' ', '\t']).next()?;
    let letters = name.trim_matches('/');
    let is_tag = !letters.is_empty() && letters.chars().all(|c| c.is_ascii_alphanumeric());
    is_tag.then_some((name, end + 2))
}

/// Whether HTML has a tag that labels are written with; another is text in angle brackets.
fn is_known(tag: &str) -> bool {
    const TAGS: [&str; 18] = [
        "a", "b", "code", "div", "em", "font", "i", "img", "kbd", "p", "pre", "s", "small", "span",
        "strong", "sub", "sup", "u",
    ];
    TAGS.contains(&tag.trim_matches('/'))
}

/// Characters by the names HTML has for them, beside those in [`entity`].
const CHARACTERS: &str = "\
    Alpha Α Beta Β Gamma Γ Delta Δ Epsilon Ε Zeta Ζ Eta Η Theta Θ Iota Ι Kappa Κ Lambda Λ Mu Μ \
    Nu Ν Xi Ξ Omicron Ο Pi Π Rho Ρ Sigma Σ Tau Τ Upsilon Υ Phi Φ Chi Χ Psi Ψ Omega Ω \
    alpha α beta β gamma γ delta δ epsilon ε zeta ζ eta η theta θ iota ι kappa κ lambda λ mu μ \
    nu ν xi ξ omicron ο pi π rho ρ sigmaf ς sigma σ tau τ upsilon υ phi φ chi χ psi ψ omega ω \
    quot \" amp & lt < gt > apos ' infin ∞ hearts ♥ spades ♠ clubs ♣ diams ♦ check ✓ cross ✗ \
    larr ← uarr ↑ rarr → darr ↓ harr ↔ lArr ⇐ uArr ⇑ rArr ⇒ dArr ⇓ hArr ⇔ \
    copy © reg ® trade ™ deg ° plusmn ± times × divide ÷ minus − ne ≠ le ≤ ge ≥ asymp ≈ equiv ≡ \
    sum ∑ prod ∏ radic √ part ∂ int ∫ forall ∀ exist ∃ empty ∅ isin ∈ notin ∉ sub ⊂ sup ⊃ cap ∩ \
    cup ∪ and ∧ or ∨ not ¬ there4 ∴ micro µ para ¶ sect § middot · bull • hellip … ndash – \
    mdash — lsquo ‘ rsquo ’ ldquo “ rdquo ” laquo « raquo » lsaquo ‹ rsaquo › \
    cent ¢ pound £ yen ¥ euro € frac12 ½ frac14 ¼ frac34 ¾ sup1 ¹ sup2 ² sup3 ³ \
    iexcl ¡ iquest ¿ star ☆ starf ★ hash # num # semi ; colon : comma , lpar ( rpar ) lsqb [ \
    rsqb ] lcub { rcub } vert | sol / bsol \\ percnt % lowbar _ hyphen ‐";

/// The length of the name of a character (`#alpha;`) at the start of `text`, known or not.
pub fn entity_length(text: &str) -> Option<usize> {
    // after a word, as in `R&D;`, it is no more than an ampersand
    let Some(inner) = text.strip_prefix('#') else {
        return entity(text).map(|(_, length)| length);
    };
    let length = inner.find(|c: char| !c.is_ascii_alphanumeric())?;
    let is_name = (1..=32).contains(&length) && inner[length..].starts_with(';');
    is_name.then(|| text.len() - inner.len() + length + 1)
}

/// The character `#name;`, `#number;` or HTML's `&name;` at the start of `text` stands for, and
/// its length.
pub fn entity(text: &str) -> Option<(char, usize)> {
    let inner = text.strip_prefix(['#', '&'])?;
    let end = find_near(inner, ';', 8).filter(|&end| end > 0)?;
    let name = inner[..end].trim_start_matches('#');
    let number = match name.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => name.parse().ok(),
    };
    let named = || {
        let mut words = CHARACTERS.split(' ');
        words.find(|&word| word == name)?;
        words.next()?.chars().next()
    };
    let c = match number {
        Some(number) => char::from_u32(number).filter(|c| !c.is_control())?,
        None if name == "nbsp" => '\u{a0}',
        None if name.len() > 1 => named()?,
        None => return None,
    };
    Some((c, end + 2))
}

/// `line` broken between words where it gets wider than `wrap`.
fn wrapped(line: Vec<Run>, wrap: f32) -> Vec<Vec<Run>> {
    if width_of(&line) <= wrap {
        return vec![line];
    }
    let mut lines: Vec<Vec<Run>> = vec![Vec::new()];
    let mut used = 0.0;
    for run in line {
        for word in run.text.split_inclusive(' ') {
            let width = text_width(word.trim_end(), run.bold);
            if used > 0.0 && used + width > wrap {
                lines.push(Vec::new());
                used = 0.0;
            }
            used += text_width(word, run.bold);
            let current = lines.last_mut().expect("there is always a line");
            match current.last_mut() {
                Some(last) if (last.bold, last.italic) == (run.bold, run.italic) => {
                    last.text.push_str(word)
                }
                _ => current.push(Run {
                    text: word.to_string(),
                    ..run.clone()
                }),
            }
        }
    }
    for line in &mut lines {
        if let Some(last) = line.last_mut() {
            last.text.truncate(last.text.trim_end().len());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(raw: &str) -> Vec<String> {
        let text = |line: &Vec<Run>| line.iter().map(|run| run.text.as_str()).collect();
        Label::new(raw, WRAP_WIDTH).lines.iter().map(text).collect()
    }

    #[test]
    fn breaks_entities_and_icons_are_read() {
        assert_eq!(lines("a<br/>b<BR>c\nd"), ["a", "b", "c", "d"]);
        assert_eq!(lines("#quot;I #9829; you#quot; &lt;3"), ["\"I ♥ you\" <3"]);
        assert_eq!(lines("fa:fa-ban forbidden"), ["forbidden"]);
        assert_eq!(
            lines("fa:fa-spinner"),
            ["spinner"],
            "nothing else says what it is"
        );
        assert_eq!(lines("a < b and #1"), ["a < b and #1"]);
        assert!(Label::new("  ", WRAP_WIDTH).is_empty());
    }

    #[test]
    fn text_in_backquotes_is_markdown() {
        let label = Label::new("`a **b** _c_`", WRAP_WIDTH);
        let looks: Vec<(&str, bool, bool)> = label.lines[0]
            .iter()
            .map(|run| (run.text.as_str(), run.bold, run.italic))
            .collect();
        let expected = [
            ("a ", false, false),
            ("b", true, false),
            (" ", false, false),
            ("c", false, true),
        ];
        assert_eq!(looks, expected);
        assert_eq!(lines("a **b**"), ["a **b**"], "only in backquotes");
    }

    #[test]
    fn a_long_label_is_broken_between_words() {
        let label = Label::new(&"word ".repeat(20), WRAP_WIDTH);
        assert!(label.lines.len() > 1);
        assert!(label.size.width <= WRAP_WIDTH);
        assert!(label.lines.iter().all(|line| !line[0].text.ends_with(' ')));
        assert_eq!(lines(&"x".repeat(60)).len(), 1, "a word is never cut");
    }
}
