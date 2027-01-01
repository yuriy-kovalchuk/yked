//! The colours of things that are told apart by colour: those the text names, or the theme's.

use super::config::Config;
use super::svg::{Colors, plain_color};

/// How many colours Mermaid's themes have for this.
const MOST: usize = 12;

#[derive(Debug, Default, PartialEq)]
pub struct Palette {
    named: Vec<Option<String>>,
}

impl Palette {
    /// What `themeVariables` names: `cScale0`, `cScale1` ...
    pub fn read(config: &Config) -> Self {
        let named = (0..MOST).map(|index| {
            let color = config.get(&format!("themeVariables.cScale{index}"))?;
            plain_color(color)
        });
        Self {
            named: named.collect(),
        }
    }

    /// `#f00, #0f0, blue`
    pub fn list(text: &str) -> Self {
        Self {
            named: text.split(',').take(MOST).map(plain_color).collect(),
        }
    }

    pub fn color(&self, index: usize, colors: &Colors) -> String {
        let named = self.named.get(index % MOST).cloned().flatten();
        named.unwrap_or_else(|| colors.series[index % colors.series.len()].to_string())
    }
}
