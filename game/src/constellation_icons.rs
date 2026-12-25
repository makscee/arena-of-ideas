//! Licensed Game-icons.net constellation icon assets and in-game attribution data.
//!
//! Consumers (`arena-review` prototype in #179, shared renderer in #183) import both
//! the alpha masks (for tintable Bevy/egui textures without extra image crates) and
//! the exact CC BY 3.0 / CC0 credits from the same checked-in `credits.json` source.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[path = "constellation_icons_data.rs"]
mod data;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconKind {
    Trigger,
    Ability,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct IconAssets {
    pub raw_svg: String,
    pub svg: String,
    pub small_svg: String,
    pub png_64: String,
    pub png_24: String,
    pub png_16: String,
    pub alpha_48: String,
    pub alpha_20: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct IconCredit {
    pub key: String,
    pub kind: IconKind,
    pub name: String,
    pub walk_subset: bool,
    pub title: String,
    pub creator: String,
    pub source_url: String,
    pub license: String,
    pub license_url: String,
    pub changes: String,
    pub assets: IconAssets,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct IconManifest {
    pub schema: u8,
    pub library: String,
    pub source: String,
    pub license_notice: String,
    pub icons: Vec<IconCredit>,
}

/// Monochrome alpha mask ready to upload as a white RGBA texture and tint in egui/Bevy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AlphaMask {
    pub size: usize,
    pub alpha: &'static [u8],
}

impl AlphaMask {
    /// Expand to unmultiplied white RGBA (`[255, 255, 255, alpha]`) for tinting.
    pub fn to_rgba_white(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(self.alpha.len() * 4);
        for &a in self.alpha {
            rgba.extend_from_slice(&[255, 255, 255, a]);
        }
        rgba
    }
}

static MANIFEST: OnceLock<IconManifest> = OnceLock::new();

pub fn manifest() -> &'static IconManifest {
    MANIFEST.get_or_init(|| {
        serde_json::from_str(data::CREDITS_JSON).expect("valid constellation icon credits.json")
    })
}

pub fn all_credits() -> &'static [IconCredit] {
    &manifest().icons
}

pub fn credit(key: &str) -> Option<&'static IconCredit> {
    all_credits().iter().find(|icon| icon.key == key)
}

pub fn credits_for_keys(keys: &[&str]) -> Vec<&'static IconCredit> {
    all_credits()
        .iter()
        .filter(|icon| keys.contains(&icon.key.as_str()))
        .collect()
}

/// Returns the regular (`48x48`) or small-size variant (`20x20`, recommended at `<= 22px`)
/// alpha mask derived from the licensed Game-icons.net SVG for `key`.
pub fn icon_mask(key: &str, small: bool) -> Option<AlphaMask> {
    if small {
        data::small_alpha_bytes(key).map(|alpha| AlphaMask {
            size: data::SMALL_MASK_SIZE,
            alpha,
        })
    } else {
        data::large_alpha_bytes(key).map(|alpha| AlphaMask {
            size: data::LARGE_MASK_SIZE,
            alpha,
        })
    }
}

/// Human-readable attribution lines suitable for an in-game Credits panel or modal.
/// Pass `Some(keys)` to show only icons used in a specific build/prototype, or `None`
/// for the complete library.
pub fn format_in_game_credits(keys: Option<&[&str]>) -> String {
    let m = manifest();
    let mut lines = vec![
        format!("{} ({})", m.library, m.source),
        m.license_notice.clone(),
        String::new(),
    ];
    let entries: Vec<&IconCredit> = match keys {
        Some(filter) => credits_for_keys(filter),
        None => m.icons.iter().collect(),
    };
    for icon in entries {
        lines.push(format!(
            "{} — \"{}\" by {} ({}, {}) — {} — Changes: {}",
            icon.name,
            icon.title,
            icon.creator,
            icon.license,
            icon.license_url,
            icon.source_url,
            icon.changes
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALK_KEYS: [&str; 7] = [
        "strike", "wound", "shield", "thorn", "heal", "expose", "shot",
    ];

    #[test]
    fn walk_subset_is_credited_and_has_valid_masks() {
        for key in WALK_KEYS {
            let entry = credit(key).unwrap_or_else(|| panic!("missing credit for {key}"));
            assert!(entry.walk_subset, "{key} should be marked walk_subset");
            assert!(!entry.title.is_empty(), "{key} missing title");
            assert!(!entry.creator.is_empty(), "{key} missing creator");
            assert!(
                entry.source_url.starts_with("https://game-icons.net/"),
                "{key} invalid source_url: {}",
                entry.source_url
            );
            assert!(
                entry.license_url.starts_with("https://creativecommons.org/"),
                "{key} invalid license_url: {}",
                entry.license_url
            );
            assert!(!entry.changes.is_empty(), "{key} missing changes");

            for small in [false, true] {
                let mask = icon_mask(key, small)
                    .unwrap_or_else(|| panic!("missing mask for {key} small={small}"));
                assert_eq!(mask.alpha.len(), mask.size * mask.size);
                let lit = mask.alpha.iter().filter(|&&a| a >= 128).count();
                let coverage = lit as f32 / mask.alpha.len() as f32;
                assert!(
                    (0.05..=0.88).contains(&coverage),
                    "{key} small={small} coverage out of bounds: {coverage:.3}"
                );
            }
        }
    }

    #[test]
    fn in_game_credits_include_all_required_cc_fields() {
        let text = format_in_game_credits(Some(&WALK_KEYS));
        for key in WALK_KEYS {
            let entry = credit(key).unwrap();
            assert!(text.contains(&entry.title));
            assert!(text.contains(&entry.creator));
            assert!(text.contains(&entry.source_url));
            assert!(text.contains(&entry.license_url));
            assert!(text.contains(&entry.changes));
        }
    }
}
