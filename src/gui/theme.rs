use gpui_kit::App;
use gpui_kit::component::{Theme, ThemeMode, ThemeSet, scroll::ScrollbarMode};
use std::rc::Rc;

const STUDIA_THEMES_JSON: &str = r##"{
  "name": "Studia",
  "themes": [
    {
      "is_default": true,
      "name": "Studia Light",
      "mode": "light",
      "radius": 8,
      "radius.lg": 12,
      "shadow": true,
      "colors": {
        "background": "#F5F6FA",
        "foreground": "#0F172A",
        "popover.background": "#FFFFFF",
        "popover.foreground": "#0F172A",
        "muted.background": "#ECEFF5",
        "muted.foreground": "#64748B",
        "secondary.background": "#EDF0F7",
        "secondary.hover.background": "#E2E7F2",
        "secondary.active.background": "#D6DDEA",
        "secondary.foreground": "#1E293B",
        "accent.background": "#E8ECFA",
        "accent.foreground": "#1E1B4B",
        "primary.background": "#4F46E5",
        "primary.hover.background": "#4338CA",
        "primary.active.background": "#3730A3",
        "primary.foreground": "#FFFFFF",
        "border": "#E2E6F0",
        "input.border": "#D5DBE8",
        "ring": "#6366F1",
        "caret": "#0F172A",
        "selection.background": "#6366F138",
        "drag.border": "#4F46E5",
        "drop_target.background": "#4F46E526",
        "overlay": "#0F172A33",
        "window.border": "#E2E6F0",
        "sidebar.background": "#FFFFFF",
        "sidebar.foreground": "#334155",
        "sidebar.border": "#E5E8F0",
        "sidebar.accent.background": "#EEF2FF",
        "sidebar.accent.foreground": "#3730A3",
        "sidebar.primary.background": "#4F46E5",
        "sidebar.primary.foreground": "#FFFFFF",
        "title_bar.background": "#FFFFFF",
        "title_bar.border": "#E5E8F0",
        "status_bar.background": "#FFFFFF",
        "status_bar.border": "#E5E8F0",
        "tab.background": "#00000000",
        "tab.foreground": "#64748B",
        "tab.active.background": "#FFFFFF",
        "tab.active.foreground": "#0F172A",
        "tab_bar.background": "#ECEFF5",
        "tab_bar.segmented.background": "#ECEFF5",
        "success.background": "#16A34A",
        "success.hover.background": "#15803D",
        "success.active.background": "#166534",
        "success.foreground": "#FFFFFF",
        "warning.background": "#D97706",
        "warning.hover.background": "#B45309",
        "warning.active.background": "#92400E",
        "warning.foreground": "#FFFFFF",
        "danger.background": "#DC2626",
        "danger.hover.background": "#B91C1C",
        "danger.active.background": "#991B1B",
        "danger.foreground": "#FFFFFF",
        "info.background": "#0284C7",
        "info.hover.background": "#0369A1",
        "info.active.background": "#075985",
        "info.foreground": "#FFFFFF",
        "progress.bar.background": "#4F46E5",
        "switch.background": "#CBD5E1",
        "switch.thumb.background": "#FFFFFF",
        "link": "#4F46E5",
        "link.hover": "#4338CA",
        "link.active": "#3730A3",
        "chart.1": "#818CF8",
        "chart.2": "#6366F1",
        "chart.3": "#4F46E5",
        "chart.4": "#4338CA",
        "chart.5": "#3730A3",
        "chart.grid": "#E2E8F099",
        "scrollbar.background": "#00000000",
        "scrollbar.thumb.background": "#94A3B899",
        "scrollbar.thumb.hover.background": "#64748BCC",
        "list.background": "#FFFFFF",
        "list.hover.background": "#F1F4FA",
        "list.active.background": "#EEF2FF",
        "list.active.border": "#6366F1",
        "list.highlight.foreground": "#4F46E5",
        "base.red": "#DC2626",
        "base.red.light": "#F87171",
        "base.green": "#16A34A",
        "base.green.light": "#4ADE80",
        "base.blue": "#4F46E5",
        "base.blue.light": "#818CF8",
        "base.yellow": "#D97706",
        "base.yellow.light": "#FBBF24",
        "base.magenta": "#9333EA",
        "base.magenta.light": "#C084FC",
        "base.cyan": "#0284C7",
        "base.cyan.light": "#38BDF8"
      }
    },
    {
      "is_default": true,
      "name": "Studia Dark",
      "mode": "dark",
      "radius": 8,
      "radius.lg": 12,
      "shadow": true,
      "colors": {
        "background": "#0B0E14",
        "foreground": "#F1F5F9",
        "popover.background": "#121621",
        "popover.foreground": "#F1F5F9",
        "muted.background": "#161B26",
        "muted.foreground": "#94A3B8",
        "secondary.background": "#191F2E",
        "secondary.hover.background": "#22293C",
        "secondary.active.background": "#2A3248",
        "secondary.foreground": "#E2E8F0",
        "accent.background": "#1E2538",
        "accent.foreground": "#F8FAFC",
        "primary.background": "#6366F1",
        "primary.hover.background": "#818CF8",
        "primary.active.background": "#4F46E5",
        "primary.foreground": "#FFFFFF",
        "border": "#22283A",
        "input.border": "#2B3348",
        "ring": "#818CF8",
        "caret": "#F8FAFC",
        "selection.background": "#6366F14D",
        "drag.border": "#6366F1",
        "drop_target.background": "#6366F126",
        "overlay": "#00000066",
        "window.border": "#1C2130",
        "sidebar.background": "#0E1119",
        "sidebar.foreground": "#CBD5E1",
        "sidebar.border": "#1C2130",
        "sidebar.accent.background": "#6366F124",
        "sidebar.accent.foreground": "#A5B4FC",
        "sidebar.primary.background": "#6366F1",
        "sidebar.primary.foreground": "#FFFFFF",
        "title_bar.background": "#0D1017",
        "title_bar.border": "#1C2130",
        "status_bar.background": "#0D1017",
        "status_bar.border": "#1C2130",
        "tab.background": "#00000000",
        "tab.foreground": "#94A3B8",
        "tab.active.background": "#202739",
        "tab.active.foreground": "#F8FAFC",
        "tab_bar.background": "#141925",
        "tab_bar.segmented.background": "#141925",
        "success.background": "#16A34A",
        "success.hover.background": "#22C55E",
        "success.active.background": "#15803D",
        "success.foreground": "#FFFFFF",
        "warning.background": "#D97706",
        "warning.hover.background": "#F59E0B",
        "warning.active.background": "#B45309",
        "warning.foreground": "#FFFFFF",
        "danger.background": "#DC2626",
        "danger.hover.background": "#EF4444",
        "danger.active.background": "#B91C1C",
        "danger.foreground": "#FFFFFF",
        "info.background": "#0284C7",
        "info.hover.background": "#0EA5E9",
        "info.active.background": "#0369A1",
        "info.foreground": "#FFFFFF",
        "progress.bar.background": "#6366F1",
        "switch.background": "#334155",
        "switch.thumb.background": "#FFFFFF",
        "link": "#818CF8",
        "link.hover": "#A5B4FC",
        "link.active": "#6366F1",
        "chart.1": "#A5B4FC",
        "chart.2": "#818CF8",
        "chart.3": "#6366F1",
        "chart.4": "#4F46E5",
        "chart.5": "#4338CA",
        "chart.grid": "#1E293B99",
        "scrollbar.background": "#00000000",
        "scrollbar.thumb.background": "#47556999",
        "scrollbar.thumb.hover.background": "#64748BCC",
        "list.background": "#121621",
        "list.hover.background": "#1A2030",
        "list.active.background": "#6366F124",
        "list.active.border": "#6366F1",
        "list.highlight.foreground": "#A5B4FC",
        "base.red": "#EF4444",
        "base.red.light": "#FCA5A5",
        "base.green": "#22C55E",
        "base.green.light": "#86EFAC",
        "base.blue": "#6366F1",
        "base.blue.light": "#A5B4FC",
        "base.yellow": "#F59E0B",
        "base.yellow.light": "#FDE68A",
        "base.magenta": "#A855F7",
        "base.magenta.light": "#D8B4FE",
        "base.cyan": "#0EA5E9",
        "base.cyan.light": "#7DD3FC"
      }
    }
  ]
}"##;

/// Installs Studia's bespoke Light and Dark themes and activates `dark_mode`.
pub fn install(dark_mode: bool, cx: &mut App) {
    if !cx.has_global::<Theme>() {
        Theme::change(ThemeMode::Light, None, cx);
    }

    let set: ThemeSet =
        serde_json::from_str(STUDIA_THEMES_JSON).expect("embedded Studia theme set is valid");
    let light_cfg = set
        .themes
        .iter()
        .find(|t| !t.mode.is_dark())
        .cloned()
        .expect("Studia Light theme exists");
    let dark_cfg = set
        .themes
        .iter()
        .find(|t| t.mode.is_dark())
        .cloned()
        .expect("Studia Dark theme exists");

    Theme::update(cx, |theme| {
        theme.light_theme = Rc::new(light_cfg);
        theme.dark_theme = Rc::new(dark_cfg);
        theme.scrollbar_mode = ScrollbarMode::Hover;
    });

    set_mode(dark_mode, cx);
}

/// Switches between Studia Light and Studia Dark themes cleanly.
pub fn set_mode(dark_mode: bool, cx: &mut App) {
    let mode = if dark_mode {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_theme_set_parses_both_modes() {
        let set: ThemeSet = serde_json::from_str(STUDIA_THEMES_JSON).unwrap();
        assert_eq!(set.themes.len(), 2);
        assert!(
            set.themes
                .iter()
                .any(|t| !t.mode.is_dark() && t.name == "Studia Light")
        );
        assert!(
            set.themes
                .iter()
                .any(|t| t.mode.is_dark() && t.name == "Studia Dark")
        );
    }
}
