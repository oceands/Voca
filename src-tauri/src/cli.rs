use clap::Parser;

use crate::settings::AppSettings;

#[derive(Debug, Clone, Default, Parser)]
#[command(
    name = "voca",
    version,
    about = "Open-source local-first voice dictation"
)]
pub struct CliArgs {
    /// Start minimized to the system tray without showing the main window.
    #[arg(long, visible_alias = "hidden")]
    pub start_hidden: bool,

    /// Disable the system tray / menu bar icon for this session.
    #[arg(long)]
    pub no_tray: bool,

    /// Enable verbose debug logging for this session.
    #[arg(long)]
    pub debug: bool,
}

impl CliArgs {
    pub fn parse_from_env() -> Self {
        Self::try_parse().unwrap_or_default()
    }

    pub fn effective_show_tray(&self, settings: &AppSettings) -> bool {
        !self.no_tray && settings.advanced.show_tray
    }

    pub fn effective_start_hidden(&self, settings: &AppSettings) -> bool {
        self.start_hidden || settings.advanced.start_hidden
    }

    pub fn log_level_filter(&self) -> log::LevelFilter {
        if let Ok(raw) = std::env::var("RUST_LOG") {
            match raw.trim().to_ascii_lowercase().as_str() {
                "trace" => return log::LevelFilter::Trace,
                "debug" => return log::LevelFilter::Debug,
                "warn" => return log::LevelFilter::Warn,
                "error" => return log::LevelFilter::Error,
                "off" => return log::LevelFilter::Off,
                "info" => return log::LevelFilter::Info,
                _ => return log::LevelFilter::Debug,
            }
        }
        if self.debug {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Info
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_overrides_are_runtime_only() {
        let args = CliArgs::try_parse_from(["voca", "--start-hidden", "--no-tray", "--debug"])
            .expect("valid flags");
        let settings = AppSettings::default();
        assert!(args.effective_start_hidden(&settings));
        assert!(!args.effective_show_tray(&settings));
        assert_eq!(args.log_level_filter(), log::LevelFilter::Debug);
        // Persisted settings remain untouched
        assert!(!settings.advanced.start_hidden);
        assert!(settings.advanced.show_tray);
    }

    #[test]
    fn hidden_alias_works_for_autostart() {
        let args = CliArgs::try_parse_from(["voca", "--hidden"]).expect("--hidden alias");
        assert!(args.start_hidden);
    }
}
