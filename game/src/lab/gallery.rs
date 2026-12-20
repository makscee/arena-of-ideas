//! Full-screen visual gallery of all 101 original heroes rendered live on the GPU.
use super::*;
use crate::unit_visual::{self, RARITY_NAMES, UnitPose, rarity_color32};
use bevy::prelude::Vec2;
use egui::{Align2, Color32, CornerRadius, FontId, Key, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2};
use expression_editor::{VISUALS, Visual, score};

#[derive(Clone, Copy, Debug)]
pub struct VisibleTile {
    pub hero_index: usize,
    pub center: Vec2,
    pub radius: f32,
    pub clip: Rect,
    pub occlude: Option<Rect>,
    pub screen: Vec2,
    pub art_only: bool,
    pub overlay: bool,
    pub alpha: f32,
}

#[derive(Default)]
pub struct GalleryState {
    pub query: String,
    pub rarity: Option<u8>,
    pub house: Option<&'static str>,
    pub only_edited: bool,
    pub focus_search: bool,
    pub reset_scroll: bool,
    pub visible_tiles: Vec<VisibleTile>,
}

fn all_houses() -> Vec<(&'static str, [u8; 3])> {
    let mut map: BTreeMap<&'static str, [u8; 3]> = BTreeMap::new();
    for v in VISUALS {
        map.entry(v.house).or_insert(v.srgb);
    }
    map.into_iter().collect()
}

fn match_score(v: &Visual, q: &str) -> usize {
    if q.is_empty() {
        return 2;
    }
    score(v.name, q).max(score(v.house, q))
}

pub fn filtered_heroes(state: &GalleryState, drafts: &BTreeMap<&'static str, String>) -> Vec<(usize, Visual)> {
    let q = state.query.trim();
    let mut items: Vec<(usize, Visual, usize)> = VISUALS
        .iter()
        .enumerate()
        .filter_map(|(idx, &v)| {
            if let Some(r) = state.rarity
                && v.rarity != r
            {
                return None;
            }
            if let Some(h) = state.house
                && v.house != h
            {
                return None;
            }
            if state.only_edited && !drafts.contains_key(v.name) {
                return None;
            }
            let s = match_score(&v, q);
            (s >= 2).then_some((idx, v, s))
        })
        .collect();
    if !q.is_empty() {
        items.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.name.cmp(b.1.name)));
    }
    items.into_iter().map(|(i, v, _)| (i, v)).collect()
}

pub fn ui(ctx: &egui::Context, lab: &mut Lab) {
    lab.gallery_state.visible_tiles.clear();

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F4)) {
        lab.exit_to_duel();
        return;
    }
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
        if !lab.gallery_state.query.is_empty() {
            lab.gallery_state.query.clear();
            lab.gallery_state.reset_scroll = true;
            lab.gallery_state.focus_search = true;
        } else {
            lab.gallery = false;
            lab.open_expression();
            return;
        }
    }

    let search_id = egui::Id::new("gallery_search");
    let mut enter_pressed = ctx.memory(|m| m.has_focus(search_id))
        && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));

    let screen_rect = ctx.content_rect();
    let screen = Vec2::new(screen_rect.width(), screen_rect.height());
    let edited_count = lab.hero_drafts.len();
    if edited_count == 0 {
        lab.gallery_state.only_edited = false;
    }

    let mut open_hero: Option<usize> = None;
    let mut close_gallery = false;
    let mut exit_duel = false;

    let houses = all_houses();
    let filtered = filtered_heroes(&lab.gallery_state, &lab.hero_drafts);
    let shown_count = filtered.len();

    let header_frame = egui::Frame::new()
        .fill(INK)
        .inner_margin(egui::Margin::symmetric(10, 8));
    egui::TopBottomPanel::top("gallery_bar")
        .frame(header_frame)
        .show(ctx, |ui| {
            ui.visuals_mut().override_text_color = Some(Color32::from_rgb(230, 235, 243));
            ui.style_mut().interaction.selectable_labels = false;
            ui.spacing_mut().item_spacing = vec2(6., 5.);
            ui.spacing_mut().button_padding = vec2(7., 5.);

            // Primary row: navigation, target side, search, animation toggle.
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Editor").color(MINT))
                            .min_size(vec2(0., 28.)),
                    )
                    .clicked()
                {
                    close_gallery = true;
                }
                if ui
                    .add(egui::Button::new("Duel").min_size(vec2(0., 28.)))
                    .clicked()
                {
                    exit_duel = true;
                }
                ui.separator();
                for (i, name) in ["Left", "Right"].into_iter().enumerate() {
                    if ui
                        .add(
                            egui::Button::selectable(lab.side == i, name)
                                .min_size(vec2(0., 28.)),
                        )
                        .on_hover_text("Target editor slot when selecting a hero")
                        .clicked()
                    {
                        lab.side = i;
                    }
                }
                ui.separator();
                let search_w = (screen.x - 420.).clamp(124., 240.);
                let search = ui.add_sized(
                    [search_w, 28.],
                    egui::TextEdit::singleline(&mut lab.gallery_state.query)
                        .id(search_id)
                        .hint_text("Find hero or house…"),
                );
                if search.changed() {
                    lab.gallery_state.reset_scroll = true;
                }
                if lab.gallery_state.focus_search {
                    search.request_focus();
                    lab.gallery_state.focus_search = false;
                }
                if search.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    enter_pressed = true;
                }
                if !lab.gallery_state.query.is_empty()
                    && ui
                        .add(egui::Button::new("×").min_size(vec2(26., 28.)))
                        .on_hover_text("Clear search")
                        .clicked()
                {
                    lab.gallery_state.query.clear();
                    lab.gallery_state.reset_scroll = true;
                }
                if ui
                    .add(
                        egui::Button::new(if lab.paused { "Play" } else { "Pause" })
                            .min_size(vec2(54., 28.)),
                    )
                    .clicked()
                {
                    lab.paused = !lab.paused;
                }
            });

            let show_house_and_count = |ui: &mut Ui, lab: &mut Lab| {
                egui::ComboBox::from_id_salt("gallery_house")
                    .selected_text(lab.gallery_state.house.unwrap_or("All houses"))
                    .width(126.)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(lab.gallery_state.house.is_none(), "All houses")
                            .clicked()
                        {
                            lab.gallery_state.house = None;
                            lab.gallery_state.reset_scroll = true;
                        }
                        for &(house, [r, g, b]) in &houses {
                            let label = RichText::new(house).color(Color32::from_rgb(r, g, b));
                            if ui
                                .selectable_label(lab.gallery_state.house == Some(house), label)
                                .clicked()
                            {
                                lab.gallery_state.house = Some(house);
                                lab.gallery_state.reset_scroll = true;
                            }
                        }
                    });
                ui.label(
                    RichText::new(if shown_count == VISUALS.len() {
                        format!("{shown_count} heroes")
                    } else {
                        format!("{shown_count} / {}", VISUALS.len())
                    })
                    .size(12.)
                    .color(QUIET),
                );
            };
            // Filter row: All / Edited, Rarity chips, House filter, match count.
            ui.horizontal_wrapped(|ui| {
                let all_selected = lab.gallery_state.rarity.is_none()
                    && lab.gallery_state.house.is_none()
                    && !lab.gallery_state.only_edited;
                if ui
                    .add(
                        egui::Button::selectable(all_selected, format!("All ({})", VISUALS.len()))
                            .min_size(vec2(0., 25.)),
                    )
                    .clicked()
                {
                    lab.gallery_state.rarity = None;
                    lab.gallery_state.house = None;
                    lab.gallery_state.only_edited = false;
                    lab.gallery_state.reset_scroll = true;
                }
                if edited_count > 0
                    && ui
                        .add(
                            egui::Button::selectable(
                                lab.gallery_state.only_edited,
                                RichText::new(format!("Edited ({edited_count})")).color(GOLD),
                            )
                            .min_size(vec2(0., 25.)),
                        )
                        .clicked()
                {
                    lab.gallery_state.only_edited = !lab.gallery_state.only_edited;
                    lab.gallery_state.reset_scroll = true;
                }
                for (r, label) in RARITY_NAMES.into_iter().enumerate() {
                    let r_u8 = r as u8;
                    let selected = lab.gallery_state.rarity == Some(r_u8);
                    let col = rarity_color32(r_u8);
                    if ui
                        .add(
                            egui::Button::selectable(selected, RichText::new(label).color(col))
                                .min_size(vec2(0., 25.)),
                        )
                        .clicked()
                    {
                        lab.gallery_state.rarity = if selected { None } else { Some(r_u8) };
                        lab.gallery_state.reset_scroll = true;
                    }
                }
                if screen.x >= 480. {
                    show_house_and_count(ui, lab);
                }
            });
            if screen.x < 480. {
                ui.horizontal(|ui| show_house_and_count(ui, lab));
            }
        });

    if exit_duel {
        lab.exit_to_duel();
        ctx.request_repaint();
        return;
    }
    if close_gallery {
        lab.gallery = false;
        lab.open_expression();
        ctx.request_repaint();
        return;
    }
    if enter_pressed && let Some(&(idx, _)) = filtered.first() {
        lab.open_hero(idx);
        ctx.request_repaint();
        return;
    }

    let active_owner = lab.side_owner(lab.side).map(|v| v.name);
    let other_owner = lab.side_owner(1 - lab.side).map(|v| v.name);

    // Transparent CentralPanel so Bevy's Camera2d hero meshes shine through cleanly.
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let avail_w = ui.available_width().max(200.);
            let pad = if avail_w < 380. { 8. } else { 12. };
            let gap = if avail_w < 380. { 8. } else { 10. };
            let min_tile = if avail_w < 380. { 136. } else { 158. };
            let cols = (((avail_w - pad * 2. + gap) / (min_tile + gap)).floor() as usize).clamp(2, 8);
            // Reserve scrollbar room (~12px) so tiles never cause horizontal overflow.
            let inner_w = (avail_w - pad * 2. - 12.).max(200.);
            let tile_w = ((inner_w - gap * (cols - 1) as f32) / cols as f32).floor().max(110.);
            let art_h = (tile_w * 0.86).clamp(96., 152.);
            let footer_h = 34.;
            let tile_h = art_h + footer_h;

            if filtered.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(48.);
                    ui.label(
                        RichText::new("No heroes match this filter")
                            .size(15.)
                            .color(QUIET),
                    );
                    ui.add_space(10.);
                    if ui.button("Clear filters").clicked() {
                        lab.gallery_state.query.clear();
                        lab.gallery_state.rarity = None;
                        lab.gallery_state.house = None;
                        lab.gallery_state.only_edited = false;
                    }
                });
                return;
            }

            let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
            if std::mem::take(&mut lab.gallery_state.reset_scroll) {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            scroll.show(ui, |ui| {
                    let scroll_clip = ui.clip_rect();
                    ui.add_space(pad);
                    for row in filtered.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(gap, 0.);
                            ui.add_space(pad - gap);
                            for &(hero_index, visual) in row {
                                let (rect, response) =
                                    ui.allocate_exact_size(vec2(tile_w, tile_h), Sense::click());
                                if response.clicked() {
                                    open_hero = Some(hero_index);
                                }
                                if !rect.intersects(scroll_clip) {
                                    continue;
                                }
                                if response.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let is_active = active_owner == Some(visual.name);
                                let is_other = other_owner == Some(visual.name);
                                let is_edited = lab.hero_drafts.contains_key(visual.name);
                                let painter = ui.painter().with_clip_rect(scroll_clip);

                                let art_rect = Rect::from_min_size(rect.min, vec2(tile_w, art_h));
                                let footer_rect = Rect::from_min_max(
                                    pos2(rect.left(), art_rect.bottom()),
                                    rect.max,
                                );

                                // Unit visual center and contact radius inside the art area.
                                // Offset slightly upward so lower (-0.9/+0.9) PWR & HP circles balance cleanly.
                                let unit_center = Vec2::new(
                                    art_rect.center().x,
                                    art_rect.center().y - art_h * 0.05,
                                );
                                let unit_radius =
                                    (art_rect.width().min(art_rect.height()) * 0.30).clamp(22., 48.);

                                lab.gallery_state.visible_tiles.push(VisibleTile {
                                    hero_index,
                                    center: unit_center,
                                    radius: unit_radius,
                                    clip: scroll_clip.intersect(art_rect),
                                    occlude: None,
                                    screen,
                                    art_only: false,
                                    overlay: false,
                                    alpha: 1.0,
                                });

                                // Paint PWR & HP digits inside their 2024 circles.
                                unit_visual::paint_stats(
                                    &painter,
                                    UnitPose::still(unit_center, unit_radius),
                                    visual.pwr,
                                    visual.hp,
                                    false,
                                    1.0,
                                    1.0,
                                    1.0,
                                    None,
                                );

                                // Footer strip with house dot, hero name, house name, and status badges.
                                painter.rect_filled(
                                    footer_rect,
                                    CornerRadius {
                                        nw: 0,
                                        ne: 0,
                                        sw: 6,
                                        se: 6,
                                    },
                                    Color32::from_rgba_unmultiplied(18, 23, 31, 235),
                                );
                                let [hr, hg, hb] = visual.srgb;
                                let house_col = Color32::from_rgb(hr, hg, hb);
                                painter.circle_filled(
                                    pos2(footer_rect.left() + 10., footer_rect.top() + 11.),
                                    3.5,
                                    house_col,
                                );
                                let name_clip = Rect::from_min_max(
                                    pos2(footer_rect.left() + 18., footer_rect.top()),
                                    pos2(footer_rect.right() - 6., footer_rect.bottom()),
                                );
                                let text_painter = painter.with_clip_rect(scroll_clip.intersect(name_clip));
                                text_painter.text(
                                    pos2(footer_rect.left() + 18., footer_rect.top() + 11.),
                                    Align2::LEFT_CENTER,
                                    visual.name,
                                    FontId::proportional(12.5),
                                    Color32::from_rgb(236, 240, 246),
                                );
                                text_painter.text(
                                    pos2(footer_rect.left() + 18., footer_rect.top() + 25.),
                                    Align2::LEFT_CENTER,
                                    visual.house,
                                    FontId::proportional(10.5),
                                    QUIET,
                                );

                                // Status badge in top-right corner of tile (Active / Edited).
                                if is_edited {
                                    painter.circle_filled(
                                        pos2(rect.right() - 10., rect.top() + 10.),
                                        4.0,
                                        GOLD,
                                    );
                                } else if is_active || is_other {
                                    let badge_text = if is_active {
                                        if lab.side == 0 { "L" } else { "R" }
                                    } else if lab.side == 0 {
                                        "R"
                                    } else {
                                        "L"
                                    };
                                    painter.text(
                                        pos2(rect.right() - 9., rect.top() + 11.),
                                        Align2::CENTER_CENTER,
                                        badge_text,
                                        FontId::proportional(11.),
                                        if is_active { MINT } else { QUIET },
                                    );
                                }

                                // Card border stroke (transparent interior leaves GPU hero unobstructed).
                                let border = if is_active {
                                    Stroke::new(1.5, MINT)
                                } else if response.hovered() {
                                    Stroke::new(1.5, Color32::from_rgb(106, 134, 164))
                                } else if is_edited {
                                    Stroke::new(1.2, GOLD.gamma_multiply(0.75))
                                } else {
                                    Stroke::new(1.0, Color32::from_rgb(35, 44, 56))
                                };
                                painter.rect_stroke(rect, 6., border, StrokeKind::Inside);

                                let rarity_name =
                                    RARITY_NAMES[(visual.rarity as usize).min(RARITY_NAMES.len() - 1)];
                                let status = if is_edited { " · edited" } else { "" };
                                response.on_hover_text(format!(
                                    "{} · {} · {} · {} PWR / {} HP{status}\nClick to edit",
                                    visual.name, visual.house, rarity_name, visual.pwr, visual.hp
                                ));
                            }
                        });
                        ui.add_space(gap);
                    }
                    ui.add_space(pad);
                });
        });

    if let Some(hero_index) = open_hero {
        lab.open_hero(hero_index);
        ctx.request_repaint();
    }
}
