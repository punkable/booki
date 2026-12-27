//! Settings of older versions, brought up to date once.
use super::*;

/// Latest config schema revision written by this build.
pub const SETTINGS_REV: u32 = 16;

/// Bring a config from any older build up to `SETTINGS_REV`. Pure, so the
/// same steps run on load and on restored profiles and backups. Returns
/// whether anything changed.
pub fn migrate(cfg: &mut Config) -> bool {
    if cfg.settings_rev >= SETTINGS_REV {
        return false;
    }
    // rev 6: one surface finish for dock + notch, derived from notchStyle.
    if cfg.settings_rev < 6 {
        cfg.surface_style = match cfg.legacy.notch_style.as_deref().unwrap_or("") {
            "mica" => "mica",
            "liquid" => "tinted",
            "windows" => "solid",
            _ => "acrylic",
        }
        .into();
    }
    // rev 7–8: explicit notch modes from the older peek / multi-notch toggles.
    if cfg.settings_rev < 8 {
        let mode = cfg.notch_mode.trim().to_ascii_lowercase();
        let valid =
            cfg.settings_rev >= 7 && matches!(mode.as_str(), "attached" | "floating" | "smart");
        cfg.notch_mode = if cfg.settings_rev < 7 && cfg.legacy.multi_notch_enabled {
            "smart".into()
        } else if valid {
            mode
        } else if cfg.legacy.notch_peek == Some(false) {
            "floating".into()
        } else {
            "attached".into()
        };
    }
    // rev 9: three real finishes and the consolidated widget set.
    if cfg.settings_rev < 9 {
        migrate_surface_v9(cfg);
        cfg.pinned = migrate_widgets_v9(std::mem::take(&mut cfg.pinned));
        if !matches!(cfg.notch_mode.as_str(), "floating" | "smart") {
            cfg.notch_mode = "attached".into();
        }
    }
    // rev 10: clicking an open app goes to its window. The old default was
    // off, so nobody chose "off"; existing setups get the new behaviour too.
    if cfg.settings_rev < 10 {
        cfg.focus_if_running = true;
    }
    // rev 11: the dock's style and fill are chosen apart from the accent.
    if cfg.settings_rev < 11 {
        migrate_look_v11(cfg);
    }
    // rev 12: "spring" was the default but moved exactly like "smooth". Now
    // that it bounces, keep the motion everyone has been seeing.
    if cfg.settings_rev < 12 && cfg.magnify_style == "spring" {
        cfg.magnify_style = default_anim();
    }
    // rev 13: the style is the material itself. "Like the taskbar" was the
    // glass at its densest, and the material apart was a second style.
    // rev 14: four materials that are told apart at a glance.
    if cfg.settings_rev < 14 {
        fresh_look(cfg);
        canonical_look(cfg);
    }
    // rev 16: one way to move, that is on or off. And the icons that grow under
    // the pointer could be on and not move: that was off.
    if cfg.settings_rev < 16 {
        cfg.animations = cfg.legacy.motion.as_deref() != Some("none");
        if cfg.magnify_style == "off" {
            cfg.magnification = false;
            cfg.magnify_style = default_anim();
        }
        // It was waited for, coming and going: nobody chose what was there from the start.
        if cfg.reveal_delay == 300 {
            cfg.reveal_delay = default_reveal_delay();
        }
        if cfg.auto_hide_delay == 650 {
            cfg.auto_hide_delay = default_hide_delay();
        }
        for look in &mut cfg.looks {
            forget_motion(look);
        }
    }
    cfg.legacy = Legacy::default();
    cfg.settings_rev = SETTINGS_REV;
    true
}

/// A look that was kept says nothing any more of how things move.
fn forget_motion(look: &mut serde_json::Value) {
    match look {
        serde_json::Value::Object(all) => {
            all.shift_remove("motion");
            all.values_mut().for_each(forget_motion);
        }
        serde_json::Value::Array(all) => all.iter_mut().for_each(forget_motion),
        _ => {}
    }
}

/// acrylic → glass; tinted → glass with its colour (black when it had none);
/// mica and solid stay.
pub(super) fn migrate_surface_v9(cfg: &mut Config) {
    let style = cfg.surface_style.trim().to_ascii_lowercase();
    cfg.surface_style = match style.as_str() {
        "mica" => "mica",
        "solid" => "solid",
        "tinted" => {
            if cfg.surface_tint.trim().is_empty() {
                cfg.surface_tint = "#000000".into();
            }
            "glass"
        }
        _ => "glass",
    }
    .into();
}

/// Split "where colours come from" into the dock's style, its fill and the
/// accent. "Like Windows" used to paint the dock like the taskbar, so it
/// becomes the taskbar style; "wallpaper" used to tint the glass, so the fill
/// follows the wallpaper; a hand-picked glass colour becomes the fill. Mica
/// was an opaque surface tinted by the wallpaper: solid with that fill.
pub(super) fn migrate_look_v11(cfg: &mut Config) {
    let tint = cfg.surface_tint.trim().to_ascii_lowercase();
    let picked = tint.len() == 7 && tint.starts_with('#');
    cfg.surface_color = match cfg.color_source.as_str() {
        "wallpaper" => "wallpaper".into(),
        _ if picked => tint,
        _ => "auto".into(),
    };
    if cfg.surface_style == "mica" {
        cfg.surface_style = "solid".into();
        if cfg.surface_color == "auto" {
            cfg.surface_color = "wallpaper".into();
        }
    }
    if cfg.color_source == "windows" {
        cfg.surface_style = "taskbar".into();
    }
    cfg.surface_tint = String::new();
    canonical_look(cfg);
}

/// Who never touched how the dock looks has the look Booki has now; one thing
/// that was chosen, and all of it stays.
fn fresh_look(cfg: &mut Config) {
    let new = Config::default();
    let untouched = cfg.surface_style == "glass"
        && cfg.glass_effect.is_empty()
        && cfg.surface_color == new.surface_color
        && cfg.surface_tint.is_empty()
        && cfg.color_source == new.color_source
        && cfg.accent.eq_ignore_ascii_case(&new.accent)
        && cfg.material_strength == new.material_strength
        && (cfg.icon_size, cfg.spacing, cfg.corner_radius) == (new.icon_size, 6, 12);
    if untouched && cfg.settings_rev == 13 {
        cfg.surface_style = new.surface_style;
        (cfg.spacing, cfg.corner_radius) = (new.spacing, new.corner_radius);
    }
}

/// How dense a glass is that lets all be seen.
const CLEAR: u32 = 12;

/// Only known styles and fills reach disk, whatever an older version wrote.
pub fn canonical_look(cfg: &mut Config) {
    let style = cfg.surface_style.trim().to_ascii_lowercase();
    match (style.as_str(), cfg.glass_effect.as_str()) {
        // What was behind it was seen as it is: the clearest glass.
        ("glass", "translucent") | ("clear", _) => {
            cfg.surface_style = "glass".into();
            cfg.material_strength = cfg.material_strength.min(CLEAR);
        }
        // Opaque, with the tones of the desktop picture.
        ("glass" | "mica", "mica") | ("mica", _) => {
            cfg.surface_style = "solid".into();
            if !cfg.surface_color.trim().starts_with('#') && cfg.surface_color != "accent" {
                cfg.surface_color = "wallpaper".into();
            }
        }
        ("glass" | "acrylic", "acrylic") | ("acrylic", _) => cfg.surface_style = "ink".into(),
        ("taskbar", _) => {
            cfg.surface_style = "ink".into();
            cfg.material_strength = 100;
        }
        ("ink" | "dew" | "glass" | "solid" | "none", _) => cfg.surface_style = style,
        _ => migrate_surface_v9(cfg),
    }
    cfg.glass_effect.clear();
    // The looks that were kept, by their own old names.
    for look in &mut cfg.looks {
        let look = &mut look["look"];
        match look["surfaceStyle"].as_str() {
            Some("clear") => {
                let dense = look["materialStrength"].as_u64().unwrap_or(0);
                look["surfaceStyle"] = "glass".into();
                look["materialStrength"] = dense.min(CLEAR.into()).into();
            }
            Some("acrylic") => look["surfaceStyle"] = "ink".into(),
            Some("mica") => {
                look["surfaceStyle"] = "solid".into();
                if look["surfaceColor"] == "auto" {
                    look["surfaceColor"] = "wallpaper".into();
                }
            }
            _ => {}
        }
    }
    let color = cfg.surface_color.trim().to_ascii_lowercase();
    let hex = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    cfg.surface_color = if hex || matches!(color.as_str(), "auto" | "wallpaper" | "accent") {
        color
    } else {
        "auto".into()
    };
}

/// CPU, RAM, disk and network become one "system" widget showing exactly
/// the metrics that were pinned; timer and tasks become "focus" (keeping the
/// timer and task data); uptime is retired. The first widget of a merged
/// family keeps its place and style, later ones are dropped. Groups are walked
/// so a widget inside a group migrates too.
pub fn migrate_widgets_v9(items: Vec<PinnedApp>) -> Vec<PinnedApp> {
    fn family(widget: &str) -> Option<Option<&'static str>> {
        match widget {
            "cpu" | "ram" | "disk" | "net" => Some(Some("system")),
            "timer" | "tasks" => Some(Some("focus")),
            "uptime" => Some(None),
            _ => None,
        }
    }
    fn collect(
        items: &[PinnedApp],
        metrics: &mut Vec<String>,
        focus: &mut serde_json::Map<String, serde_json::Value>,
    ) {
        for item in items {
            collect(&item.children, metrics, focus);
            let widget = item.widget.as_deref().unwrap_or("");
            if item.kind != "widget" {
                continue;
            }
            if matches!(widget, "cpu" | "ram" | "disk" | "net")
                && !metrics.iter().any(|m| m == widget)
            {
                metrics.push(widget.to_string());
            }
            if matches!(widget, "timer" | "tasks") {
                if let Some(serde_json::Value::Object(style)) = &item.style {
                    for (key, value) in style {
                        focus.entry(key.clone()).or_insert_with(|| value.clone());
                    }
                }
            }
        }
    }
    fn walk(
        items: Vec<PinnedApp>,
        seen: &mut std::collections::HashSet<&'static str>,
        metrics: &[String],
        focus: &serde_json::Map<String, serde_json::Value>,
    ) -> Vec<PinnedApp> {
        let mut out = Vec::with_capacity(items.len());
        for mut item in items {
            item.children = walk(std::mem::take(&mut item.children), seen, metrics, focus);
            let mapped = if item.kind == "widget" {
                family(item.widget.as_deref().unwrap_or(""))
            } else {
                None
            };
            let Some(target) = mapped else {
                out.push(item);
                continue;
            };
            let Some(target) = target else { continue };
            if !seen.insert(target) {
                continue;
            }
            let mut style = match item.style.take() {
                Some(serde_json::Value::Object(map)) => map,
                _ => serde_json::Map::new(),
            };
            if target == "system" {
                style.insert("metrics".into(), serde_json::json!(metrics));
            } else {
                for (key, value) in focus {
                    style.entry(key.clone()).or_insert_with(|| value.clone());
                }
            }
            item.widget = Some(target.to_string());
            item.style = Some(serde_json::Value::Object(style));
            out.push(item);
        }
        out
    }
    let mut metrics = Vec::new();
    let mut focus = serde_json::Map::new();
    collect(&items, &mut metrics, &mut focus);
    let mut seen = std::collections::HashSet::new();
    walk(items, &mut seen, &metrics, &focus)
}
