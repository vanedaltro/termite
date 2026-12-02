//! The opt-in built-in system command provider and the interrupt quit hint.

use serde::{Deserialize, Serialize};

use crate::{
    ActionId, CommandEntry, CommandQuery, Error, Event, Invalidation, Key, Notification, RichText,
    Session, TextSpan, TextStyle,
};

/// The provider name that system command matches report. While the provider
/// is enabled, applications cannot register a provider with this name.
pub const SYSTEM_COMMAND_PROVIDER: &str = "system";

const THEME_ENTRY_PREFIX: &str = "theme:";

/// Session options for the built-in system commands. Both are off by default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SystemCommands {
    /// Offer the Keys, Maximize or Minimize, Quit, Screenshot and Theme
    /// commands in every command query.
    #[serde(default)]
    pub provider: bool,
    /// The application action that quits. When a winning binding invokes
    /// it, the interrupt key shows a notification naming that binding
    /// instead of quitting.
    #[serde(default)]
    pub quit_action: Option<ActionId>,
}

impl SystemCommands {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register the built-in system command provider.
    pub fn with_provider(mut self) -> Self {
        self.provider = true;
        self
    }

    /// Name the action whose binding the interrupt quit hint reports.
    pub fn with_quit_action(mut self, action: ActionId) -> Self {
        self.quit_action = Some(action);
        self
    }
}

/// What an invoked command match did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandInvocation {
    /// An application entry selected its action.
    Action(ActionId),
    /// The Quit system command requested the session quit outcome.
    Quit,
    /// The Keys system command showed (`true`) or hid the help panel.
    HelpPanel(bool),
    /// Maximize presented the focused component, or Minimize restored the
    /// normal arrangement (`None`).
    Maximized(Option<Key>),
    /// The Theme system command started a query over the registered themes.
    ThemeQuery(CommandQuery),
    /// A theme entry switched to the named registered theme.
    Theme(String),
    /// The Screenshot system command captured the current frame as SVG.
    Screenshot(String),
}

impl CommandInvocation {
    /// The routed outcome equivalent to the invocation.
    pub fn event(&self) -> Event {
        match self {
            Self::Action(action) => Event::Action(*action),
            Self::Quit => Event::Quit,
            _ => Event::Updated,
        }
    }
}

fn entry(id: impl Into<String>, label: impl Into<String>, description: &str) -> CommandEntry {
    CommandEntry {
        id: id.into(),
        label: label.into(),
        description: description.into(),
        available: true,
        action: 0,
    }
}

impl Session {
    /// Configure the built-in system command provider and the interrupt quit
    /// hint. Any active command query is cancelled.
    pub fn set_system_commands(&mut self, commands: SystemCommands) -> Result<(), Error> {
        self.ensure_open()?;
        if commands.provider && self.palette.has_provider(SYSTEM_COMMAND_PROVIDER) {
            return Err(Error::InvalidCommand);
        }
        self.palette.cancel();
        self.palette.system = commands;
        Ok(())
    }

    pub fn system_commands(&self) -> Result<SystemCommands, Error> {
        self.ensure_open()?;
        Ok(self.palette.system)
    }

    /// Whether the active screen shows the system help panel.
    pub fn help_panel(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.help_panel)
    }

    /// Show or hide the system help panel on the active screen. It is docked
    /// to the right edge above the screen and shows the focused component's
    /// contextual help and the winning key bindings. It does not take input.
    pub fn set_help_panel(&mut self, shown: bool) -> Result<(), Error> {
        self.ensure_open()?;
        if self.help_panel != shown {
            self.help_panel = shown;
            self.invalidate(Invalidation::Layout);
        }
        Ok(())
    }

    /// The system entries for a query, in label order.
    pub(crate) fn system_entries(&self, text: &str) -> Vec<CommandEntry> {
        let terms = crate::palette::query_terms(text);
        let entries = if self.palette.picking_theme {
            self.themes
                .keys()
                .map(|name| entry(format!("{THEME_ENTRY_PREFIX}{name}"), name.clone(), ""))
                .collect()
        } else if self.palette.system.provider {
            let mut entries = vec![if self.help_panel {
                entry("keys", "Keys", "Hide the keys and widget help panel")
            } else {
                entry(
                    "keys",
                    "Keys",
                    "Show help for the focused widget and a summary of available keys",
                )
            }];
            if self.maximized.is_some() {
                entries.push(entry(
                    "minimize",
                    "Minimize",
                    "Minimize the widget and restore to normal size",
                ));
            } else if self.focus.is_some_and(|key| self.maximize_allowed(key)) {
                entries.push(entry("maximize", "Maximize", "Maximize the focused widget"));
            }
            entries.extend([
                entry("quit", "Quit", "Quit the application as soon as possible"),
                entry(
                    "screenshot",
                    "Screenshot",
                    "Save an SVG 'screenshot' of the current screen",
                ),
                entry("theme", "Theme", "Change the current theme"),
            ]);
            entries
        } else {
            Vec::new()
        };
        entries
            .into_iter()
            .filter(|entry| crate::palette::matches_terms(&terms, entry))
            .collect()
    }

    pub(crate) fn run_system_command(
        &mut self,
        id: &str,
    ) -> Result<Option<CommandInvocation>, Error> {
        if !self
            .palette
            .system_results
            .iter()
            .any(|entry| entry.id == id)
        {
            return Ok(None);
        }
        if let Some(name) = id.strip_prefix(THEME_ENTRY_PREFIX) {
            if !self.palette.picking_theme {
                return Ok(None);
            }
            let name = name.to_owned();
            self.switch_theme(&name)?;
            self.palette.cancel();
            return Ok(Some(CommandInvocation::Theme(name)));
        }
        let invocation = match id {
            "keys" => {
                self.set_help_panel(!self.help_panel)?;
                CommandInvocation::HelpPanel(self.help_panel)
            }
            "maximize" => {
                // The entry is a snapshot, so recheck the focused component.
                let Some(key) = self
                    .focus
                    .filter(|&key| self.maximized.is_none() && self.maximize_allowed(key))
                else {
                    return Ok(None);
                };
                CommandInvocation::Maximized(Some(self.maximize(key)?))
            }
            "minimize" => {
                self.restore_maximized()?;
                CommandInvocation::Maximized(None)
            }
            "quit" => CommandInvocation::Quit,
            "screenshot" => CommandInvocation::Screenshot(self.inspect_frame()?.snapshot_svg()),
            "theme" => {
                self.palette.cancel();
                self.palette.picking_theme = true;
                return Ok(Some(CommandInvocation::ThemeQuery(
                    self.begin_command_query("")?,
                )));
            }
            _ => return Ok(None),
        };
        self.palette.cancel();
        Ok(Some(invocation))
    }

    /// The interrupt key quits unless a winning binding invokes the
    /// configured quit action. Then it shows a notification naming the first
    /// such binding and reports an update.
    pub(crate) fn interrupt(&mut self) -> Result<Event, Error> {
        let Some(action) = self.palette.system.quit_action else {
            return Ok(Event::Quit);
        };
        let Some(binding) = self
            .key_hints()?
            .into_iter()
            .find(|binding| binding.action == action)
        else {
            return Ok(Event::Quit);
        };
        let chord = crate::chrome::chord_label(&binding.shortcut);
        let body = RichText::new(vec![
            TextSpan::plain("Press "),
            TextSpan::plain(chord).styled(TextStyle {
                bold: Some(true),
                ..TextStyle::default()
            }),
            TextSpan::plain(" to quit the app"),
        ]);
        self.notify(Notification::new(body).with_title("Do you want to quit?"))?;
        Ok(Event::Updated)
    }
}
