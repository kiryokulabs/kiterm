//! Global non-modal usage dashboard. The UI never opens provider files.
use chrono::{Datelike, Days, Local, NaiveDate};
use egui::{Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use kiterm_config::ThemeColors;
use kiterm_platform::ai_usage::{Provider, Snapshot, Tokens};
use std::collections::BTreeMap;

pub struct AiUsageView {
    provider: Option<Provider>,
    period: u16,
    year: i32,
    records_heatmap: bool,
}
impl Default for AiUsageView {
    fn default() -> Self {
        Self {
            provider: None,
            period: 30,
            year: Local::now().year(),
            records_heatmap: false,
        }
    }
}
#[derive(Default)]
pub struct AiUsageResponse {
    pub close: bool,
    pub refresh: bool,
}

pub fn ai_usage_panel(
    ctx: &egui::Context,
    snapshot: &Snapshot,
    busy: bool,
    view: &mut AiUsageView,
    colors: &ThemeColors,
    bindings: &[kiterm_keybindings::Binding],
) -> AiUsageResponse {
    if view.year != Local::now().year() {
        view.period = 0;
    }
    let mut response = AiUsageResponse::default();
    let max_height = (ctx.screen_rect().height() * 0.65).max(100.0);
    egui::TopBottomPanel::bottom(egui::Id::new(("ai-usage-panel",ctx.viewport_id())))
        .resizable(true).default_height(360.0).min_height(100.0).max_height(max_height)
        .frame(egui::Frame::NONE.fill(super::color(colors.header)).inner_margin(12.0)
            .stroke(Stroke::new(1.0_f32,super::color(colors.divider))))
        .show(ctx, |ui| {
            ui.style_mut().override_font_id = Some(FontId::proportional(11.5));
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                draw_ai_icon(ui.painter(), icon, super::color(colors.accent), 1.15);
                ui.label(RichText::new("AI usage").strong().size(13.0));
                ui.label(RichText::new("LOCAL · READ ONLY").small().color(super::color(colors.muted)));
                if busy { ui.spinner(); ui.weak("Reading usage…"); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| {
                    response.close = ui.small_button("Close").on_hover_text(kiterm_keybindings::action_hint(bindings, &[kiterm_keybindings::Action::ToggleAiUsage], "Toggle AI usage")).clicked();
                    response.refresh = ui.add_enabled(!busy,egui::Button::new("Refresh").small()).clicked();
                    if let Some(at)=snapshot.collected_at { ui.weak(at.format("Updated %H:%M:%S").to_string()); }
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt("ai-usage-scroll").auto_shrink([false,false]).show(ui,|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut view.provider,None,"All tools");
                    for provider in Provider::ALL { ui.selectable_value(&mut view.provider,Some(provider),provider.name()); }
                    ui.separator();
                    for (days,label) in [(1,"Today"),(7,"7 days"),(30,"30 days"),(0,"Year")] {
                        if ui.selectable_value(&mut view.period,days,label).clicked() && days != 0 {
                            view.year = Local::now().year();
                        }
                    }
                });
                let today=Local::now().date_naive();
                let year_start=NaiveDate::from_ymd_opt(view.year,1,1).unwrap_or(today);
                let year_end=NaiveDate::from_ymd_opt(view.year,12,31).unwrap_or(today);
                let (start,end)=if view.period==0 { (year_start,year_end.min(today)) }
                    else { (today.checked_sub_days(Days::new(u64::from(view.period-1))).unwrap_or(today),today) };
                let all=snapshot.totals(None,start,end);
                let total=if view.provider.is_none() { all.clone() } else { snapshot.totals(view.provider,start,end) };
                ui.add_space(6.0);
                if snapshot.collected_at.is_none() {
                    ui.weak("Waiting for the first local scan. Large histories may take a moment.");
                } else if total.records==0 {
                    ui.weak("No recorded usage for this selection. Missing history does not mean zero account usage.");
                }
                ui.horizontal_wrapped(|ui| {
                    for (label,value) in [
                        ("TOKENS",compact(total.tokens.total())),("INPUT",compact(total.tokens.input)),
                        ("OUTPUT",compact(total.tokens.output)),("CACHE READ",compact(total.tokens.cached)),
                        ("REASONING",compact(total.tokens.reasoning)),("SESSIONS",total.sessions.to_string()),
                        ("RECORDS",total.records.to_string()),
                    ] {
                        ui.label(RichText::new(label).small().color(super::color(colors.muted)));
                        ui.label(RichText::new(value).monospace().color(super::color(colors.accent)));
                        ui.add_space(8.0);
                    }
                });
                ui.add_space(8.0);
                egui::ScrollArea::horizontal().id_salt("ai-provider-scroll").show(ui,|ui| {
                    ui.horizontal_top(|ui| {
                        for provider in Provider::ALL {
                            if view.provider.is_some_and(|p|p!=provider) { continue; }
                            let usage=snapshot.totals(Some(provider),start,end);
                            let status=snapshot.providers.iter().find(|s|s.provider==provider);
                            egui::Frame::NONE.inner_margin(8.0).stroke(Stroke::new(1.0_f32,super::color(colors.divider))).show(ui,|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(190.0);
                                    let detection=status.map_or("Not scanned",|s| if s.installed {"Detected"} else if s.local_data {"Local data only"} else {"Not detected"});
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(provider.name()).strong());
                                        ui.weak(detection);
                                    });
                                    let percent=if all.tokens.total()>0 { usage.tokens.total() as f64/all.tokens.total() as f64 } else {0.0};
                                    ui.add(egui::ProgressBar::new(percent as f32).desired_width(190.0).desired_height(12.0).fill(provider_color(provider,colors))
                                        .text(RichText::new(if usage.records==0 {"No token records".into()} else {format!("{} · {:.1}% local share",compact(usage.tokens.total()),percent*100.0)}).size(9.0)));
                                });
                            });
                        }
                    });
                });
                ui.add_space(8.0);
                let selected_provider = view.provider;
                let days = snapshot.days(selected_provider);
                let mut activity = |ui: &mut egui::Ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Activity").strong());
                        if ui.small_button("‹").clicked() { view.year=(view.year-1).max(2000); view.period=0; }
                        ui.monospace(view.year.to_string());
                        if ui.add_enabled(view.year<today.year(),egui::Button::new("›").small()).clicked() {view.year+=1; view.period=0;}
                        ui.selectable_value(&mut view.records_heatmap,false,"Tokens");
                        ui.selectable_value(&mut view.records_heatmap,true,"Records");
                        ui.weak("One square per day · local time");
                    });
                    egui::ScrollArea::horizontal().id_salt("ai-heatmap-scroll").show(ui,|ui| {
                        heatmap(ui,view.year,today,&days,view.records_heatmap,colors);
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("{start} – {end} · tokens")).small().weak());
                    daily_chart(ui,start,end,&days,colors);
                };
                let models_section = |ui: &mut egui::Ui| {
                    ui.label(RichText::new("Models · selected period").strong());
                    type ModelUsage = (Tokens, usize, f64, usize);
                    let mut models: BTreeMap<(Provider, &str, &str), ModelUsage> = BTreeMap::new();
                    for r in snapshot.records.iter().filter(|r|selected_provider.is_none_or(|p|p==r.provider)&&r.date>=start&&r.date<=end) {
                        let entry=models.entry((r.provider,&r.model,&r.backend)).or_default();
                        entry.0.add(r.tokens);entry.1+=1;
                        if let Some(cost)=r.cost { entry.2+=cost;entry.3+=1; }
                    }
                    let mut models:Vec<_>=models.into_iter().collect();
                    models.sort_by_key(|(_,v)|std::cmp::Reverse(v.0.total()));
                    egui::ScrollArea::horizontal().id_salt("ai-model-scroll").show(ui,|ui| {
                        egui::Grid::new("ai-model-table").striped(true).spacing([18.0,5.0]).show(ui,|ui| {
                            for label in ["Model / tool","Input","Output","Cache read","Cache write","Reasoning","Records","Local share","Reported USD"] {ui.weak(label);} ui.end_row();
                            for ((provider,model,backend),(tokens,records,cost,priced)) in &models {
                                ui.label(format!("{model} · {}{}",provider.name(),if backend.is_empty(){String::new()}else{format!(" / {backend}")}));
                                for n in [tokens.input,tokens.output,tokens.cached,tokens.cache_write,tokens.reasoning,*records as u64] {ui.monospace(compact(n));}
                                let share=if total.tokens.total()>0 {tokens.total() as f32/total.tokens.total() as f32}else{0.0};
                                ui.add(egui::ProgressBar::new(share).desired_width(100.0).desired_height(12.0).fill(provider_color(*provider,colors)).text(RichText::new(format!("{:.1}%",share*100.0)).size(9.0)));
                                ui.monospace(if *priced>0 {format!("{cost:.4}{}",if priced<records{" *"}else{""})}else{"—".into()})
                                    .on_hover_text("Only costs reported in local OpenCode messages. Not an invoice or estimated subscription cost. * = incomplete cost coverage.");
                                ui.end_row();
                            }
                        });
                    });
                };
                // A complete 54-column leap-year heatmap needs 574px; keep
                // both sections independently scrollable within their column.
                if ui.available_width() >= 1160.0 {
                    ui.columns(2, |columns| {
                        activity(&mut columns[0]);
                        models_section(&mut columns[1]);
                    });
                } else {
                    activity(ui);
                    ui.add_space(8.0);
                    models_section(ui);
                }
                ui.add_space(8.0);
                ui.weak("Local history, not account-wide billing. Cache/reasoning are included in token totals; absent fields are not reported by the source. No credentials or network requests.");
                ui.weak(format!("{} files indexed · {} coverage warnings. Unsupported, unreadable, oversized or reset/mixed-format records can leave gaps.",snapshot.files,snapshot.warnings));
            });
        });
    response
}
pub(super) fn draw_ai_icon(painter: &egui::Painter, rect: Rect, color: Color32, width: f32) {
    let p = |x: f32, y: f32| rect.min + Vec2::new(x, y);
    let stroke = Stroke::new(width, color);
    let star = vec![
        p(6.5, 2.0),
        p(7.9, 6.1),
        p(12.0, 7.5),
        p(7.9, 8.9),
        p(6.5, 13.0),
        p(5.1, 8.9),
        p(1.0, 7.5),
        p(5.1, 6.1),
        p(6.5, 2.0),
    ];
    painter.add(egui::Shape::line(star, stroke));
    let small = Stroke::new(1.0_f32, color);
    painter.line_segment([p(10.2, 2.8), p(13.0, 2.8)], small);
    painter.line_segment([p(11.6, 1.4), p(11.6, 4.2)], small);
}
fn provider_color(provider: Provider, colors: &ThemeColors) -> Color32 {
    super::color(
        colors.ansi[match provider {
            Provider::Codex => 4,
            Provider::Claude => 3,
            Provider::OpenCode => 2,
            Provider::Copilot => 5,
            Provider::Cursor => 6,
            Provider::Antigravity => 1,
        }],
    )
}
fn compact(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0)
    } else {
        n.to_string()
    }
}
fn calendar(year: i32) -> Vec<(NaiveDate, usize, usize)> {
    let Some(first) = NaiveDate::from_ymd_opt(year, 1, 1) else {
        return Vec::new();
    };
    let offset = first.weekday().num_days_from_monday() as usize;
    (0..366)
        .filter_map(|n| first.checked_add_days(Days::new(n)))
        .take_while(|d| d.year() == year)
        .enumerate()
        .map(|(n, d)| (d, (n + offset) / 7, (n + offset) % 7))
        .collect()
}
fn heatmap(
    ui: &mut egui::Ui,
    year: i32,
    today: NaiveDate,
    days: &BTreeMap<NaiveDate, kiterm_platform::ai_usage::Totals>,
    records: bool,
    colors: &ThemeColors,
) {
    let cells = calendar(year);
    let columns = cells.last().map_or(53, |(_, x, _)| x + 1);
    let step = ((ui.available_width() - 34.0) / columns as f32).clamp(10.0, 18.0);
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(34.0 + columns as f32 * step, 18.0 + 7.0 * step + 18.0),
        Sense::hover(),
    );
    let max = days
        .iter()
        .filter(|(d, _)| d.year() == year && **d <= today)
        .map(|(_, t)| {
            if records {
                t.records as u64
            } else {
                t.tokens.total()
            }
        })
        .max()
        .unwrap_or(0);
    let fg = super::color(colors.muted);
    let accent = super::color(colors.ansi[2]);
    let empty = super::color(colors.divider);
    for (label, row) in [("Mon", 0), ("Wed", 2), ("Fri", 4)] {
        ui.painter().text(
            area.min + Vec2::new(0.0, 18.0 + row as f32 * step),
            egui::Align2::LEFT_TOP,
            label,
            FontId::proportional(9.0),
            fg,
        );
    }
    for (date, col, row) in cells {
        let top = area.min + Vec2::new(34.0 + col as f32 * step, 18.0 + row as f32 * step);
        if date.day() == 1 {
            ui.painter().text(
                Pos2::new(top.x, area.top()),
                egui::Align2::LEFT_TOP,
                date.format("%b").to_string(),
                FontId::proportional(10.0),
                fg,
            );
        }
        let count = days.get(&date).map_or(0, |t| {
            if records {
                t.records as u64
            } else {
                t.tokens.total()
            }
        });
        let intensity = if max > 0 && count > 0 {
            (count as f64 / max as f64).sqrt() as f32 * 0.7 + 0.3
        } else {
            0.0
        };
        let fill = if date > today {
            empty.gamma_multiply(0.35)
        } else {
            empty.lerp_to_gamma(accent, intensity)
        };
        let rect = Rect::from_min_size(top, Vec2::splat(step - 3.0));
        ui.painter().rect_filled(rect, 1.0, fill);
        ui.interact(rect,ui.id().with(("ai-day",date)),Sense::hover()).on_hover_text(
            if date>today {format!("{date} · future date")}
            else if let Some(t)=days.get(&date) {format!("{date}\n{} tokens · {} records\nInput {} · output {} · cache read {} · reasoning {}",t.tokens.total(),t.records,t.tokens.input,t.tokens.output,t.tokens.cached,t.tokens.reasoning)}
            else {format!("{date}\nNo local usage records. History may be incomplete.")});
    }
    ui.painter().text(
        area.left_bottom(),
        egui::Align2::LEFT_BOTTOM,
        "Less",
        FontId::proportional(9.0),
        fg,
    );
    for i in 0..5 {
        let rect = Rect::from_min_size(
            area.left_bottom() + Vec2::new(30.0 + i as f32 * 12.0, -10.0),
            Vec2::splat(8.0),
        );
        ui.painter()
            .rect_filled(rect, 1.0, empty.lerp_to_gamma(accent, i as f32 / 4.0));
    }
    ui.painter().text(
        area.left_bottom() + Vec2::new(94.0, 0.0),
        egui::Align2::LEFT_BOTTOM,
        "More",
        FontId::proportional(9.0),
        fg,
    );
}
fn daily_chart(
    ui: &mut egui::Ui,
    start: NaiveDate,
    end: NaiveDate,
    days: &BTreeMap<NaiveDate, kiterm_platform::ai_usage::Totals>,
    colors: &ThemeColors,
) {
    let values: Vec<_> = (0..=(end - start).num_days().max(-1))
        .filter_map(|n| start.checked_add_days(Days::new(n as u64)))
        .map(|d| (d, days.get(&d).map_or(0, |v| v.tokens.total())))
        .collect();
    let max = values.iter().map(|(_, v)| *v).max().unwrap_or(0).max(1);
    let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
    let step = area.width() / values.len().max(1) as f32;
    for (i, (day, value)) in values.iter().enumerate() {
        let rect = Rect::from_min_max(
            Pos2::new(
                area.left() + i as f32 * step,
                area.bottom() - (*value as f64 / max as f64) as f32 * area.height(),
            ),
            Pos2::new(
                area.left() + (i + 1) as f32 * step - (step * 0.2).min(2.0),
                area.bottom(),
            ),
        );
        ui.painter()
            .rect_filled(rect, 0.0, super::color(colors.accent));
        let hit = Rect::from_min_size(
            Pos2::new(rect.left(), area.top()),
            Vec2::new(step, area.height()),
        );
        ui.interact(hit, ui.id().with(("ai-daily", day)), Sense::hover())
            .on_hover_text(format!("{day} · {value} recorded tokens"));
    }
    ui.painter().line_segment(
        [area.left_bottom(), area.right_bottom()],
        Stroke::new(1.0_f32, super::color(colors.divider)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar_has_every_day_once_with_correct_weekday_and_leap_day() {
        let days = calendar(2024);
        assert_eq!(days.len(), 366);
        assert!(days.iter().any(|(d, _, _)| d.month() == 2 && d.day() == 29));
        assert_eq!(calendar(2025).len(), 365);
        for (date, _, row) in days {
            assert_eq!(date.weekday().num_days_from_monday() as usize, row);
        }
        assert_eq!(calendar(2012).last().unwrap().1, 53);
    }
    #[test]
    fn panel_is_full_width_above_footer_and_leaves_terminal_area() {
        let ctx = egui::Context::default();
        let colors = ThemeColors::default();
        let mut view = AiUsageView::default();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                ..Default::default()
            },
            |ctx| {
                crate::status_footer(ctx, &[], "clock", "clock", &colors);
                ai_usage_panel(ctx, &Snapshot::default(), false, &mut view, &colors, &[]);
                let id = egui::Id::new(("ai-usage-panel", ctx.viewport_id()));
                let rect = egui::containers::panel::PanelState::load(ctx, id)
                    .unwrap()
                    .rect;
                assert_eq!(rect.left(), 0.0);
                assert_eq!(rect.right(), 1200.0);
                assert_eq!(rect.bottom(), 800.0 - crate::FOOTER_HEIGHT);
                assert!(rect.top() > 200.0);
            },
        );
    }
    fn dashboard_frame(width: f32) -> egui::FullOutput {
        use kiterm_platform::ai_usage::{ProviderStatus, Quota};
        let ctx = egui::Context::default();
        let colors = ThemeColors::default();
        let mut view = AiUsageView::default();
        let snapshot = Snapshot {
            collected_at: Some(Local::now()),
            providers: Provider::ALL
                .into_iter()
                .map(|provider| ProviderStatus {
                    provider,
                    installed: true,
                    local_data: true,
                    note: "Hidden provider explanation".repeat(30),
                    quotas: vec![Quota {
                        label: "Hidden quota".into(),
                        used_percent: 27.0,
                        observed: chrono::Utc::now(),
                        resets: None,
                    }],
                })
                .collect(),
            ..Default::default()
        };
        let mut output = egui::FullOutput::default();
        for _ in 0..3 {
            output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 1200.0))),
                    ..Default::default()
                },
                |ctx| {
                    let id = egui::Id::new(("ai-usage-panel", ctx.viewport_id()));
                    if let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id) {
                        state.rect.min.y = state.rect.max.y - 700.0;
                        ctx.data_mut(|d| d.insert_persisted(id, state));
                    }
                    crate::status_footer(ctx, &[], "clock", "clock", &colors);
                    ai_usage_panel(ctx, &snapshot, false, &mut view, &colors, &[]);
                },
            );
        }
        output
    }
    fn text_rects(output: &egui::FullOutput, label: &str) -> Vec<Rect> {
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(Rect::from_min_size(text.pos, text.galley.size()))
                }
                _ => None,
            })
            .collect()
    }
    #[test]
    fn dashboard_uses_two_columns_only_when_both_sections_fit() {
        for (width, side_by_side) in [
            (1600.0, true),
            (1200.0, true),
            (1000.0, false),
            (640.0, false),
        ] {
            let output = dashboard_frame(width);
            let activity = text_rects(&output, "Activity")[0];
            let models = text_rects(&output, "Models · selected period")[0];
            if side_by_side {
                assert!(
                    (activity.center().y - models.center().y).abs() < 4.0,
                    "Headers must align at {width}px: {activity:?} / {models:?}"
                );
                assert!(models.left() > width / 2.0);
            } else {
                assert!(models.top() > activity.bottom() + 100.0);
                assert!((models.left() - activity.left()).abs() < 2.0);
            }
        }
    }
    #[test]
    fn provider_cards_have_only_name_detection_and_bar_without_overlapping_text() {
        let output = dashboard_frame(1600.0);
        assert!(text_rects(&output, "Source details").is_empty());
        assert!(text_rects(&output, "Account quota: unavailable").is_empty());
        assert!(text_rects(&output, "Hidden quota: 27% used · snapshot").is_empty());
        let bars = text_rects(&output, "No token records");
        assert_eq!(bars.len(), Provider::ALL.len());
        for provider in Provider::ALL {
            let names = text_rects(&output, provider.name());
            let name = names
                .iter()
                .max_by(|a, b| a.top().total_cmp(&b.top()))
                .unwrap();
            let bar = bars
                .iter()
                .find(|bar| bar.center().x > name.left() && bar.center().x < name.left() + 190.0)
                .unwrap();
            assert!(name.bottom() < bar.top());
            let statuses = text_rects(&output, "Detected");
            let status = statuses
                .iter()
                .find(|rect| rect.left() >= name.right() && rect.left() < name.left() + 190.0)
                .unwrap();
            assert!(status.right() <= name.left() + 191.0);
            assert!(status.bottom() < bar.top());
        }
    }
    #[test]
    fn provider_progress_bars_are_thin_and_their_labels_fit() {
        let output = dashboard_frame(1600.0);
        let bars: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if (shape.rect.width() - 190.0).abs() < 0.1 => {
                    Some(shape.rect)
                }
                _ => None,
            })
            .collect();
        assert!(bars.len() >= Provider::ALL.len());
        for bar in bars {
            assert!((bar.height() - 12.0).abs() < 0.1);
        }
        for label in text_rects(&output, "No token records") {
            assert!(
                label.height() <= 12.0,
                "Progress text must not be clipped: {label:?}"
            );
        }
    }
    #[test]
    fn daily_token_chart_respects_selected_dates_and_complete_leap_years() {
        use kiterm_platform::ai_usage::{Tokens, Totals};
        let start = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
        for length in [1u64, 7, 30, 365, 366] {
            let end = start.checked_add_days(Days::new(length - 1)).unwrap();
            let mut days: BTreeMap<_, _> = (0..length)
                .map(|n| {
                    (
                        start.checked_add_days(Days::new(n)).unwrap(),
                        Totals {
                            tokens: Tokens {
                                input: 2,
                                output: 1,
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                    )
                })
                .collect();
            for date in [
                start.checked_sub_days(Days::new(1)).unwrap(),
                end.checked_add_days(Days::new(1)).unwrap(),
            ] {
                days.insert(
                    date,
                    Totals {
                        tokens: Tokens {
                            input: 999,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                );
            }
            let colors = ThemeColors::default();
            let ctx = egui::Context::default();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| daily_chart(ui, start, end, &days, &colors));
                },
            );
            let bars: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Rect(rect) if rect.fill == super::super::color(colors.accent) => {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(bars.len(), length as usize);
            assert!(
                bars.iter()
                    .all(|bar| bar.width() > 0.0 && bar.height() == 38.0),
                "Out-of-period totals must not affect scaling; year bars must remain positive"
            );
        }
    }
    #[test]
    fn chart_caption_and_year_selection_follow_active_presets() {
        fn render(
            ctx: &egui::Context,
            view: &mut AiUsageView,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 1200.0))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    ai_usage_panel(
                        ctx,
                        &Snapshot::default(),
                        false,
                        view,
                        &ThemeColors::default(),
                        &[],
                    );
                },
            )
        }
        let ctx = egui::Context::default();
        let mut view = AiUsageView::default();
        let today = Local::now().date_naive();
        for period in [1u16, 7, 30, 0] {
            view.period = period;
            let mut output = egui::FullOutput::default();
            for _ in 0..2 {
                output = render(&ctx, &mut view, vec![]);
            }
            let start = if period == 0 {
                NaiveDate::from_ymd_opt(today.year(), 1, 1).unwrap()
            } else {
                today
                    .checked_sub_days(Days::new(u64::from(period - 1)))
                    .unwrap()
            };
            assert!(!text_rects(&output, &format!("{start} – {today} · tokens")).is_empty());
        }
        view.period = 30;
        let output = render(&ctx, &mut view, vec![]);
        let previous = text_rects(&output, "‹")[0].center();
        for pressed in [true, false] {
            render(
                &ctx,
                &mut view,
                vec![
                    egui::Event::PointerMoved(previous),
                    egui::Event::PointerButton {
                        pos: previous,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(view.year, today.year() - 1);
        assert_eq!(view.period, 0);
        let output = render(&ctx, &mut view, vec![]);
        assert!(!text_rects(
            &output,
            &format!("{}-01-01 – {}-12-31 · tokens", view.year, view.year)
        )
        .is_empty());
        let button = text_rects(&output, "7 days")[0].center();
        for pressed in [true, false] {
            render(
                &ctx,
                &mut view,
                vec![
                    egui::Event::PointerMoved(button),
                    egui::Event::PointerButton {
                        pos: button,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(view.year, today.year());
        assert_eq!(view.period, 7);
        let output = render(&ctx, &mut view, vec![]);
        let start = today.checked_sub_days(Days::new(6)).unwrap();
        assert!(!text_rects(&output, &format!("{start} – {today} · tokens")).is_empty());
    }
}
