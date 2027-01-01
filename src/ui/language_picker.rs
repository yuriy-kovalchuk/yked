//! The command palette's "Change language": every language, the typed filter above them.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Span;

use super::conflicts::Drawn;
use super::name_picker::{self, Words};
use crate::language_picker::LanguagePicker;

const WORDS: Words = Words {
    title: " Languages ",
    noun: "language",
    hint: "Type a language's name",
    nothing: "No language is called that",
};

/// Draws the popup over `screen`; returns where its rows and its keys are.
pub fn render(frame: &mut Frame, picker: &LanguagePicker, screen: Rect) -> Drawn {
    let row = |choice: &crate::syntax::LanguageChoice| vec![Span::raw(choice.name())];
    name_picker::render(frame, picker, &WORDS, row, screen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::popup::QueryInput;
    use crate::syntax::LanguageChoice;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn the_picker_lists_the_languages_under_the_two_that_are_none() {
        let mut picker = LanguagePicker::new(LanguageChoice::ByName);
        let drawn = |picker: &LanguagePicker| {
            let mut terminal = Terminal::new(TestBackend::new(60, 20)).unwrap();
            terminal
                .draw(|frame| {
                    render(frame, picker, frame.area());
                })
                .unwrap();
            crate::testing::screen_rows(terminal.backend().buffer()).join("\n")
        };
        let text = drawn(&picker);
        for shown in ["Languages", "Automatic (by the file's name)", "Plain text"] {
            assert!(text.contains(shown), "{text}");
        }
        "zzz".chars().for_each(|c| picker.type_char(c));
        assert!(drawn(&picker).contains("No language is called that"));
    }
}
