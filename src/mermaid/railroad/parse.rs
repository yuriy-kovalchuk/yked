//! Reading grammars: EBNF, ABNF, PEG, and Mermaid's own calls.

use super::{Railroad, Track};
use crate::mermaid::Error;
use crate::mermaid::source::{Cursor, Source, unquoted};

/// Brackets in brackets; more is a mistake, not a grammar.
const MAX_DEPTH: usize = 40;
const MAX_TRACKS: usize = 3000;

/// How rules are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notation {
    Ebnf,
    Abnf,
    Peg,
    /// `sequence(terminal("a"), nonterminal("b"))`
    Calls,
}

impl Notation {
    /// What stands between a rule's name and what it is; the longer ones come first.
    fn assigns(self) -> &'static [&'static str] {
        match self {
            Self::Ebnf => &["::=", ":=", "="],
            Self::Abnf => &["=/", "="],
            Self::Peg => &["<-", "←", "="],
            Self::Calls => &["="],
        }
    }

    fn divides_choices(self) -> char {
        if self == Self::Ebnf { '|' } else { '/' }
    }
}

pub fn read(source: &Source) -> Result<Railroad, Error> {
    let kind = source.kind.trim_end_matches("-beta");
    let mut reader = Reader {
        cursor: source.cursor(),
        notation: match kind {
            "railroad-ebnf" => Notation::Ebnf,
            "railroad-abnf" => Notation::Abnf,
            "railroad-peg" => Notation::Peg,
            _ => Notation::Calls,
        },
        depth: 0,
        count: 0,
    };
    let mut title = None;
    let mut rules = Vec::new();
    loop {
        reader.skip()?;
        if reader.cursor.is_done() {
            return Ok(Railroad { title, rules });
        }
        if reader.cursor.skips_description() {
            continue;
        }
        let mut ahead = reader.cursor.clone();
        if ahead.keyword(&["title"]).is_some() {
            title = Some(unquoted(ahead.line().trim_end_matches(';').trim()).to_string());
            reader.cursor = ahead;
            continue;
        }
        rules.push(reader.rule()?);
    }
}

struct Reader<'a> {
    cursor: Cursor<'a>,
    notation: Notation,
    depth: usize,
    count: usize,
}

impl Reader<'_> {
    /// Moves over spaces, line ends and comments.
    fn skip(&mut self) -> Result<(), Error> {
        loop {
            self.cursor.take_while(char::is_whitespace);
            let here = self.cursor.clone();
            let end = match self.notation {
                Notation::Abnf => None,
                _ if self.cursor.eat("/*") => Some("*/"),
                Notation::Ebnf if self.cursor.eat("(*") => Some("*)"),
                Notation::Peg if self.cursor.eat("#") => {
                    self.cursor.line();
                    continue;
                }
                _ => None,
            };
            let Some(end) = end else { return Ok(()) };
            if self.cursor.until(end).is_none() {
                return Err(here.error("a comment is not closed"));
            }
        }
    }

    fn eat(&mut self, token: &str) -> Result<bool, Error> {
        self.skip()?;
        Ok(self.cursor.eat(token))
    }

    fn expect(&mut self, token: &str) -> Result<(), Error> {
        let is_there = self.eat(token)?;
        is_there.then_some(()).ok_or_else(|| {
            let error = self.cursor.error(format!("'{token}' is missing"));
            if self.cursor.is_done() {
                error
            } else {
                self.cursor.unexpected()
            }
        })
    }

    fn peek(&mut self) -> Result<Option<char>, Error> {
        self.skip()?;
        Ok(self.cursor.peek())
    }

    /// `name = ... ;`
    fn rule(&mut self) -> Result<(String, Track), Error> {
        let name = self.name();
        if name.is_empty() {
            return Err(self.cursor.unexpected());
        }
        self.skip()?;
        if !self
            .notation
            .assigns()
            .iter()
            .any(|sign| self.cursor.eat(sign))
        {
            return Err(self.cursor.unexpected());
        }
        let track = match self.notation {
            Notation::Calls => self.call()?,
            _ => self.choice()?,
        };
        self.expect(";")?;
        if self.notation == Notation::Abnf {
            // what follows a rule on its line is a comment
            self.cursor.line();
        }
        Ok((name, track))
    }

    fn name(&mut self) -> String {
        let is_bracketed = self.cursor.eat("<");
        let name = self.cursor.name().to_string();
        if is_bracketed {
            self.cursor.eat(">");
        }
        name
    }

    fn counted(&mut self, track: Track) -> Result<Track, Error> {
        self.count += 1;
        if self.count > MAX_TRACKS {
            return Err(Error::TooLarge);
        }
        Ok(track)
    }

    /// What is in brackets, up to `close`.
    fn inside(&mut self, close: &str) -> Result<Track, Error> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
        let track = self.choice()?;
        self.depth -= 1;
        self.expect(close)?;
        Ok(track)
    }

    fn choice(&mut self) -> Result<Track, Error> {
        let mut ways = vec![self.sequence()?];
        let sign = self.notation.divides_choices();
        while self.peek()? == Some(sign) {
            self.cursor.take(1);
            ways.push(self.sequence()?);
        }
        Ok(if ways.len() == 1 {
            ways.remove(0)
        } else {
            Track::Choice(ways)
        })
    }

    fn sequence(&mut self) -> Result<Track, Error> {
        let mut parts = Vec::new();
        loop {
            let next = self.peek()?;
            let is_end = next.is_none_or(|c| ";)]}".contains(c));
            if is_end || next == Some(self.notation.divides_choices()) {
                break;
            }
            if self.notation == Notation::Ebnf && !parts.is_empty() {
                if self.cursor.eat(",") {
                    continue;
                }
                if self.cursor.eat("-") {
                    let without = self.part()?;
                    parts.push(Track::Noted("but not", Box::new(without)));
                    continue;
                }
            }
            let part = self.part()?;
            parts.push(self.counted(part)?);
        }
        Ok(if parts.len() == 1 {
            parts.remove(0)
        } else {
            Track::Sequence(parts)
        })
    }

    /// One thing, with the signs before and after it that say how often it comes.
    fn part(&mut self) -> Result<Track, Error> {
        self.skip()?;
        match self.notation {
            Notation::Abnf => return self.counted_part(),
            Notation::Peg => {
                for (sign, word) in [("!", "not"), ("&", "followed by")] {
                    if self.cursor.eat(sign) {
                        // signs on signs are brackets without brackets
                        self.depth += 1;
                        if self.depth > MAX_DEPTH {
                            return Err(Error::TooLarge);
                        }
                        let track = self.part()?;
                        self.depth -= 1;
                        return Ok(Track::Noted(word, Box::new(track)));
                    }
                }
            }
            _ => {}
        }
        let mut track = self.thing()?;
        // `a?*` says no more than the last sign, which ends the loop as well
        for (sign, is_optional) in [("?", true), ("*", true), ("+", false)] {
            if self.eat(sign)? {
                track = match sign {
                    "?" => Track::Optional(Box::new(track)),
                    _ => repeated(track, is_optional, String::new()),
                };
                break;
            }
        }
        Ok(track)
    }

    /// ABNF's `1*3a`, `*a`, `3a`
    fn counted_part(&mut self) -> Result<Track, Error> {
        let digits = |cursor: &mut Cursor| cursor.take_while(|c| c.is_ascii_digit()).to_string();
        let least = digits(&mut self.cursor);
        if !self.cursor.eat("*") {
            let track = self.thing()?;
            return Ok(match &*least {
                "" | "1" => track,
                "0" => Track::Sequence(Vec::new()),
                count => repeated(track, false, format!("{count} times")),
            });
        }
        let most = digits(&mut self.cursor);
        let track = self.thing()?;
        let is_optional = least.trim_start_matches('0').is_empty();
        if is_optional && most == "1" {
            return Ok(Track::Optional(Box::new(track)));
        }
        let times = match (&*least, &*most) {
            ("" | "0" | "1", "") => String::new(),
            (least, "") => format!("{least} or more times"),
            ("" | "0", most) => format!("up to {most} times"),
            (least, most) => format!("{least} to {most} times"),
        };
        Ok(repeated(track, is_optional, times))
    }

    /// A text, a name, or something in brackets.
    fn thing(&mut self) -> Result<Track, Error> {
        self.skip()?;
        let here = self.cursor.clone();
        let (is_ebnf, is_peg) = (
            self.notation == Notation::Ebnf,
            self.notation == Notation::Peg,
        );
        match self.cursor.peek() {
            Some('"' | '\'') => return Ok(Track::Terminal(self.text()?)),
            Some('(') => {
                self.cursor.take(1);
                return self.inside(")");
            }
            Some('[') if is_peg => {
                let class = self.cursor.until("]");
                let class = class.ok_or_else(|| here.error("'[' is not closed"))?;
                return Ok(Track::Special(format!("{class}]")));
            }
            Some('.') if is_peg => {
                self.cursor.take(1);
                return Ok(Track::Special("any character".to_string()));
            }
            Some('[') => {
                self.cursor.take(1);
                return Ok(Track::Optional(Box::new(self.inside("]")?)));
            }
            Some('{') if is_ebnf => {
                self.cursor.take(1);
                return Ok(repeated(self.inside("}")?, true, String::new()));
            }
            Some('?') if is_ebnf => {
                self.cursor.take(1);
                let text = self.cursor.until("?");
                let text = text.ok_or_else(|| here.error("'?' is not closed"))?;
                return Ok(Track::Special(text.trim().to_string()));
            }
            Some('%') if self.notation == Notation::Abnf => {
                let is_value = |c: char| c.is_ascii_alphanumeric() || "%-.".contains(c);
                let value = self.cursor.take_while(is_value).to_string();
                // `%s"text"` and `%i"text"` are texts
                if self.cursor.peek() == Some('"') {
                    return Ok(Track::Terminal(self.text()?));
                }
                return Ok(Track::Terminal(value));
            }
            _ => {}
        }
        let name = self.name();
        if name.is_empty() {
            return Err(here.unexpected());
        }
        Ok(Track::Rule(name))
    }

    /// Text in quotes of either kind.
    fn text(&mut self) -> Result<String, Error> {
        let here = self.cursor.clone();
        let quote = if self.cursor.eat("\"") { "\"" } else { "'" };
        if quote == "'" && !self.cursor.eat("'") {
            return Err(here.unexpected());
        }
        let text = self.cursor.until(quote);
        let text = text.ok_or_else(|| here.error("a text is not closed"))?;
        Ok(text.to_string())
    }

    /// `choice(terminal("a"), nonterminal("b"))`
    fn call(&mut self) -> Result<Track, Error> {
        self.skip()?;
        let here = self.cursor.clone();
        let word = self.cursor.take_while(|c| c.is_ascii_alphabetic());
        self.expect("(")?;
        if matches!(word, "terminal" | "nonterminal" | "special") {
            self.skip()?;
            let text = self.text()?;
            self.expect(")")?;
            return self.counted(match word {
                "terminal" => Track::Terminal(text),
                "nonterminal" => Track::Rule(text),
                _ => Track::Special(text),
            });
        }
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Error::TooLarge);
        }
        let mut inner = vec![self.call()?];
        while self.eat(",")? {
            inner.push(self.call()?);
        }
        self.depth -= 1;
        self.expect(")")?;
        let track = match word {
            "sequence" => Track::Sequence(inner),
            "choice" => Track::Choice(inner),
            _ if inner.len() > 1 => return Err(here.error(format!("'{word}' is of one thing"))),
            "optional" => Track::Optional(Box::new(inner.remove(0))),
            "zeroOrMore" => repeated(inner.remove(0), true, String::new()),
            "oneOrMore" => repeated(inner.remove(0), false, String::new()),
            _ => return Err(here.unexpected()),
        };
        self.counted(track)
    }
}

fn repeated(track: Track, is_optional: bool, times: String) -> Track {
    Track::Repeat {
        track: Box::new(track),
        is_optional,
        times,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(kind: &str, text: &str) -> Result<Track, Error> {
        let mut read = read(&Source::read(&format!("{kind}\n{text}")))?;
        Ok(read.rules.remove(0).1)
    }

    /// How a track would be written in EBNF.
    fn written(track: &Track) -> String {
        let all = |tracks: &[Track], sign: &str| {
            tracks.iter().map(written).collect::<Vec<_>>().join(sign)
        };
        match track {
            Track::Terminal(text) => format!("'{text}'"),
            Track::Rule(name) => name.clone(),
            Track::Special(text) => format!("?{text}?"),
            Track::Sequence(parts) => format!("({})", all(parts, " ")),
            Track::Choice(ways) => format!("({})", all(ways, "|")),
            Track::Optional(track) => format!("{}?", written(track)),
            Track::Repeat {
                track,
                is_optional,
                times,
            } => {
                format!(
                    "{}{}{times}",
                    written(track),
                    if *is_optional { "*" } else { "+" }
                )
            }
            Track::Noted(word, track) => format!("<{word} {}>", written(track)),
        }
    }

    #[test]
    fn every_notation_makes_the_same_tracks() {
        for (kind, text, expected) in [
            (
                "railroad-ebnf",
                "a = b, 'c' | [d] {e} (* x *) ;",
                "((b 'c')|(d? e*))",
            ),
            (
                "railroad-ebnf",
                "a ::= (b | c)+ d? - \"e\" ;",
                "((b|c)+ d? <but not 'e'>)",
            ),
            (
                "railroad-ebnf",
                "a = ? any thing ? b* ;",
                "(?any thing? b*)",
            ),
            (
                "railroad-abnf",
                "a = *b 1*c 2*4d 3e / [ %x30-39 ] ; x",
                "((b* c+ d+2 to 4 times e+3 times)|'%x30-39'?)",
            ),
            (
                "railroad-peg",
                "a <- !b &c d+ / [a-z] . ;",
                "((<not b> <followed by c> d+)|(?[a-z]? ?any character?))",
            ),
            (
                "railroad",
                "a = sequence(terminal(\"b\"), zeroOrMore(choice(nonterminal(\"c\"), special(\"d\")))) ;",
                "('b' (c|?d?)*)",
            ),
        ] {
            assert_eq!(written(&rule(kind, text).unwrap()), expected, "{text}");
        }
    }

    #[test]
    fn what_is_wrong_is_told() {
        for wrong in [
            "a = b", "a b ;", "a = (b ;", "a = 'b ;", "a = ) ;", "(* x", "= b ;",
        ] {
            assert!(rule("railroad-ebnf", wrong).is_err(), "{wrong}");
        }
        assert!(
            rule(
                "railroad",
                "a = optional(terminal(\"b\"), terminal(\"c\")) ;"
            )
            .is_err()
        );
        assert_eq!(
            rule("railroad-peg", &format!("a <- {}b ;", "!".repeat(90))),
            Err(Error::TooLarge)
        );
    }
}
