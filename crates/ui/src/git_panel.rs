//! Non-modal Git repository activity, contribution heatmap and metrics panel.
//! Automatically reflects the focused terminal's working directory.
use chrono::{Datelike, Days, Local, NaiveDate};
use egui::{Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use kiterm_config::ThemeColors;
use kiterm_platform::git::{DayStats, Snapshot};
use std::{collections::BTreeMap, path::Path};

pub struct GitPanelView {
    pub only_me: bool,
    pub period: u16,
    pub year: i32,
    pub churn_heatmap: bool,
}
impl Default for GitPanelView {
    fn default() -> Self {
        Self {
            only_me: false,
            period: 30,
            year: Local::now().year(),
            churn_heatmap: false,
        }
    }
}

#[derive(Default)]
pub struct GitPanelResponse {
    pub close: bool,
    pub refresh: bool,
}

pub fn git_panel(
    ctx: &egui::Context,
    current_dir: &Path,
    snapshot: &Snapshot,
    busy: bool,
    view: &mut GitPanelView,
    colors: &ThemeColors,
    bindings: &[kiterm_keybindings::Binding],
) -> GitPanelResponse {
    // Historical years always use their calendar year, never a rolling preset.
    if view.year != Local::now().year() {
        view.period = 0;
    }
    let mut response = GitPanelResponse::default();
    let max_height = (ctx.screen_rect().height() * 0.65).max(100.0);
    egui::TopBottomPanel::bottom(egui::Id::new(("git-panel", ctx.viewport_id())))
        .resizable(true)
        .default_height(360.0)
        .min_height(100.0)
        .max_height(max_height)
        .frame(
            egui::Frame::NONE
                .fill(super::color(colors.header))
                .inner_margin(12.0)
                .stroke(Stroke::new(1.0_f32, super::color(colors.divider))),
        )
        .show(ctx, |ui| {
            ui.style_mut().override_font_id = Some(FontId::proportional(11.5));
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                draw_git_icon(ui.painter(), icon, super::color(colors.accent), 1.2);
                ui.label(RichText::new("Git activity").strong().size(13.0));
                if snapshot.is_repo() {
                    ui.label(
                        RichText::new(&snapshot.repo_name)
                            .strong()
                            .color(super::color(colors.accent)),
                    );
                    let branch = if snapshot.status.branch.is_empty() {
                        "HEAD"
                    } else {
                        &snapshot.status.branch
                    };
                    ui.label(
                        RichText::new(format!(" {branch}"))
                            .monospace()
                            .color(super::color(colors.ansi[2])),
                    );
                    if snapshot.status.ahead > 0 || snapshot.status.behind > 0 {
                        ui.label(
                            RichText::new(format!(
                                "↑{} ↓{}",
                                snapshot.status.ahead, snapshot.status.behind
                            ))
                            .small()
                            .monospace()
                            .color(super::color(colors.ansi[3])),
                        );
                    }
                }
                ui.label(
                    RichText::new(current_dir.display().to_string())
                        .small()
                        .monospace()
                        .color(super::color(colors.muted)),
                );
                ui.label(
                    RichText::new("LOCAL · READ ONLY")
                        .small()
                        .color(super::color(colors.muted)),
                );
                if busy {
                    ui.spinner();
                    ui.weak("Reading repository…");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    response.close = ui
                        .small_button("Close")
                        .on_hover_text(kiterm_keybindings::action_hint(bindings, &[kiterm_keybindings::Action::ToggleGitPanel], "Toggle Git panel"))
                        .clicked();
                    response.refresh = ui
                        .add_enabled(!busy, egui::Button::new("Refresh").small())
                        .clicked();
                    if let Some(at) = snapshot.collected_at {
                        ui.weak(at.format("Updated %H:%M:%S").to_string());
                    }
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("git-panel-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut view.only_me, false, "All contributors");
                        let author_label = snapshot
                            .user_name
                            .as_deref()
                            .map(|name| format!("My commits ({name})"))
                            .unwrap_or_else(|| "My commits".into());
                        let has_user =
                            snapshot.user_name.is_some() || snapshot.user_email.is_some();
                        if ui
                            .add_enabled(
                                has_user,
                                egui::Button::selectable(view.only_me, author_label),
                            )
                            .clicked()
                        {
                            view.only_me = true;
                        }
                        ui.separator();
                        let current_year = Local::now().year();
                        for (days, label) in
                            [(1, "Today"), (7, "7 days"), (30, "30 days"), (0, "Year")]
                        {
                            if ui
                                .selectable_value(&mut view.period, days, label)
                                .clicked()
                                && days != 0
                                && view.year != current_year
                            {
                                view.year = current_year;
                                response.refresh = true;
                            }
                        }
                    });
                    let today = Local::now().date_naive();
                    let year_start = NaiveDate::from_ymd_opt(view.year, 1, 1).unwrap_or(today);
                    let year_end = NaiveDate::from_ymd_opt(view.year, 12, 31).unwrap_or(today);
                    let (start, end) = if view.period == 0 || view.year != today.year() {
                        (year_start, year_end.min(today))
                    } else {
                        (
                            today
                                .checked_sub_days(Days::new(u64::from(view.period - 1)))
                                .unwrap_or(today),
                            today,
                        )
                    };
                    let total = snapshot.totals(view.only_me, start, end);
                    let (current_streak, best_streak) = snapshot.streaks(view.only_me, today);
                    ui.add_space(6.0);
                    if snapshot.collected_at.is_none() {
                        ui.weak("Scanning focused terminal directory…");
                    } else if !snapshot.is_repo() {
                        ui.weak(format!(
                            "No Git repository found at {}. Navigate to a repository in the focused terminal.",
                            current_dir.display()
                        ));
                    } else if total.commits == 0 {
                        ui.weak("No commits recorded for this date preset.");
                    }
                    ui.horizontal_wrapped(|ui| {
                        let worktree_summary = if !snapshot.is_repo() {
                            "—".into()
                        } else if snapshot.status.is_clean() {
                            "Clean".into()
                        } else {
                            format!(
                                "{}s · {}m · {}u",
                                snapshot.status.staged,
                                snapshot.status.modified,
                                snapshot.status.untracked
                            )
                        };
                        for (label, value) in [
                            ("COMMITS", compact(total.commits as u64)),
                            ("ACTIVE DAYS", total.active_days.to_string()),
                            ("CONTRIBUTORS", total.contributors.to_string()),
                            ("INSERTIONS", format!("+{}", compact(total.insertions))),
                            ("DELETIONS", format!("-{}", compact(total.deletions))),
                            ("FILES", compact(total.files_changed as u64)),
                            ("STREAK", format!("{current_streak}d (best {best_streak}d)")),
                            ("WORKTREE", worktree_summary),
                        ] {
                            ui.label(
                                RichText::new(label)
                                    .small()
                                    .color(super::color(colors.muted)),
                            );
                            ui.label(
                                RichText::new(value)
                                    .monospace()
                                    .color(super::color(colors.accent)),
                            );
                            ui.add_space(8.0);
                        }
                    });
                    ui.add_space(8.0);
                    egui::ScrollArea::horizontal()
                        .id_salt("git-cards-scroll")
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                status_cards(ui, snapshot, &total, start, end, colors);
                            });
                        });
                    ui.add_space(8.0);
                    let days = snapshot.days(view.only_me);
                    let mut activity = |ui: &mut egui::Ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Activity").strong());
                            if ui.small_button("‹").clicked() {
                                view.year = (view.year - 1).max(2000);
                                view.period = 0;
                                response.refresh = true;
                            }
                            ui.monospace(view.year.to_string());
                            if ui
                                .add_enabled(
                                    view.year < today.year(),
                                    egui::Button::new("›").small(),
                                )
                                .clicked()
                            {
                                view.year += 1;
                                view.period = 0;
                                response.refresh = true;
                            }
                            ui.selectable_value(&mut view.churn_heatmap, false, "Commits");
                            ui.selectable_value(&mut view.churn_heatmap, true, "Lines changed");
                            ui.weak("One square per day · local time");
                        });
                        egui::ScrollArea::horizontal()
                            .id_salt("git-heatmap-scroll")
                            .show(ui, |ui| {
                                heatmap(
                                    ui,
                                    view.year,
                                    today,
                                    &days,
                                    view.churn_heatmap,
                                    colors,
                                );
                            });
                        ui.add_space(4.0);
                        let metric_name = if view.churn_heatmap {
                            "lines changed"
                        } else {
                            "commits"
                        };
                        ui.label(
                            RichText::new(format!("{start} – {end} · {metric_name}"))
                                .small().weak(),
                        );
                        daily_chart(ui, start, end, &days, view.churn_heatmap, colors);
                    };
                    let metrics_section = |ui: &mut egui::Ui| {
                        ui.label(RichText::new("Contributors & commits · selected period").strong());
                        let contributors = snapshot.contributors(view.only_me, start, end);
                        egui::ScrollArea::horizontal()
                            .id_salt("git-contributors-scroll")
                            .show(ui, |ui| {
                                egui::Grid::new("git-contributors-table")
                                    .striped(true)
                                    .spacing([16.0, 5.0])
                                    .show(ui, |ui| {
                                        for label in [
                                            "Contributor",
                                            "Commits",
                                            "Days",
                                            "+Lines",
                                            "-Lines",
                                            "Share",
                                            "Latest",
                                        ] {
                                            ui.weak(label);
                                        }
                                        ui.end_row();
                                        for (idx, c) in contributors.iter().take(8).enumerate() {
                                            ui.label(&c.name).on_hover_text(&c.email);
                                            ui.monospace(compact(c.commits as u64));
                                            ui.monospace(c.active_days.to_string());
                                            ui.monospace(
                                                RichText::new(format!("+{}", compact(c.insertions)))
                                                    .color(super::color(colors.ansi[2])),
                                            );
                                            ui.monospace(
                                                RichText::new(format!("-{}", compact(c.deletions)))
                                                    .color(super::color(colors.ansi[1])),
                                            );
                                            let share = if total.commits > 0 {
                                                c.commits as f32 / total.commits as f32
                                            } else {
                                                0.0
                                            };
                                            let bar_color = super::color(
                                                colors.ansi[2 + (idx % 5)],
                                            );
                                            ui.add(
                                                egui::ProgressBar::new(share)
                                                    .desired_width(90.0)
                                                    .desired_height(12.0)
                                                    .fill(bar_color)
                                                    .text(
                                                        RichText::new(format!(
                                                            "{:.1}%",
                                                            share * 100.0
                                                        ))
                                                        .size(9.0),
                                                    ),
                                            );
                                            ui.monospace(c.last_commit.to_string());
                                            ui.end_row();
                                        }
                                    });
                            });
                        let recent = snapshot.recent_commits(view.only_me, start, end, 8);
                        if !recent.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "Recent commits (showing {} of {})",
                                    recent.len(),
                                    total.commits
                                ))
                                .small()
                                .weak(),
                            );
                            egui::ScrollArea::horizontal()
                                .id_salt("git-recent-commits-scroll")
                                .show(ui, |ui| {
                                    egui::Grid::new("git-recent-commits-table")
                                        .striped(true)
                                        .spacing([12.0, 4.0])
                                        .show(ui, |ui| {
                                            for commit in recent {
                                                ui.monospace(
                                                    RichText::new(&commit.hash)
                                                        .color(super::color(colors.accent)),
                                                );
                                                ui.monospace(
                                                    RichText::new(
                                                        commit
                                                            .timestamp
                                                            .format("%m-%d %H:%M")
                                                            .to_string(),
                                                    )
                                                    .color(super::color(colors.muted)),
                                                );
                                                ui.label(&commit.author);
                                                let short_subject =
                                                    truncate_subject(&commit.subject, 58);
                                                ui.label(short_subject)
                                                    .on_hover_text(&commit.subject);
                                                ui.end_row();
                                            }
                                        });
                                });
                        }
                    };
                    if ui.available_width() >= 1160.0 {
                        ui.columns(2, |columns| {
                            activity(&mut columns[0]);
                            metrics_section(&mut columns[1]);
                        });
                    } else {
                        activity(ui);
                        ui.add_space(8.0);
                        metrics_section(ui);
                    }
                    ui.add_space(8.0);
                    ui.weak("Read-only local Git metrics (--no-optional-locks). Tracks the active terminal directory automatically; large histories use bounded queries.");
                    if snapshot.truncated {
                        ui.weak("Repository history was capped for fast rendering. Totals and line statistics may be incomplete for the selected period.");
                    }
                });
        });
    response
}

pub(super) fn draw_git_icon(painter: &egui::Painter, rect: Rect, color: Color32, width: f32) {
    let p = |x: f32, y: f32| rect.min + Vec2::new(x, y);
    let stroke = Stroke::new(width, color);
    painter.line_segment([p(4.0, 4.6), p(4.0, 9.4)], stroke);
    painter.add(egui::Shape::line(
        vec![p(4.0, 8.8), p(10.0, 6.4), p(10.0, 5.2)],
        stroke,
    ));
    for center in [p(4.0, 3.0), p(4.0, 11.0), p(10.0, 3.6)] {
        painter.circle_stroke(center, 1.6, stroke);
    }
}

fn status_cards(
    ui: &mut egui::Ui,
    snapshot: &Snapshot,
    total: &kiterm_platform::git::PeriodTotals,
    start: NaiveDate,
    end: NaiveDate,
    colors: &ThemeColors,
) {
    let span_days = (end - start).num_days().max(0) as usize + 1;
    let active_ratio = if span_days > 0 {
        (total.active_days as f32 / span_days as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let churn_total = total.insertions + total.deletions;
    let ins_ratio = if churn_total > 0 {
        (total.insertions as f32 / churn_total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dirty = snapshot.status.dirty_total();
    let dirty_ratio = if !snapshot.is_repo() || dirty == 0 {
        0.0
    } else {
        (dirty as f32 / 20.0).clamp(0.15, 1.0)
    };
    let cards = [
        (
            "Working tree",
            if !snapshot.is_repo() {
                "Not a repo".into()
            } else if snapshot.status.is_clean() {
                "Clean".into()
            } else {
                format!("{dirty} changed")
            },
            dirty_ratio,
            if dirty == 0 {
                super::color(colors.ansi[2])
            } else {
                super::color(colors.ansi[3])
            },
            if !snapshot.is_repo() {
                "No worktree".into()
            } else if snapshot.status.is_clean() {
                format!("0 uncommitted · {} stashes", snapshot.status.stashes)
            } else {
                format!(
                    "{} staged · {} mod · {} untracked",
                    snapshot.status.staged, snapshot.status.modified, snapshot.status.untracked
                )
            },
        ),
        (
            "Active days",
            format!("{}/{}d", total.active_days, span_days),
            active_ratio,
            super::color(colors.ansi[4]),
            if total.commits == 0 {
                "No commits in period".into()
            } else {
                format!(
                    "{:.1} commits/day · {:.0}% days",
                    total.commits as f64 / span_days as f64,
                    active_ratio * 100.0
                )
            },
        ),
        (
            "Code balance",
            if churn_total == 0 {
                "No diffstat".into()
            } else {
                format!("{} lines", compact(churn_total))
            },
            ins_ratio,
            super::color(colors.ansi[2]),
            if churn_total == 0 {
                "No line changes in selected period".into()
            } else {
                format!(
                    "+{} / -{} ({:.0}% +)",
                    compact(total.insertions),
                    compact(total.deletions),
                    ins_ratio * 100.0
                )
            },
        ),
    ];
    for (title, status, progress, fill, bar_text) in cards {
        egui::Frame::NONE
            .inner_margin(8.0)
            .stroke(Stroke::new(1.0_f32, super::color(colors.divider)))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(190.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(title).strong());
                        ui.weak(status);
                    });
                    ui.add(
                        egui::ProgressBar::new(progress)
                            .desired_width(190.0)
                            .desired_height(12.0)
                            .fill(fill)
                            .text(RichText::new(bar_text).size(9.0)),
                    );
                });
            });
    }
}

fn truncate_subject(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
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
    days: &BTreeMap<NaiveDate, DayStats>,
    churn_mode: bool,
    colors: &ThemeColors,
) {
    let cells = calendar(year);
    let columns = cells.last().map_or(53, |(_, x, _)| x + 1);
    let step = ((ui.available_width() - 34.0) / columns as f32).clamp(10.0, 18.0);
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(34.0 + columns as f32 * step, 18.0 + 7.0 * step + 18.0),
        Sense::hover(),
    );
    let metric = |t: &DayStats| -> u64 {
        if churn_mode {
            (t.insertions + t.deletions).max(t.commits as u64)
        } else {
            t.commits as u64
        }
    };
    let max = days
        .iter()
        .filter(|(d, _)| d.year() == year && **d <= today)
        .map(|(_, t)| metric(t))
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
        let count = days.get(&date).map_or(0, metric);
        let intensity = if max > 0 && count > 0 {
            (count as f64 / max as f64).sqrt() as f32 * 0.7 + 0.3
        } else {
            0.0
        };
        let fill: Color32 = if date > today {
            empty.gamma_multiply(0.35)
        } else {
            empty.lerp_to_gamma(accent, intensity)
        };
        let rect = Rect::from_min_size(top, Vec2::splat(step - 3.0));
        ui.painter().rect_filled(rect, 1.0, fill);
        ui.interact(rect, ui.id().with(("git-day", date)), Sense::hover())
            .on_hover_text(if date > today {
                format!("{date} · future date")
            } else if let Some(t) = days.get(&date) {
                format!(
                    "{date}\n{} commits · {} contributors\n+{} insertions · -{} deletions · {} files",
                    t.commits, t.authors, t.insertions, t.deletions, t.files_changed
                )
            } else {
                format!("{date}\nNo commits recorded on this day.")
            });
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
    days: &BTreeMap<NaiveDate, DayStats>,
    churn_mode: bool,
    colors: &ThemeColors,
) {
    let metric = |v: &DayStats| -> u64 {
        if churn_mode {
            v.insertions + v.deletions
        } else {
            v.commits as u64
        }
    };
    let values: Vec<_> = (0..=(end - start).num_days().max(-1))
        .filter_map(|n| start.checked_add_days(Days::new(n as u64)))
        .map(|d| (d, days.get(&d).copied().unwrap_or_default()))
        .collect();
    let max = values
        .iter()
        .map(|(_, v)| metric(v))
        .max()
        .unwrap_or(0)
        .max(1);
    let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
    let step = area.width() / values.len().max(1) as f32;
    for (i, (day, stats)) in values.iter().enumerate() {
        let value = metric(stats);
        let rect = Rect::from_min_max(
            Pos2::new(
                area.left() + i as f32 * step,
                area.bottom() - (value as f64 / max as f64) as f32 * area.height(),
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
        ui.interact(hit, ui.id().with(("git-daily", day)), Sense::hover())
            .on_hover_text(format!(
                "{day} · {} commits (+{} / -{})",
                stats.commits, stats.insertions, stats.deletions
            ));
    }
    ui.painter().line_segment(
        [area.left_bottom(), area.right_bottom()],
        Stroke::new(1.0_f32, super::color(colors.divider)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn git_panel_is_full_width_above_footer_and_leaves_terminal_area() {
        let ctx = egui::Context::default();
        let colors = ThemeColors::default();
        let mut view = GitPanelView::default();
        let path = PathBuf::from("/tmp/example-repo");
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                ..Default::default()
            },
            |ctx| {
                crate::status_footer(ctx, &[], "clock", "clock", &colors);
                git_panel(
                    ctx,
                    &path,
                    &Snapshot::default(),
                    false,
                    &mut view,
                    &colors,
                    &[],
                );
                let id = egui::Id::new(("git-panel", ctx.viewport_id()));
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
    fn git_dashboard_uses_two_columns_when_wide_and_stacks_when_narrow() {
        let path = PathBuf::from("/tmp/example-repo");
        for (width, side_by_side) in [(1600.0, true), (1200.0, true), (1000.0, false)] {
            let ctx = egui::Context::default();
            let colors = ThemeColors::default();
            let mut view = GitPanelView::default();
            let snapshot = Snapshot {
                collected_at: Some(Local::now()),
                repo_root: Some(path.clone()),
                repo_name: "example-repo".into(),
                ..Default::default()
            };
            let mut output = egui::FullOutput::default();
            for _ in 0..3 {
                output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(width, 1200.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        let id = egui::Id::new(("git-panel", ctx.viewport_id()));
                        if let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id)
                        {
                            state.rect.min.y = state.rect.max.y - 700.0;
                            ctx.data_mut(|d| d.insert_persisted(id, state));
                        }
                        crate::status_footer(ctx, &[], "clock", "clock", &colors);
                        git_panel(ctx, &path, &snapshot, false, &mut view, &colors, &[]);
                    },
                );
            }
            let activity = text_rects(&output, "Activity")[0];
            let metrics = text_rects(&output, "Contributors & commits · selected period")[0];
            if side_by_side {
                assert!(
                    (activity.center().y - metrics.center().y).abs() < 4.0,
                    "Headers must align at {width}px"
                );
                assert!(metrics.left() > width / 2.0);
            } else {
                assert!(metrics.top() > activity.bottom() + 100.0);
            }
        }
    }
    fn date_filter_frame(
        ctx: &egui::Context,
        view: &mut GitPanelView,
        snapshot: &Snapshot,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, GitPanelResponse) {
        let mut response = GitPanelResponse::default();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 1200.0))),
                events,
                ..Default::default()
            },
            |ctx| {
                let id = egui::Id::new(("git-panel", ctx.viewport_id()));
                if let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id) {
                    state.rect.min.y = state.rect.max.y - 700.0;
                    ctx.data_mut(|d| d.insert_persisted(id, state));
                }
                crate::status_footer(ctx, &[], "clock", "clock", &ThemeColors::default());
                response = git_panel(
                    ctx,
                    Path::new("/tmp/repo"),
                    snapshot,
                    false,
                    view,
                    &ThemeColors::default(),
                    &[],
                );
            },
        );
        (output, response)
    }
    #[test]
    fn switching_year_selects_year_and_rolling_presets_return_to_current_year() {
        let ctx = egui::Context::default();
        let snapshot = Snapshot::default();
        let current_year = Local::now().year();
        let mut view = GitPanelView::default();
        let mut output = egui::FullOutput::default();
        for _ in 0..3 {
            output = date_filter_frame(&ctx, &mut view, &snapshot, vec![]).0;
        }
        let previous = text_rects(&output, "‹")[0].center();
        for pressed in [true, false] {
            date_filter_frame(
                &ctx,
                &mut view,
                &snapshot,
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
        assert_eq!(view.year, current_year - 1);
        assert_eq!(view.period, 0);
        let output = date_filter_frame(&ctx, &mut view, &snapshot, vec![]).0;
        let today_button = text_rects(&output, "Today")[0].center();
        for pressed in [true, false] {
            date_filter_frame(
                &ctx,
                &mut view,
                &snapshot,
                vec![
                    egui::Event::PointerMoved(today_button),
                    egui::Event::PointerButton {
                        pos: today_button,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(view.year, current_year);
        assert_eq!(view.period, 1);
        view.year = current_year - 1;
        view.period = 30;
        date_filter_frame(&ctx, &mut view, &snapshot, vec![]);
        assert_eq!(
            view.period, 0,
            "Restored/programmatically selected past years also require Year"
        );
    }
    #[test]
    fn insertion_and_deletion_labels_follow_each_preset_and_previous_year() {
        use chrono::TimeZone;
        use kiterm_platform::git::CommitRecord;
        let today = Local::now().date_naive();
        let dates = [
            today,
            today.checked_sub_days(Days::new(3)).unwrap(),
            today.checked_sub_days(Days::new(15)).unwrap(),
            today.checked_sub_days(Days::new(45)).unwrap(),
            NaiveDate::from_ymd_opt(today.year() - 1, 6, 15).unwrap(),
        ];
        let changes = [(2, 1), (20, 10), (200, 100), (300, 150), (700, 350)];
        let snapshot = Snapshot {
            repo_root: Some(PathBuf::from("/tmp/repo")),
            year: today.year(),
            collected_at: Some(Local::now()),
            commits: dates
                .into_iter()
                .zip(changes)
                .map(|(date, (insertions, deletions))| CommitRecord {
                    hash: date.to_string(),
                    date,
                    timestamp: Local
                        .with_ymd_and_hms(date.year(), date.month(), date.day(), 12, 0, 0)
                        .single()
                        .unwrap(),
                    author: "Tester".into(),
                    email: "tester@kiterm.test".into(),
                    subject: "Change".into(),
                    files_changed: 1,
                    insertions,
                    deletions,
                })
                .collect(),
            ..Default::default()
        };
        for (year, period) in [
            (today.year(), 1),
            (today.year(), 7),
            (today.year(), 30),
            (today.year(), 0),
            (today.year() - 1, 30),
        ] {
            let ctx = egui::Context::default();
            let mut view = GitPanelView {
                year,
                period,
                ..Default::default()
            };
            let mut output = egui::FullOutput::default();
            for _ in 0..3 {
                output = date_filter_frame(&ctx, &mut view, &snapshot, vec![]).0;
            }
            let start = if view.period == 0 {
                NaiveDate::from_ymd_opt(year, 1, 1).unwrap()
            } else {
                today
                    .checked_sub_days(Days::new(u64::from(view.period - 1)))
                    .unwrap()
            };
            let end = NaiveDate::from_ymd_opt(year, 12, 31).unwrap().min(today);
            let selected: Vec<_> = dates
                .into_iter()
                .zip(changes)
                .filter(|(d, _)| *d >= start && *d <= end)
                .collect();
            let insertions = selected.iter().map(|(_, v)| v.0).sum::<u64>();
            let deletions = selected.iter().map(|(_, v)| v.1).sum::<u64>();
            assert!(
                !text_rects(&output, &format!("+{}", compact(insertions))).is_empty(),
                "Insertions for {year}/{period}"
            );
            assert!(
                !text_rects(&output, &format!("-{}", compact(deletions))).is_empty(),
                "Deletions for {year}/{period}"
            );
            assert!(!text_rects(&output, &format!("{start} – {end} · commits")).is_empty());
        }
    }
    #[test]
    fn daily_line_chart_draws_only_the_selected_date_range() {
        let start = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
        for length in [1u64, 7, 30, 365] {
            let end = start.checked_add_days(Days::new(length - 1)).unwrap();
            let days = (0..length)
                .map(|n| {
                    (
                        start.checked_add_days(Days::new(n)).unwrap(),
                        DayStats {
                            insertions: 2,
                            deletions: 1,
                            ..Default::default()
                        },
                    )
                })
                .collect();
            let colors = ThemeColors::default();
            let ctx = egui::Context::default();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0))),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| daily_chart(ui, start, end, &days, true, &colors));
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
            assert!(bars
                .iter()
                .all(|bar| bar.width() > 0.0 && bar.height() == 38.0));
        }
    }
}
