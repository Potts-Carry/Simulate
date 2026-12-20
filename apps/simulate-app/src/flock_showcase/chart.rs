//! Publication-grade 2×2 morphology compositor and performance/metrics dashboard renderer.

use super::canvas::{Canvas, Color};

/// One panel in the `08_comparison_2x2_morphologies.png` grid.
pub struct MorphologyTile<'a> {
    /// Short uppercase title.
    pub title: &'a str,
    /// Subtitle showing key metric readout (e.g., `"P=0.72  M=0.28  N=10K"`).
    pub subtitle: &'a str,
    /// Tight RGBA8 source image pixels.
    pub rgba: &'a [u8],
    /// Source width in pixels.
    pub width: u32,
    /// Source height in pixels.
    pub height: u32,
}

/// Measured CPU + GPU scaling row for `09_performance_and_metrics.png`.
#[derive(Clone, Copy, Debug)]
pub struct ChartBenchRow {
    /// Agent count `N`.
    pub count: usize,
    /// Mean CPU physics step time in milliseconds.
    pub cpu_step_ms: f64,
    /// Mean GPU frame render time in milliseconds (`1920x1080`).
    pub gpu_render_ms: f64,
    /// Combined throughput `1000 / (cpu_step_ms + gpu_render_ms)` in FPS.
    pub total_fps: f64,
}

/// Order-parameter summary row for `09_performance_and_metrics.png`.
#[derive(Clone, Debug)]
pub struct ChartMetricRow {
    /// Short preset axis label.
    pub label: String,
    /// Polarization order parameter `P ∈ [0, 1]`.
    pub polarization: f64,
    /// Milling angular momentum `M ∈ [0, 1]`.
    pub milling: f64,
    /// Mean nearest-neighbor distance in metres.
    pub nnd_m: f64,
}

const BG: Color = Color::rgb(11, 16, 28);
const CARD: Color = Color::rgb(19, 27, 44);
const BORDER: Color = Color::rgb(46, 62, 92);
const GRID: Color = Color::rgb(35, 48, 72);
const TEXT: Color = Color::rgb(232, 239, 248);
const MUTED: Color = Color::rgb(148, 166, 192);
const AMBER: Color = Color::rgb(245, 158, 11);
const CYAN: Color = Color::rgb(56, 189, 248);
const EMERALD: Color = Color::rgb(52, 211, 153);
const ROSE: Color = Color::rgb(244, 114, 182);
const SKY: Color = Color::rgb(96, 165, 250);

/// Composites four showcase frames into a crisp `1920x1080` 2×2 comparison grid.
pub fn compose_2x2_morphologies(tiles: &[MorphologyTile<'_>; 4]) -> Vec<u8> {
    let out_w = 1920_u32;
    let out_h = 1080_u32;
    let mut canvas = Canvas::filled(out_w, out_h, BG);
    let pad = 16_u32;
    let header_h = 56_u32;
    let tile_w = (out_w - pad * 3) / 2;
    let tile_h = (out_h - header_h - pad * 3) / 2;

    canvas.draw_text(
        "COLLECTIVE MOTION MORPHOLOGY COMPARISON  (N = 10,000 AGENTS, 4X MSAA)",
        pad as f32 + 4.0,
        18.0,
        21.0,
        2.6,
        TEXT,
    );
    canvas.draw_text_right(
        "SIM-FLOCK + SIM-RENDER",
        (out_w - pad) as f32 - 4.0,
        21.0,
        15.0,
        2.0,
        CYAN,
    );

    for (idx, tile) in tiles.iter().enumerate() {
        let col = (idx % 2) as u32;
        let row = (idx / 2) as u32;
        let x = pad + col * (tile_w + pad);
        let y = header_h + pad + row * (tile_h + pad);
        canvas.blit_scaled(tile.rgba, tile.width, tile.height, x, y, tile_w, tile_h);
        canvas.stroke_round_rect(
            x as f32,
            y as f32,
            tile_w as f32,
            tile_h as f32,
            4.0,
            2.0,
            BORDER,
        );
        // Translucent caption pill in bottom-left of each quadrant.
        let pill_w = 500.0_f32.min(tile_w as f32 - 24.0);
        let pill_x = x as f32 + 14.0;
        let pill_y = (y + tile_h) as f32 - 64.0;
        canvas.fill_round_rect(
            pill_x,
            pill_y,
            pill_w,
            50.0,
            8.0,
            Color::rgba(10, 15, 26, 210),
        );
        canvas.stroke_round_rect(
            pill_x,
            pill_y,
            pill_w,
            50.0,
            8.0,
            1.4,
            Color::rgba(96, 130, 178, 160),
        );
        canvas.draw_text(tile.title, pill_x + 14.0, pill_y + 10.0, 14.5, 2.0, TEXT);
        canvas.draw_text(tile.subtitle, pill_x + 14.0, pill_y + 31.0, 11.5, 1.5, CYAN);
    }
    canvas.pixels
}

/// Renders the `1920x1080` performance scaling and order-parameter dashboard PNG.
pub fn render_performance_and_metrics_chart(
    bench: &[ChartBenchRow],
    metrics: &[ChartMetricRow],
    adapter_label: &str,
) -> Vec<u8> {
    let mut canvas = Canvas::filled(1920, 1080, BG);
    canvas.draw_text(
        "SIM-FLOCK PERFORMANCE SCALING & COLLECTIVE ORDER PARAMETERS",
        44.0,
        28.0,
        26.0,
        3.1,
        TEXT,
    );
    canvas.draw_text(
        &format!("GPU: {}  |  1920X1080 INSTANCED", adapter_label),
        44.0,
        66.0,
        14.0,
        1.8,
        MUTED,
    );

    draw_latency_panel(&mut canvas, 44.0, 104.0, 902.0, 446.0, bench);
    draw_fps_panel(&mut canvas, 974.0, 104.0, 902.0, 446.0, bench);
    draw_orders_panel(&mut canvas, 44.0, 580.0, 1832.0, 456.0, metrics);
    canvas.pixels
}

fn draw_card(canvas: &mut Canvas, x: f32, y: f32, w: f32, h: f32, title: &str, subtitle: &str) {
    canvas.fill_round_rect(x, y, w, h, 14.0, CARD);
    canvas.stroke_round_rect(x, y, w, h, 14.0, 1.8, BORDER);
    canvas.draw_text(title, x + 26.0, y + 22.0, 17.5, 2.2, TEXT);
    canvas.draw_text(subtitle, x + 26.0, y + 48.0, 12.0, 1.5, MUTED);
}

fn draw_latency_panel(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    bench: &[ChartBenchRow],
) {
    draw_card(
        canvas,
        x,
        y,
        w,
        h,
        "STEP & FRAME LATENCY (MS)",
        "LOWER IS BETTER  |  CPU SOA + SPATIAL HASH VS METAL GPU DRAW",
    );
    let plot_x = x + 78.0;
    let plot_y = y + 92.0;
    let plot_w = w - 116.0;
    let plot_h = h - 156.0;
    let max_val = bench
        .iter()
        .map(|r| {
            r.cpu_step_ms
                .max(r.gpu_render_ms)
                .max(r.cpu_step_ms + r.gpu_render_ms)
        })
        .fold(18.0_f64, f64::max)
        * 1.15;
    let max_y = (max_val / 5.0).ceil() * 5.0;

    draw_y_grid(canvas, plot_x, plot_y, plot_w, plot_h, 5, max_y, "");
    // 60 FPS budget line (16.67 ms).
    if 16.67 <= max_y {
        let by = plot_y + plot_h * (1.0 - (16.67 / max_y) as f32);
        draw_dashed_h(canvas, plot_x, plot_x + plot_w, by, 10.0, 7.0, ROSE);
        canvas.draw_text("16.7MS (60FPS)", plot_x + 12.0, by - 18.0, 11.0, 1.5, ROSE);
    }

    let n = bench.len().max(1);
    let x_at = |i: usize| -> f32 {
        if n <= 1 {
            plot_x + plot_w * 0.5
        } else {
            plot_x + plot_w * (i as f32 / (n - 1) as f32)
        }
    };
    let y_at = |v: f64| -> f32 { plot_y + plot_h * (1.0 - (v / max_y).clamp(0.0, 1.0) as f32) };

    for (i, row) in bench.iter().enumerate() {
        let lx = x_at(i);
        let label = format!("{}K", row.count / 1000);
        canvas.draw_text_center(&label, lx, plot_y + plot_h + 14.0, 12.5, 1.6, MUTED);
    }

    let draw_series = |canvas: &mut Canvas, color: Color, val_fn: fn(&ChartBenchRow) -> f64| {
        let mut prev: Option<(f32, f32)> = None;
        for (i, row) in bench.iter().enumerate() {
            let px = x_at(i);
            let py = y_at(val_fn(row));
            if let Some((ax, ay)) = prev {
                canvas.draw_line(ax, ay, px, py, 3.2, color);
            }
            canvas.fill_circle(px, py, 5.5, color);
            prev = Some((px, py));
        }
    };
    draw_series(canvas, AMBER, |r| r.cpu_step_ms);
    draw_series(canvas, CYAN, |r| r.gpu_render_ms);
    draw_series(canvas, EMERALD, |r| r.cpu_step_ms + r.gpu_render_ms);

    // Legend top-right inside card.
    let ly = y + 26.0;
    draw_legend_dot(canvas, x + w - 356.0, ly, AMBER, "CPU");
    draw_legend_dot(canvas, x + w - 252.0, ly, CYAN, "GPU");
    draw_legend_dot(canvas, x + w - 148.0, ly, EMERALD, "TOTAL");
}

fn draw_fps_panel(canvas: &mut Canvas, x: f32, y: f32, w: f32, h: f32, bench: &[ChartBenchRow]) {
    draw_card(
        canvas,
        x,
        y,
        w,
        h,
        "COMBINED THROUGHPUT (FPS)",
        "HIGHER IS BETTER  |  FULL CPU STEP + 1920X1080 GPU RENDER",
    );
    let plot_x = x + 78.0;
    let plot_y = y + 92.0;
    let plot_w = w - 116.0;
    let plot_h = h - 156.0;
    let max_fps = bench.iter().map(|r| r.total_fps).fold(120.0_f64, f64::max) * 1.18;
    let max_y = (max_fps / 50.0).ceil() * 50.0;

    draw_y_grid(canvas, plot_x, plot_y, plot_w, plot_h, 5, max_y, "");
    if 60.0 <= max_y {
        let by = plot_y + plot_h * (1.0 - (60.0 / max_y) as f32);
        draw_dashed_h(canvas, plot_x, plot_x + plot_w, by, 10.0, 7.0, ROSE);
        canvas.draw_text_right("60 FPS TARGET", plot_x + plot_w, by - 40.0, 11.0, 1.5, ROSE);
    }

    let n = bench.len().max(1);
    let slot = plot_w / n as f32;
    let bar_w = slot * 0.56;
    for (i, row) in bench.iter().enumerate() {
        let bx = plot_x + slot * i as f32 + (slot - bar_w) * 0.5;
        let bh = (row.total_fps / max_y).clamp(0.0, 1.0) as f32 * plot_h;
        let by = plot_y + plot_h - bh;
        let col = if row.total_fps >= 60.0 {
            EMERALD
        } else {
            AMBER
        };
        canvas.fill_round_rect(bx, by, bar_w, bh.max(2.0), 6.0, col);
        let val = format!("{:.0}", row.total_fps);
        canvas.draw_text_center(&val, bx + bar_w * 0.5, by - 19.0, 12.0, 1.6, TEXT);
        let lbl = format!("{}K", row.count / 1000);
        canvas.draw_text_center(
            &lbl,
            bx + bar_w * 0.5,
            plot_y + plot_h + 14.0,
            12.5,
            1.6,
            MUTED,
        );
    }
}

fn draw_orders_panel(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    metrics: &[ChartMetricRow],
) {
    draw_card(
        canvas,
        x,
        y,
        w,
        h,
        "ORDER PARAMETERS BY PRESET  (N = 10,000)",
        "POLARIZATION P (ALIGNMENT)  VS  MILLING M (ANGULAR MOMENTUM)  |  RANGE [0, 1]",
    );
    draw_legend_dot(canvas, x + w - 410.0, y + 26.0, SKY, "POLARIZATION P");
    draw_legend_dot(canvas, x + w - 200.0, y + 26.0, AMBER, "MILLING M");

    let plot_x = x + 78.0;
    let plot_y = y + 92.0;
    let plot_w = w - 120.0;
    let plot_h = h - 166.0;
    draw_y_grid(canvas, plot_x, plot_y, plot_w, plot_h, 5, 1.0, "");

    let n = metrics.len().max(1);
    let slot = plot_w / n as f32;
    let bar_w = slot * 0.28;
    let gap = 8.0_f32;
    for (i, row) in metrics.iter().enumerate() {
        let cx = plot_x + slot * (i as f32 + 0.5);
        let ph = (row.polarization.clamp(0.0, 1.0) as f32) * plot_h;
        let mh = (row.milling.clamp(0.0, 1.0) as f32) * plot_h;

        let px = cx - gap * 0.5 - bar_w;
        let py = plot_y + plot_h - ph;
        canvas.fill_round_rect(px, py, bar_w, ph.max(2.0), 5.0, SKY);
        canvas.draw_text_center(
            &format!("{:.2}", row.polarization),
            px + bar_w * 0.5,
            py - 18.0,
            11.5,
            1.5,
            TEXT,
        );

        let mx = cx + gap * 0.5;
        let my = plot_y + plot_h - mh;
        canvas.fill_round_rect(mx, my, bar_w, mh.max(2.0), 5.0, AMBER);
        canvas.draw_text_center(
            &format!("{:.2}", row.milling),
            mx + bar_w * 0.5,
            my - 18.0,
            11.5,
            1.5,
            TEXT,
        );

        canvas.draw_text_center(&row.label, cx, plot_y + plot_h + 14.0, 12.5, 1.6, TEXT);
        canvas.draw_text_center(
            &format!("NND {:.2}M", row.nnd_m),
            cx,
            plot_y + plot_h + 36.0,
            10.5,
            1.3,
            MUTED,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_y_grid(
    canvas: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    steps: u32,
    max_val: f64,
    suffix: &str,
) {
    for i in 0..=steps {
        let frac = i as f32 / steps.max(1) as f32;
        let py = y + h * (1.0 - frac);
        canvas.draw_line(x, py, x + w, py, 1.2, GRID);
        let val = max_val * f64::from(frac);
        let txt = if max_val <= 1.01 {
            format!("{val:.1}{suffix}")
        } else {
            format!("{val:.0}{suffix}")
        };
        canvas.draw_text_right(&txt, x - 12.0, py - 6.0, 11.5, 1.5, MUTED);
    }
    canvas.draw_line(x, y, x, y + h, 1.8, BORDER);
}

fn draw_dashed_h(canvas: &mut Canvas, x0: f32, x1: f32, y: f32, dash: f32, gap: f32, color: Color) {
    let mut cx = x0;
    while cx < x1 {
        let end = (cx + dash).min(x1);
        canvas.draw_line(cx, y, end, y, 2.0, color);
        cx += dash + gap;
    }
}

fn draw_legend_dot(canvas: &mut Canvas, x: f32, y: f32, color: Color, label: &str) {
    canvas.fill_circle(x, y + 6.0, 5.5, color);
    canvas.draw_text(label, x + 13.0, y, 11.5, 1.6, TEXT);
}
