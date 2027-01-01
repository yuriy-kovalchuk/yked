//! One member of a class, as it is shown: `+getPoints() : List<int>`.

use crate::mermaid::label::{Label, generics};

#[derive(Debug)]
pub struct Member {
    pub label: Label,
    pub is_method: bool,
}

impl Member {
    /// Reads `+getPoints(int n)* List~int~`. A `*` marks what is abstract, a `$` what is static.
    pub fn read(text: &str) -> Self {
        let text = text.trim();
        let (mut shown, mut mark) = (String::new(), None);
        let mut take_mark = |text: &str| -> String {
            let bare = text.trim_end_matches(['*', '$']);
            mark = text[bare.len()..].chars().next().or(mark);
            bare.trim().to_string()
        };
        // the sign for who sees it is no part of its type: a package's is `~`
        let signs = text.len() - text.trim_start_matches(['+', '-', '#', '~']).len();
        let (sign, rest) = text.split_at(signs.min(1));
        let method = rest.rfind(')').filter(|_| rest.contains('('));
        if let Some(end) = method {
            shown += &generics(&rest[..=end]);
            let after = rest[end + 1..].trim();
            // the mark stands after the brackets or after what is returned
            let marks = after.len() - after.trim_start_matches(['*', '$']).len();
            take_mark(&after[..marks]);
            let returned = take_mark(&after[marks..]);
            let returned = returned.trim_start_matches(':').trim();
            if !returned.is_empty() {
                shown += " : ";
                shown += &generics(returned);
            }
        } else {
            shown += &generics(&take_mark(rest));
        }
        let label = Label::plain(&format!("{sign}{}", shown.trim()));
        Self {
            label: label.in_look(|run| {
                run.italic = mark == Some('*');
                run.underline = mark == Some('$');
            }),
            is_method: method.is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_is_shown_with_its_types_and_marks() {
        let cases = [
            ("+String owner", "+String owner", false, ""),
            ("List~int~ position", "List<int> position", false, ""),
            ("-idCard : IdCard", "-idCard : IdCard", false, ""),
            ("~count$", "~count", false, "underline"),
            ("+deposit(amount) bool", "+deposit(amount) : bool", true, ""),
            ("+draw()*", "+draw()", true, "italic"),
            ("+find(id)$ Item", "+find(id) : Item", true, "underline"),
            ("make() Item*", "make() : Item", true, "italic"),
            ("+m() List~List~int~~", "+m() : List<List<int>>", true, ""),
            ("#set(List~T~ a)", "#set(List<T> a)", true, ""),
            ("a < b <br> c", "a < b <br> c", false, ""),
        ];
        for (text, shown, is_method, look) in cases {
            let member = Member::read(text);
            let run = &member.label.lines[0][0];
            assert_eq!(run.text, shown);
            assert_eq!(member.is_method, is_method, "{text}");
            let read = match (run.italic, run.underline) {
                (true, _) => "italic",
                (_, true) => "underline",
                _ => "",
            };
            assert_eq!(read, look, "{text}");
        }
        for text in ["", "~", "é(", ")", "*", "~~~", ") * ("] {
            Member::read(text);
        }
    }
}
