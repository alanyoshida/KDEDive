//! The closed list of KDE commands and queries. Everything a command may do,
//! and how much confirmation it needs, is declared here and nowhere else.
use serde::{Deserialize, Serialize};

use super::ControlError;
use super::gate::RiskBand;

/// Longest argument a command or query accepts.
pub const ARGUMENT_LIMIT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KdeCommand {
    OpenSettings,
    WindowMinimize,
    WindowMaximize,
    WindowRestore,
    WindowTileLeft,
    WindowTileRight,
    WindowClose,
    Overview,
    ShowDesktop,
    DesktopNext,
    DesktopPrevious,
    SetColorScheme,
    SearchStore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KdeQuery {
    SettingsPages,
    ColorSchemes,
    Applications,
}

/// Friendly page names and their System Settings modules.
pub const PAGES: &[(&str, &str)] = &[
    ("window_behavior", "kcm_kwinoptions"),
    ("window_rules", "kcm_kwinrules"),
    ("window_decorations", "kcm_kwindecoration"),
    ("task_switcher", "kcm_kwintabbox"),
    ("desktop_effects", "kcm_kwin_effects"),
    ("virtual_desktops", "kcm_kwin_virtualdesktops"),
    ("screen_edges", "kcm_kwinscreenedges"),
    ("animations", "kcm_animations"),
    ("global_theme", "kcm_lookandfeel"),
    ("colors", "kcm_colors"),
    ("icons", "kcm_icons"),
    ("fonts", "kcm_fonts"),
    ("cursor", "kcm_cursortheme"),
    ("wallpaper", "kcm_wallpaper"),
    ("display", "kcm_kscreen"),
    ("night_light", "kcm_nightlight"),
    ("accessibility", "kcm_access"),
    ("sound", "kcm_pulseaudio"),
    ("notifications", "kcm_notifications"),
    ("mouse", "kcm_mouse"),
    ("touchpad", "kcm_touchpad"),
    ("keyboard", "kcm_keyboard"),
    ("shortcuts", "kcm_keys"),
    ("bluetooth", "kcm_bluetooth"),
    ("network", "kcm_networkmanagement"),
    ("power", "kcm_powerdevilprofilesconfig"),
    ("screen_lock", "kcm_screenlocker"),
    ("default_apps", "kcm_componentchooser"),
    ("file_associations", "kcm_filetypes"),
    ("autostart", "kcm_autostart"),
    ("region_language", "kcm_regionandlang"),
    ("date_time", "kcm_clock"),
    ("printers", "kcm_printer_manager"),
    ("users", "kcm_users"),
];

impl KdeCommand {
    pub const ALL: [Self; 13] = [
        Self::OpenSettings,
        Self::WindowMinimize,
        Self::WindowMaximize,
        Self::WindowRestore,
        Self::WindowTileLeft,
        Self::WindowTileRight,
        Self::WindowClose,
        Self::Overview,
        Self::ShowDesktop,
        Self::DesktopNext,
        Self::DesktopPrevious,
        Self::SetColorScheme,
        Self::SearchStore,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::OpenSettings => "open_settings",
            Self::WindowMinimize => "window_minimize",
            Self::WindowMaximize => "window_maximize",
            Self::WindowRestore => "window_restore",
            Self::WindowTileLeft => "window_tile_left",
            Self::WindowTileRight => "window_tile_right",
            Self::WindowClose => "window_close",
            Self::Overview => "overview",
            Self::ShowDesktop => "show_desktop",
            Self::DesktopNext => "desktop_next",
            Self::DesktopPrevious => "desktop_previous",
            Self::SetColorScheme => "set_color_scheme",
            Self::SearchStore => "search_store",
        }
    }

    // No wildcard here or below: a new command must say what it risks.
    pub(super) const fn risk(self) -> Option<RiskBand> {
        match self {
            Self::WindowClose => Some(RiskBand::HighImpact),
            Self::SetColorScheme => Some(RiskBand::RoutineEdit),
            Self::OpenSettings
            | Self::WindowMinimize
            | Self::WindowMaximize
            | Self::WindowRestore
            | Self::WindowTileLeft
            | Self::WindowTileRight
            | Self::Overview
            | Self::ShowDesktop
            | Self::DesktopNext
            | Self::DesktopPrevious
            | Self::SearchStore => None,
        }
    }

    /// Confirmed in every permission mode.
    pub const fn always_confirms(self) -> bool {
        match self {
            Self::WindowClose => true,
            Self::OpenSettings
            | Self::WindowMinimize
            | Self::WindowMaximize
            | Self::WindowRestore
            | Self::WindowTileLeft
            | Self::WindowTileRight
            | Self::Overview
            | Self::ShowDesktop
            | Self::DesktopNext
            | Self::DesktopPrevious
            | Self::SetColorScheme
            | Self::SearchStore => false,
        }
    }

    /// The program the user's app rules see; `None` means the active window.
    pub const fn application(self) -> Option<&'static str> {
        match self {
            Self::OpenSettings | Self::SetColorScheme => Some("systemsettings"),
            Self::SearchStore => Some("org.kde.discover"),
            Self::WindowMinimize
            | Self::WindowMaximize
            | Self::WindowRestore
            | Self::WindowTileLeft
            | Self::WindowTileRight
            | Self::WindowClose
            | Self::Overview
            | Self::ShowDesktop
            | Self::DesktopNext
            | Self::DesktopPrevious => None,
        }
    }

    /// Acts on the window that has the focus.
    pub const fn on_window(self) -> bool {
        matches!(
            self,
            Self::WindowMinimize
                | Self::WindowMaximize
                | Self::WindowRestore
                | Self::WindowTileLeft
                | Self::WindowTileRight
                | Self::WindowClose
        )
    }

    /// The KWin global shortcut that performs it.
    pub const fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::WindowMinimize => Some("Window Minimize"),
            Self::WindowTileLeft => Some("Window Quick Tile Left"),
            Self::WindowTileRight => Some("Window Quick Tile Right"),
            Self::Overview => Some("Overview"),
            Self::ShowDesktop => Some("Show Desktop"),
            Self::DesktopNext => Some("Switch to Next Desktop"),
            Self::DesktopPrevious => Some("Switch to Previous Desktop"),
            // KWin's maximize shortcut toggles; these two name the state they want.
            Self::WindowMaximize
            | Self::WindowRestore
            | Self::OpenSettings
            | Self::WindowClose
            | Self::SetColorScheme
            | Self::SearchStore => None,
        }
    }

    pub fn check_argument(self, argument: &str) -> Result<(), ControlError> {
        match self {
            Self::OpenSettings => {
                clean(argument)?;
                if PAGES.iter().any(|(page, _)| *page == argument) {
                    return Ok(());
                }
                let pages: Vec<_> = PAGES.iter().map(|(page, _)| *page).collect();
                Err(invalid(format!("Pages are: {}", pages.join(", "))))
            }
            Self::SetColorScheme | Self::SearchStore => clean(argument),
            Self::WindowMinimize
            | Self::WindowMaximize
            | Self::WindowRestore
            | Self::WindowTileLeft
            | Self::WindowTileRight
            | Self::WindowClose
            | Self::Overview
            | Self::ShowDesktop
            | Self::DesktopNext
            | Self::DesktopPrevious => {
                if argument.is_empty() {
                    Ok(())
                } else {
                    Err(invalid(format!("{} takes no argument", self.name())))
                }
            }
        }
    }
}

impl KdeQuery {
    pub fn check_argument(self, argument: &str) -> Result<(), ControlError> {
        match self {
            Self::Applications => clean(argument),
            Self::SettingsPages | Self::ColorSchemes if argument.is_empty() => Ok(()),
            Self::SettingsPages | Self::ColorSchemes => {
                Err(invalid("This query takes no argument".into()))
            }
        }
    }
}

fn invalid(message: String) -> ControlError {
    ControlError::InvalidRequest(message)
}

/// A value that may be handed to a program as one argument.
fn clean(argument: &str) -> Result<(), ControlError> {
    if argument.trim().is_empty()
        || argument.trim_start().starts_with('-')
        || argument.chars().any(char::is_control)
        || argument.chars().count() > ARGUMENT_LIMIT
    {
        return Err(invalid(format!(
            "Expected 1 to {ARGUMENT_LIMIT} plain characters, not starting with '-'"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use KdeCommand as C;

    #[test]
    fn arguments_are_checked_before_anything_runs() {
        for bad in [
            "",
            " ",
            "-x",
            " --y",
            "a\nb",
            &"a".repeat(ARGUMENT_LIMIT + 1),
        ] {
            assert!(C::SearchStore.check_argument(bad).is_err(), "{bad:?}");
            assert!(C::SetColorScheme.check_argument(bad).is_err(), "{bad:?}");
            assert!(
                KdeQuery::Applications.check_argument(bad).is_err(),
                "{bad:?}"
            );
        }
        assert!(C::SearchStore.check_argument("Inkscape").is_ok());
        assert!(C::OpenSettings.check_argument("colors").is_ok());
        assert!(C::OpenSettings.check_argument("kcm_colors").is_err());
        assert!(C::WindowClose.check_argument("x").is_err());
        assert!(C::WindowClose.check_argument("").is_ok());
        assert!(KdeQuery::ColorSchemes.check_argument("x").is_err());
    }

    #[test]
    fn unknown_names_are_not_commands_and_every_name_round_trips() {
        let parse = |name: &str| serde_json::from_value::<C>(name.into());
        assert!(parse("shutdown").is_err());
        for command in C::ALL {
            assert_eq!(parse(command.name()).unwrap(), command);
        }
    }

    #[test]
    fn risk_and_targets_follow_the_design_table() {
        for command in C::ALL {
            let (risk, app, window) = match command {
                C::OpenSettings => (None, Some("systemsettings"), false),
                C::SetColorScheme => (Some(RiskBand::RoutineEdit), Some("systemsettings"), false),
                C::SearchStore => (None, Some("org.kde.discover"), false),
                C::WindowClose => (Some(RiskBand::HighImpact), None, true),
                C::WindowMinimize
                | C::WindowMaximize
                | C::WindowRestore
                | C::WindowTileLeft
                | C::WindowTileRight => (None, None, true),
                C::Overview | C::ShowDesktop | C::DesktopNext | C::DesktopPrevious => {
                    (None, None, false)
                }
            };
            assert_eq!(command.risk(), risk, "{command:?}");
            assert_eq!(command.application(), app, "{command:?}");
            assert_eq!(command.on_window(), window, "{command:?}");
            assert_eq!(command.always_confirms(), command == C::WindowClose);
        }
    }
}
