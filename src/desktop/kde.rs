//! Runs the KDE commands and queries. Programs get their arguments one by one,
//! never through a shell, and every wait has a limit.
use std::{path::PathBuf, process::Stdio, time::Duration};

use serde_json::{Value, json};
use tokio::{io::AsyncReadExt, process::Command, sync::OnceCell};

use super::{DesktopError, focus::format_wmctrl_window_id, xdg};
use crate::control::kde::{KdeCommand, KdeQuery, PAGES};

/// How long a program or KWin may take to answer.
const LIMIT: Duration = Duration::from_secs(5);
/// A window program that is still running after this has started.
const OPENED: Duration = Duration::from_millis(500);
const OUTPUT_LIMIT: u64 = 64 * 1024;
const APP_LIMIT: usize = 20;
const LIST_LIMIT: usize = 60;

/// The user's app rules, applied to what a search may reveal.
#[derive(Clone, Debug, Default)]
pub struct AppFilter {
    /// When not empty, only these desktop entry IDs are shown.
    pub allowed: Vec<String>,
    pub blocked: Vec<String>,
}

/// A command that passed every check and only has to be sent.
#[derive(Debug, PartialEq, Eq)]
pub enum KdeStep {
    OpenPage(String),
    Store(String),
    Shortcut(&'static str),
    Close(String),
    /// The window and whether it should end up maximized.
    Maximize(String, bool),
    Scheme(String),
    SchemeInUse(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum KdeOutcome {
    /// Handed over; only the screen can tell what it did.
    Sent,
    /// Read back from the system.
    Applied(String),
}

pub struct Kde {
    /// Where to look for programs; `None` uses `PATH`.
    programs: Option<PathBuf>,
    /// D-Bus address; `None` uses the session bus.
    bus: Option<String>,
    desktop: String,
    version: String,
    limit: Duration,
    modules: OnceCell<Vec<String>>,
}

impl Default for Kde {
    fn default() -> Self {
        let var = |name| std::env::var(name).unwrap_or_default();
        Self {
            programs: None,
            bus: None,
            desktop: var("XDG_CURRENT_DESKTOP"),
            version: var("KDE_SESSION_VERSION"),
            limit: LIMIT,
            modules: OnceCell::new(),
        }
    }
}

/// What a desktop without KDE support answers.
pub(crate) fn unavailable() -> DesktopError {
    refused("KDE commands are unavailable on this desktop")
}

fn refused(message: impl Into<String>) -> DesktopError {
    DesktopError::Unavailable(message.into())
}

const NO_ANSWER: &str = "did not answer in time";

fn silent(what: &str) -> DesktopError {
    DesktopError::Backend(format!("{what} {NO_ANSWER}"))
}

fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Entries are the lines starting with `*`. The list is translated, so the one
/// in use is told apart only by being the single entry ending in parentheses.
fn color_schemes(output: &str) -> (Vec<String>, Option<String>) {
    let mut names: Vec<String> = output
        .lines()
        .filter_map(|line| line.trim().strip_prefix("* "))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    let marked: Vec<usize> = (0..names.len())
        .filter(|&i| names[i].ends_with(')') && names[i].contains(" ("))
        .collect();
    let current = if let [index] = marked[..] {
        let name = names[index]
            .rsplit_once(" (")
            .map_or("", |(name, _)| name)
            .to_owned();
        names[index] = name.clone();
        Some(name)
    } else {
        None
    };
    (names, current)
}

impl Kde {
    pub fn supported(&self) -> Result<(), DesktopError> {
        if self.desktop.split(':').any(|name| name == "KDE") && self.version == "6" {
            Ok(())
        } else {
            Err(refused(
                "This needs KDE Plasma 6, which this session is not. Use the screen instead",
            ))
        }
    }

    fn program(&self, name: &str) -> Result<PathBuf, DesktopError> {
        let dirs: Vec<PathBuf> = match &self.programs {
            Some(dir) => vec![dir.clone()],
            None => std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect(),
        };
        dirs.into_iter()
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
            .ok_or_else(|| refused(format!("{name} is not installed")))
    }

    /// Run a short program and read what it prints.
    async fn capture(&self, name: &str, args: &[&str]) -> Result<String, DesktopError> {
        let mut child = Command::new(self.program(name)?)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| refused(format!("{name}: {error}")))?;
        let mut stdout = child.stdout.take().expect("piped");
        let run = async {
            let mut output = Vec::new();
            (&mut stdout)
                .take(OUTPUT_LIMIT)
                .read_to_end(&mut output)
                .await?;
            // Keep draining, or a chatty program never exits.
            tokio::io::copy(&mut stdout, &mut tokio::io::sink()).await?;
            Ok::<_, std::io::Error>((child.wait().await?, output))
        };
        let (status, output) = tokio::time::timeout(self.limit, run)
            .await
            .map_err(|_| silent(name))?
            .map_err(|error| refused(format!("{name}: {error}")))?;
        if !status.success() {
            return Err(DesktopError::Backend(format!("{name} failed: {status}")));
        }
        Ok(String::from_utf8_lossy(&output).into_owned())
    }

    /// Start a program with a window and leave it running.
    async fn open(&self, name: &str, args: &[&str]) -> Result<(), DesktopError> {
        let mut command = Command::new(self.program(name)?);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        command.process_group(0);
        let mut child = command
            .spawn()
            .map_err(|error| refused(format!("{name}: {error}")))?;
        match tokio::time::timeout(OPENED, child.wait()).await {
            // Still running, or handed over to an instance already open.
            Err(_) => Ok(()),
            Ok(Ok(status)) if status.success() => Ok(()),
            Ok(Ok(status)) => Err(DesktopError::Backend(format!("{name} failed: {status}"))),
            Ok(Err(error)) => Err(DesktopError::Backend(format!("{name}: {error}"))),
        }
    }

    /// Names of the installed System Settings modules.
    async fn modules(&self) -> Result<&[String], DesktopError> {
        self.modules
            .get_or_try_init(|| async {
                let list = self.capture("kcmshell6", &["--list"]).await?;
                Ok::<_, DesktopError>(
                    list.lines()
                        .filter_map(|line| line.split_whitespace().next())
                        .filter(|name| name.starts_with("kcm_"))
                        .map(str::to_owned)
                        .collect(),
                )
            })
            .await
            .map(Vec::as_slice)
    }

    async fn pages(&self) -> Result<Vec<(&'static str, String)>, DesktopError> {
        let modules = self.modules().await?;
        let has = |name: &str| modules.iter().any(|m| m == name);
        Ok(PAGES
            .iter()
            .filter_map(|&(page, module)| {
                // KDEDive runs on X11, so the X11 variant of a page wins.
                [format!("{module}_x11"), module.to_owned()]
                    .into_iter()
                    .find(|name| has(name))
                    .map(|name| (page, name))
            })
            .collect())
    }

    async fn schemes(&self) -> Result<(Vec<String>, Option<String>), DesktopError> {
        let output = self
            .capture("plasma-apply-colorscheme", &["--list-schemes"])
            .await?;
        let (names, current) = color_schemes(&output);
        if names.is_empty() {
            return Err(refused("Could not read the list of color schemes"));
        }
        Ok((names, current))
    }

    /// Every check that can fail before anything changes.
    pub async fn prepare(
        &self,
        command: KdeCommand,
        argument: &str,
        window: Option<&str>,
    ) -> Result<KdeStep, DesktopError> {
        // Whatever went wrong here, nothing was sent.
        self.check(command, argument, window)
            .await
            .map_err(|error| match error {
                DesktopError::Backend(message) => refused(message),
                error => error,
            })
    }

    async fn check(
        &self,
        command: KdeCommand,
        argument: &str,
        window: Option<&str>,
    ) -> Result<KdeStep, DesktopError> {
        self.supported()?;
        command
            .check_argument(argument)
            .map_err(|error| refused(error.to_string()))?;
        match command {
            KdeCommand::OpenSettings => {
                self.program("systemsettings")?;
                let pages = self.pages().await?;
                match pages.iter().find(|(page, _)| *page == argument) {
                    Some((_, module)) => Ok(KdeStep::OpenPage(module.clone())),
                    None => Err(refused(format!(
                        "That page is not installed. Available: {}",
                        pages
                            .iter()
                            .map(|(page, _)| *page)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))),
                }
            }
            KdeCommand::SearchStore => {
                self.program("plasma-discover")?;
                Ok(KdeStep::Store(argument.to_owned()))
            }
            KdeCommand::SetColorScheme => {
                let (names, current) = self.schemes().await?;
                if current.as_deref() == Some(argument) {
                    Ok(KdeStep::SchemeInUse(argument.to_owned()))
                } else if names.iter().any(|name| name == argument) {
                    Ok(KdeStep::Scheme(argument.to_owned()))
                } else {
                    Err(refused(format!(
                        "No such color scheme. Installed: {}",
                        names
                            .iter()
                            .take(LIST_LIMIT)
                            .map(|n| clean(n))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )))
                }
            }
            KdeCommand::WindowClose => {
                self.program("wmctrl")?;
                let id = window.ok_or_else(|| refused("There is no active window"))?;
                Ok(KdeStep::Close(format_wmctrl_window_id(id)))
            }
            KdeCommand::WindowMaximize | KdeCommand::WindowRestore => {
                self.program("wmctrl")?;
                let id = window.ok_or_else(|| refused("There is no active window"))?;
                Ok(KdeStep::Maximize(
                    format_wmctrl_window_id(id),
                    command == KdeCommand::WindowMaximize,
                ))
            }
            _ => {
                let name = command
                    .shortcut()
                    .ok_or_else(|| refused("Unsupported command"))?;
                if command.on_window() && window.is_none() {
                    return Err(refused("There is no active window"));
                }
                if !self.shortcut_names().await?.iter().any(|n| n == name) {
                    return Err(refused(format!("KWin has no action named {name}")));
                }
                Ok(KdeStep::Shortcut(name))
            }
        }
    }

    pub async fn run(&self, step: KdeStep) -> Result<KdeOutcome, DesktopError> {
        self.send(step).await.map_err(|error| match error {
            DesktopError::Backend(message) if message.ends_with(NO_ANSWER) => {
                DesktopError::Backend(format!("{message}; the result is uncertain"))
            }
            error => error,
        })
    }

    async fn send(&self, step: KdeStep) -> Result<KdeOutcome, DesktopError> {
        match step {
            KdeStep::OpenPage(module) => {
                self.open("systemsettings", &[&module]).await?;
            }
            KdeStep::Store(text) => {
                self.open("plasma-discover", &["--search", &text]).await?;
            }
            KdeStep::Shortcut(name) => self.invoke_shortcut(name).await?,
            KdeStep::Close(id) => {
                self.capture("wmctrl", &["-i", "-c", &id]).await?;
            }
            KdeStep::Maximize(id, on) => {
                let change = if on { "add" } else { "remove" };
                let state = format!("{change},maximized_vert,maximized_horz");
                self.capture("wmctrl", &["-i", "-r", &id, "-b", &state])
                    .await?;
            }
            KdeStep::SchemeInUse(name) => {
                return Ok(KdeOutcome::Applied(format!("{name} is already in use")));
            }
            KdeStep::Scheme(name) => {
                self.capture("plasma-apply-colorscheme", &[&name]).await?;
                if self.schemes().await?.1.as_deref() == Some(&name) {
                    return Ok(KdeOutcome::Applied(format!("Color scheme is now {name}")));
                }
            }
        }
        Ok(KdeOutcome::Sent)
    }

    pub async fn query(
        &self,
        query: KdeQuery,
        argument: &str,
        filter: AppFilter,
    ) -> Result<Value, DesktopError> {
        query
            .check_argument(argument)
            .map_err(|error| refused(error.to_string()))?;
        match query {
            KdeQuery::Applications => {
                let text = argument.to_owned();
                let desktops = self.desktop.clone();
                let search = tokio::task::spawn_blocking(move || {
                    xdg::search_applications(
                        &text,
                        &xdg::application_dirs(),
                        &desktops,
                        &filter,
                        APP_LIMIT,
                    )
                });
                // A hung network directory must not hold the request.
                let (apps, more) = tokio::time::timeout(self.limit, search)
                    .await
                    .map_err(|_| refused("The application search took too long"))?
                    .map_err(|error| refused(error.to_string()))?;
                let apps: Vec<_> = apps
                    .into_iter()
                    .map(
                        |app| json!({"id": app.id, "name": app.name, "categories": app.categories}),
                    )
                    .collect();
                Ok(json!({"applications": apps, "more": more}))
            }
            KdeQuery::SettingsPages => {
                self.supported()?;
                let pages: Vec<_> = self.pages().await?.into_iter().map(|p| p.0).collect();
                Ok(json!({
                    "pages": pages.iter().take(LIST_LIMIT).collect::<Vec<_>>(),
                    "more": pages.len() > LIST_LIMIT
                }))
            }
            KdeQuery::ColorSchemes => {
                self.supported()?;
                let (names, current) = self.schemes().await?;
                Ok(json!({
                    "schemes": names.iter().take(LIST_LIMIT).map(|n| clean(n)).collect::<Vec<_>>(),
                    "current": current.map(|n| clean(&n)),
                    "more": names.len() > LIST_LIMIT
                }))
            }
        }
    }

    #[cfg(any(feature = "tray", feature = "wayland"))]
    async fn kwin<T>(
        &self,
        method: &str,
        body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
    ) -> Result<T, DesktopError>
    where
        T: serde::de::DeserializeOwned + zbus::zvariant::Type,
    {
        let call = async {
            let builder = match &self.bus {
                Some(address) => zbus::connection::Builder::address(address.as_str()),
                None => zbus::connection::Builder::session(),
            };
            builder
                .build()
                .await?
                .call_method(
                    Some("org.kde.kglobalaccel"),
                    "/component/kwin",
                    Some("org.kde.kglobalaccel.Component"),
                    method,
                    body,
                )
                .await?
                .body()
                .deserialize::<T>()
        };
        tokio::time::timeout(self.limit, call)
            .await
            .map_err(|_| silent("KWin"))?
            .map_err(|error| refused(format!("KWin: {error}")))
    }

    #[cfg(any(feature = "tray", feature = "wayland"))]
    async fn shortcut_names(&self) -> Result<Vec<String>, DesktopError> {
        self.kwin("shortcutNames", &()).await
    }

    #[cfg(any(feature = "tray", feature = "wayland"))]
    async fn invoke_shortcut(&self, name: &str) -> Result<(), DesktopError> {
        self.kwin("invokeShortcut", &(name,)).await
    }

    #[cfg(not(any(feature = "tray", feature = "wayland")))]
    async fn shortcut_names(&self) -> Result<Vec<String>, DesktopError> {
        Err(refused("Window actions are unavailable in this build"))
    }

    #[cfg(not(any(feature = "tray", feature = "wayland")))]
    async fn invoke_shortcut(&self, _: &str) -> Result<(), DesktopError> {
        Err(refused("Window actions are unavailable in this build"))
    }
}

#[cfg(all(test, unix))]
mod tests;
