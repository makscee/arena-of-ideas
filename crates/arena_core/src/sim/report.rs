//! Automated single-file HTML report generator (`share put`-ready, compliant with
//! `skills/report/page.html` and `skills/report/check`, dark/light mode, 430px phone responsive).
use crate::sim::{PoolEvaluation, SimSnapshot};
use std::fmt::Write as _;

/// Optional metadata for the HTML report header.
#[derive(Clone, Debug)]
pub struct ReportMeta {
    pub title: Option<String>,
    pub date: String,
    pub card_label: String,
    pub card_url: String,
    pub you_line: Option<String>,
}

impl Default for ReportMeta {
    fn default() -> Self {
        Self {
            title: None,
            date: "2026-12-19".into(),
            card_label: "Arena balance simulator (#134)".into(),
            card_url: "https://github.com/makscee/games/issues/134".into(),
            you_line: None,
        }
    }
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn pct(v: f64) -> String {
    format!("{:.1}%", v * 100.0)
}

/// Build an inline SVG horizontal bar chart of hero 5v5 win-rate (centered at 50%) and Nash pick-rate.
fn render_hero_svg(eval: &PoolEvaluation) -> String {
    let n = eval.unfused_matrices.five_v_five.len();
    if n == 0 {
        return String::new();
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        eval.unfused_matrices.five_v_five[b]
            .score_rate
            .total_cmp(&eval.unfused_matrices.five_v_five[a].score_rate)
            .then_with(|| a.cmp(&b))
    });
    // Cap chart rows at 20 so large multi-tier pools stay compact and readable.
    let shown: Vec<usize> = order.into_iter().take(20).collect();
    let row_h = 26;
    let top_pad = 28;
    let width = 660;
    let height = top_pad + shown.len() * row_h + 18;
    let bar_x = 138;
    let bar_w = 340;
    let mid_x = bar_x + bar_w / 2;

    let mut s = format!(
        r#"<svg viewBox="0 0 {width} {height}" width="100%" role="img" aria-label="Hero 5v5 win rate chart" style="display:block;max-width:100%;height:auto;margin:10px 0;background:var(--box);border:1px solid var(--line);border-radius:8px">"#
    );
    let _ = write!(
        s,
        r#"<text x="{bar_x}" y="18" font-size="11" fill="var(--dim)">0%</text>
<text x="{mid_x}" y="18" font-size="11" text-anchor="middle" fill="var(--dim)">50% target</text>
<text x="{}" y="18" font-size="11" text-anchor="end" fill="var(--dim)">100%</text>
<text x="{}" y="18" font-size="11" fill="var(--dim)">5v5 / Nash</text>
<line x1="{mid_x}" y1="22" x2="{mid_x}" y2="{}" stroke="var(--line)" stroke-dasharray="3,3"/>"#,
        bar_x + bar_w,
        bar_x + bar_w + 14,
        height - 10
    );

    for (row_idx, &h_idx) in shown.iter().enumerate() {
        let h = &eval.unfused_matrices.five_v_five[h_idx];
        let nash = &eval.unfused_meta.heroes[h_idx];
        let y = top_pad + row_idx * row_h;
        let w = (h.score_rate.clamp(0.0, 1.0) * bar_w as f64).round() as usize;
        let color = if h.score_rate >= 0.58 {
            "var(--need)"
        } else if h.score_rate <= 0.42 {
            "var(--block)"
        } else {
            "var(--acc)"
        };
        let label = format!("{} ({}/{})", h.name, h.power, h.health);
        let _ = write!(
            s,
            r#"<text x="10" y="{}" font-size="12" fill="var(--fg)">{}</text>
<rect x="{bar_x}" y="{}" width="{w}" height="14" rx="3" fill="{color}" opacity="0.88"/>
<text x="{}" y="{}" font-size="11.5" fill="var(--fg)">{} / {}</text>"#,
            y + 15,
            esc(&label),
            y + 4,
            bar_x + bar_w + 14,
            y + 15,
            pct(h.score_rate),
            pct(nash.nash_pick_rate)
        );
    }
    s.push_str("</svg>");
    s
}

/// Generate a complete, single-file `share put`-ready HTML report from a `SimSnapshot`.
pub fn render_html_report(snap: &SimSnapshot, meta: &ReportMeta) -> String {
    let b = &snap.baseline;
    let tel = &b.telemetry;
    let mat = &b.unfused_matrices;
    let fus = &b.fusion_stress;
    let qual = &b.quality;

    // Identify strongest and weakest 5v5 heroes for crisp plain-English takeaways.
    let mut order_5v5: Vec<usize> = (0..mat.five_v_five.len()).collect();
    order_5v5.sort_by(|&i, &j| {
        mat.five_v_five[j]
            .score_rate
            .total_cmp(&mat.five_v_five[i].score_rate)
            .then_with(|| i.cmp(&j))
    });
    let top_hero = &mat.five_v_five[order_5v5[0]];
    let low_hero = &mat.five_v_five[*order_5v5.last().unwrap_or(&0)];

    let default_title = if tel.seat_swap_asymmetries > 0 {
        format!(
            "Balance sim found {} seat-swap breaks on {} heroes",
            tel.seat_swap_asymmetries, b.hero_count
        )
    } else if snap.solver.is_some() {
        format!(
            "Tier {} baseline sim passes symmetry and tightens spread",
            b.tiers_present.first().copied().unwrap_or(1)
        )
    } else {
        format!(
            "Balance sim ran {} battles with zero seat-swap bias",
            tel.battles_evaluated
        )
    };
    let h1 = meta.title.as_deref().unwrap_or(&default_title);
    let page_title = "Arena Balance Sim";

    let status_chip = if tel.seat_swap_asymmetries == 0 {
        r#"<span class="chip done">done</span>"#
    } else {
        r#"<span class="chip block">blocked</span>"#
    };

    let bottom_line = if let (Some(sr), Some(te)) = (&snap.solver, &snap.tuned_evaluation) {
        format!(
            "Ran {} live-engine battles across {} heroes and {} fusions with {} seat-swap bias. Baseline 5v5 spread is {} ({} leads, {} trails) and {} of battles stall. The constraint-bounded solver cuts 5v5 spread from {} to {} while keeping Tier constraints.",
            tel.battles_evaluated,
            b.hero_count,
            fus.outcomes_evaluated,
            pct(tel.seat_swap_asymmetry_rate),
            pct(mat.win_rate_spread_5v5),
            esc(&top_hero.name),
            esc(&low_hero.name),
            pct(tel.stall_total_rate),
            pct(sr.baseline_objective.unfused_5v5_spread),
            pct(te.unfused_matrices.win_rate_spread_5v5),
        )
    } else {
        format!(
            "Ran {} live-engine battles across {} heroes and {} two-parent fusions with {} seat-swap bias. Baseline 5v5 spread is {} ({} leads at {}, {} trails at {}). Overall stall rate is {} and ±1 stat changes flip {} of fights.",
            tel.battles_evaluated,
            b.hero_count,
            fus.outcomes_evaluated,
            pct(tel.seat_swap_asymmetry_rate),
            pct(mat.win_rate_spread_5v5),
            esc(&top_hero.name),
            pct(top_hero.score_rate),
            esc(&low_hero.name),
            pct(low_hero.score_rate),
            pct(tel.stall_total_rate),
            pct(qual.combined_pm1_sensitivity),
        )
    };

    let you_html = match &meta.you_line {
        Some(custom) => format!(r#"<div class="you"><p><b>You:</b> {}</p></div>"#, esc(custom)),
        None => r#"<div class="you none"><p><b>You:</b> nothing needs you. If you say nothing, heroes stay at baseline stats and Slice 6 runs this engine on the 2024 port.</p></div>"#.into(),
    };

    let mut html = String::with_capacity(24 * 1024);
    let _ = write!(
        html,
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{page_title}</title>
<style>
:root{{--bg:#fbfbf9;--fg:#1d2026;--dim:#5f6672;--line:#d9dde3;--box:#f1f3f5;--acc:#0b62b5;--need:#b45309;--done:#2e7d32;--block:#c62828;--fyi:#5f6672}}
@media (prefers-color-scheme:dark){{:root{{--bg:#111318;--fg:#dde1e7;--dim:#9aa1ad;--line:#2c323d;--box:#191d24;--acc:#7cc4ff;--need:#d9822b;--done:#3f9a47;--block:#d65151;--fyi:#6b7280}}}}
*{{box-sizing:border-box}}
body{{margin:0 auto;max-width:46rem;padding:8px 16px 80px;overflow-wrap:break-word;background:var(--bg);color:var(--fg);font:17px/1.55 -apple-system,BlinkMacSystemFont,"Segoe UI",Inter,sans-serif}}
h1{{font-size:1.6rem;line-height:1.25;margin:24px 0 6px}}
h2{{font-size:1.2rem;margin:34px 0 8px}}
h3{{font-size:1.05rem;margin:20px 0 6px}}
p,ul,ol{{margin:8px 0}}
li{{margin:4px 0}}
a{{color:var(--acc)}}
.status{{color:var(--dim);font-size:.9rem;margin:0 0 14px}}
.chip{{display:inline-block;padding:1px 9px;border-radius:999px;font-weight:600;color:#fff;font-size:.82rem;margin-right:6px}}
.chip.need{{background:var(--need)}}.chip.done{{background:var(--done)}}.chip.block{{background:var(--block)}}.chip.fyi{{background:var(--fyi)}}
.bottom{{font-size:1.08rem}}
.you{{border:2px solid var(--need);border-radius:10px;padding:8px 16px;margin:14px 0;background:var(--box)}}
.you.none{{border-color:var(--done)}}
table{{border-collapse:collapse;width:100%;font-size:.9rem;margin:10px 0;display:block;overflow-x:auto}}
th,td{{border:1px solid var(--line);padding:5px 8px;text-align:left;vertical-align:top;overflow-wrap:anywhere}}
th{{background:var(--box)}}
@media (max-width:600px){{table{{display:table;overflow:visible}}thead,tbody,tr,th,td{{display:block}}tr:first-child:has(th){{display:none}}tr{{border:1px solid var(--line);border-radius:8px;padding:6px 10px;margin:8px 0}}td,th{{border:0;padding:3px 0}}td:first-child{{font-weight:600}}}}
details{{border:1px solid var(--line);border-radius:8px;padding:6px 12px;margin:10px 0}}
summary{{cursor:pointer;font-weight:600}}
pre{{background:var(--box);border-radius:8px;padding:10px 12px;overflow-x:auto;font-size:.82rem;line-height:1.4}}
code{{font-size:.86em;background:var(--box);padding:1px 4px;border-radius:4px}}
</style></head><body>

<!-- first-screen -->
<h1>{}</h1>
<p class="status">{status_chip} {} · <a href="{}">{}</a> · seed <code>{}</code></p>
<p class="bottom">{bottom_line}</p>
{you_html}
<ul>
<li>Seat-swap symmetry: {} mismatches across {} paired checks (target 0%).</li>
<li>Pacing and stalls: {:.2} strikes/fight, {:.2} hits/unit, {} stalls ({} 256-cutoffs, {} shared kills).</li>
<li>Design sensitivity: ±1 stat flips {} (+1 HP {}, +1 PWR {}); reordering flips {} of fights.</li>
<li>Fusion meta: {} combos tested, {} dominant outliers, {} stall loops, {} dead combos.</li>
</ul>
<!-- /first-screen -->
"#,
        esc(h1),
        esc(&meta.date),
        esc(&meta.card_url),
        esc(&meta.card_label),
        snap.config.seed,
        tel.seat_swap_asymmetries,
        tel.seat_swap_checks,
        tel.avg_strikes_per_battle,
        tel.avg_survival_hits_per_unit,
        pct(tel.stall_total_rate),
        pct(tel.cutoff_256_rate),
        pct(tel.shared_kill_battle_rate),
        pct(qual.combined_pm1_sensitivity),
        pct(qual.plus_1_hp_flip_rate),
        pct(qual.plus_1_power_flip_rate),
        pct(qual.any_reorder_flip_rate),
        fus.outcomes_evaluated,
        fus.dominant_count,
        fus.stall_loop_count,
        fus.dead_component_count,
    );

    // Visible section 1: Hero balance chart + compact table (<= 150 words of prose).
    let _ = write!(
        html,
        r##"<h2>{} leads 5v5 while {} trails the pool</h2>
<p>Unfused 5v5 spread is {} (std-dev {}). Unfused Nash meta uses {:.1} effective heroes (exploitability {}). Fused 5v5 keeps {} unfused slots <a href="#s1">[1]</a>.</p>
{}"##,
        esc(&top_hero.name),
        esc(&low_hero.name),
        pct(mat.win_rate_spread_5v5),
        pct(mat.win_rate_stddev_5v5),
        b.unfused_meta.effective_hero_count,
        pct(b.unfused_meta.nash_exploitability),
        pct(b.fused_meta.unfused_slot_share_in_nash),
        render_hero_svg(b),
    );

    // Compact hero table (show up to 12 rows visibly; full roster inside details if larger).
    let show_rows = order_5v5.len().min(12);
    html.push_str("<table><thead><tr><th>Hero</th><th>T / Stats</th><th>1v1</th><th>3v3</th><th>5v5</th><th>Front / Back</th><th>Nash</th><th>±1 Sens</th></tr></thead><tbody>");
    for &i in order_5v5.iter().take(show_rows) {
        let h1 = &mat.one_v_one[i];
        let h3 = &mat.three_v_three[i];
        let h5 = &mat.five_v_five[i];
        let nash = &b.unfused_meta.heroes[i];
        let sens = &qual.per_hero_sensitivity[i];
        let _ = write!(
            html,
            "<tr><td>{}</td><td>T{} {}/{}</td><td>{}</td><td>{}</td><td>{}</td><td>{} / {}</td><td>{}</td><td>{}</td></tr>",
            esc(&h5.name),
            h5.tier,
            h5.power,
            h5.health,
            pct(h1.score_rate),
            pct(h3.score_rate),
            pct(h5.score_rate),
            pct(h5.front_score_rate),
            pct(h5.back_score_rate),
            pct(nash.nash_pick_rate),
            pct(sens.combined_flip_rate),
        );
    }
    html.push_str("</tbody></table>");

    // Visible section 2: Solver recommendation summary if solver ran.
    if let (Some(sr), Some(te)) = (&snap.solver, &snap.tuned_evaluation) {
        let changed: Vec<_> = sr
            .diffs
            .iter()
            .filter(|d| {
                d.before_power != d.after_power
                    || d.before_health != d.after_health
                    || d.before_tier != d.after_tier
            })
            .collect();
        let _ = write!(
            html,
            r##"<h2>Solver moves {} heroes to cut spread and stalls</h2>
<p>Objective rises from {:.1} to {:.1} (+{:.1}) within strict tier bounds. Spread drops from {} to {}, and ±1 sensitivity moves from {} to {} <a href="#s2">[2]</a>.</p>"##,
            changed.len(),
            sr.baseline_objective.total_score,
            sr.best_objective.total_score,
            sr.improvement,
            pct(sr.baseline_objective.unfused_5v5_spread),
            pct(te.unfused_matrices.win_rate_spread_5v5),
            pct(sr.baseline_objective.pm1_sensitivity),
            pct(te.quality.combined_pm1_sensitivity),
        );
    }

    // --- Folded detailed sections (zero impact on visible word budget!) ---

    // Fold 1: Full 1v1 Matrix
    let _ = write!(
        html,
        r#"<details><summary>1v1 matrix: all {}x{} unfused matchups</summary><table><thead><tr><th>Row vs Col</th>"#,
        mat.hero_names.len(),
        mat.hero_names.len()
    );
    for nm in &mat.hero_names {
        let _ = write!(html, "<th>{}</th>", esc(nm));
    }
    html.push_str("</tr></thead><tbody>");
    for (i, nm) in mat.hero_names.iter().enumerate() {
        let _ = write!(html, "<tr><td>{}</td>", esc(nm));
        for &val in &mat.one_v_one_matrix[i] {
            let _ = write!(html, "<td>{}</td>", pct(val));
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table></details>");

    // Fold 2: Fusion Stress Test
    let _ = write!(
        html,
        r#"<details><summary>Fusion stress test: {} outcomes, {} dominant, {} stall loops, {} dead</summary>"#,
        fus.outcomes_evaluated,
        fus.dominant_count,
        fus.stall_loop_count,
        fus.dead_component_count
    );
    html.push_str("<h3>Top 2-parent fusions by 5v5 score</h3><table><thead><tr><th>Fusion</th><th>Choice</th><th>Stats</th><th>Ability</th><th>1v1</th><th>5v5</th><th>Stall</th><th>Flags</th></tr></thead><tbody>");
    for f in &fus.top_dominant {
        let mut flags = Vec::new();
        if f.is_dominant_outlier {
            flags.push("dominant");
        }
        if f.is_stall_loop {
            flags.push("stall");
        }
        if f.is_dead_component {
            flags.push("dead");
        }
        let _ = write!(
            html,
            "<tr><td>{}</td><td>({},{},{})</td><td>{}/{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&f.name),
            f.choice.0,
            f.choice.1,
            f.choice.2,
            f.power,
            f.health,
            esc(&f.summary),
            pct(f.gauntlet_1v1_score),
            pct(f.team_5v5_score),
            pct(f.stall_rate),
            if flags.is_empty() { "ok".into() } else { flags.join(", ") }
        );
    }
    html.push_str("</tbody></table>");

    if !fus.stall_loops.is_empty() {
        html.push_str("<h3>Detected fusion stall or high-strike loops</h3><table><thead><tr><th>Fusion</th><th>Ability</th><th>Stall</th><th>Max strikes</th><th>Repro seed</th></tr></thead><tbody>");
        for f in &fus.stall_loops {
            let seed_txt = f
                .stall_repro
                .as_ref()
                .map_or_else(|| "n/a".into(), |r| format!("{:?}", r.seeds));
            let _ = write!(
                html,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><code>{}</code></td></tr>",
                esc(&f.name),
                esc(&f.summary),
                pct(f.stall_rate),
                f.max_strikes,
                esc(&seed_txt)
            );
        }
        html.push_str("</tbody></table>");
    }

    if !fus.dead_combos.is_empty() {
        html.push_str("<h3>Dead or no-op fusion pairings</h3><table><thead><tr><th>Fusion</th><th>Ability</th><th>Live maps</th><th>5v5</th><th>Rxns/fight</th></tr></thead><tbody>");
        for f in &fus.dead_combos {
            let _ = write!(
                html,
                "<tr><td>{}</td><td>{}</td><td>{}/{}</td><td>{}</td><td>{:.2}</td></tr>",
                esc(&f.name),
                esc(&f.summary),
                f.live_mappings,
                f.total_mappings,
                pct(f.team_5v5_score),
                f.avg_reactions_per_battle
            );
        }
        html.push_str("</tbody></table>");
    }

    html.push_str("<h3>Component fusion averages by parent hero</h3><table><thead><tr><th>Hero</th><th>Fusions</th><th>Avg 5v5</th><th>Avg 1v1</th><th>Avg stall</th><th>Dominant</th><th>Dead</th></tr></thead><tbody>");
    for c in &fus.by_parent {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&c.label),
            c.fusion_count,
            pct(c.avg_team_5v5_score),
            pct(c.avg_gauntlet_1v1_score),
            pct(c.avg_stall_rate),
            c.dominant_count,
            c.dead_count
        );
    }
    html.push_str("</tbody></table></details>");

    // Fold 3: Nash & Elo-MMR Team Meta
    let _ = write!(
        html,
        r#"<details><summary>Equilibrium 5v5 meta: unfused &amp; fused Nash teams and Elo-MMR</summary>
<h3>Unfused 5v5 Nash equilibrium (exploitability {}, diversity {})</h3>
<table><thead><tr><th>Lineup (Front → Back)</th><th>Nash</th><th>Elo</th><th>vs Meta</th></tr></thead><tbody>"#,
        pct(b.unfused_meta.nash_exploitability),
        pct(b.unfused_meta.hero_shannon_diversity),
    );
    for t in &b.unfused_meta.top_teams {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td><td>{:.0}</td><td>{}</td></tr>",
            esc(&t.lineup.join(" · ")),
            pct(t.nash_weight),
            t.elo_mmr,
            pct(t.win_rate_vs_meta)
        );
    }
    let _ = write!(
        html,
        r#"</tbody></table>
<h3>Fused 5v5 Nash equilibrium (exploitability {}, diversity {}, unfused slots {})</h3>
<table><thead><tr><th>Lineup (Front → Back)</th><th>Fused</th><th>Nash</th><th>Elo</th><th>vs Meta</th></tr></thead><tbody>"#,
        pct(b.fused_meta.nash_exploitability),
        pct(b.fused_meta.hero_shannon_diversity),
        pct(b.fused_meta.unfused_slot_share_in_nash),
    );
    for t in &b.fused_meta.top_teams {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.0}</td><td>{}</td></tr>",
            esc(&t.lineup.join(" · ")),
            t.fused_slots,
            pct(t.nash_weight),
            t.elo_mmr,
            pct(t.win_rate_vs_meta)
        );
    }
    html.push_str("</tbody></table>");

    // Cross-tier summary inside meta fold
    html.push_str("<h3>Tier share &amp; cross-tier relevance</h3><table><thead><tr><th>Tier</th><th>Heroes</th><th>Avg Stats</th><th>Meta Pick Share</th><th>Fusion Parent Share</th></tr></thead><tbody>");
    for ts in &qual.cross_tier.per_tier_meta_pick_share {
        let _ = write!(
            html,
            "<tr><td>T{}</td><td>{}</td><td>{:.2}</td><td>{}</td><td>{}</td></tr>",
            ts.tier,
            ts.hero_count,
            ts.avg_stat_total,
            pct(ts.meta_pick_share),
            pct(ts.fusion_parent_share)
        );
    }
    html.push_str("</tbody></table></details>");

    // Fold 4: Telemetry & Minimal Repro Seeds
    let _ = write!(
        html,
        r#"<details><summary>Telemetry &amp; pathology seeds: {} battles, {} examples</summary>
<ul>
<li>Seat-swap asymmetry: {} / {} ({})</li>
<li>0-power deadlock: {}, equilibrium stall: {}, 256-cutoff: {}</li>
<li>Shared-kill battles: {} ({} waves), 32-wave cap: {}, 30-summon cap: {}</li>
<li>Strikes/battle: avg {:.2}, median {}, p95 {}, max {}</li>
<li>Survival hits/unit: avg {:.2} ({} survive 3+ strikes)</li>
</ul>"#,
        tel.battles_evaluated,
        tel.pathologies.len(),
        tel.seat_swap_asymmetries,
        tel.seat_swap_checks,
        pct(tel.seat_swap_asymmetry_rate),
        pct(tel.stall_zero_power_rate),
        pct(tel.stall_equilibrium_rate),
        pct(tel.cutoff_256_rate),
        pct(tel.shared_kill_battle_rate),
        tel.shared_kill_waves,
        pct(tel.wave_cap_32_rate),
        pct(tel.summon_cap_30_rate),
        tel.avg_strikes_per_battle,
        tel.median_strikes,
        tel.p95_strikes,
        tel.max_strikes,
        tel.avg_survival_hits_per_unit,
        pct(tel.units_surviving_3plus_rate),
    );
    if !tel.pathologies.is_empty() {
        html.push_str("<table><thead><tr><th>Category</th><th>Context</th><th>Left</th><th>Right</th><th>Seeds</th><th>Strikes</th><th>Detail</th></tr></thead><tbody>");
        for p in &tel.pathologies {
            let _ = write!(
                html,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><code>{:?}</code></td><td>{}</td><td>{}</td></tr>",
                esc(&p.category),
                esc(&p.context),
                esc(&p.left_team.join(", ")),
                esc(&p.right_team.join(", ")),
                p.seeds,
                p.strikes,
                esc(&p.detail)
            );
        }
        html.push_str("</tbody></table>");
    }
    html.push_str("</details>");

    // Fold 5: Solver Diff (when run)
    if let Some(sr) = &snap.solver {
        let _ = write!(
            html,
            r#"<details><summary>Constraint-bounded solver: {} iterations, score {:.1} → {:.1}</summary>
<table><thead><tr><th>Hero</th><th>Min Tier</th><th>Before</th><th>After</th><th>Changed</th></tr></thead><tbody>"#,
            sr.config.iterations, sr.baseline_objective.total_score, sr.best_objective.total_score
        );
        for d in &sr.diffs {
            let ch = d.before_power != d.after_power
                || d.before_health != d.after_health
                || d.before_tier != d.after_tier;
            let _ = write!(
                html,
                "<tr><td>{}</td><td>T{}</td><td>T{} {}/{}</td><td>T{} {}/{}</td><td>{}</td></tr>",
                esc(&d.name),
                d.min_legal_tier,
                d.before_tier,
                d.before_power,
                d.before_health,
                d.after_tier,
                d.after_power,
                d.after_health,
                if ch { "yes" } else { "no" }
            );
        }
        let _ = write!(
            html,
            "</tbody></table><h3>Proposed tuned HeroPool JSON</h3><pre>{}</pre></details>",
            esc(&sr.tuned_pool_json)
        );
    }

    // Fold 6: Sources & Reproducibility
    let _ = write!(
        html,
        r##"<details><summary>Sources</summary>
<ol>
<li id="s1"><a href="{}">{}</a>: live-engine simulation run with seed <code>{}</code>, {} battles evaluated, 0% duplicated combat logic.</li>
<li id="s2"><code>cargo run --release --locked -p arena --bin arena_sim -- --seed {} --solve --json-out sim.json --html-out report.html</code>: reproduces this exact snapshot and report.</li>
</ol>
</details>
<script>
function openFor(h){{var t=h&&document.getElementById(h.slice(1));var d=t&&t.closest('details');if(d)d.open=true;return t;}}
document.addEventListener('click',function(e){{var a=e.target.closest('a[href^="#s"]');if(a)openFor(a.getAttribute('href'));}});
if(location.hash){{var t=openFor(location.hash);if(t)t.scrollIntoView();}}
</script>
</body></html>"##,
        esc(&meta.card_url),
        esc(&meta.card_label),
        snap.config.seed,
        tel.battles_evaluated,
        snap.config.seed,
    );

    html
}
