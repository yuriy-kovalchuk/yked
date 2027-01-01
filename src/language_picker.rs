//! The command palette's "Change language": every language as a list, for a file whose name
//! tells the wrong one or none.

use crate::name_picker::{NamePicker, Named};
use crate::syntax::LanguageChoice;

pub type LanguagePicker = NamePicker<LanguageChoice>;

impl LanguagePicker {
    /// The list with `current` selected.
    pub fn new(current: LanguageChoice) -> Self {
        Self::of(LanguageChoice::all(), current.name())
    }
}

impl Named for LanguageChoice {
    fn name(&self) -> &str {
        LanguageChoice::name(*self)
    }

    /// `js` and `yml` find a language too.
    fn fits(&self, query: &str) -> bool {
        let is_called = matches!(self, Self::Chosen(language) if language.is_called(query));
        is_called || LanguageChoice::name(*self).to_lowercase().contains(query)
    }
}

#[cfg(all(test, feature = "lang-javascript", feature = "lang-yaml"))]
mod tests {
    use super::*;
    use crate::popup::QueryInput;

    #[test]
    fn a_language_is_found_by_what_it_is_called() {
        for (query, name) in [
            ("yaml", "YAML"),
            ("yml", "YAML"),
            ("JS", "JavaScript"),
            ("auto", "Automatic (by the file's name)"),
        ] {
            let mut picker = LanguagePicker::new(LanguageChoice::ByName);
            query.chars().for_each(|c| picker.type_char(c));
            assert!(
                picker.shown().any(|choice| choice.name() == name),
                "{query}"
            );
        }
        let current = crate::syntax::Language::named("yaml").unwrap();
        let picker = LanguagePicker::new(LanguageChoice::Chosen(current));
        assert_eq!(picker.chosen().unwrap().name(), "YAML");
    }
}
