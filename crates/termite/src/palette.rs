use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{ActionId, Error, Event, Session};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommandEntry {
    pub id: String,
    pub label: String,
    pub description: String,
    pub available: bool,
    pub action: ActionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandQuery {
    pub ticket: u64,
    pub text: String,
    pub providers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandMatch {
    pub provider: String,
    pub entry: CommandEntry,
}

#[derive(Default)]
pub(crate) struct Palette {
    providers: Vec<String>,
    generation: u64,
    active: Option<CommandQuery>,
    results: BTreeMap<String, Vec<CommandEntry>>,
    pub(crate) system: crate::SystemCommands,
    /// Entries offered by the built-in system provider for the active query.
    pub(crate) system_results: Vec<CommandEntry>,
    /// Whether queries search registered themes after the Theme command.
    pub(crate) picking_theme: bool,
}

impl Palette {
    pub(crate) fn cancel(&mut self) -> bool {
        self.picking_theme = false;
        self.clear_query()
    }

    fn clear_query(&mut self) -> bool {
        self.results.clear();
        self.system_results.clear();
        self.active.take().is_some()
    }

    pub(crate) fn has_provider(&self, name: &str) -> bool {
        self.providers.iter().any(|provider| provider == name)
    }
}

/// Whether an entry contains every case-insensitive query term in its label
/// or description.
pub(crate) fn matches_terms(terms: &[String], entry: &CommandEntry) -> bool {
    let label = entry.label.to_lowercase();
    let description = entry.description.to_lowercase();
    terms
        .iter()
        .all(|term| label.contains(term) || description.contains(term))
}

pub(crate) fn query_terms(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

impl Session {
    /// Replace the registered providers in display order and cancel any active query.
    pub fn set_command_providers(&mut self, providers: Vec<String>) -> Result<(), Error> {
        self.ensure_open()?;
        let mut names = HashSet::new();
        let reserved = self.palette.system.provider;
        if providers.iter().any(|name| {
            name.trim().is_empty()
                || !names.insert(name)
                || (reserved && name == crate::SYSTEM_COMMAND_PROVIDER)
        }) {
            return Err(Error::InvalidCommand);
        }
        self.palette.cancel();
        self.palette.providers = providers;
        Ok(())
    }

    /// Start a search and return the provider requests for the host to fulfill.
    pub fn begin_command_query(&mut self, text: impl Into<String>) -> Result<CommandQuery, Error> {
        self.ensure_open()?;
        let ticket = self
            .palette
            .generation
            .checked_add(1)
            .ok_or(Error::InvalidCommand)?;
        let picking_theme = self.palette.picking_theme;
        let query = CommandQuery {
            ticket,
            text: text.into(),
            providers: if picking_theme {
                Vec::new()
            } else {
                self.palette.providers.clone()
            },
        };
        self.palette.clear_query();
        self.palette.generation = ticket;
        self.palette.system_results = self.system_entries(&query.text);
        self.palette.active = Some(query.clone());
        Ok(query)
    }

    /// Deliver results for the current ticket. Stale tickets return false without modifying results.
    pub fn publish_commands(
        &mut self,
        ticket: u64,
        provider: &str,
        entries: Vec<CommandEntry>,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        let Some(query) = &self.palette.active else {
            return Ok(false);
        };
        if query.ticket != ticket {
            return Ok(false);
        }
        if !query.providers.iter().any(|name| name == provider) {
            return Err(Error::InvalidCommand);
        }
        let mut ids = HashSet::new();
        if entries.iter().any(|entry| {
            entry.id.trim().is_empty() || entry.label.trim().is_empty() || !ids.insert(&entry.id)
        }) {
            return Err(Error::InvalidCommand);
        }
        let terms = query_terms(&query.text);
        let matches = entries
            .into_iter()
            .filter(|entry| matches_terms(&terms, entry))
            .collect();
        self.palette.results.insert(provider.into(), matches);
        Ok(true)
    }

    /// Matches in provider registration order, followed by any entries of the
    /// built-in system provider.
    pub fn command_matches(&self) -> Result<Vec<CommandMatch>, Error> {
        self.ensure_open()?;
        let providers = self
            .palette
            .active
            .as_ref()
            .map_or(&[][..], |query| &query.providers[..]);
        Ok(providers
            .iter()
            .flat_map(|provider| {
                self.palette
                    .results
                    .get(provider)
                    .into_iter()
                    .flatten()
                    .map(|entry| CommandMatch {
                        provider: provider.clone(),
                        entry: entry.clone(),
                    })
            })
            .chain(
                self.palette
                    .system_results
                    .iter()
                    .map(|entry| CommandMatch {
                        provider: crate::SYSTEM_COMMAND_PROVIDER.to_owned(),
                        entry: entry.clone(),
                    }),
            )
            .collect())
    }

    /// Consume the active query on success so one selection yields one action.
    /// A system command performs its session operation and reports
    /// [`Event::Quit`] for Quit and [`Event::Updated`] otherwise.
    pub fn invoke_command(&mut self, provider: &str, id: &str) -> Result<Option<Event>, Error> {
        Ok(self
            .run_command(provider, id)?
            .map(|invocation| invocation.event()))
    }

    /// Invoke a match and report what it did. Application entries report
    /// their action. System entries report the session operation they ran.
    pub fn run_command(
        &mut self,
        provider: &str,
        id: &str,
    ) -> Result<Option<crate::CommandInvocation>, Error> {
        self.ensure_open()?;
        if provider == crate::SYSTEM_COMMAND_PROVIDER
            && (self.palette.system.provider || self.palette.picking_theme)
        {
            return self.run_system_command(id);
        }
        let action = self
            .palette
            .results
            .get(provider)
            .and_then(|entries| {
                entries
                    .iter()
                    .find(|entry| entry.id == id && entry.available)
            })
            .map(|entry| entry.action);
        if let Some(action) = action {
            self.palette.cancel();
            Ok(Some(crate::CommandInvocation::Action(action)))
        } else {
            Ok(None)
        }
    }

    pub fn cancel_command_query(&mut self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.palette.cancel())
    }
}
