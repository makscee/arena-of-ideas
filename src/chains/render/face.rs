//! Card face descriptor and canonical rule styling shared by 3D face textures and tests.
use super::*;

/// Semantic styling role for tokens inside a card's resolved rule text.
/// Keeps Value-scaled outputs visually distinct from fixed resource costs and static numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleTone {
    /// Regular rule prose (warm ivory).
    Body,
    /// Structural timing / trigger keyword (`Aura:`, `Global:`, `First:`, `Shop start:`, etc.).
    Keyword,
    /// Value-scaled number or output (e.g., Barrier's `4 Shield`, Spark's `2 damage`, Nova's `2 Charge`).
    Scaled,
    /// Fixed resource cost (e.g., Barrier's `3 Mana`, Bolt's `½ Mana`, Overdrive's `2 Mana`).
    FixedCost,
    /// Fixed non-cost numeric value (e.g., Scout's `1 Mana`, Flint's `1 damage`, Blacksmith's `+1`).
    Fixed,
}

/// High-luminance faction accent used for the `V` badge digit, Value-scaled rule outputs,
/// and donor nameplates so they glow crisply against dark obsidian card stock.
pub fn bright_ink(id: Id) -> u32 {
    match id.def().family {
        "Cobalt" => 0x8de2ff,
        "Crimson" => 0xff9a7a,
        "Solar" => 0xffe078,
        "Emerald" => 0x8ef0b8,
        _ => 0xe0afff,
    }
}

/// Color assigned to each semantic rule token for card `id`.
pub fn tone_color(id: Id, tone: RuleTone) -> u32 {
    match tone {
        RuleTone::Body => TEXT,
        RuleTone::Keyword => 0xd9c396,
        RuleTone::Scaled => bright_ink(id),
        RuleTone::FixedCost => 0xa2acc2,
        RuleTone::Fixed => 0xc9bc9e,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainCardFace {
    pub card: Card,
    pub active: bool,
    pub offer: bool,
}

impl ChainCardFace {
    /// Records this card as a 3D tabletop face on `scene` (rendered via `Camera3d` + `Mesh3d`
    /// with cached high-res textures, 2.5D portrait depth parallax, and dynamic shadows).
    pub fn draw(self, scene: &mut Scene, area: Area) {
        scene.cards.push(SceneCard {
            area,
            card: self.card,
            active: self.active,
            offer: self.offer,
        });
    }
}

/// Formats and classifies a card's rule text into styled spans, preserving canonical clauses
/// and distinguishing Value-scaled outputs from fixed resource costs.
pub fn rule_styled(id: Id, value: u32) -> Vec<(String, RuleTone)> {
    let source = id.def().rule;
    let resolve_v = !matches!(
        id,
        Id::Alchemist | Id::Squire | Id::Overdrive | Id::Parasite
    ) && value < 10_000;

    // Insert the same curated line breaks before tokenizing so layout stays balanced.
    let before = match id {
        Id::Sculptor => "clockwise",
        Id::Oak | Id::Hollow => "per empty",
        Id::Monument => "per neighbor",
        Id::Banner => "this chain",
        Id::Abundance => "have",
        Id::SunMirror => "for damage",
        Id::Squire => "Copy",
        Id::Eclipse => "gain",
        Id::Axis => "also",
        Id::Pact => "for Shield",
        Id::Overheat => "Charge",
        Id::Weaver => "per Mana",
        Id::Wildfire => "prior",
        Id::Orchard => "Plant",
        Id::Shunt => "for 2",
        Id::Echo => "per 2",
        Id::Tribute => "per ally",
        _ => "",
    };
    let wrapped = if before.is_empty() {
        source.replace(". ", ".\n")
    } else {
        source.replace(&format!(" {before}"), &format!("\n{before}"))
    };

    // Tokenize words (keeping trailing space/newline) BEFORE substituting `V` so we know
    // with 100% accuracy which numbers came from `V` vs literal fixed numbers in the rule.
    let raw_words: Vec<&str> = wrapped.split_inclusive([' ', '\n']).collect();
    let mut out: Vec<(String, RuleTone)> = Vec::new();
    let mut i = 0usize;
    let mut in_spend = false;
    let mut prev_was_scaled_num = false;
    let mut prev_was_fixed_cost = false;

    while i < raw_words.len() {
        let raw = raw_words[i];
        let trimmed = raw.trim_end_matches([' ', '\n']);
        let trail = &raw[trimmed.len()..];
        let core = trimmed.trim_end_matches(['.', ',', ':']);
        let punct = &trimmed[core.len()..];

        // Multi-word Value tokens: "twice V" or "double V"
        if matches!(core, "twice" | "double") && i + 1 < raw_words.len() {
            let next_raw = raw_words[i + 1];
            let next_trim = next_raw.trim_end_matches([' ', '\n']);
            let next_trail = &next_raw[next_trim.len()..];
            let next_core = next_trim.trim_end_matches(['.', ',', ':']);
            let next_punct = &next_trim[next_core.len()..];
            if next_core == "V" {
                let text = if core == "twice" && resolve_v {
                    format!("{}{next_punct}{next_trail}", value.saturating_mul(2))
                } else {
                    format!("{core} V{next_punct}{next_trail}")
                };
                push_span(&mut out, text, RuleTone::Scaled);
                prev_was_scaled_num = true;
                prev_was_fixed_cost = false;
                if next_punct.contains('.') {
                    in_spend = false;
                }
                i += 2;
                continue;
            }
        }

        // Track "Spend ..." clause for fixed resource cost classification.
        if core == "Spend" {
            in_spend = true;
            prev_was_scaled_num = false;
            prev_was_fixed_cost = false;
            push_span(&mut out, raw.to_owned(), RuleTone::Body);
            i += 1;
            continue;
        }

        let is_v_token = core == "V"
            || core == "+V"
            || core == "−V"
            || core == "≤V"
            || (core.ends_with('V')
                && core.len() > 1
                && core.chars().next().is_some_and(|c| !c.is_ascii_alphabetic()));

        let is_resource_or_output = matches!(core, "damage" | "Shield" | "Mana" | "Charge");
        let is_fixed_num = core.contains(|c: char| c.is_ascii_digit()) || core.contains('½');

        let (rendered, tone) = if is_v_token {
            let replaced = if resolve_v {
                core.replace('V', &value.to_string())
            } else {
                core.to_owned()
            };
            prev_was_scaled_num = true;
            prev_was_fixed_cost = false;
            (format!("{replaced}{punct}{trail}"), RuleTone::Scaled)
        } else if in_spend && (is_fixed_num || core == "all") {
            prev_was_scaled_num = false;
            prev_was_fixed_cost = true;
            (raw.to_owned(), RuleTone::FixedCost)
        } else if is_resource_or_output && prev_was_scaled_num {
            prev_was_scaled_num = false;
            prev_was_fixed_cost = false;
            (raw.to_owned(), RuleTone::Scaled)
        } else if is_resource_or_output && prev_was_fixed_cost {
            prev_was_scaled_num = false;
            prev_was_fixed_cost = false;
            (raw.to_owned(), RuleTone::FixedCost)
        } else if is_fixed_num {
            prev_was_scaled_num = false;
            prev_was_fixed_cost = false;
            (raw.to_owned(), RuleTone::Fixed)
        } else if punct == ":"
            || (matches!(core, "Shop" | "Battle" | "After")
                && i + 1 < raw_words.len()
                && raw_words[i + 1].trim_end_matches([' ', '\n']).ends_with(':'))
        {
            prev_was_scaled_num = false;
            prev_was_fixed_cost = false;
            (raw.to_owned(), RuleTone::Keyword)
        } else {
            prev_was_scaled_num = false;
            prev_was_fixed_cost = false;
            (raw.to_owned(), RuleTone::Body)
        };

        push_span(&mut out, rendered, tone);
        if punct.contains('.') || punct.contains(',') {
            in_spend = false;
            prev_was_scaled_num = false;
            prev_was_fixed_cost = false;
        }
        i += 1;
    }

    out
}

fn push_span(spans: &mut Vec<(String, RuleTone)>, text: String, tone: RuleTone) {
    if let Some((prev_text, prev_tone)) = spans.last_mut()
        && *prev_tone == tone
    {
        prev_text.push_str(&text);
    } else {
        spans.push((text, tone));
    }
}

/// Legacy colorized spans helper built on `rule_styled`.
#[cfg(test)]
pub(super) fn rule(id: Id, value: u32) -> Vec<(String, u32)> {
    rule_styled(id, value)
        .into_iter()
        .map(|(text, tone)| (text, tone_color(id, tone)))
        .collect()
}
