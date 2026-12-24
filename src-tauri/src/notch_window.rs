//! The notch window: placement on the screen edge, toasts and previews.

use super::*;

/// Offset a window of size `win` along an edge that spans `[start, start+span)`,
/// honoring the chosen along-edge slot ("start" | "center" | "end"). The result
/// is clamped on-screen without panicking when the span is tiny. Shared by the
/// notch and the dock so they land aligned (the dock stays "parallel" to the notch).
pub(crate) fn along_offset(start: i32, span: i32, win: i32, position: &str) -> i32 {
    // A stage window that fills (or exceeds) the whole span just pins to the
    // start — the bar aligns itself inside via CSS.
    if win >= span {
        return start;
    }
    let want = match position {
        "start" => start + span / 6 - win / 2,
        "end" => start + span - span / 6 - win / 2,
        _ => start + (span - win) / 2,
    };
    let lo = start + 4;
    let hi = (start + span - win - 4).max(lo);
    want.max(lo).min(hi)
}

/// Padding around the floating pill inside its window (`body.notch-body.floating`).
const FLOATING_PAD: u32 = 6;

/// Where the notch's window goes, in pixels, and the scale of its screen.
pub(crate) fn frame(app: &AppHandle, edge: &str) -> Option<([i32; 4], f64)> {
    let monitor = pick_monitor(app)?;
    let mpos = monitor.position();
    let msize = monitor.size();
    let dpr = monitor.scale_factor();
    let cfg = config::load();
    let (ax, ay, aw, ah) = win::work_area_ex(
        mpos.x + msize.width as i32 / 2,
        mpos.y + msize.height as i32 / 2,
        cfg.taskbar_follow,
    )
    .unwrap_or((mpos.x, mpos.y, msize.width as i32, msize.height as i32));

    // The notch always lives on the dock's edge.
    let vertical = edge == "left" || edge == "right";
    let attached = !notch_floating(&cfg);

    // Window sized just large enough for the painted pill + a small hover/glow
    // pad. Transparent padding must stay click-through via NOTCH_HIT_RECTS —
    // never rely on CSS pointer-events alone (WebView2 still eats OS hits).
    let (lw, lh): (f64, f64) = if vertical {
        if attached {
            (28.0, 140.0)
        } else {
            (40.0, 156.0)
        }
    } else {
        // Horizontal tabs open into a live card on hover (notch.js), so the
        // window holds the card's size. Only the painted pill takes clicks.
        (356.0, if attached { 68.0 } else { 76.0 })
    };
    let ww = (lw * dpr).round() as i32;
    let wh = (lh * dpr).round() as i32;

    // Attached: flush to the work-area edge (iPhone tab).
    // Floating / smart: sit at the user's edge gap (0 = glued). When the dock
    // is also visible (always-visible notch), the dock stacks inward via
    // notch_stack_depth_css — the notch keeps the outer slot so they don't collide.
    // The floating pill sits 6 px inside its window (notch CSS padding), and
    // the dock bar sits exactly edge_gap from the edge: take that padding off
    // so the pill's outer edge lines up with the dock's instead of floating
    // above it.
    let margin: i32 = if attached {
        0
    } else {
        ((cfg.edge_gap.min(96).saturating_sub(FLOATING_PAD) as f64) * dpr).round() as i32
    };

    let along = |start: i32, span: i32, win: i32| {
        along_offset(start, span, win, cfg.notch_position.as_str())
    };
    let (x, y) = match edge {
        "top" => (along(ax, aw, ww), ay + margin),
        "left" => (ax + margin, along(ay, ah, wh)),
        "right" => (ax + aw - ww - margin, along(ay, ah, wh)),
        _ => (along(ax, aw, ww), ay + ah - wh - margin),
    };
    let (dx, dy) = crate::make_room::notch_step();
    Some(([x + dx, y + dy, ww, wh], dpr))
}

/// Only the attached tab sits flush with the edge; the floating pill and the
/// smart dot share the inset placement and window size.
pub(crate) fn notch_floating(cfg: &Config) -> bool {
    cfg.notch_mode != "attached"
}
