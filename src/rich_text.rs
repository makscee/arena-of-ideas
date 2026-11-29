//! Card copy markup → styled runs for native Bevy `TextSpan`s (Council R4 rich text).
//!
//! Plain text with bracketed runs: `[t:On strike:]` trigger, `[d:1 damage]` damage,
//! `[p:+2 PWR]` power, `[la:SHIELD ×1]` lane aura, `[ta:HOLLOW OATH]` team aura,
//! `[c:↳ Inherited from Ember]` copied/inherited line.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Plain,
    /// Bold dark trigger words.
    Trigger,
    /// Burnt-ember damage, distinct from HP crimson.
    Damage,
    /// Amber power, kept unbroken (`+2 PWR`).
    Power,
    /// `◈` lane aura reference, bold uppercase at 0.85em.
    LaneAura,
    /// `✦` team aura reference, bold uppercase at 0.85em.
    TeamAura,
    /// Unified cobalt-indigo ink for copied or inherited lines.
    Copied,
}

impl Style {
    pub fn glyph(self) -> Option<char> {
        match self {
            Style::LaneAura => Some('◈'),
            Style::TeamAura => Some('✦'),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub style: Style,
    pub text: String,
}

const NBSP: char = '\u{00A0}';

fn style_for(tag: &str) -> Option<Style> {
    Some(match tag {
        "t" => Style::Trigger,
        "d" => Style::Damage,
        "p" => Style::Power,
        "la" => Style::LaneAura,
        "ta" => Style::TeamAura,
        "c" => Style::Copied,
        _ => return None,
    })
}

/// Parses card copy into runs. Unknown or unclosed tags stay as plain text.
pub fn parse(src: &str) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut plain = String::new();
    let mut rest = src;
    while let Some(open) = rest.find('[') {
        plain.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let parsed = after.find(']').and_then(|close| {
            let (tag, body) = after[..close].split_once(':')?;
            Some((style_for(tag)?, body, close))
        });
        match parsed {
            Some((style, body, close)) => {
                if !plain.is_empty() {
                    runs.push(Run {
                        style: Style::Plain,
                        text: std::mem::take(&mut plain),
                    });
                }
                runs.push(Run {
                    style,
                    text: shape(style, body),
                });
                rest = &after[close + 1..];
            }
            None => {
                plain.push('[');
                rest = after;
            }
        }
    }
    plain.push_str(rest);
    if !plain.is_empty() {
        runs.push(Run {
            style: Style::Plain,
            text: plain,
        });
    }
    runs
}

/// Applies a style's text rules: aura names go uppercase, and power and aura
/// runs never break across lines.
fn shape(style: Style, body: &str) -> String {
    match style {
        Style::LaneAura | Style::TeamAura => body.to_uppercase().replace(' ', &NBSP.to_string()),
        Style::Power | Style::Damage => body.replace(' ', &NBSP.to_string()),
        _ => body.to_string(),
    }
}

/// Plain text without markup, for tests.
#[cfg(test)]
pub fn plain_text(src: &str) -> String {
    parse(src)
        .into_iter()
        .map(|r| match r.style.glyph() {
            Some(g) => format!("{g} {}", r.text.replace(NBSP, " ")),
            None => r.text.replace(NBSP, " "),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_triggers_damage_and_plain_text() {
        let runs = parse("[t:On strike:] Strike twice. Take [d:1 damage] per strike.");
        let styles: Vec<Style> = runs.iter().map(|r| r.style).collect();
        assert_eq!(
            styles,
            vec![Style::Trigger, Style::Plain, Style::Damage, Style::Plain]
        );
        assert_eq!(runs[0].text, "On strike:");
        assert_eq!(runs[2].text, "1\u{00A0}damage");
    }

    #[test]
    fn auras_are_uppercase_unbroken_and_carry_their_glyph() {
        let runs = parse("Add [la:Shield ×1] to my lane and [ta:hollow oath].");
        assert_eq!(runs[1].style, Style::LaneAura);
        assert_eq!(runs[1].text, "SHIELD\u{00A0}×1");
        assert_eq!(runs[1].style.glyph(), Some('◈'));
        assert_eq!(runs[3].style, Style::TeamAura);
        assert_eq!(runs[3].style.glyph(), Some('✦'));
    }

    #[test]
    fn power_never_breaks() {
        let runs = parse("Gain [p:+2 PWR].");
        assert_eq!(runs[1], Run { style: Style::Power, text: "+2\u{00A0}PWR".into() });
    }

    #[test]
    fn unknown_or_unclosed_brackets_stay_plain() {
        assert_eq!(plain_text("a [x:b] c [t:d"), "a [x:b] c [t:d");
        assert_eq!(parse("[c:↳ Inherited from Ember]")[0].style, Style::Copied);
        assert_eq!(plain_text("Add [la:shield ×1]."), "Add ◈ SHIELD ×1.");
    }
}
