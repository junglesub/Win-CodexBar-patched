//! Self-contained "Float Bar" feature module.
//!
//! Owns the auxiliary `floatbar` Tauri window, the Tauri commands that
//! mutate it, the settings-patch surface, the startup restore hook, the
//! window-event hook, and the tray-menu glue. The rest of the desktop
//! shell only needs to call into the small public API exported here.

mod commands;
mod placement;
mod topmost_guard;
mod window;

pub use commands::*;
pub use window::FLOATBAR_LABEL;

use codexbar::settings::Settings;
use tauri::{Emitter, Manager};

/// Install the native z-order guard and reopen the floating bar on app start
/// if it was enabled previously.
///
/// Called once from `main.rs::setup` so the guard has the app handle before
/// the floatbar is shown.
pub fn install(app: &tauri::AppHandle) {
    topmost_guard::install(app);
    let persisted = Settings::load();
    if persisted.float_bar_enabled {
        // Best-effort floatbar show on startup; a show failure is logged
        // by the window layer and is non-fatal to app setup.
        let _show = window::show(app, &persisted);
    }
}

/// Handle a `WindowEvent` targeting the floatbar window. Returns `true`
/// when the event was for the floatbar (and was handled), `false`
/// otherwise so the caller can fall through to its own handling.
pub fn handle_window_event(window: &tauri::Window, event: &tauri::WindowEvent) -> bool {
    if window.label() != FLOATBAR_LABEL {
        return false;
    }
    match event {
        tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
            // Probe first (no I/O). Load style only when recovery runs.
            // Always reassert topmost on geometry change; the visibility-scoped
            // topmost_guard timer stays overlap-gated.
            let relocated = if window::is_off_all_monitors(window) {
                let style = Settings::load().float_bar_style;
                window::recover_onto_primary(window, &style)
            } else {
                window::track_move(window);
                false
            };
            if let Some(floatbar) = window.app_handle().get_webview_window(FLOATBAR_LABEL) {
                if relocated {
                    window::apply_no_activate(&floatbar);
                }
                window::apply_always_on_top(&floatbar);
            }
        }
        tauri::WindowEvent::CloseRequested { .. } => window::remember_user_geometry(window),
        tauri::WindowEvent::Destroyed => {
            topmost_guard::set_active(false);
            placement::with_tracker(placement::PlacementTracker::reset);
        }
        _ => {}
    }
    true
}

/// Toggle the floating bar from the tray menu. Persists the new state
/// and shows or hides the window accordingly.
pub fn toggle(app: &tauri::AppHandle) {
    let mut settings = Settings::load();
    settings.float_bar_enabled = !settings.float_bar_enabled;
    // Tray-toggle persists state; a save failure keeps the in-memory flag
    // consistent with the UI toggle and is non-fatal.
    let _save = settings.save();
    if settings.float_bar_enabled {
        // Best-effort show; window::show logs its own failures and the
        // toggle is fire-and-forget from the tray.
        let _show = window::show(app, &settings);
    } else {
        // Best-effort hide; a hide failure leaves the bar visible, which
        // the next toggle corrects — non-fatal.
        let _hide = window::hide(app);
    }
}

/// Bring the floating-bar window in line with persisted settings: open,
/// close, or re-apply opacity / click-through as appropriate. Used after
/// a settings patch is saved.
pub fn apply_state(app: &tauri::AppHandle, settings: &Settings) {
    let open = app.get_webview_window(FLOATBAR_LABEL).is_some();
    if settings.float_bar_enabled && !open {
        let _show = window::show(app, settings);
    } else if !settings.float_bar_enabled && open {
        let _hide = window::hide(app);
    } else if let Some(w) = app.get_webview_window(FLOATBAR_LABEL) {
        let _ensure_visible =
            window::ensure_visible_on_active_monitor(&w, &settings.float_bar_style);
        window::apply_opacity(&w, settings.float_bar_opacity);
        window::apply_click_through(&w, settings.float_bar_click_through);
        // After possible unminimize/relocate, re-assert widget interaction flags.
        window::apply_no_activate(&w);
        window::apply_always_on_top(&w);
    }
}

/// Float Bar settings fields in a single optional
/// patch. Used by `update_settings` so the bulk of float-bar plumbing
/// stays in this module rather than spread across the settings handler.
#[derive(Debug, Default)]
pub struct SettingsPatch {
    pub enabled: Option<bool>,
    pub opacity: Option<u8>,
    pub background_color: Option<String>,
    pub background_opacity: Option<u8>,
    pub scale: Option<u8>,
    pub orientation: Option<String>,
    pub style: Option<String>,
    pub click_through: Option<bool>,
    pub provider_ids: Option<Vec<String>>,
    pub dark_text: Option<bool>,
    pub show_reset_inline: Option<bool>,
    pub hide_percent_when_exhausted: Option<bool>,
    pub exhausted_clock_time: Option<bool>,
    pub exhausted_weekday_time: Option<bool>,
    pub show_cost: Option<bool>,
    pub show_weekly: Option<bool>,
    pub battery_style: Option<bool>,
    pub battery_slots: Option<Vec<String>>,
    pub battery_low_percent: Option<i32>,
    pub battery_full_percent: Option<bool>,
    pub pace_text_color: Option<bool>,
    pub pace_time_delta: Option<bool>,
    pub show_remaining: Option<bool>,
    pub use_provider_order: Option<bool>,
}

impl SettingsPatch {
    pub fn is_empty(&self) -> bool {
        self.enabled.is_none()
            && self.opacity.is_none()
            && self.background_color.is_none()
            && self.background_opacity.is_none()
            && self.scale.is_none()
            && self.orientation.is_none()
            && self.style.is_none()
            && self.click_through.is_none()
            && self.provider_ids.is_none()
            && self.dark_text.is_none()
            && self.show_reset_inline.is_none()
            && self.hide_percent_when_exhausted.is_none()
            && self.exhausted_clock_time.is_none()
            && self.exhausted_weekday_time.is_none()
            && self.show_cost.is_none()
            && self.show_weekly.is_none()
            && self.battery_style.is_none()
            && self.battery_slots.is_none()
            && self.battery_low_percent.is_none()
            && self.battery_full_percent.is_none()
            && self.pace_text_color.is_none()
            && self.pace_time_delta.is_none()
            && self.show_remaining.is_none()
            && self.use_provider_order.is_none()
    }

    /// Apply this patch to a mutable `Settings`. Values are clamped and
    /// normalized before assignment to keep the on-disk state safe.
    pub fn apply(&self, settings: &mut Settings) {
        if let Some(v) = self.enabled {
            settings.float_bar_enabled = v;
        }
        if let Some(v) = self.opacity {
            settings.float_bar_opacity = codexbar::settings::clamp_float_bar_opacity(v);
        }
        if let Some(v) = &self.background_color {
            settings.float_bar_background_color =
                codexbar::settings::normalize_float_bar_background_color(v);
        }
        if let Some(v) = self.background_opacity {
            settings.float_bar_background_opacity =
                codexbar::settings::clamp_float_bar_background_opacity(v);
        }
        if let Some(v) = self.scale {
            settings.float_bar_scale = codexbar::settings::clamp_float_bar_scale(v);
        }
        if let Some(v) = &self.orientation {
            settings.float_bar_orientation = codexbar::settings::normalize_float_bar_orientation(v);
        }
        if let Some(v) = &self.style {
            settings.float_bar_style = codexbar::settings::normalize_float_bar_style(v);
        }
        if let Some(v) = self.click_through {
            settings.float_bar_click_through = v;
        }
        if let Some(v) = &self.provider_ids {
            settings.float_bar_provider_ids = v.clone();
        }
        if let Some(v) = self.dark_text {
            settings.float_bar_dark_text = v;
        }
        if let Some(v) = self.show_reset_inline {
            settings.float_bar_show_reset_inline = v;
        }
        if let Some(v) = self.hide_percent_when_exhausted {
            settings.float_bar_hide_percent_when_exhausted = v;
        }
        if let Some(v) = self.exhausted_clock_time {
            settings.float_bar_exhausted_clock_time = v;
        }
        if let Some(v) = self.exhausted_weekday_time {
            settings.float_bar_exhausted_weekday_time = v;
        }
        if let Some(v) = self.show_cost {
            settings.float_bar_show_cost = v;
        }
        if let Some(v) = self.show_weekly {
            settings.float_bar_show_weekly = v;
        }
        if let Some(v) = self.battery_style {
            settings.float_bar_battery_style = v;
        }
        if let Some(v) = &self.battery_slots {
            settings.float_bar_battery_slots = v.clone();
        }
        if let Some(v) = self.battery_low_percent {
            settings.float_bar_battery_low_percent =
                codexbar::settings::clamp_float_bar_battery_low_percent(v);
        }
        if let Some(v) = self.battery_full_percent {
            settings.float_bar_battery_full_percent = v;
        }
        if let Some(v) = self.pace_text_color {
            settings.float_bar_pace_text_color = v;
        }
        if let Some(v) = self.pace_time_delta {
            settings.float_bar_pace_time_delta = v;
        }
        if let Some(v) = self.show_remaining {
            settings.float_bar_show_remaining = v;
        }
        if let Some(v) = self.use_provider_order {
            settings.float_bar_use_provider_order = v;
        }
    }
}

/// React to a saved settings patch: emit the live-config event and bring
/// the window in line. No-op when nothing in the patch was float-bar
/// related.
pub fn after_settings_saved(
    app: &tauri::AppHandle,
    patch: &SettingsPatch,
    settings: &Settings,
    notify_live_config: bool,
) {
    if notify_live_config || !patch.is_empty() {
        notify_settings_changed(app);
    }
    if !patch.is_empty() {
        apply_state(app, settings);
    }
}

pub fn notify_settings_changed(app: &tauri::AppHandle) {
    let _ = app.emit(crate::events::FLOAT_BAR_CONFIG_CHANGED, ());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_patch_is_empty_by_default() {
        assert!(SettingsPatch::default().is_empty());
    }

    #[test]
    fn settings_patch_apply_only_writes_present_fields() {
        let mut s = Settings {
            float_bar_enabled: false,
            float_bar_opacity: 80,
            float_bar_scale: 100,
            float_bar_orientation: "horizontal".into(),
            float_bar_style: "floating".into(),
            float_bar_dark_text: false,
            float_bar_show_reset_inline: false,
            float_bar_hide_percent_when_exhausted: false,
            float_bar_exhausted_clock_time: false,
            float_bar_exhausted_weekday_time: false,
            ..Settings::default()
        };

        let patch = SettingsPatch {
            enabled: Some(true),
            opacity: Some(45),
            scale: Some(135),
            style: Some("taskbar".into()),
            dark_text: Some(true),
            show_reset_inline: Some(true),
            show_weekly: Some(true),
            hide_percent_when_exhausted: Some(true),
            exhausted_clock_time: Some(true),
            exhausted_weekday_time: Some(true),
            ..SettingsPatch::default()
        };
        patch.apply(&mut s);
        assert!(s.float_bar_enabled);
        assert_eq!(s.float_bar_opacity, 45);
        assert_eq!(s.float_bar_scale, 135);
        assert_eq!(s.float_bar_style, "taskbar");
        assert!(s.float_bar_dark_text);
        assert!(s.float_bar_show_reset_inline);
        assert!(s.float_bar_show_weekly);
        assert!(s.float_bar_hide_percent_when_exhausted);
        assert!(s.float_bar_exhausted_clock_time);
        assert!(s.float_bar_exhausted_weekday_time);
        // Orientation untouched by the patch.
        assert_eq!(s.float_bar_orientation, "horizontal");
    }

    #[test]
    fn settings_patch_clamps_and_normalizes_on_apply() {
        let mut s = Settings::default();
        let patch = SettingsPatch {
            opacity: Some(250),
            scale: Some(250),
            orientation: Some("diagonal".into()),
            style: Some("glass".into()),
            ..SettingsPatch::default()
        };
        patch.apply(&mut s);
        assert_eq!(s.float_bar_opacity, 100);
        assert_eq!(s.float_bar_scale, 200);
        assert_eq!(s.float_bar_orientation, "horizontal");
        assert_eq!(s.float_bar_style, "floating");
    }

    #[test]
    fn background_patch_is_not_empty_and_clamps_on_apply() {
        let patch = SettingsPatch {
            background_color: Some("#12abEF".into()),
            background_opacity: Some(255),
            ..SettingsPatch::default()
        };
        assert!(!patch.is_empty());

        let mut s = Settings {
            float_bar_background_color: "#ABCDEF".into(),
            float_bar_background_opacity: 42,
            ..Settings::default()
        };
        let original_enabled = s.float_bar_enabled;
        let original_style = s.float_bar_style.clone();

        patch.apply(&mut s);
        assert_eq!(s.float_bar_background_color, "#12ABEF");
        assert_eq!(s.float_bar_background_opacity, 100);
        // Unrelated fields are untouched.
        assert_eq!(s.float_bar_enabled, original_enabled);
        assert_eq!(s.float_bar_style, original_style);
    }

    #[test]
    fn show_remaining_patch_is_not_empty_and_writes_only_that_field() {
        let patch = SettingsPatch {
            show_remaining: Some(true),
            ..SettingsPatch::default()
        };
        assert!(!patch.is_empty());

        let mut s = Settings::default();
        assert!(!s.float_bar_show_remaining);
        patch.apply(&mut s);
        assert!(s.float_bar_show_remaining);
        // The neighbouring display flag is untouched by the patch.
        assert!(!s.float_bar_battery_style);
    }

    #[test]
    fn battery_slots_patch_is_not_empty_and_writes_only_that_field() {
        let patch = SettingsPatch {
            battery_slots: Some(vec!["weekly".into(), "fallback".into()]),
            ..SettingsPatch::default()
        };
        assert!(!patch.is_empty());

        let mut s = Settings::default();
        assert!(s.float_bar_battery_slots.is_empty());
        patch.apply(&mut s);
        assert_eq!(s.float_bar_battery_slots, ["weekly", "fallback"]);
        assert!(!s.float_bar_battery_style);
    }

    #[test]
    fn use_provider_order_patch_is_not_empty_and_writes_only_that_field() {
        let patch = SettingsPatch {
            use_provider_order: Some(true),
            ..SettingsPatch::default()
        };
        assert!(!patch.is_empty());

        let mut s = Settings::default();
        assert!(!s.float_bar_use_provider_order);
        patch.apply(&mut s);
        assert!(s.float_bar_use_provider_order);
        // The neighbouring display flag is untouched by the patch.
        assert!(!s.float_bar_show_remaining);
    }

    #[test]
    fn empty_patch_leaves_settings_unchanged() {
        let original = Settings::default();
        let mut s = Settings::default();
        SettingsPatch::default().apply(&mut s);
        assert_eq!(s.float_bar_enabled, original.float_bar_enabled);
        assert_eq!(s.float_bar_opacity, original.float_bar_opacity);
        assert_eq!(s.float_bar_scale, original.float_bar_scale);
        assert_eq!(s.float_bar_orientation, original.float_bar_orientation);
        assert_eq!(s.float_bar_style, original.float_bar_style);
        assert_eq!(s.float_bar_dark_text, original.float_bar_dark_text);
        assert_eq!(
            s.float_bar_show_reset_inline,
            original.float_bar_show_reset_inline
        );
        assert_eq!(
            s.float_bar_hide_percent_when_exhausted,
            original.float_bar_hide_percent_when_exhausted
        );
        assert_eq!(
            s.float_bar_exhausted_clock_time,
            original.float_bar_exhausted_clock_time
        );
        assert_eq!(
            s.float_bar_exhausted_weekday_time,
            original.float_bar_exhausted_weekday_time
        );
        assert_eq!(
            s.float_bar_background_color,
            original.float_bar_background_color
        );
        assert_eq!(
            s.float_bar_background_opacity,
            original.float_bar_background_opacity
        );
    }
}
