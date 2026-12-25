//! Licensed Game-icons.net constellation icon assets and in-game attribution data.
//!
//! Consumers (`arena-review` prototype in #179, shared renderer in #183) import both
//! the alpha masks (128x128 regular and 48x48 small-size variant for crisp 3x phone
//! rendering without extra image crates) and the exact CC BY 3.0 / CC0 credits from
//! the same checked-in `credits.json` source.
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
    pub png_128: String,
    pub png_48: String,
    pub png_24: String,
    pub png_16: String,
    pub alpha_128: String,
    pub alpha_48: String,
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
pub struct ReplacedCandidate {
    pub key: String,
    pub rejected_title: String,
    pub rejected_creator: String,
    pub rejected_source_url: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct IconManifest {
    pub schema: u8,
    pub library: String,
    pub source: String,
    pub license_notice: String,
    pub icons: Vec<IconCredit>,
    #[serde(default)]
    pub replaced_candidates: Vec<ReplacedCandidate>,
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

/// Returns the regular (`128x128`, ~8% padding) or small-size variant (`48x48`, tight
/// crop for compact/status glyphs at `<= 22pt`) alpha mask derived from the licensed
/// Game-icons.net SVG for `key`.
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
    use std::collections::BTreeSet;
    use std::path::Path;

    const WALK_KEYS: [&str; 7] = [
        "strike", "wound", "shield", "thorn", "heal", "expose", "shot",
    ];

    #[test]
    fn covers_all_27_study_triggers_and_abilities_with_distinct_sources() {
        let study: serde_json::Value =
            serde_json::from_str(include_str!("../fixtures/constellation/study.json"))
                .expect("valid study.json");
        let ports = study["ports"].as_array().expect("ports array");
        assert_eq!(ports.len(), 27, "expected 12 triggers + 15 abilities");
        assert_eq!(all_credits().len(), 27, "expected 27 credited icons");

        let mut seen_urls = BTreeSet::new();
        let mut triggers = 0usize;
        let mut abilities = 0usize;

        for port in ports {
            let key = port["key"].as_str().expect("port key");
            let kind = port["kind"].as_str().expect("port kind");
            let entry = credit(key).unwrap_or_else(|| panic!("missing icon credit for {key}"));
            match kind {
                "trigger" => {
                    assert_eq!(entry.kind, IconKind::Trigger, "{key} kind mismatch");
                    triggers += 1;
                }
                "ability" => {
                    assert_eq!(entry.kind, IconKind::Ability, "{key} kind mismatch");
                    abilities += 1;
                }
                other => panic!("unexpected port kind {other}"),
            }
            assert!(
                seen_urls.insert(entry.source_url.as_str()),
                "duplicate Game-icons source URL reused across icons: {}",
                entry.source_url
            );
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

            for (small, expected_size) in [(false, 128), (true, 48)] {
                let mask = icon_mask(key, small)
                    .unwrap_or_else(|| panic!("missing mask for {key} small={small}"));
                assert_eq!(mask.size, expected_size);
                assert_eq!(mask.alpha.len(), expected_size * expected_size);
                let lit = mask.alpha.iter().filter(|&&a| a >= 128).count();
                let coverage = lit as f32 / mask.alpha.len() as f32;
                assert!(
                    (0.05..=0.88).contains(&coverage),
                    "{key} small={small} coverage out of bounds: {coverage:.3}"
                );
            }
        }
        assert_eq!((triggers, abilities), (12, 15));
        for key in WALK_KEYS {
            assert!(credit(key).unwrap().walk_subset);
        }
    }

    #[test]
    fn all_manifest_asset_paths_exist_on_disk() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root");
        for icon in all_credits() {
            for rel in [
                &icon.assets.raw_svg,
                &icon.assets.svg,
                &icon.assets.small_svg,
                &icon.assets.png_128,
                &icon.assets.png_48,
                &icon.assets.png_24,
                &icon.assets.png_16,
                &icon.assets.alpha_128,
                &icon.assets.alpha_48,
            ] {
                let path = repo_root.join(rel);
                assert!(
                    path.is_file(),
                    "manifest asset missing on disk for {}: {}",
                    icon.key,
                    rel
                );
            }
        }
        assert!(
            repo_root
                .join("game/assets/icons/constellation/CREDITS.md")
                .is_file()
        );
    }

    #[test]
    fn in_game_credits_include_all_required_cc_fields_and_no_private_paths() {
        let text = format_in_game_credits(None);
        assert!(!text.contains("/Users/"));
        assert!(!text.contains("/tmp/"));
        for icon in all_credits() {
            assert!(text.contains(&icon.title));
            assert!(text.contains(&icon.creator));
            assert!(text.contains(&icon.source_url));
            assert!(text.contains(&icon.license_url));
            assert!(text.contains(&icon.changes));
        }
    }
}
