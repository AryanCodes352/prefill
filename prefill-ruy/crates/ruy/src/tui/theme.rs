use std::sync::atomic::{AtomicUsize, Ordering};

use ratatui::style::Style;
use ratatui::text::Span;

pub use crate::tui::palettes::{DARK_THEMES, Theme};
use crate::tui::palettes_light::LIGHT_THEMES;

static ACTIVE_THEME_IDX: AtomicUsize = AtomicUsize::new(0);

/// Returns the currently active TUI theme.
pub fn active_theme() -> &'static Theme {
    let idx = ACTIVE_THEME_IDX.load(Ordering::Relaxed);
    if let Some(t) = DARK_THEMES.get(idx) {
        t
    } else if let Some(t) = LIGHT_THEMES.get(idx.saturating_sub(DARK_THEMES.len())) {
        t
    } else {
        &DARK_THEMES[0]
    }
}

/// Returns all built-in light and dark themes.
pub fn all_themes() -> Vec<&'static Theme> {
    DARK_THEMES.iter().chain(LIGHT_THEMES.iter()).collect()
}

/// Switches the active theme by name (case-insensitive) and returns it if found.
pub fn set_theme_by_name(name: &str) -> Option<&'static Theme> {
    let needle = name.trim().to_ascii_lowercase();
    let all = all_themes();
    let idx = all
        .iter()
        .position(|t| t.name == needle || t.label.to_ascii_lowercase() == needle)?;
    ACTIVE_THEME_IDX.store(idx, Ordering::Relaxed);
    Some(all[idx])
}

/// Filters built-in themes by substring query on name, label, or `light`/`dark`.
pub fn filtered_themes(query: &str) -> Vec<&'static Theme> {
    let q = query.trim().to_ascii_lowercase();
    all_themes()
        .into_iter()
        .filter(|t| {
            q.is_empty()
                || t.name.contains(&q)
                || t.label.to_ascii_lowercase().contains(&q)
                || (q == "light" && t.is_light)
                || (q == "dark" && !t.is_light)
        })
        .collect()
}

const BRAILLE_SPIN: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Smooth 10-frame braille spinner used only while the agent is actively working.
pub fn pixel_spinner(tick: u64) -> &'static str {
    BRAILLE_SPIN[(tick as usize) % BRAILLE_SPIN.len()]
}

/// Subtle neutral streaming cursor that pulses softly without neon glare.
pub fn streaming_cursor(tick: u64) -> Span<'static> {
    let t = active_theme();
    let color = match ((tick / 2) as usize) % 4 {
        0 | 1 => t.text_secondary,
        2 => t.text_dim,
        _ => t.border_dim,
    };
    Span::styled("▎", Style::new().fg(color))
}

/// Renders a quiet keycap + muted description pair: `[key] label`.
pub fn keycap(key: &'static str, label: &'static str) -> Vec<Span<'static>> {
    let t = active_theme();
    vec![
        Span::styled(format!(" {key} "), t.keycap_style()),
        Span::styled(format!(" {label}  "), t.dim_style()),
    ]
}

/// Compact token formatter (`940`, `1.4k`, `1.2M`).
pub fn format_tokens(count: u64) -> String {
    if count >= 1_000_000 {
        format!("{:.1}M", count as f64 / 1_000_000.0)
    } else if count >= 1_000 {
        format!("{:.1}k", count as f64 / 1_000.0)
    } else {
        count.to_string()
    }
}

/// Compact duration formatter (`42ms`, `1.8s`, `1m 12s`).
pub fn format_duration(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1_000.0)
    } else {
        let secs = ms / 1_000;
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::{active_theme, all_themes, filtered_themes, set_theme_by_name};

    #[test]
    fn exposes_ten_light_and_dark_themes_and_switches_cleanly() {
        assert!(all_themes().len() >= 10);
        assert!(filtered_themes("light").len() >= 4);
        assert!(filtered_themes("dark").len() >= 6);

        let prev = active_theme().name;
        assert_eq!(set_theme_by_name("paper").map(|t| t.is_light), Some(true));
        assert_eq!(active_theme().name, "paper");
        assert!(set_theme_by_name(prev).is_some());
    }
}
