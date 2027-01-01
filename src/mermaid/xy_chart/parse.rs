//! Reading an XY chart's text, line by line.

use super::{Axis, Kind, Plot, ValuesAt, XyChart};
use crate::mermaid::Error;
use crate::mermaid::palette::Palette;
use crate::mermaid::source::{Cursor, Source, first_word, split_outside_quotes, unquoted};

/// The furthest a number may be from 0, so that none is lost in what is worked out from it.
const FURTHEST: f64 = 1e100;

pub fn read(source: &Source) -> Result<XyChart, Error> {
    let config = &source.config;
    let side = |name: &str, default: f32| {
        let side = config.number(&format!("xyChart.{name}"));
        side.unwrap_or(default).clamp(200.0, 2000.0)
    };
    let palette = config.get("themeVariables.xyChart.plotColorPalette");
    let values_on_bars = match config.is("xyChart.showDataLabelOutsideBar", false) {
        true => ValuesAt::Outside,
        false => ValuesAt::Inside,
    };
    let mut chart = XyChart {
        title: None,
        is_sideways: config.get("xyChart.chartOrientation") == Some("horizontal"),
        width: side("width", 700.0),
        height: side("height", 500.0),
        shows_legend: config.is("xyChart.showLegend", true),
        values_on_bars: config
            .is("xyChart.showDataLabel", false)
            .then_some(values_on_bars),
        categories: Axis::default(),
        values: Axis::default(),
        plots: Vec::new(),
        palette: palette.map_or_else(Palette::default, Palette::list),
    };
    let mut cursor = source.cursor();
    cursor.skip_spaces();
    for (name, is_sideways) in [("horizontal", true), ("vertical", false)] {
        if cursor.eat(name) {
            chart.is_sideways = is_sideways;
        }
    }
    loop {
        cursor.skip_to_statement();
        if cursor.is_done() {
            break;
        }
        if cursor.skips_description() {
            continue;
        }
        let here = cursor.clone();
        let (word, rest) = first_word(cursor.line());
        match word {
            "title" => chart.title = Some(unquoted(rest).to_string()),
            "x-axis" => chart.categories = axis(rest, &here)?,
            "y-axis" => {
                chart.values = axis(rest, &here)?;
                if !chart.values.names.is_empty() {
                    return Err(here.error("the y-axis has numbers, and no names"));
                }
            }
            "line" => chart.plots.push(plot(Kind::Line, rest, &here)?),
            "bar" => chart.plots.push(plot(Kind::Bar, rest, &here)?),
            _ => return Err(here.unexpected()),
        }
    }
    Ok(chart)
}

/// `title ["a", b]`, `title 0 --> 10`, or only one of both.
fn axis(text: &str, here: &Cursor) -> Result<Axis, Error> {
    let (title, rest) = titled(text);
    if let Some(names) = rest.strip_prefix('[') {
        let names = names.strip_suffix(']');
        let names = names.ok_or_else(|| here.error("'[' is not closed"))?;
        let names = split_outside_quotes(names, ',').map(|name| unquoted(name).to_string());
        return Ok(Axis {
            title: title.to_string(),
            names: names.collect(),
            range: None,
        });
    }
    let Some((start, end)) = rest.split_once("-->") else {
        return Ok(Axis {
            title: format!("{title}{rest}"),
            ..Axis::default()
        });
    };
    let start = start.trim();
    // a title without quotes is before the first number
    let (words, start) = start.rsplit_once([' ', '\t']).unwrap_or(("", start));
    let (Some(start), Some(end)) = (number(start), number(end)) else {
        return Err(here.error("an axis goes from a number to a number"));
    };
    Ok(Axis {
        title: format!("{title}{}", words.trim()),
        names: Vec::new(),
        range: Some((start, end)),
    })
}

/// `"name" [1, 2 "two", 3]`
fn plot(kind: Kind, text: &str, here: &Cursor) -> Result<Plot, Error> {
    let (name, rest) = titled(text);
    let values = rest
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    let values = values.ok_or_else(|| here.error("the values stand in '[' and ']'"))?;
    let values = split_outside_quotes(values, ',').map(|value| {
        let (value, label) = first_word(value);
        let value = number(value).ok_or_else(|| here.error(format!("'{value}' is no number")))?;
        Ok((value, unquoted(label).to_string()))
    });
    Ok(Plot {
        kind,
        name: name.to_string(),
        values: values.collect::<Result<_, _>>()?,
    })
}

/// A title, in quotes or up to a `[`, and what follows it.
fn titled(text: &str) -> (&str, &str) {
    if let Some(inner) = text.strip_prefix('"')
        && let Some((title, rest)) = inner.split_once('"')
    {
        return (title, rest.trim());
    }
    match text.find('[') {
        Some(at) => (text[..at].trim(), text[at..].trim()),
        None => ("", text),
    }
}

fn number(text: &str) -> Option<f64> {
    let number: f64 = text.trim().parse().ok()?;
    (number.abs() <= FURTHEST).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_and_plots_are_read() {
        let text = "xychart horizontal\ntitle \"T\"\nx-axis Months of it [jan, \"feb, mar\"]\n\
                    y-axis Revenue in $ -1 --> 1.5e3\nbar [1, +2]\nline \"a b\" [.5 \"half\", -3]";
        let chart = read(&Source::read(text)).unwrap();
        assert!(chart.is_sideways);
        assert_eq!(chart.categories.title, "Months of it");
        assert_eq!(chart.categories.names, ["jan", "feb, mar"]);
        assert_eq!(chart.values.title, "Revenue in $");
        assert_eq!(chart.values.range, Some((-1.0, 1500.0)));
        let values: Vec<_> = chart.plots.iter().map(|plot| &plot.values[..]).collect();
        let none = String::new;
        assert_eq!(values[0], [(1.0, none()), (2.0, none())]);
        assert_eq!(values[1], [(0.5, "half".to_string()), (-3.0, none())]);
        assert_eq!(chart.plots[1].name, "a b");
    }

    #[test]
    fn what_is_wrong_is_said_on_its_line() {
        for wrong in [
            "bar [1, two]",
            "bar 1",
            "line [1",
            "x-axis [a",
            "x-axis a --> b",
            "dots [1]",
        ] {
            let error = read(&Source::read(&format!("xychart\n{wrong}"))).unwrap_err();
            assert!(matches!(error, Error::Invalid { line: 2, .. }), "{wrong}");
        }
    }
}
