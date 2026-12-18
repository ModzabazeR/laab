//! Reads the LAAB config file, `$XDG_CONFIG_HOME/laab/config.toml`
//! (or `~/.config/laab/config.toml`). Laab reads it once at start.

use std::path::PathBuf;
use std::sync::OnceLock;

use serde::Deserialize;

/// When the window draws its own title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decorations {
    /// Off on tiling compositors, on elsewhere.
    Auto,
    /// Always on.
    On,
    /// Always off.
    Off,
}

/// Settings from `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub decorations: Decorations,
    pub upstream_notice: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            decorations: Decorations::Auto,
            upstream_notice: true,
        }
    }
}

/// Parses config text. Never fails. A bad key logs a warning and
/// uses its default. Other keys keep their values.
pub fn parse(text: &str) -> Config {
    let mut config = Config::default();
    let table: toml::Table = match toml::from_str(text) {
        Ok(table) => table,
        Err(e) => {
            tracing::warn!("config.toml is not valid TOML, using defaults: {e}");
            return config;
        }
    };
    if let Some(value) = table.get("decorations") {
        match Decorations::deserialize(value.clone()) {
            Ok(mode) => config.decorations = mode,
            Err(e) => tracing::warn!("config.toml: decorations: {e}; using \"auto\""),
        }
    }
    if let Some(value) = table.get("upstream_notice") {
        match value.as_bool() {
            Some(flag) => config.upstream_notice = flag,
            None => tracing::warn!("config.toml: upstream_notice must be true or false; using true"),
        }
    }
    config
}

fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("laab").join("config.toml"))
}

/// The config, read once. A missing file gives the defaults.
pub fn get() -> &'static Config {
    static CONFIG: OnceLock<Config> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let Some(path) = config_path() else {
            return Config::default();
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => {
                tracing::warn!("cannot read {}: {e}; using defaults", path.display());
                Config::default()
            }
        }
    })
}

/// Whether the window draws a title bar, for the given mode and
/// `XDG_CURRENT_DESKTOP` value.
pub fn decorations_on(mode: Decorations, desktop: &str) -> bool {
    match mode {
        Decorations::On => true,
        Decorations::Off => false,
        Decorations::Auto => !desktop.split(':').any(|d| {
            matches!(
                d.to_ascii_lowercase().as_str(),
                "hyprland" | "sway" | "niri" | "i3"
            )
        }),
    }
}

/// Whether the window draws a title bar, using the config and the
/// current desktop.
pub fn decorations() -> bool {
    decorations_on(
        get().decorations,
        &std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn empty_file_gives_defaults() { let c = parse(""); assert_eq!(c.decorations, Decorations::Auto); assert!(c.upstream_notice); }
    #[test] fn reads_both_keys() { let c = parse("decorations = \"off\"\nupstream_notice = false"); assert_eq!(c.decorations, Decorations::Off); assert!(!c.upstream_notice); }
    #[test] fn unknown_value_falls_back_to_auto() { assert_eq!(parse("decorations = \"maybe\"").decorations, Decorations::Auto); }
    #[test] fn broken_toml_gives_defaults() { assert_eq!(parse("decorations = ").decorations, Decorations::Auto); }
    #[test] fn auto_hides_on_tiling() { for d in ["Hyprland", "sway", "niri", "i3", "KDE:Hyprland"] { assert!(!decorations_on(Decorations::Auto, d), "{d}"); } }
    #[test] fn auto_shows_elsewhere() { for d in ["KDE", "GNOME", "ubuntu:GNOME", ""] { assert!(decorations_on(Decorations::Auto, d), "{d}"); } }
    #[test] fn on_and_off_ignore_desktop() { assert!(decorations_on(Decorations::On, "Hyprland")); assert!(!decorations_on(Decorations::Off, "KDE")); }
}
