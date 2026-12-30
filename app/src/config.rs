//! User configuration: pinned apps, appearance and dock behavior.
//! Persisted as JSON under the OS config dir (e.g. %APPDATA%\Booki\config.json).

mod migrate;
mod store;
pub(crate) use migrate::*;
pub(crate) use store::*;

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
fn default_kind() -> String {
    "app".into()
}

/// A single item pinned to the dock.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PinnedApp {
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Absolute path to the executable (or file/shortcut/folder) to launch.
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// "app" | "separator" | "folder" | "group" | "widget".
    #[serde(default = "default_kind")]
    pub kind: String,
    /// Built-in Booki command, never an executable path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// For kind == "widget": which widget ("clock" | "cpu" | "ram" | "net").
    #[serde(default)]
    pub widget: Option<String>,
    /// Free-form visual style for a widget (variant, color, animated, …). Kept as
    /// JSON so the look can evolve without backend changes.
    #[serde(default)]
    pub style: Option<serde_json::Value>,
    /// Optional custom icon: a path to an image or a data URI overriding the
    /// native icon.
    #[serde(default)]
    pub icon: Option<String>,
    /// Global shortcut that opens this pin from anywhere (e.g. "Ctrl+Alt+M").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    /// Child items for a "group" pin (a folder/container of other pins).
    #[serde(default)]
    pub children: Vec<PinnedApp>,
    /// Recently opened files for this app (most-recent first) — a lightweight
    /// jump list of things opened through Booki.
    #[serde(default)]
    pub recents: Vec<String>,
    /// The person kept it on the dock although its program is not installed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep: bool,
}

/// Whether a widget of this kind is on the dock, inside a group included.
pub fn has_widget(pins: &[PinnedApp], kind: &str, wanted: &dyn Fn(&PinnedApp) -> bool) -> bool {
    pins.iter().any(|pin| {
        pin.kind == "widget" && pin.widget.as_deref() == Some(kind) && wanted(pin)
            || has_widget(&pin.children, kind, wanted)
    })
}

fn default_edge() -> String {
    "bottom".into()
}
fn default_accent() -> String {
    // Booki brand tan.
    "#dfaa75".into()
}
fn default_theme() -> String {
    "system".into()
}
fn default_color_source() -> String {
    // Existing setups keep the colours they picked.
    "custom".into()
}
fn default_icon_size() -> u32 {
    36
}
fn default_zoom() -> f32 {
    1.25
}
fn default_auto_hide_mode() -> String {
    // Smart by default: visible on the desktop, slides to the notch when a window
    // covers the dock area, and returns by explicit notch click unless the user
    // opts into hover/edge reveal. Measured against a stable home rect.
    "smart".into()
}
fn default_monitor() -> i32 {
    -1
}
fn default_material() -> u32 {
    // Glass intensity: frosted enough to read over any wallpaper.
    60
}
fn default_surface_color() -> String {
    // "auto": the style's own neutral fill for the current theme.
    "auto".into()
}
fn default_surface_tint() -> String {
    // Empty = auto (black for tinted). User can pick any hex in Appearance.
    String::new()
}
fn default_language() -> String {
    "system".into()
}
fn default_spacing() -> u32 {
    8
}
fn default_radius() -> u32 {
    17
}
fn default_hide_delay() -> u32 {
    450
}
fn default_notch_position() -> String {
    "center".into()
}
fn default_notch_mode() -> String {
    // A quiet dot at rest; existing explicit placement preferences are kept.
    "smart".into()
}
fn default_surface_style() -> String {
    // One finish for dock + notch.
    "ink".into()
}
fn default_anim() -> String {
    "smooth".into()
}
fn default_edge_gap() -> u32 {
    // Close to the taskbar, like a second dock beside it; 48 read as floating
    // in the middle of the screen.
    12
}
fn default_taskbar_settle_ms() -> u32 {
    // After an auto-hide taskbar tucks away, give the user a beat to hit the
    // notch/dock before Booki drops back to the screen edge.
    1000
}
fn default_clipboard_retention_days() -> u32 {
    7
}
fn default_clipboard_history_limit() -> u32 {
    60
}
fn default_clipboard_images() -> bool {
    true
}

fn default_clipboard_sensitive_guard() -> bool {
    true
}

fn default_launcher_hotkey() -> String {
    "Ctrl+Alt+Space".into()
}
fn default_true() -> bool {
    true
}

fn default_hide_in_fullscreen() -> bool {
    true
}

/// Automatic profile switching. The dock evaluates these (it already knows
/// the clock and the monitors); an empty profile name means "no rule".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProfileRules {
    pub enabled: bool,
    /// Profile while an external monitor is connected (2+ displays).
    pub monitor_profile: String,
    /// Profile during the schedule below.
    pub schedule_profile: String,
    /// "HH:MM" local time.
    pub schedule_from: String,
    pub schedule_to: String,
    /// Days the schedule applies, 0 = Sunday … 6 = Saturday.
    pub schedule_days: Vec<u8>,
    /// Profile while a game is open.
    pub game_profile: String,
    /// Profile while the sound goes to headphones.
    pub headphones_profile: String,
    /// Profile when no rule above matches.
    pub other_profile: String,
}

/// Which apps' notifications Booki shows. Off, and no app, until chosen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppNoticeRules {
    pub enabled: bool,
    /// Show what the message says, not only which app sent it.
    pub show_text: bool,
    /// Count each pinned app's waiting notifications on its icon.
    pub badges: bool,
    /// Show the codes to sign in that arrive, whichever app sends them.
    pub codes: bool,
    pub apps: Vec<NoticeApp>,
}

impl Default for AppNoticeRules {
    fn default() -> Self {
        Self {
            enabled: false,
            show_text: true,
            badges: false,
            codes: false,
            apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NoticeApp {
    /// AppUserModelID.
    pub id: String,
    pub name: String,
}

/// A fresh schedule is 09:00–18:00, Monday to Friday, like the Settings
/// defaults; missing fields in a saved file get these too.
impl Default for ProfileRules {
    fn default() -> Self {
        Self {
            enabled: false,
            monitor_profile: String::new(),
            schedule_profile: String::new(),
            schedule_from: "09:00".into(),
            schedule_to: "18:00".into(),
            schedule_days: vec![1, 2, 3, 4, 5],
            game_profile: String::new(),
            headphones_profile: String::new(),
            other_profile: String::new(),
        }
    }
}

/// Local opt-ins. Never carried by profiles.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaTools {
    pub pulse: bool,
    pub pulse_input: String,
    pub pulse_denoise: String,
    pub encoder: String,
    pub autosave: String,
    pub pulso: bool,
    pub estudio: bool,
    pub hide_guide: bool,
    pub monthly: bool,
    pub no_preview: bool,
    pub folder: String,
    pub fast: bool,
    pub qhd: bool,
    pub silent: bool,
    pub mic: bool,
    pub vertical: bool,
    pub crop: bool,
    pub export_qhd: bool,
    pub input: String,
    pub output: String,
    pub mic_loss: String,
    pub pc_loss: String,
    pub transition: String,
    pub duration: String,
    pub quiet: bool,
    pub music: bool,
    pub overlay: bool,
}

/// Full dock configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Monotonic persisted revision, independent of the application version.
    #[serde(default)]
    pub revision: u64,
    #[serde(default = "default_true")]
    pub usage_recommendations_enabled: bool,
    /// Offer on the dock the app that usually comes next (foresight.rs).
    #[serde(default = "default_true")]
    pub suggest_next: bool,
    /// Once a week, what is spare on the dock and what is missing.
    #[serde(default = "default_true")]
    pub weekly_review: bool,
    /// Booki looks by itself whether there is a newer one.
    #[serde(default = "default_true")]
    pub look_for_updates: bool,
    /// A version that is not to be told again.
    #[serde(default)]
    pub skipped_update: String,
    /// Whether the person wants the AI at all, everywhere in Booki. Nobody has
    /// said yet: it is so for who gave a key.
    #[serde(default)]
    pub assistant_ai: Option<bool>,
    /// And the Assistant thinks about it, with the person's plan: only for who
    /// said so on this PC.
    #[serde(default)]
    pub assistant_weekly: bool,
    /// Which of Booki's own notices may show: {downloads, devices, updates, ai}.
    #[serde(default)]
    pub notices: serde_json::Map<String, serde_json::Value>,
    /// The OpenCode Go model that answers; empty lets Booki choose.
    #[serde(default)]
    pub assistant_model: String,
    /// Allow it models processed outside Europe and the United States.
    #[serde(default)]
    pub assistant_global: bool,
    /// Where else its plan may help when it is asked to there: {search, clip,
    /// day}.
    #[serde(default)]
    pub ai_help: serde_json::Map<String, serde_json::Value>,
    /// Parts of Booki that are not used, each with `false`: {profiles,
    /// assistant, plugins, day, activity}.
    #[serde(default)]
    pub parts: serde_json::Map<String, serde_json::Value>,
    /// What the menus of the right click have, where it is not as it comes.
    #[serde(default)]
    pub menus: serde_json::Value,
    #[serde(default)]
    pub ignored_app_suggestions: Vec<String>,
    /// Whole looks the person kept: a name and what it is made of.
    #[serde(default)]
    pub looks: Vec<serde_json::Value>,
    #[serde(default)]
    pub pinned: Vec<PinnedApp>,
    /// Screen edge the dock is anchored to: "bottom" | "left" | "right" | "top".
    #[serde(default = "default_edge")]
    pub edge: String,
    /// Accent color (hex).
    #[serde(default = "default_accent")]
    pub accent: String,
    /// "system" | "light" | "dark" | "auto" (light by day, dark by night).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Where the accent comes from: "custom" (picked in Settings), "windows"
    /// (the Windows accent) or "wallpaper" (sampled from the wallpaper). The
    /// dock's fill has its own setting, `surface_color`, since rev 11.
    #[serde(default = "default_color_source")]
    pub color_source: String,
    #[serde(default = "default_icon_size")]
    pub icon_size: u32,
    #[serde(default)]
    pub magnification: bool,
    /// Peak magnification scale (e.g. 1.8 = tiles grow up to 180%).
    #[serde(default = "default_zoom")]
    pub zoom: f32,
    /// Gap between tiles, in px.
    #[serde(default = "default_spacing")]
    pub spacing: u32,
    /// Corner roundness of tiles (px). 0 = square, larger = rounder.
    #[serde(default = "default_radius")]
    pub corner_radius: u32,
    /// Each app in a tile of its own, as widgets are.
    #[serde(default)]
    pub app_tiles: bool,
    /// Show name tooltips on hover.
    #[serde(default = "default_true")]
    pub show_labels: bool,
    /// Show running-app indicator dots.
    #[serde(default = "default_true")]
    pub show_indicators: bool,
    #[serde(default)]
    pub auto_hide: bool,
    /// Auto-hide behaviour: "off" | "smart" (hide when a window covers it) | "edge".
    #[serde(default = "default_auto_hide_mode")]
    pub auto_hide_mode: String,
    /// Auto-hide delay before sliding away, in ms.
    #[serde(default = "default_hide_delay")]
    pub auto_hide_delay: u32,
    /// Hide Booki entirely during true fullscreen (games / movie / presentation).
    /// Off = stay visible even then (respects "Never" auto-hide honesty).
    #[serde(default = "default_hide_in_fullscreen")]
    pub hide_in_fullscreen: bool,
    /// Notch placement along the anchored edge: "center" | "start" | "end".
    #[serde(default = "default_notch_position")]
    pub notch_position: String,
    /// Notch shape: "attached" (a tab flush with the edge), "floating" (an
    /// inset pill) or "smart" (a dot that becomes a capsule for live
    /// activities). It always follows the dock's edge.
    #[serde(default = "default_notch_mode")]
    pub notch_mode: String,
    /// Unified dock + notch style: "taskbar" (the Windows taskbar's look),
    /// "ink", "glass", "solid" or "none". A saved "clear" is a thin glass
    /// and "mica" a solid with the tones of the desktop picture.
    #[serde(default = "default_surface_style")]
    pub surface_style: String,
    #[serde(default)]
    pub glass_effect: String,
    /// Real blurred material behind the dock and notch (win/material.rs).
    /// A switch so it can be turned off if a system renders it badly.
    #[serde(default = "default_true")]
    pub native_material: bool,
    #[serde(default = "default_true")]
    pub always_on_top: bool,
    /// Things are seen to come, to go and to move.
    #[serde(default = "default_true")]
    pub animations: bool,
    /// How the icons grow under the pointer: "smooth", or "spring" (they bounce).
    #[serde(default = "default_anim")]
    pub magnify_style: String,
    /// What arrives gives a little.
    #[serde(default)]
    pub springs: bool,
    /// Global hotkey accelerator to toggle the dock (e.g. "Alt+Space"); empty = none.
    #[serde(default)]
    pub hotkey: String,
    /// Global shortcut that opens the quick app launcher; empty = none.
    #[serde(default = "default_launcher_hotkey")]
    pub launcher_hotkey: String,
    #[serde(default)]
    pub collector_directory: String,
    #[serde(default)]
    pub collector_format: String,
    #[serde(default)]
    pub collector_quality: String,
    /// Monitor index to place the dock on (-1 = primary).
    #[serde(default = "default_monitor")]
    pub monitor: i32,
    /// Stable display name; fall back to primary while disconnected.
    #[serde(default)]
    pub monitor_name: String,
    #[serde(default = "default_overflow")]
    pub overflow_mode: String,
    #[serde(default)]
    pub reduce_transparency: bool,
    /// Glass solidity 0–100 (higher = more opaque fill; blur stays).
    #[serde(default = "default_material")]
    pub material_strength: u32,
    /// Before rev 11, the glass fill colour (hex, empty = auto). Read once by
    /// the migration into `surface_color`, then left empty.
    #[serde(default = "default_surface_tint")]
    pub surface_tint: String,
    /// The dock's fill: "auto", "wallpaper", "accent" or a "#rrggbb" colour.
    /// The "taskbar" style ignores it and takes the taskbar's colour.
    #[serde(default = "default_surface_color")]
    pub surface_color: String,
    /// Start with Windows.
    #[serde(default)]
    pub autostart: bool,
    /// Explorer right-click "Add to Booki" menu (files + folders).
    #[serde(default = "default_true")]
    pub context_menu: bool,
    /// Visual gap (CSS px) between the bar and its screen edge.
    #[serde(default = "default_edge_gap")]
    pub edge_gap: u32,
    /// When Windows auto-hides the taskbar, rise with the revealed bar so the
    /// dock/notch stay above it (Windhawk height mods included via tray HWND).
    #[serde(default = "default_true")]
    pub taskbar_follow: bool,
    /// After the auto-hide taskbar hides again, wait this many ms before the
    /// dock/notch drop back to the screen edge. Rising with a revealed bar is
    /// still immediate so they never sit under it.
    #[serde(default = "default_taskbar_settle_ms")]
    pub taskbar_settle_ms: u32,
    /// While the cursor is over the dock or notch, keep the raised position and
    /// reset the settle timer — so you can actually use Booki after revealing
    /// the taskbar.
    #[serde(default = "default_true")]
    pub taskbar_hold_while_hover: bool,
    /// UI language: "system" | "es" | "en".
    #[serde(default = "default_language")]
    pub language: String,
    /// Internal settings/migration revision (not user-facing).
    #[serde(default)]
    pub settings_rev: u32,
    /// The app version whose changelog the user has already seen. When the app
    /// updates, this differs from the running version → we show "What's new".
    #[serde(default)]
    pub seen_version: String,
    /// Whether the three first-run tip bubbles were already shown.
    #[serde(default)]
    pub onboarded: bool,
    /// Whether the Settings "start here" intro banner was dismissed.
    #[serde(default)]
    pub settings_intro_seen: bool,
    /// Name of the last dock profile applied/saved (shown with a check mark).
    #[serde(default)]
    pub last_profile: String,
    /// Switch profiles on their own: by schedule or when an external monitor
    /// is connected. Global, so applying a profile never changes them.
    #[serde(default)]
    pub profile_rules: ProfileRules,
    /// Notifications of other apps on the notch. Global, like the rules above.
    #[serde(default)]
    pub app_notices: AppNoticeRules,
    /// Set in a profile's file once Booki keeps it up to date by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_saved: bool,
    /// How a group with no icon of its own is seen: "mosaic", its first apps
    /// alike, or "lead", the first one large and the rest beside it.
    #[serde(default = "default_group_look")]
    pub group_look: String,
    /// How it opens: "panel", or "list", where pressing it, sliding to an app
    /// and letting go opens that one.
    #[serde(default = "default_group_opens")]
    pub group_opens: String,
    /// How the tucked-away dock comes back: "click" (only clicking the notch —
    /// nothing auto-reveals) or "hover" (hovering the notch, or pushing the
    /// cursor against its screen edge, brings it out).
    #[serde(default = "default_notch_trigger")]
    pub notch_trigger: String,
    /// When the tucked-away notch shows itself: "always"; "auto" (steps
    /// aside while a maximized or fullscreen app is in front, and comes back
    /// when the pointer nears it or something new happens); or "edge" (stays
    /// out of sight until the pointer nears it or something new happens).
    #[serde(default = "default_notch_visibility")]
    pub notch_visibility: String,
    /// Show Claude Code / Codex working, waiting or done on the notch, read
    /// from their local session logs (agent_activity.rs).
    #[serde(default = "default_true")]
    pub notch_agents: bool,
    /// What the notch shows live: {media, timer, battery, volume} → bool.
    #[serde(default)]
    pub notch_live: serde_json::Map<String, serde_json::Value>,
    /// What the mouse does on the dock besides pressing: each gesture → bool.
    #[serde(default)]
    pub gestures: serde_json::Map<String, serde_json::Value>,
    /// What Booki does by itself when something happens (rules.rs).
    #[serde(default)]
    pub rules: serde_json::Map<String, serde_json::Value>,
    /// Music in the notch: "brief" (a few seconds per track) or "playing"
    /// (the whole time something plays).
    #[serde(default = "default_notch_music")]
    pub notch_music: String,
    /// Milliseconds the pointer rests on the notch before it opens (hover).
    #[serde(default = "default_reveal_delay")]
    pub reveal_delay: u32,
    /// Executables the dock always steps aside for while they are in front.
    #[serde(default)]
    pub hide_for_apps: Vec<String>,
    #[serde(default)]
    pub always_games: Vec<String>,
    #[serde(default)]
    pub never_games: Vec<String>,
    /// Compact density: tighter padding/gaps for small screens.
    #[serde(default)]
    pub compact: bool,
    /// Position hotkeys: modifier+1…9 launches the Nth dock item.
    #[serde(default = "default_true")]
    pub position_hotkeys: bool,
    /// Modifier for the position hotkeys ("Alt" | "Ctrl+Alt" | "Alt+Shift").
    #[serde(default = "default_hotkey_modifier")]
    pub hotkey_modifier: String,
    /// When on (the default), clicking a pin whose app already has a window
    /// focuses that window instead of launching a new instance; with several
    /// windows the dock lists them.
    #[serde(default = "default_true")]
    pub focus_if_running: bool,
    /// Store clipboard history on disk between app restarts. Off by default for
    /// privacy; the in-session clipboard history still works either way.
    #[serde(default)]
    pub clipboard_persist: bool,
    /// Delete clipboard-history entries older than this many days.
    #[serde(default = "default_clipboard_retention_days")]
    pub clipboard_retention_days: u32,
    /// Maximum number of clipboard-history entries to keep.
    #[serde(default = "default_clipboard_history_limit")]
    pub clipboard_history_limit: u32,
    /// Local-only privacy guard: skip obvious secrets/tokens from clipboard history.
    #[serde(default = "default_clipboard_sensitive_guard")]
    pub clipboard_sensitive_guard: bool,
    /// Keep copied pictures too, not only texts.
    #[serde(default = "default_clipboard_images")]
    pub clipboard_images: bool,
    /// Denser clipboard flyout rows for long histories.
    #[serde(default)]
    pub clipboard_compact: bool,
    /// Whether Booki should be visible in screen captures / recordings.
    #[serde(default)]
    pub capture_visible: bool,
    /// Version of the plugin terms (TERMS.md) the person accepted; 0 = none.
    #[serde(default)]
    pub plugin_terms: u32,
    #[serde(default)]
    pub media_tools: MediaTools,
    /// Updates the person dismissed, as "package id@version"; a newer
    /// version of the same package shows again.
    #[serde(default)]
    pub ignored_updates: Vec<String>,
    /// A folder (OneDrive, Google Drive…) that receives a copy of these
    /// settings after every change; empty when automatic backup is off.
    #[serde(default)]
    pub backup_folder: String,
    /// Settings from older builds, read only so `migrate` can convert them
    /// and never written back.
    #[serde(flatten, skip_serializing)]
    pub legacy: Legacy,
}

/// Fields older builds wrote. Deserialized for migration, never serialized.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Legacy {
    pub notch_peek: Option<bool>,
    pub notch_edge: Option<String>,
    pub notch_style: Option<String>,
    pub multi_notch_enabled: bool,
    /// "swift", "fluid" or "none", until 2.4.
    pub motion: Option<String>,
}

fn default_hotkey_modifier() -> String {
    "Alt".into()
}

fn default_group_look() -> String {
    "mosaic".into()
}

fn default_group_opens() -> String {
    "panel".into()
}

fn default_notch_trigger() -> String {
    "click".into()
}

fn default_notch_music() -> String {
    "brief".into()
}

fn default_reveal_delay() -> u32 {
    120
}

fn default_notch_visibility() -> String {
    "auto".into()
}

fn default_overflow() -> String {
    "scroll".into()
}

impl Config {
    /// The person has not turned off that part of Booki.
    pub(crate) fn uses(&self, part: &str) -> bool {
        self.parts.get(part) != Some(&serde_json::Value::Bool(false))
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            revision: 0,
            usage_recommendations_enabled: true,
            suggest_next: true,
            weekly_review: true,
            look_for_updates: true,
            skipped_update: String::new(),
            assistant_ai: None,
            assistant_weekly: false,
            assistant_model: String::new(),
            assistant_global: false,
            ai_help: serde_json::Map::new(),
            parts: serde_json::Map::new(),
            menus: serde_json::Value::Null,
            notices: serde_json::Map::new(),
            ignored_app_suggestions: Vec::new(),
            pinned: Vec::new(),
            edge: default_edge(),
            accent: default_accent(),
            theme: default_theme(),
            color_source: default_color_source(),
            icon_size: default_icon_size(),
            magnification: false,
            zoom: default_zoom(),
            spacing: default_spacing(),
            corner_radius: default_radius(),
            app_tiles: false,
            show_labels: true,
            show_indicators: true,
            auto_hide: false,
            auto_hide_mode: default_auto_hide_mode(),
            auto_hide_delay: default_hide_delay(),
            hide_in_fullscreen: true,
            notch_position: default_notch_position(),
            notch_mode: default_notch_mode(),
            surface_style: default_surface_style(),
            glass_effect: String::new(),
            native_material: true,
            always_on_top: true,
            animations: true,
            magnify_style: default_anim(),
            springs: false,
            hotkey: String::new(),
            launcher_hotkey: default_launcher_hotkey(),
            collector_directory: String::new(),
            collector_format: String::new(),
            collector_quality: String::new(),
            monitor: default_monitor(),
            monitor_name: String::new(),
            overflow_mode: default_overflow(),
            reduce_transparency: false,
            material_strength: default_material(),
            surface_tint: default_surface_tint(),
            surface_color: default_surface_color(),
            autostart: false,
            context_menu: true,
            edge_gap: default_edge_gap(),
            taskbar_follow: true,
            taskbar_settle_ms: default_taskbar_settle_ms(),
            taskbar_hold_while_hover: true,
            language: default_language(),
            settings_rev: 0,
            legacy: Legacy::default(),
            seen_version: String::new(),
            onboarded: false,
            settings_intro_seen: false,
            last_profile: String::new(),
            profile_rules: ProfileRules::default(),
            app_notices: AppNoticeRules::default(),
            auto_saved: false,
            group_look: default_group_look(),
            group_opens: default_group_opens(),
            notch_trigger: default_notch_trigger(),
            notch_visibility: default_notch_visibility(),
            notch_agents: true,
            notch_live: serde_json::Map::new(),
            gestures: serde_json::Map::new(),
            rules: serde_json::Map::new(),
            notch_music: default_notch_music(),
            reveal_delay: default_reveal_delay(),
            hide_for_apps: Vec::new(),
            always_games: Vec::new(),
            never_games: Vec::new(),
            compact: false,
            position_hotkeys: true,
            hotkey_modifier: default_hotkey_modifier(),
            focus_if_running: true,
            clipboard_persist: false,
            clipboard_retention_days: default_clipboard_retention_days(),
            clipboard_history_limit: default_clipboard_history_limit(),
            clipboard_sensitive_guard: default_clipboard_sensitive_guard(),
            clipboard_images: default_clipboard_images(),
            clipboard_compact: false,
            capture_visible: false,
            plugin_terms: 0,
            media_tools: MediaTools::default(),
            ignored_updates: Vec::new(),
            looks: Vec::new(),
            backup_folder: String::new(),
        }
    }
}

pub(crate) fn selected_monitor() -> i32 {
    snapshot().monitor
}

#[cfg(test)]
mod tests {
    #[test]
    fn named_groups_survive_disk_reload_and_unrelated_preference_edits() {
        // Run in a fresh process so Config's cache, recovery state and dirs
        // cannot race with other tests or touch a real user's configuration.
        const MARKER: &str = "BOOKI_GROUP_ROUNDTRIP_TEST";
        if std::env::var_os(MARKER).is_some() {
            let mut cfg = super::Config {
                settings_rev: 8,
                onboarded: true,
                pinned: serde_json::from_value(serde_json::json!([
                    {"id":"empty", "name":"Projects", "kind":"group", "children":[]},
                    {"id":"single", "name":"Work", "kind":"group", "icon":"custom", "children":[
                        {"id":"app", "name":"Editor", "path":"C:/editor.exe", "args":["--safe"]}
                    ]}
                ]))
                .unwrap(),
                ..super::Config::default()
            };
            let original = serde_json::to_value(&cfg.pinned).unwrap();
            super::save(&cfg).unwrap();
            super::invalidate_cache();
            cfg = super::load();
            assert_eq!(serde_json::to_value(&cfg.pinned).unwrap(), original);
            let first = super::snapshot();
            assert!(std::sync::Arc::ptr_eq(&first, &super::snapshot()));
            cfg.theme = "light".into();
            cfg.surface_style = "glass".into();
            cfg.surface_style = "solid".into();
            super::save(&cfg).unwrap();
            assert!(!std::sync::Arc::ptr_eq(&first, &super::snapshot()));
            assert_eq!(super::snapshot().surface_style, "solid");
            assert_eq!(first.surface_style, "glass");
            super::invalidate_cache();
            assert_eq!(super::snapshot().surface_style, "solid");
            assert_eq!(
                serde_json::to_value(super::load().pinned).unwrap(),
                original
            );
            return;
        }
        let root =
            std::env::temp_dir().join(format!("booki-group-roundtrip-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "config::tests::named_groups_survive_disk_reload_and_unrelated_preference_edits",
                "--nocapture",
            ])
            .env(MARKER, "1")
            .env("BOOKI_TEST_CONFIG_DIR", root.join("Booki"))
            .status()
            .unwrap();
        let saved = root.join("Booki").join("config.json").exists();
        let _ = std::fs::remove_dir_all(root);
        assert!(status.success());
        assert!(saved, "the isolated regression test must actually execute");
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    fn widget(id: &str, w: &str) -> PinnedApp {
        serde_json::from_value(serde_json::json!({"id": id, "kind": "widget", "widget": w}))
            .unwrap()
    }
    fn names(items: &[PinnedApp]) -> Vec<String> {
        items
            .iter()
            .map(|i| i.widget.clone().unwrap_or_else(|| i.kind.clone()))
            .collect()
    }

    #[test]
    fn widgets_merge_into_system_and_focus_in_place() {
        let mut group: PinnedApp =
            serde_json::from_value(serde_json::json!({"id": "g", "kind": "group"})).unwrap();
        group.children = vec![widget("t", "tasks"), widget("k", "clock")];
        let mut timer = widget("m", "timer");
        timer.style = Some(serde_json::json!({"minutes": 25}));
        let mut tasks = group.children.remove(0);
        tasks.style = Some(serde_json::json!({"tasks": [{"text": "a"}]}));
        group.children.insert(0, tasks);
        let items = vec![
            widget("a", "cpu"),
            widget("b", "ram"),
            widget("u", "uptime"),
            widget("n", "net"),
            timer,
            group,
        ];
        let out = migrate_widgets_v9(items);
        assert_eq!(names(&out), ["system", "focus", "group"]);
        let focus = out[1].style.as_ref().unwrap();
        assert_eq!(
            (focus["minutes"].clone(), focus["tasks"][0]["text"].clone()),
            (serde_json::json!(25), serde_json::json!("a"))
        );
        assert_eq!(out[0].id, "a");
        assert_eq!(
            out[0].style.as_ref().unwrap()["metrics"],
            serde_json::json!(["cpu", "ram", "net"])
        );
        assert_eq!(names(&out[2].children), ["clock"]);
    }

    #[test]
    fn a_change_of_settings_touches_only_what_it_names() {
        let all = |cfg: &Config| serde_json::to_value(cfg).unwrap();
        let mut cfg = Config::default();
        let mut before = all(&cfg);
        store::put_on(&mut cfg, &serde_json::json!({ "iconSize": 61 })).unwrap();
        before["iconSize"] = 61.into();
        assert_eq!(all(&cfg), before);
        for wrong in [
            serde_json::json!({ "revision": 9 }),
            serde_json::json!({ "iconSize": 40, "nothingLikeThis": 1 }),
            serde_json::json!({ "iconSize": "large" }),
            serde_json::json!(3),
        ] {
            assert!(store::put_on(&mut cfg, &wrong).is_err(), "{wrong}");
            assert_eq!(all(&cfg), before, "nothing of it stays: {wrong}");
        }
    }

    #[test]
    fn old_finishes_become_a_style_and_a_fill() {
        for (old, tint, want, want_color) in [
            ("acrylic", "", "glass", "auto"),
            ("tinted", "", "glass", "#000000"),
            ("tinted", "#0b1a2a", "glass", "#0b1a2a"),
            ("mica", "", "solid", "wallpaper"),
            ("solid", "", "solid", "auto"),
        ] {
            let mut cfg = Config {
                settings_rev: 8,
                surface_style: old.into(),
                surface_tint: tint.into(),
                ..Config::default()
            };
            assert!(migrate(&mut cfg));
            assert_eq!(
                (cfg.surface_style.as_str(), cfg.surface_color.as_str()),
                (want, want_color),
                "{old}"
            );
            assert!(cfg.surface_tint.is_empty());
            assert_eq!(cfg.settings_rev, SETTINGS_REV);
            assert!(!migrate(&mut cfg));
        }
    }

    #[test]
    fn colour_sources_split_into_style_fill_and_accent_at_rev_11() {
        let rev10 = |source: &str, style: &str, tint: &str| Config {
            settings_rev: 10,
            color_source: source.into(),
            surface_style: style.into(),
            surface_tint: tint.into(),
            ..Config::default()
        };
        // "Like Windows" painted the dock like the taskbar.
        let mut cfg = rev10("windows", "glass", "#000000");
        migrate(&mut cfg);
        assert_eq!(cfg.surface_style, "ink");
        assert_eq!(cfg.material_strength, 100, "as dense as it was");
        assert_eq!(
            cfg.color_source, "windows",
            "the accent keeps following Windows"
        );
        // "Wallpaper" tinted the glass with the wallpaper.
        let mut cfg = rev10("wallpaper", "glass", "");
        migrate(&mut cfg);
        assert_eq!(
            (cfg.surface_style.as_str(), cfg.surface_color.as_str()),
            ("glass", "wallpaper")
        );
        // A hand-picked colour stays the fill.
        let mut cfg = rev10("custom", "solid", "#223344");
        migrate(&mut cfg);
        assert_eq!(
            (cfg.surface_style.as_str(), cfg.surface_color.as_str()),
            ("solid", "#223344")
        );
    }

    #[test]
    fn the_material_apart_becomes_the_style_at_rev_13() {
        for (style, effect, want) in [
            ("glass", "translucent", "glass"),
            ("glass", "mica", "solid"),
            ("clear", "", "glass"),
            ("mica", "", "solid"),
            ("glass", "acrylic", "ink"),
            ("acrylic", "", "ink"),
            ("glass", "", "glass"),
            ("solid", "mica", "solid"),
        ] {
            let mut cfg = Config {
                settings_rev: 12,
                surface_style: style.into(),
                glass_effect: effect.into(),
                ..Config::default()
            };
            assert!(migrate(&mut cfg));
            assert_eq!(cfg.surface_style, want, "{style} {effect}");
            assert!(cfg.glass_effect.is_empty());
        }
    }

    #[test]
    fn a_look_nobody_touched_is_the_new_one_and_a_chosen_one_stays() {
        let old = |change: fn(&mut Config)| {
            let mut cfg = Config {
                settings_rev: 13,
                surface_style: "glass".into(),
                spacing: 6,
                corner_radius: 12,
                ..Config::default()
            };
            change(&mut cfg);
            assert!(migrate(&mut cfg));
            (cfg.surface_style, cfg.spacing, cfg.corner_radius)
        };
        assert_eq!(old(|_| ()), ("ink".into(), 8, 17));
        assert_eq!(old(|cfg| cfg.corner_radius = 4), ("glass".into(), 6, 4));
        let blue = |cfg: &mut Config| cfg.accent = "#0000ff".into();
        assert_eq!(old(blue), ("glass".into(), 6, 12));
    }

    #[test]
    fn unknown_styles_and_fills_never_reach_disk() {
        let mut cfg = Config {
            surface_style: "Mica".into(),
            surface_color: "rainbow".into(),
            ..Config::default()
        };
        canonical_look(&mut cfg);
        assert_eq!(
            (cfg.surface_style.as_str(), cfg.surface_color.as_str()),
            ("solid", "wallpaper")
        );
        cfg.surface_style = "CLEAR".into();
        cfg.surface_color = "#AABBCC".into();
        canonical_look(&mut cfg);
        assert_eq!(
            (cfg.surface_style.as_str(), cfg.surface_color.as_str()),
            ("glass", "#aabbcc")
        );
        assert_eq!(cfg.material_strength, 12, "the clearest");
    }

    #[test]
    fn clicking_an_open_app_focuses_it_after_rev_10() {
        let mut cfg = Config {
            settings_rev: 9,
            focus_if_running: false,
            ..Config::default()
        };
        assert!(migrate(&mut cfg));
        assert!(cfg.focus_if_running);
        cfg.focus_if_running = false;
        assert!(!migrate(&mut cfg), "a later choice of off is kept");
        assert!(!cfg.focus_if_running);
    }

    #[test]
    fn one_way_to_move_and_no_switch_that_undoes_another_at_rev_16() {
        let old = |motion: &str, style: &str, delay: u32| {
            let mut cfg: Config = serde_json::from_value(serde_json::json!({
                "settingsRev": 15, "motion": motion, "magnification": true,
                "magnifyStyle": style, "revealDelay": delay,
                "looks": [{ "name": "Mine", "look": { "motion": motion, "zoom": 1.2 } }],
            }))
            .unwrap();
            assert!(migrate(&mut cfg));
            cfg
        };
        assert!(old("swift", "spring", 300).animations && old("fluid", "smooth", 300).animations);
        assert!(!old("none", "smooth", 300).animations);
        let off = old("swift", "off", 600);
        assert_eq!(
            (off.magnification, off.magnify_style.as_str()),
            (false, "smooth")
        );
        assert_eq!(
            (off.reveal_delay, old("swift", "spring", 300).reveal_delay),
            (600, 120)
        );
        assert!(old("swift", "spring", 300).magnification);
        let look = &old("swift", "smooth", 300).looks[0]["look"];
        assert_eq!(look, &serde_json::json!({ "zoom": 1.2 }));
        let kept = serde_json::to_value(off).unwrap();
        assert!(kept.get("motion").is_none());
    }

    #[test]
    fn fresh_defaults_are_already_current() {
        let mut cfg = Config::default();
        migrate(&mut cfg);
        assert_eq!(cfg.surface_style, "glass");
        assert_eq!(cfg.surface_color, "auto");
        assert!(cfg.surface_tint.is_empty());
    }

    #[test]
    fn notch_and_exception_preferences_survive_a_round_trip() {
        let value = serde_json::json!({
            "notchLive": { "media": false },
            "notchMusic": "playing",
            "revealDelay": 600,
            "hideForApps": ["obs64.exe"],
        });
        let cfg: Config = serde_json::from_value(value).unwrap();
        let back = serde_json::to_value(&cfg).unwrap();
        assert_eq!(back["notchLive"]["media"], false);
        assert_eq!(back["notchMusic"], "playing");
        assert_eq!(back["revealDelay"], 600);
        assert_eq!(back["hideForApps"][0], "obs64.exe");
    }
}
