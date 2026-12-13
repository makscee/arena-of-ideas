use ab_glyph::{Font, ScaleFont};

use super::{
    GridCardSpec,
    print::{Family, Ink},
};
use crate::badges::W;
use crate::text::{FontPack, RichTextLayout, draw_text_with_symbols, measure_str_with_symbols};

fn accent(word: &str) -> Option<Ink> {
    let clean = word.trim_matches(|c: char| !c.is_alphanumeric());
    Some(match clean.to_ascii_lowercase().as_str() {
        "damage" | "dmg" => [255, 115, 93],
        "heal" | "heals" | "poison" => [146, 239, 130],
        "shield" => [100, 215, 255],
        "ward" | "wards" | "warded" => [114, 241, 237],
        "skeleton" | "skeletons" | "seal" | "sealed" => [227, 150, 247],
        "gold" => [255, 207, 109],
        s if s.ends_with('g') && s[..s.len() - 1].parse::<u32>().is_ok() => [255, 207, 109],
        _ => return None,
    })
}

fn word_ink(words: &[&str], i: usize) -> Ink {
    let word = words[i];
    if let Some(ink) = accent(word) {
        return ink;
    }
    if word.contains(|c: char| c.is_ascii_digit()) || word == "half" {
        if i > 0 && words[i - 1].eq_ignore_ascii_case("heal") {
            return [146, 239, 130];
        }
        if let Some(ink) = words.get(i + 1).and_then(|next| accent(next)) {
            return ink;
        }
        if let Some(ink) = word.split('/').nth(1).and_then(accent) {
            return ink;
        }
        if word != "half" {
            return [255, 115, 93];
        }
    }
    [255, 238, 208]
}

fn title(rgba: &mut [u8], fonts: &FontPack, name: &str, family: &Family, golden: bool) {
    let font = &fonts.blackletter;
    let size = (452. / measure_str_with_symbols(fonts, font, name, 1.)).min(100.);
    let width = measure_str_with_symbols(fonts, font, name, size);
    let left = (640. - width) / 2.;
    family.flourish(rgba, ((left - 31.).min(142.)) as usize);
    let sf = font.as_scaled(size);
    let baseline = 435. + (sf.ascent() + sf.descent()) / 2.;
    draw_text_with_symbols(
        rgba,
        fonts,
        font,
        name,
        left,
        baseline,
        size,
        [255, 234, 197],
        None,
    );
    if golden && width > 0. {
        // Tint only the ivory glyph coverage inside the name, leaving family ink intact.
        for y in 387..484 {
            for x in left as usize - 4..(left + width) as usize + 4 {
                let px = &mut rgba[(y * W + x) * 4..];
                let t = (x as f32 - left + (y as f32 - 435.) * 0.36) / width;
                let shine = 1. - ((t * 4.).rem_euclid(2.) - 1.).abs();
                if px[0] < 42 {
                    continue;
                }
                let coverage = px[0] as f32 / 255.;
                px[1] = ((189. + 56. * shine) * coverage) as u8;
                let amber = 23. - 5. * t.clamp(0., 1.);
                px[2] = ((amber + (163. - amber) * shine) * coverage) as u8;
            }
        }
    }
}

const MAX_WIDTH: f32 = 574.;

/// Measure and paint with the same advances, including fallback symbols. Preserve
/// the three-line starter layout when readable and use a fourth for longer copy.
fn rules(rgba: &mut [u8], fonts: &FontPack, text: &str) -> RichTextLayout {
    let words: Vec<_> = text.split_whitespace().collect();
    let measure = |s| measure_str_with_symbols(fonts, &fonts.bold, s, 1.);
    let widths: Vec<_> = words.iter().map(|w| measure(w)).collect();
    let space = measure(" ");
    // Keep amounts with their effect when a phrase would straddle a line.
    let mut spans = widths.clone();
    for i in 0..words.len().saturating_sub(1) {
        if words[i].trim_start_matches('+').parse::<u32>().is_ok() && accent(words[i + 1]).is_some()
        {
            spans[i] += space + widths[i + 1];
        }
    }
    let mut size = 66.0_f32;
    let mut limit = 3;
    let mut breaks = Vec::new();
    loop {
        breaks.clear();
        let mut line = 0.;
        let mut fits = true;
        for (i, &width) in widths.iter().enumerate() {
            if line > 0. && (line + spans[i]) * size > MAX_WIDTH {
                breaks.push(i);
                line = 0.;
            }
            fits &= width * size <= MAX_WIDTH;
            line += width + space;
        }
        if fits && breaks.len() < limit {
            break;
        }
        size *= 0.97;
        // Don't carry the reduced three-line size into a four-line box.
        // Four lines at full size still fit below the name (66 × 3.85 < 260).
        if limit == 3 && size < 55. {
            limit = 4;
            size = 66.;
        }
    }
    breaks.push(words.len());
    let mut lines = Vec::new();
    let mut start = 0;
    let mut baseline = 504. + fonts.bold.as_scaled(size).ascent();
    for end in breaks {
        let mut x = 33.;
        for i in start..end {
            draw_text_with_symbols(
                rgba,
                fonts,
                &fonts.bold,
                words[i],
                x,
                baseline,
                size,
                word_ink(&words, i),
                None,
            );
            x += (widths[i] + space) * size;
        }
        lines.push(words[start..end].join(" "));
        baseline += size * 0.95;
        start = end;
    }
    RichTextLayout {
        lines,
        font_size: size,
        overflow: false,
    }
}

pub(super) fn draw(
    rgba: &mut [u8],
    fonts: &FontPack,
    card: &GridCardSpec,
    family: &Family,
    golden: bool,
) -> RichTextLayout {
    let tier_size = if card.tier == "III" { 51. } else { 58. };
    let width = measure_str_with_symbols(fonts, &fonts.bold, &card.tier, tier_size);
    draw_text_with_symbols(
        rgba,
        fonts,
        &fonts.bold,
        &card.tier,
        61. - width * 0.5,
        if golden { 65. } else { 58. },
        tier_size,
        [255, 239, 207],
        None,
    );
    title(rgba, fonts, &card.name, family, golden);
    let text = card
        .idea
        .iter()
        .map(|run| run.t.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    rules(rgba, fonts, &text)
}
