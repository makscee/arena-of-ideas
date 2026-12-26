//! Shared palette, fonts, Game-icons textures, credits, and probe helpers.
use super::read::ReadLine;
use arena::constellation_icons;
use bevy_egui::egui::{
    Align2, Color32, ColorImage, Context, CursorIcon, FontData, FontDefinitions, FontFamily,
    FontId, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
    Vec2, pos2, vec2,
};
use serde::Serialize;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

pub mod tokens;
pub use tokens::*;

pub const WALK_ICON_KEYS: [&str; 7] =
    ["hurt", "wound", "shield", "thorn", "heal", "expose", "shot"];

const FONT_REGULAR: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../assets/fonts/SometypeMono-Bold.ttf");
const FONT_SYMBOLS: &[u8] = include_bytes!("../../../assets/fonts/DejaVuSans-Bold.ttf");

#[cfg(test)]
const PORTRAIT_SIZE: usize = 160;
#[cfg(test)]
const PORTRAIT_BYTES: usize = PORTRAIT_SIZE * PORTRAIT_SIZE * 4;
#[cfg(test)]
const PORTRAIT_SUPPORT: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/support.rgba");
#[cfg(test)]
const PORTRAIT_ALLY: &[u8] = include_bytes!("../../fixtures/constellation/portraits/ally.rgba");
#[cfg(test)]
const PORTRAIT_ATTACKER: &[u8] =
    include_bytes!("../../fixtures/constellation/portraits/attacker.rgba");

/// Move this table into the constellation roster at integration. The review
/// uses one House for both the hero's UnitColor and its starting ability.
struct House {
    name: &'static str,
    abilities: &'static [&'static str],
    rgb: fn() -> [u8; 3],
}

const HOUSES: &[House] = &[
    House {
        name: "Paladins",
        abilities: &["shield", "revive"],
        rgb: house_paladins,
    },
    House {
        name: "Druids",
        abilities: &["thorn", "summon"],
        rgb: house_druids,
    },
    House {
        name: "Medics",
        abilities: &["heal"],
        rgb: house_medics,
    },
    House {
        name: "Mages",
        abilities: &["shot"],
        rgb: house_mages,
    },
    House {
        name: "Assassins",
        abilities: &["expose"],
        rgb: house_assassins,
    },
    House {
        name: "Meta",
        abilities: &["swap", "betray"],
        rgb: house_meta,
    },
    House {
        name: "Witches",
        abilities: &["curse", "silence"],
        rgb: house_witches,
    },
    House {
        name: "Warlocks",
        abilities: &["bone", "bomb"],
        rgb: house_warlocks,
    },
    House {
        name: "Death Knights",
        abilities: &["plague"],
        rgb: house_death_knights,
    },
    House {
        name: "Vampires",
        abilities: &["feast"],
        rgb: house_vampires,
    },
];

fn house(key: &str) -> &'static House {
    HOUSES
        .iter()
        .find(|h| h.abilities.contains(&key))
        .unwrap_or_else(|| panic!("no House for ability {key}"))
}

pub fn house_rgb(key: &str) -> [u8; 3] {
    (house(key).rgb)()
}

pub fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn key_house(key: &str) -> Option<&'static House> {
    (!super::rules::entry_spec(key).is_some_and(|e| e.is_trigger)).then(|| house(key))
}

pub fn key_color(key: &str) -> Color32 {
    key_house(key).map_or(trigger(), |h| rgb((h.rgb)()))
}

/// Keep solid fills exact, even when the ink needs lifting on black.
pub fn key_ink(key: &str) -> Color32 {
    match key_house(key) {
        Some(h) if matches!(h.name, "Warlocks" | "Vampires") => {
            rgb(arena_core::director::text_srgb((h.rgb)()))
        }
        Some(h) => rgb((h.rgb)()),
        None => trigger(),
    }
}

pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Desaturate a color toward neutral grey for spent status state language.
pub fn desaturate(c: Color32, amount: f32) -> Color32 {
    let t = amount.clamp(0.0, 1.0);
    let lum = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    let mix = |ch: u8| {
        ((ch as f32) * (1.0 - t) + lum * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(mix(c.r()), mix(c.g()), mix(c.b()), c.a())
}

thread_local! {
    static FONTS_READY: Cell<bool> = const { Cell::new(false) };
}

pub fn title_font(size: f32) -> FontId {
    if arena::ui_fonts::fonts_ready() {
        FontId::new(size, FontFamily::Name("merri".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_bold(size: f32) -> FontId {
    if FONTS_READY.with(Cell::get) {
        FontId::new(size, FontFamily::Name("type_bold".into()))
    } else {
        FontId::proportional(size)
    }
}

/// Install SometypeMono Regular/Bold + DejaVuSans symbol fallback once per egui context.
/// `ctx.set_fonts` takes effect on the next frame, so `FONTS_READY` gates `"type_bold"`.
pub fn ensure_fonts(ctx: &Context) {
    let target = FontFamily::Name("type_bold".into());
    let ready = ctx.fonts_mut(|f| f.families().contains(&target));
    FONTS_READY.with(|cell| cell.set(ready));
    arena::ui_fonts::set_fonts_ready(ready);
    if ready {
        return;
    }
    let key = Id::new("constellation_fonts_installed");
    if ctx.data(|d| d.get_temp::<bool>(key).unwrap_or(false)) {
        ctx.request_repaint();
        return;
    }
    let mut defs = FontDefinitions::default();
    let fallback: Vec<String> = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    defs.font_data.insert(
        "arena_type".into(),
        Arc::new(FontData::from_static(FONT_REGULAR)),
    );
    defs.font_data.insert(
        "arena_type_bold".into(),
        Arc::new(FontData::from_static(FONT_BOLD)),
    );
    defs.font_data.insert(
        "arena_symbols".into(),
        Arc::new(FontData::from_static(FONT_SYMBOLS)),
    );

    defs.font_data.insert(
        "merri".into(),
        Arc::new(FontData::from_static(include_bytes!(
            "../../assets/fonts/Merriweather_24pt-Medium.ttf"
        ))),
    );
    defs.families
        .insert(FontFamily::Name("merri".into()), vec!["merri".into()]);
    let mut regular = vec!["arena_type".to_owned(), "arena_symbols".to_owned()];
    regular.extend(fallback.iter().cloned());
    let mut bold = vec!["arena_type_bold".to_owned(), "arena_symbols".to_owned()];
    bold.extend(fallback);

    defs.families
        .insert(FontFamily::Proportional, regular.clone());
    defs.families.insert(FontFamily::Monospace, regular.clone());
    defs.families
        .insert(FontFamily::Name("type".into()), regular);
    defs.families
        .insert(FontFamily::Name("type_bold".into()), bold);

    ctx.set_fonts(defs);
    ctx.data_mut(|d| d.insert_temp(key, true));
    ctx.request_repaint();
}

/// Fallback initials for any key without a loaded icon mask.
pub fn icon_initials(key: &str) -> &'static str {
    match key {
        "wound" => "AH",
        "strike" => "AS",
        "shield" => "Sh",
        "thorn" => "Th",
        "shot" => "M",
        "expose" => "E",
        "heal" => "H",
        _ => "?",
    }
}

#[derive(Default)]
pub struct AssetCache {
    icons: HashMap<(String, bool), Option<TextureHandle>>,
}

impl AssetCache {
    /// Load a Game-icons alpha mask once as a white RGBA texture with linear filtering.
    /// Reads `mask.size` dynamically so resolution updates from #182 work automatically.
    pub fn icon_texture(
        &mut self,
        ctx: &Context,
        key: &str,
        small: bool,
    ) -> Option<&TextureHandle> {
        let entry = self
            .icons
            .entry((key.to_string(), small))
            .or_insert_with(|| {
                let mask = constellation_icons::icon_mask(key, small)?;
                let rgba = mask.to_rgba_white();
                let img = ColorImage::from_rgba_unmultiplied([mask.size, mask.size], &rgba);
                Some(ctx.load_texture(
                    format!(
                        "constellation-icon-{key}-{}",
                        if small { "sm" } else { "lg" }
                    ),
                    img,
                    TextureOptions::LINEAR,
                ))
            });
        entry.as_ref()
    }
}

/// Paint a single icon (`small` for compact circles or anything drawn below 24 logical px).
pub fn paint_icon(
    ui: &Ui,
    assets: &mut AssetCache,
    center: Pos2,
    size: f32,
    key: &str,
    small: bool,
    tint: Color32,
) {
    let use_small = small || size < tokens::icon_cutoff();
    if let Some(tex) = assets.icon_texture(ui.ctx(), key, use_small) {
        let rect = Rect::from_center_size(center, Vec2::splat(size));
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );
    } else {
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            icon_initials(key),
            font_bold((size * 0.65).max(tokens::small_size())),
            tint,
        );
    }
}

/// `(text, x0, y0, x1, y1, panel_x0, panel_y0, panel_x1, panel_y1)`
pub type TextRectEntry = (String, f32, f32, f32, f32, f32, f32, f32, f32);

/// Structural & visual telemetry recorded per painted graph for walk assertions.
#[derive(Serialize, Clone, Debug)]
pub struct GraphMetric {
    pub nodes: usize,
    pub painted_edges: usize,
    pub filled_nodes: Vec<u32>,
    pub active_nodes: Vec<u32>,
    pub circle_d: f32,
    pub bounds: [f32; 4],
}

/// Read-only probe exported every frame to `window.arenaReview`.
#[derive(Serialize, Default)]
pub struct Probe {
    #[cfg(test)]
    #[serde(skip)]
    pub cast_stems: Vec<(u32, Pos2, Pos2)>,
    #[cfg(test)]
    #[serde(skip)]
    pub cast_heads: Vec<Rect>,
    #[cfg(test)]
    #[serde(skip)]
    pub slashes: Vec<Pos2>,
    #[cfg(test)]
    #[serde(skip)]
    pub cast_labels: Vec<(u32, Rect)>,
    pub orbs: Vec<(f32, f32, f32)>,
    pub numbers: Vec<(u32, String, f32, f32, f32)>,
    pub exchange: Vec<(String, f32, f32, f32)>,
    pub controls: Vec<(String, f32, f32)>,
    pub control_rects: Vec<(String, f32, f32, f32, f32)>,
    pub text_rects: Vec<TextRectEntry>,
    /// `(label, cx, cy, radius)` for graph and inventory circles
    pub node_circles: Vec<(String, f32, f32, f32)>,
    pub graphs: Vec<GraphMetric>,
    pub resting_graphs: Vec<GraphMetric>,
    /// Exact square well rects on Scale screen (`[x0, y0, x1, y1]`).
    pub scale_wells: Vec<[f32; 4]>,
    /// `(circle_diameter, painted_edges)` for the 4 pairs in Scale's smallest-readable-size strip.
    pub scale_size_strip: Vec<(f32, usize)>,
    pub focused: Option<String>,
    #[serde(skip)]
    panel_stack: Vec<Rect>,
    #[serde(skip)]
    pub pending_focus: Option<String>,
}

impl Probe {
    pub fn push_panel(&mut self, r: Rect) {
        self.panel_stack.push(r);
    }

    pub fn pop_panel(&mut self) {
        self.panel_stack.pop();
    }

    pub fn current_panel(&self) -> Rect {
        self.panel_stack
            .last()
            .copied()
            .unwrap_or(Rect::from_min_max(pos2(0.0, 0.0), pos2(10000.0, 10000.0)))
    }

    pub fn record_control(&mut self, id: &str, r: Rect) {
        let c = r.center();
        self.controls.push((id.into(), c.x, c.y));
        self.control_rects
            .push((id.into(), r.min.x, r.min.y, r.max.x, r.max.y));
    }

    pub fn record_text(&mut self, label: &str, r: Rect) {
        if r.width() > 0.0 && r.height() > 0.0 {
            let p = self.current_panel();
            self.text_rects.push((
                label.into(),
                r.min.x,
                r.min.y,
                r.max.x,
                r.max.y,
                p.min.x,
                p.min.y,
                p.max.x,
                p.max.y,
            ));
        }
    }

    pub fn record_circle(&mut self, label: &str, center: Pos2, radius: f32) {
        if radius > 0.0 {
            self.node_circles
                .push((label.into(), center.x, center.y, radius));
        }
    }
}

pub fn panel(ui: &Ui, r: Rect, fill: Color32, stroke: Color32, radius: f32) {
    ui.painter().rect(
        r,
        radius,
        fill,
        Stroke::new(thin(), stroke),
        StrokeKind::Inside,
    );
}

pub fn hit(ui: &mut Ui, probe: &mut Probe, id: &str, r: Rect, sense: Sense) -> Response {
    probe.record_control(id, r);
    let egui_id = Id::new(("constellation", id));
    if probe.pending_focus.as_deref() == Some(id) {
        ui.memory_mut(|m| m.request_focus(egui_id));
        probe.pending_focus = None;
    }
    let resp = ui
        .interact(r, egui_id, sense)
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.has_focus() {
        probe.focused = Some(id.into());
    }
    resp
}

pub fn focus_ring(ui: &Ui, r: Rect, radius: f32, response: &Response) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            r.expand(well_inset()),
            radius + well_inset(),
            Stroke::new(mark_width(), focus_ink()),
            StrokeKind::Outside,
        );
    }
}

pub fn paint_text(
    ui: &Ui,
    probe: &mut Probe,
    pos: Pos2,
    align: Align2,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> Rect {
    let s = text.into();
    let r = ui.painter().text(pos, align, &s, font, color);
    probe.record_text(&s, r);
    r
}

pub fn paint_wrapped(
    ui: &Ui,
    probe: &mut Probe,
    top_left: Pos2,
    max_width: f32,
    text: impl Into<String>,
    font: FontId,
    color: Color32,
) -> Rect {
    let s = text.into();
    let galley =
        ui.fonts_mut(|f| f.layout(s.clone(), font, color, max_width.max(tokens::touch_size())));
    let r = Rect::from_min_size(top_left, galley.size());
    ui.painter().galley(top_left, galley, color);
    probe.record_text(&s, r);
    r
}

/// Measure height of `ReadLine` rows with hanging indent when lines wrap.
pub fn measure_read_lines(ui: &Ui, max_width: f32, lines: &[ReadLine], font: &FontId) -> f32 {
    let mut y = 0.0f32;
    for (idx, line) in lines.iter().enumerate() {
        let base_indent = line.depth as f32 * rule_depth();
        let first_w = (max_width - base_indent).max(rule_min_width());
        let galley = ui.fonts_mut(|f| f.layout(line.text.clone(), font.clone(), text(), first_w));
        let rows = galley.rows.len();
        if rows <= 1 {
            y += galley.size().y;
        } else {
            // Re-measure with hanging indent for continuation rows.
            let line_h = galley.rows[0].rect().height();
            let first_len = galley.rows[0].glyphs.len();
            let split_byte = line
                .text
                .char_indices()
                .nth(first_len)
                .map_or(line.text.len(), |(b, _)| b);
            let rest = line.text[split_byte..].trim_start();
            y += line_h;
            if !rest.is_empty() {
                let cont_w = (max_width - base_indent - rule_hang()).max(rule_min_width());
                let g2 = ui.fonts_mut(|f| f.layout(rest.to_string(), font.clone(), text(), cont_w));
                y += g2.size().y;
            }
        }
        if idx + 1 < lines.len() {
            y += rule_row_gap();
        }
    }
    y
}

/// Paint `ReadLine` rows with a hanging indent whenever a line wraps.
pub fn paint_read_lines(
    ui: &Ui,
    probe: &mut Probe,
    top_left: Pos2,
    max_width: f32,
    lines: &[ReadLine],
    font: FontId,
    color: Color32,
) -> f32 {
    let mut y = top_left.y;
    for (idx, line) in lines.iter().enumerate() {
        let base_indent = line.depth as f32 * rule_depth();
        let first_x = top_left.x + base_indent;
        let first_w = (max_width - base_indent).max(rule_min_width());
        let galley = ui.fonts_mut(|f| f.layout(line.text.clone(), font.clone(), color, first_w));
        if galley.rows.len() <= 1 {
            let r = Rect::from_min_size(pos2(first_x, y), galley.size());
            ui.painter().galley(pos2(first_x, y), galley, color);
            probe.record_text(&line.text, r);
            y = r.bottom();
        } else {
            let first_len = galley.rows[0].glyphs.len();
            let split_byte = line
                .text
                .char_indices()
                .nth(first_len)
                .map_or(line.text.len(), |(b, _)| b);
            let head = line.text[..split_byte].trim_end();
            let rest = line.text[split_byte..].trim_start();

            let g_head = ui.fonts_mut(|f| {
                f.layout(
                    head.to_string(),
                    font.clone(),
                    color,
                    first_w + rule_wrap_pad(),
                )
            });
            let r_head = Rect::from_min_size(pos2(first_x, y), g_head.size());
            ui.painter().galley(pos2(first_x, y), g_head, color);
            probe.record_text(head, r_head);
            y = r_head.bottom();

            if !rest.is_empty() {
                let cont_x = first_x + rule_hang();
                let cont_w = (max_width - base_indent - rule_hang()).max(rule_min_width());
                let g_rest =
                    ui.fonts_mut(|f| f.layout(rest.to_string(), font.clone(), color, cont_w));
                let r_rest = Rect::from_min_size(pos2(cont_x, y), g_rest.size());
                ui.painter().galley(pos2(cont_x, y), g_rest, color);
                probe.record_text(rest, r_rest);
                y = r_rest.bottom();
            }
        }
        if idx + 1 < lines.len() {
            y += rule_row_gap();
        }
    }
    y
}

/// Paint a standard interactive button with visible keyboard focus ring.
/// Keep `filled: true` for the single primary action per screen; quiet buttons pass `accent = text(), filled = false`.
#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut Ui,
    probe: &mut Probe,
    r: Rect,
    id: &str,
    label: &str,
    accent: Color32,
    enabled: bool,
    filled: bool,
) -> bool {
    let resp = enabled.then(|| hit(ui, probe, id, r, Sense::click()));
    let hover = resp.as_ref().is_some_and(|v| v.hovered() || v.has_focus());
    let radius = if filled { button_curve() } else { pill_curve() };
    let ink = if !enabled {
        disabled()
    } else if filled || accent == choice() {
        choice()
    } else {
        paper()
    };
    let fill = if hover {
        hover_bg()
    } else if filled {
        battle_btn_bg()
    } else {
        bg()
    };
    panel(
        ui,
        r,
        fill,
        if hover {
            secondary()
        } else if accent == choice() && !filled {
            choice()
        } else {
            rule_line()
        },
        radius,
    );
    let sz = if filled {
        primary_size()
    } else if r.width() < toolbar_width() {
        hint_size()
    } else {
        body_size()
    };
    probe.push_panel(r);
    paint_text(
        ui,
        probe,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        if filled {
            font_bold(sz)
        } else {
            font_regular(sz)
        },
        ink,
    );
    probe.pop_panel();
    if let Some(resp) = resp {
        focus_ring(ui, r, radius, &resp);
        resp.clicked()
    } else {
        false
    }
}
pub fn toggle_button(
    ui: &mut Ui,
    probe: &mut Probe,
    r: Rect,
    id: &str,
    label: &str,
    active: bool,
) -> bool {
    button(
        ui,
        probe,
        r,
        id,
        label,
        if active { choice() } else { paper() },
        true,
        false,
    )
}

pub fn dashed(ui: &Ui, r: Rect, colour: Color32) {
    for (a, b) in [
        (r.left_top(), r.right_top()),
        (r.right_top(), r.right_bottom()),
        (r.right_bottom(), r.left_bottom()),
        (r.left_bottom(), r.left_top()),
    ] {
        ui.painter().extend(bevy_egui::egui::Shape::dashed_line(
            &[a, b],
            Stroke::new(thin(), colour),
            dash(),
            dash_space(),
        ));
    }
}

pub fn show_credits_modal(ui: &mut Ui, probe: &mut Probe, screen: Rect, open: &mut bool) {
    ui.painter().rect_filled(screen, 0.0, tokens::backdrop());
    let narrow = screen.width() < tokens::credits_narrow();
    let w = (screen.width()
        - if narrow {
            tokens::credits_inset()
        } else {
            tokens::credits_margin()
        })
    .min(tokens::credits_width());
    let h = (screen.height()
        - if narrow {
            tokens::credits_inset()
        } else {
            tokens::icon_cutoff()
        })
    .min(tokens::credits_height());
    let box_r = Rect::from_center_size(screen.center(), vec2(w, h));
    panel(ui, box_r, panel_fill(), border(), tokens::credits_inset());
    probe.push_panel(box_r);

    let pad = if narrow {
        tokens::small_size()
    } else {
        tokens::credits_pad()
    };
    let heading = if w < tokens::credits_short_title() {
        "Icon Credits"
    } else {
        "Icon Credits · Game-icons.net"
    };
    paint_text(
        ui,
        probe,
        pos2(box_r.left() + pad, box_r.top() + tokens::credits_title_y()),
        Align2::LEFT_CENTER,
        heading,
        font_bold(tokens::credits_title()),
        gold(),
    );
    let close_r = Rect::from_min_size(
        pos2(
            box_r.right() - pad - tokens::credits_close_width(),
            box_r.top() + tokens::slot_pad(),
        ),
        vec2(tokens::credits_close_width(), tokens::section_height()),
    );
    if button(
        ui,
        probe,
        close_r,
        "close-credits",
        "Close",
        text(),
        true,
        false,
    ) {
        *open = false;
    }

    let mut y = box_r.top() + tokens::credits_body_top();
    let max_w = box_r.width() - pad * 2.0;
    let f1 = font_regular(if narrow {
        tokens::note_size()
    } else {
        tokens::credits_font()
    });
    let f2 = font_regular(if narrow {
        tokens::small_size()
    } else {
        tokens::credits_url_font()
    });
    let notice = paint_wrapped(
        ui,
        probe,
        pos2(box_r.left() + pad, y),
        max_w,
        "Game-icons.net assets used in this prototype:",
        f1.clone(),
        muted(),
    );
    y = notice.bottom()
        + if narrow {
            tokens::credits_small_gap()
        } else {
            tokens::section_gap()
        };

    let credits = constellation_icons::credits_for_keys(&WALK_ICON_KEYS);
    for c in credits {
        let line1 = format!(
            "{} — \"{}\" by {} ({})",
            c.name, c.title, c.creator, c.license
        );
        let h1 = ui
            .fonts_mut(|f| f.layout(line1.clone(), f1.clone(), text(), max_w))
            .size()
            .y;
        let h2 = ui
            .fonts_mut(|f| f.layout(c.source_url.clone(), f2.clone(), muted(), max_w))
            .size()
            .y;
        if y + h1 + 2.0 + h2 > box_r.bottom() - tokens::slot_pad() {
            break;
        }
        let r1 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, y),
            max_w,
            line1,
            f1.clone(),
            text(),
        );
        let r2 = paint_wrapped(
            ui,
            probe,
            pos2(box_r.left() + pad, r1.bottom() + 1.5),
            max_w,
            &c.source_url,
            f2.clone(),
            muted(),
        );
        y = r2.bottom()
            + if narrow {
                tokens::credits_line_gap()
            } else {
                tokens::credits_gap()
            };
    }
    probe.pop_panel();
}

pub fn hud_button(
    ui: &mut Ui,
    probe: &mut Probe,
    rect: Rect,
    id: &str,
    label: &str,
    ink: Color32,
    compact: bool,
) -> bool {
    let resp = ui
        .push_id(id, |ui| {
            ui.put(
                rect,
                arena::battle_hud::button(label, tokens::battle_btn_bg(), ink, compact),
            )
        })
        .inner;
    probe.record_control(id, resp.rect);
    probe.push_panel(resp.rect);
    probe.record_text(label, resp.rect);
    probe.pop_panel();
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_node_status_and_card_uses_the_study_ability_house() {
        for row in arena_core::constellation::roster::POOL {
            assert_eq!(house(row.ability).name, row.house());
        }
        for (key, entry) in &crate::rules::study().entries {
            let houses: Vec<_> = HOUSES
                .iter()
                .filter(|h| h.abilities.contains(&key.as_str()))
                .collect();
            if entry.is_trigger {
                assert!(houses.is_empty());
                assert_eq!(key_color(key), trigger());
                assert_eq!(key_ink(key), trigger());
            } else {
                assert_eq!(houses.len(), 1, "{key}");
                let h = houses[0];
                assert_eq!(key_color(key), rgb((h.rgb)()), "node fill for {key}");
                let ink = match h.name {
                    "Warlocks" | "Vampires" => arena_core::director::text_srgb((h.rgb)()),
                    _ => (h.rgb)(),
                };
                assert_eq!(key_ink(key), rgb(ink), "status and card ink for {key}");
            }
        }
    }

    #[test]
    #[should_panic(expected = "no House for ability")]
    fn unknown_ability_has_no_fallback_colour() {
        key_color("missing");
    }

    #[test]
    fn embedded_rgba_portraits_match_160px_and_are_non_blank() {
        for (name, bytes) in [
            ("support", PORTRAIT_SUPPORT),
            ("ally", PORTRAIT_ALLY),
            ("attacker", PORTRAIT_ATTACKER),
        ] {
            assert_eq!(bytes.len(), PORTRAIT_BYTES, "{name} RGBA byte size");
            let lit = bytes
                .chunks_exact(4)
                .filter(|p| p[3] > 200 && (p[0] > 40 || p[1] > 40 || p[2] > 40))
                .count();
            assert!(lit > 400, "{name} portrait appears blank ({lit} lit px)");
        }
    }

    #[test]
    fn final_icon_masks_load_for_walk_subset() {
        for key in WALK_ICON_KEYS {
            let lg = constellation_icons::icon_mask(key, false).expect(key);
            let sm = constellation_icons::icon_mask(key, true).expect(key);
            assert_eq!(lg.alpha.len(), lg.size * lg.size);
            assert_eq!(sm.alpha.len(), sm.size * sm.size);
        }
    }
}
