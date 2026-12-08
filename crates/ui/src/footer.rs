use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use kiterm_config::ThemeColors;
use kiterm_platform::metrics::{SystemSample, Usage};
use std::time::Duration;

pub const FOOTER_HEIGHT: f32 = 24.0;
/// Read-only full-window status strip. Sampling is owned by the application, not UI.
pub fn status_footer(
    ctx: &egui::Context,
    history: &[SystemSample],
    clock: &str,
    compact_clock: &str,
    colors: &ThemeColors,
) {
    ctx.request_repaint_after(Duration::from_secs(1));
    egui::TopBottomPanel::bottom(egui::Id::new(("system-footer",ctx.viewport_id())))
        .exact_height(FOOTER_HEIGHT).resizable(false)
        .frame(egui::Frame::NONE.fill(super::color(colors.header)))
        .show(ctx,|ui| {
            let rect=ui.max_rect();
            ui.painter().line_segment([rect.left_top(),rect.right_top()],Stroke::new(1.0_f32,super::color(colors.divider)));
            let (left,right)=halves(rect);
            ui.painter().line_segment([left.right_top(),left.right_bottom()],Stroke::new(1.0_f32,super::color(colors.divider)));
            let rect=left.shrink2(Vec2::new(8.0,2.0));
            let latest=history.last().filter(|s|s.is_fresh());
            let cpu=latest.and_then(|s|s.cpu_percent);
            let gpu=latest.and_then(|s|s.gpu_percent);
            let memory=latest.and_then(|s|s.memory);
            let disk=latest.and_then(|s|s.disk);
            let cpu_history:Vec<_>=history.iter().map(|s|s.cpu_percent).collect();
            let gpu_history:Vec<_>=history.iter().map(|s|s.gpu_percent).collect();
            let memory_history:Vec<_>=history.iter().map(|s|s.memory.and_then(Usage::percent)).collect();
            let disk_history:Vec<_>=history.iter().map(|s|s.disk.and_then(Usage::percent)).collect();
            let metrics=[
                ("CPU",cpu,&cpu_history,colors.ansi[4],"System CPU, all cores combined (0–100%). First reading needs two samples. — means waiting, unavailable or stale.".into()),
                ("GPU",gpu,&gpu_history,colors.ansi[5],if cfg!(target_os = "linux") {
                    "Busiest GPU: amdgpu sysfs or NVML utilization. Intel and drivers without an unprivileged counter show —; it is not 0%.".into()
                } else {
                    "Busiest GPU: driver-reported device utilization. — means no supported counter, no GPU, or a stale sample; it is not 0%.".into()
                }),
                ("RAM",memory.and_then(Usage::percent),&memory_history,colors.ansi[2],usage_label(if cfg!(target_os = "linux") {
                    "Physical memory in use: MemTotal minus MemAvailable (/proc/meminfo)"
                } else {
                    "Physical memory (apps, wired and compressor; excludes purgeable pages)"
                },memory)),
                ("DISK",disk.and_then(Usage::percent),&disk_history,colors.ansi[3],usage_label(if cfg!(target_os = "linux") {
                    "Root filesystem: blocks not available to the user (statvfs /), includes reserved space; not disk I/O"
                } else {
                    "System volume: capacity unavailable to the user (includes reservations/snapshots), not disk I/O"
                },disk)),
            ];
            let width=(rect.width()/4.0).max(0.0);
            for (index,(name,value,history,color,tooltip)) in metrics.into_iter().enumerate() {
                let area=Rect::from_min_size(rect.min+Vec2::new(index as f32*width,0.0),Vec2::new(width,rect.height()));
                draw_metric(ui,area,name,value,history,super::color(color),tooltip);
            }
            draw_host(ui,right.shrink2(Vec2::new(8.0,2.0)),latest,clock,compact_clock,colors);
        });
}
/// Split before padding: each group owns exactly half, including odd widths.
fn halves(rect: Rect) -> (Rect, Rect) {
    let center = rect.center().x;
    (
        Rect::from_min_max(rect.min, Pos2::new(center, rect.bottom())),
        Rect::from_min_max(Pos2::new(center, rect.top()), rect.max),
    )
}
fn draw_host(
    ui: &mut egui::Ui,
    rect: Rect,
    sample: Option<&SystemSample>,
    clock: &str,
    compact_clock: &str,
    colors: &ThemeColors,
) {
    let host = sample.map(|s| &s.host);
    let region = host.and_then(|h| h.region.as_deref()).unwrap_or("—");
    let local = host
        .and_then(|h| h.local_ip)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "—".into());
    let font = FontId::monospace(10.5);
    let color = super::color(colors.foreground);
    let full = [
        connection_status(sample, false),
        format!("LAN {local}"),
        format!("{region} · {}", clock.replace(' ', " · ")),
    ];
    let compact = [
        connection_status(sample, true),
        format!("L {local}"),
        format!("{region} · {}", compact_clock.replace(' ', " · ")),
    ];
    let measure = |text: &str| {
        ui.painter()
            .layout_no_wrap(text.into(), font.clone(), color)
            .size()
            .x
    };
    let gap = 20.0;
    let full_width: f32 = full.iter().map(|s| measure(s)).sum::<f32>()
        + gap * if full[0].is_empty() { 1.0 } else { 2.0 };
    let is_compact = full_width > rect.width();
    let fields = if !is_compact { full } else { compact };
    let desired: Vec<_> = fields.iter().map(|s| measure(s).ceil()).collect();
    let has_status = !fields[0].is_empty();
    let available = (rect.width() - gap * if has_status { 2.0 } else { 1.0 }).max(0.0);
    let date_width = desired[2].min(available);
    let status_width = desired[0].min((available - date_width - 32.0).max(0.0));
    let widths = [
        status_width,
        (available - date_width - status_width).max(0.0),
        date_width,
    ];
    let battery_info = sample
        .and_then(|s| s.battery)
        .map(|b| {
            use kiterm_platform::metrics::BatteryState;
            let state = match b.state {
                BatteryState::Charging => "charging",
                BatteryState::Discharging => "discharging",
                BatteryState::Full => "full",
                BatteryState::NotCharging => "not charging",
                BatteryState::Unknown => "unknown",
            };
            format!(
                "Battery: {state}. Compact suffix: + external power, - battery power, ? unknown."
            )
        })
        .unwrap_or_else(|| "No battery detected or battery information unavailable.".into());
    let tooltips = [
        format!("{}\nInterface: {}\nTraffic is received/sent bytes per second on this interface, not Internet speed.\nFirst reading, interface changes and counter resets show —.\n{}",
            connection_status(sample,false),host.and_then(|h|h.interface.as_deref()).unwrap_or("—"),battery_info),
        format!("Local interface address: {local}\nInterface: {}\nRead from the OS.",host.and_then(|h|h.interface.as_deref()).unwrap_or("—")),
        format!("OS region: {region}. This is the configured region, not your physical country or geolocation.\nComputer local date and time: {clock}"),
    ];
    let mut x = rect.left();
    for (index, ((text, width), tooltip)) in
        fields.into_iter().zip(widths).zip(tooltips).enumerate()
    {
        if index == 0 && !has_status {
            continue;
        }
        if index > 0 && (index == 2 || has_status) {
            ui.painter().text(
                Pos2::new(x - gap / 2.0, rect.center().y),
                Align2::CENTER_CENTER,
                "·",
                font.clone(),
                color,
            );
        }
        let area = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, rect.height()));
        let mut job = egui::text::LayoutJob::simple(text, font.clone(), color, width.floor());
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let galley = ui.painter().layout_job(job);
        let position = Pos2::new(
            if index == 2 {
                area.right() - galley.size().x
            } else {
                area.left()
            },
            area.center().y - galley.size().y / 2.0,
        );
        ui.painter()
            .with_clip_rect(area)
            .galley(position, galley, color);
        if index == 0 {
            if let Some(battery) = sample.and_then(|s| s.battery) {
                let percent = battery
                    .percent
                    .filter(|p| p.is_finite() && (0.0..=100.0).contains(p));
                let tint = match percent {
                    Some(level) if level > 50.0 => super::color(colors.ansi[2]),
                    Some(level) if level >= 20.0 => super::color(colors.ansi[3]),
                    Some(_) => super::color(colors.ansi[1]),
                    None => ui.visuals().weak_text_color(),
                };
                let label = connection_status(sample, is_compact)
                    .split_whitespace()
                    .take(if is_compact { 1 } else { 3 })
                    .collect::<Vec<_>>()
                    .join(" ");
                let track = Rect::from_min_size(
                    Pos2::new(area.left(), area.bottom() - 3.0),
                    Vec2::new(measure(&label).min(area.width()), 2.0),
                );
                let painter = ui.painter().with_clip_rect(area);
                painter.rect_filled(track, 0.0, tint.gamma_multiply(0.15));
                if let Some(percent) = percent {
                    painter.rect_filled(
                        Rect::from_min_size(
                            track.min,
                            Vec2::new(track.width() * percent / 100.0, track.height()),
                        ),
                        0.0,
                        tint,
                    );
                }
            }
        }
        ui.interact(area, ui.id().with(("host-info", index)), Sense::hover())
            .on_hover_text(tooltip);
        x += width + gap;
    }
}
fn connection_status(sample: Option<&SystemSample>, compact: bool) -> String {
    use kiterm_platform::metrics::Connection;
    let Some(sample) = sample else {
        return String::new();
    };
    let mut parts = Vec::new();
    if let Some(battery) = sample.battery {
        let value = battery
            .percent
            .filter(|p| p.is_finite() && (0.0..=100.0).contains(p))
            .map(|p| format!("{p:.0}%"))
            .unwrap_or_else(|| "—".into());
        let power = match battery.on_ac {
            Some(true) => "+",
            Some(false) => "-",
            None => "?",
        };
        parts.push(if compact {
            format!("{value}{power}")
        } else {
            format!(
                "BAT {value} {}",
                match battery.on_ac {
                    Some(true) => "AC",
                    Some(false) => "Battery",
                    None => "?",
                }
            )
        });
    }
    if let Some(kind) = sample.host.connection {
        parts.push(
            if compact {
                match kind {
                    Connection::Wifi => "WiFi",
                    Connection::Ethernet => "Eth",
                    Connection::Cellular => "Cell",
                    Connection::Tunnel => "Tun",
                    Connection::Other => "Net",
                }
            } else {
                kind.label()
            }
            .into(),
        );
    }
    if sample.host.interface.is_some() {
        parts.push(match sample.network {
            Some(rate) => format!(
                "↓{} ↑{}",
                rate_label(rate.received, compact),
                rate_label(rate.sent, compact)
            ),
            None => "↓— ↑—".into(),
        });
    }
    parts.join(" · ")
}
fn rate_label(bytes: f64, compact: bool) -> String {
    if !bytes.is_finite() || bytes < 0.0 {
        return "—".into();
    }
    let (value, unit) = if bytes >= 1_000_000_000.0 {
        (bytes / 1_000_000_000.0, "G")
    } else if bytes >= 1_000_000.0 {
        (bytes / 1_000_000.0, "M")
    } else if bytes >= 1_000.0 {
        (bytes / 1_000.0, "K")
    } else {
        (bytes, "B")
    };
    if compact {
        format!("{value:.0}{unit}")
    } else {
        format!("{value:.1}{unit}/s")
    }
}
fn usage_label(label: &str, usage: Option<Usage>) -> String {
    match usage {
        Some(usage) => format!(
            "{label}\n{:.1} / {:.1} GiB\n~1-second sampling; chart shows up to 60 samples",
            usage.used as f64 / 1_073_741_824.0,
            usage.total as f64 / 1_073_741_824.0
        ),
        None => format!("{label}\nSystem counter unavailable or sample is stale"),
    }
}
fn draw_metric(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &str,
    value: Option<f32>,
    history: &[Option<f32>],
    tint: Color32,
    tooltip: String,
) {
    let rect = rect.shrink2(Vec2::new(3.0, 1.0));
    let painter = ui.painter().with_clip_rect(rect);
    let value = value.filter(|v| v.is_finite() && (0.0..=100.0).contains(v));
    let color = if value.is_some() {
        tint
    } else {
        ui.visuals().weak_text_color()
    };
    painter.rect_filled(
        Rect::from_min_size(rect.left_top() + Vec2::new(0.0, 3.0), Vec2::new(2.0, 9.0)),
        0.0,
        color,
    );
    let font = FontId::monospace(if rect.width() < 62.0 { 9.0 } else { 10.5 });
    painter.text(
        rect.left_top() + Vec2::new(4.0, 1.0),
        Align2::LEFT_TOP,
        name,
        font.clone(),
        color,
    );
    let value_x = rect.left()
        + 4.0
        + painter
            .layout_no_wrap(name.into(), font.clone(), color)
            .size()
            .x
        + 4.0;
    let value_width = painter
        .layout_no_wrap("100%".into(), font.clone(), color)
        .size()
        .x;
    painter.text(
        Pos2::new(value_x, rect.top() + 1.0),
        Align2::LEFT_TOP,
        value
            .map(|v| format!("{v:.0}%"))
            .unwrap_or_else(|| "—".into()),
        font,
        ui.visuals().text_color(),
    );
    if rect.width() > 118.0 {
        let chart = Rect::from_min_max(
            Pos2::new(value_x + value_width + 6.0, rect.top() + 1.0),
            Pos2::new(rect.right() - 2.0, rect.top() + 13.0),
        );
        let mut previous = None;
        for (index, value) in history.iter().enumerate() {
            if let Some(value) = value.filter(|v| v.is_finite() && (0.0..=100.0).contains(v)) {
                let x = chart.right() - (history.len() - 1 - index) as f32 / 59.0 * chart.width();
                let point = Pos2::new(x, chart.bottom() - value / 100.0 * chart.height());
                if let Some(previous) = previous {
                    painter.line_segment([previous, point], Stroke::new(1.1_f32, color));
                }
                previous = Some(point);
            } else {
                previous = None;
            }
        }
    }
    let track = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.bottom() - 2.0),
        Vec2::new((rect.width() - 7.0).max(0.0), 2.0),
    );
    painter.rect_filled(track, 0.0, color.gamma_multiply(0.15));
    if let Some(value) = value {
        painter.rect_filled(
            Rect::from_min_size(
                track.min,
                Vec2::new(track.width() * value / 100.0, track.height()),
            ),
            0.0,
            color,
        );
    }
    ui.interact(rect, ui.id().with(name), Sense::hover())
        .on_hover_text(tooltip);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn texts(shape: &egui::epaint::Shape, out: &mut Vec<String>) {
        match shape {
            egui::epaint::Shape::Text(text) => out.push(text.galley.job.text.clone()),
            egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    texts(shape, out);
                }
            }
            _ => {}
        }
    }
    fn paint(width: f32, samples: &[SystemSample]) -> egui::FullOutput {
        let ctx = egui::Context::default();
        ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 800.0))),
                ..Default::default()
            },
            |ctx| {
                status_footer(
                    ctx,
                    samples,
                    "2026-11-26 12:34:56",
                    "26/11 12:34",
                    &ThemeColors::default(),
                );
            },
        )
    }
    #[test]
    fn wide_strip_stays_thin_and_contains_real_labels_graphs_and_clock() {
        let mut history = Vec::new();
        for cpu in [10.0, 35.0, 20.0] {
            history.push(SystemSample {
                cpu_percent: Some(cpu),
                gpu_percent: Some(40.0),
                memory: Some(Usage { used: 8, total: 16 }),
                disk: Some(Usage {
                    used: 60,
                    total: 100,
                }),
                ..Default::default()
            });
        }
        let out = paint(1200.0, &history);
        let mut labels = Vec::new();
        for shape in &out.shapes {
            texts(&shape.shape, &mut labels);
        }
        for label in [
            "CPU",
            "GPU",
            "RAM",
            "DISK",
            "20%",
            "40%",
            "50%",
            "60%",
            "— · 2026-11-26 · 12:34:56",
        ] {
            assert!(
                labels.iter().any(|text| text == label),
                "{label}: {labels:?}"
            );
        }
        let strip = out
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Rect(r)
                    if r.fill == super::super::color(ThemeColors::default().header) =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .find(|rect| rect.width() == 1200.0)
            .unwrap();
        assert_eq!(strip.height(), FOOTER_HEIGHT);
        assert_eq!(strip.bottom(), 800.0);
        let lines = out
            .shapes
            .iter()
            .filter(|shape| matches!(shape.shape, egui::epaint::Shape::LineSegment { .. }))
            .count();
        assert!(
            lines >= 9,
            "History lines should be drawn, not just text percentages"
        );
    }
    #[test]
    fn wide_charts_use_remaining_width_after_left_aligned_percentages() {
        let history: Vec<_> = (0..60)
            .map(|_| SystemSample {
                cpu_percent: Some(100.0),
                gpu_percent: Some(100.0),
                memory: Some(Usage {
                    used: 100,
                    total: 100,
                }),
                disk: Some(Usage {
                    used: 100,
                    total: 100,
                }),
                ..Default::default()
            })
            .collect();
        for width in [1200.0, 1920.0] {
            let out = paint(width, &history);
            let labels: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) => Some((
                        t.galley.job.text.as_str(),
                        Rect::from_min_size(t.pos, t.galley.size()),
                    )),
                    _ => None,
                })
                .collect();
            for name in ["CPU", "GPU", "RAM", "DISK"] {
                let (_, label) = labels.iter().find(|(t, _)| *t == name).unwrap();
                let (_, value) = labels
                    .iter()
                    .find(|(t, r)| *t == "100%" && r.left() > label.left())
                    .unwrap();
                assert!((value.left() - label.right() - 4.0).abs() < 0.1);
                let points: Vec<_> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::epaint::Shape::LineSegment { points, .. }
                            if points[0].x >= value.right()
                                && points[1].x < label.left() + width / 8.0
                                && points[0].y == value.top() =>
                        {
                            Some(*points)
                        }
                        _ => None,
                    })
                    .flatten()
                    .collect();
                let start = points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
                let end = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                assert!(
                    end - start > 42.0,
                    "{name}: graph should expand beyond old fixed width"
                );
                assert!(start >= value.right() + 5.0);
            }
        }
    }
    #[test]
    fn power_network_and_connection_are_readable_in_wide_and_compact_footers() {
        use kiterm_platform::metrics::{Battery, BatteryState, Connection, HostInfo, NetworkRate};
        let sample = SystemSample {
            host: HostInfo {
                region: Some("ES".into()),
                local_ip: Some("192.168.1.64".parse().unwrap()),
                interface: Some("en0".into()),
                connection: Some(Connection::Wifi),
            },
            battery: Some(Battery {
                percent: Some(76.0),
                on_ac: Some(true),
                state: BatteryState::Charging,
            }),
            network: Some(NetworkRate {
                received: 2_400_000.0,
                sent: 180_000.0,
            }),
            ..Default::default()
        };
        assert_eq!(
            connection_status(Some(&sample), false),
            "BAT 76% AC · Wi-Fi · ↓2.4M/s ↑180.0K/s"
        );
        assert_eq!(
            connection_status(Some(&sample), true),
            "76%+ · WiFi · ↓2M ↑180K"
        );
        for width in [640.0, 641.0, 756.0, 1200.0, 1920.0] {
            let out = paint(width, std::slice::from_ref(&sample));
            assert_eq!(
                out.shapes
                    .iter()
                    .filter(|s| matches!(&s.shape,
                egui::epaint::Shape::Text(t) if t.galley.job.text == "·"))
                    .count(),
                2
            );
            let mut right = Vec::new();
            for shape in out.shapes {
                if let egui::epaint::Shape::Text(text) = shape.shape {
                    if text.pos.x >= width / 2.0 && text.galley.job.text != "·" {
                        let rect = Rect::from_min_size(text.pos, text.galley.size());
                        assert!(
                            rect.right() <= shape.clip_rect.right() + 0.1,
                            "{width}: text clipped"
                        );
                        assert!(rect.left() >= shape.clip_rect.left() - 0.1);
                        assert!(text.galley.rows.len() <= 1);
                        right.push((rect, text.galley.job.text.clone()));
                    }
                }
            }
            assert_eq!(right.len(), 3);
            assert!(
                right[0].1.contains("76%") && right[0].1.contains('↓') && right[0].1.contains('↑')
            );
            assert!(right[1].1.contains("192.168.1.64"));
            assert!(right[2].1.starts_with("ES · "));
            for pair in right.windows(2) {
                assert!(pair[0].0.right() < pair[1].0.left());
            }
        }
    }
    #[test]
    fn battery_progress_line_matches_percentage_in_full_and_compact_modes() {
        use kiterm_platform::metrics::{Battery, BatteryState, Connection, HostInfo};
        let colors = ThemeColors::default();
        for width in [640.0, 1920.0] {
            for (percent, color_index) in [
                (Some(0.0), 1),
                (Some(19.9), 1),
                (Some(20.0), 3),
                (Some(27.0), 3),
                (Some(50.0), 3),
                (Some(50.1), 2),
                (Some(76.0), 2),
                (Some(100.0), 2),
                (None, 2),
                (Some(f32::NAN), 2),
            ] {
                let tint = super::super::color(colors.ansi[color_index]);
                let sample = SystemSample {
                    host: HostInfo {
                        interface: Some("en0".into()),
                        connection: Some(Connection::Wifi),
                        ..Default::default()
                    },
                    battery: Some(Battery {
                        percent,
                        on_ac: Some(true),
                        state: BatteryState::Charging,
                    }),
                    ..Default::default()
                };
                let out = paint(width, &[sample]);
                let bars: Vec<_> = out
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::epaint::Shape::Rect(r)
                            if r.rect.left() >= width / 2.0 && r.rect.height() == 2.0 =>
                        {
                            Some(r)
                        }
                        _ => None,
                    })
                    .collect();
                let valid = percent.filter(|p| p.is_finite());
                assert_eq!(bars.len(), if valid.is_some() { 2 } else { 1 });
                assert!(bars[0].rect.width() > 0.0);
                assert_eq!(bars[0].rect.top(), 795.0);
                if let Some(percent) = valid {
                    assert_eq!(bars[1].fill, tint);
                    assert!(
                        (bars[1].rect.width() - bars[0].rect.width() * percent / 100.0).abs()
                            < 0.01
                    );
                }
            }
            let out = paint(width, &[SystemSample::default()]);
            assert!(!out.shapes.iter().any(|shape| matches!(&shape.shape,
                egui::epaint::Shape::Rect(r) if r.rect.left() >= width/2.0 && r.rect.height()==2.0)));
        }
    }
    #[test]
    fn battery_is_hidden_when_absent_and_missing_traffic_is_not_zero_filled() {
        use kiterm_platform::metrics::{Connection, HostInfo, NetworkRate};
        let mut sample = SystemSample {
            host: HostInfo {
                interface: Some("eth0".into()),
                connection: Some(Connection::Ethernet),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(connection_status(Some(&sample), false), "Ethernet · ↓— ↑—");
        sample.network = Some(NetworkRate {
            received: 0.0,
            sent: 0.0,
        });
        assert_eq!(connection_status(Some(&sample), true), "Eth · ↓0B ↑0B");
        assert_eq!(rate_label(f64::NAN, false), "—");
        assert_eq!(rate_label(-1.0, false), "—");
        assert!(connection_status(Some(&SystemSample::default()), false).is_empty());
        sample.sampled_at = std::time::Instant::now() - Duration::from_secs(10);
        let out = paint(1200.0, &[sample]);
        let mut labels = Vec::new();
        for shape in out.shapes {
            texts(&shape.shape, &mut labels);
        }
        assert!(!labels
            .iter()
            .any(|s| s.contains("Ethernet") || s.contains("Eth ")));
    }
    #[test]
    fn halves_are_exact_even_for_odd_window_widths() {
        for width in [640.0, 641.0, 756.0, 960.0, 1180.0, 1920.0] {
            let rect = Rect::from_min_size(Pos2::new(5.0, 10.0), Vec2::new(width, FOOTER_HEIGHT));
            let (left, right) = halves(rect);
            assert_eq!(left.width(), width / 2.0);
            assert_eq!(right.width(), width / 2.0);
            assert_eq!(left.right(), right.left());
            assert_eq!(left.min, rect.min);
            assert_eq!(right.max, rect.max);
        }
    }
    #[test]
    fn narrow_footer_preserves_metric_labels_values_and_metadata_without_overlap() {
        for width in [640.0, 641.0, 756.0, 960.0, 1180.0, 1920.0] {
            let out = paint(
                width,
                &[SystemSample {
                    host: kiterm_platform::metrics::HostInfo {
                        region: Some("ES".into()),
                        local_ip: Some("192.168.100.100".parse().unwrap()),
                        interface: Some("en0".into()),
                        ..Default::default()
                    },
                    cpu_percent: Some(100.0),
                    gpu_percent: Some(100.0),
                    memory: Some(Usage {
                        used: 100,
                        total: 100,
                    }),
                    disk: Some(Usage {
                        used: 100,
                        total: 100,
                    }),
                    ..Default::default()
                }],
            );
            let labels: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::epaint::Shape::Text(t) => Some((
                        t.galley.job.text.as_str(),
                        Rect::from_min_size(t.pos, t.galley.size()),
                        s.clip_rect,
                    )),
                    _ => None,
                })
                .collect();
            for name in ["CPU", "GPU", "RAM", "DISK"] {
                let (_, label, _) = labels.iter().find(|(text, _, _)| *text == name).unwrap();
                let (_, value, _) = labels
                    .iter()
                    .find(|(text, r, _)| *text == "100%" && r.left() > label.left())
                    .unwrap();
                assert!(
                    label.right() <= value.left(),
                    "{width}: {name} overlaps value"
                );
                assert!(
                    value.right() < width / 2.0,
                    "{width}: metrics must remain on left half"
                );
            }
            for (_, rect, clip) in &labels {
                assert!(
                    rect.left() >= clip.left() - 0.1 && rect.right() <= clip.right() + 0.1,
                    "{width}: text is clipped: {rect:?} vs {clip:?}"
                );
            }
            assert!(labels.iter().any(|(t, _, _)| t.contains("192.168.100.100")));
            assert!(!labels
                .iter()
                .any(|(t, _, _)| t.starts_with("PUB ") || *t == "P —"));
            assert!(labels
                .iter()
                .any(|(t, _, _)| *t == "ES · 26/11 · 12:34" || *t == "ES · 2026-11-26 · 12:34:56"));
            let (_, date, _) = labels
                .iter()
                .find(|(t, _, _)| t.starts_with("ES · "))
                .unwrap();
            let (_, local, _) = labels
                .iter()
                .find(|(t, _, _)| t.contains("192.168.100.100"))
                .unwrap();
            assert!(date.left() > local.right());
            assert!(
                (date.right() - (width - 8.0)).abs() < 0.1,
                "{width}: {date:?}"
            );
            assert!(!labels
                .iter()
                .any(|(t, _, _)| t.starts_with("REG ") || t.starts_with("R ES")));
            assert!(
                out.shapes.iter().any(|s| match &s.shape {
                    egui::epaint::Shape::LineSegment { points, .. } =>
                        points[0].x == width / 2.0 && points[1].x == width / 2.0,
                    _ => false,
                }),
                "Exact-center divider must remain at every width"
            );
        }
    }
    #[test]
    fn long_ipv6_is_ellipsized_inside_right_half_not_over_neighbor_fields() {
        let out = paint(
            640.0,
            &[SystemSample {
                host: kiterm_platform::metrics::HostInfo {
                    region: Some("ES".into()),
                    local_ip: Some("2001:db8:abcd:1234:5678:90ab:cdef:1234".parse().unwrap()),
                    interface: Some("en0".into()),
                    ..Default::default()
                },
                ..Default::default()
            }],
        );
        let mut found = false;
        for shape in out.shapes {
            if let egui::epaint::Shape::Text(text) = shape.shape {
                if text.galley.job.text.starts_with("L ") {
                    found = true;
                    assert_eq!(text.galley.rows.len(), 1);
                    assert!(text.galley.elided);
                    assert!(text.pos.x >= 320.0);
                    assert!(
                        text.galley.size().x <= shape.clip_rect.width() + 0.1,
                        "{:?} vs {:?}",
                        text.galley.size(),
                        shape.clip_rect
                    );
                }
            }
        }
        assert!(found);
    }
    #[test]
    fn absent_or_stale_counters_are_never_displayed_as_zero() {
        for samples in [
            Vec::new(),
            vec![SystemSample::default()],
            vec![SystemSample {
                cpu_percent: Some(50.0),
                sampled_at: std::time::Instant::now() - Duration::from_secs(10),
                ..Default::default()
            }],
        ] {
            let out = paint(1200.0, &samples);
            let mut labels = Vec::new();
            for shape in out.shapes {
                texts(&shape.shape, &mut labels);
            }
            assert_eq!(labels.iter().filter(|s| s.as_str() == "—").count(), 4);
            assert!(!labels.iter().any(|s| s == "0%" || s == "50%"));
        }
    }
    #[test]
    fn actual_zero_utilization_is_a_valid_reading_not_an_unavailable_counter() {
        let out = paint(
            1200.0,
            &[SystemSample {
                cpu_percent: Some(0.0),
                gpu_percent: Some(0.0),
                ..Default::default()
            }],
        );
        let mut labels = Vec::new();
        for shape in out.shapes {
            texts(&shape.shape, &mut labels);
        }
        assert_eq!(labels.iter().filter(|s| s.as_str() == "0%").count(), 2);
    }
}
