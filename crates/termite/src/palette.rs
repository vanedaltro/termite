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
}

impl Palette {
    pub(crate) fn cancel(&mut self) -> bool {
        self.results.clear();
        self.active.take().is_some()
    }
}

impl Session {
    /// Replace the registered providers in display order and cancel any active query.
    pub fn set_command_providers(&mut self, providers: Vec<String>) -> Result<(), Error> {
        self.ensure_open()?;
        let mut names = HashSet::new();
        if providers
            .iter()
            .any(|name| name.trim().is_empty() || !names.insert(name))
        {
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
        let query = CommandQuery {
            ticket,
            text: text.into(),
            providers: self.palette.providers.clone(),
        };
        self.palette.cancel();
        self.palette.generation = ticket;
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
        let terms: Vec<_> = query
            .text
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let matches = entries
            .into_iter()
            .filter(|entry| {
                let label = entry.label.to_lowercase();
                let description = entry.description.to_lowercase();
                terms
                    .iter()
                    .all(|term| label.contains(term) || description.contains(term))
            })
            .collect();
        self.palette.results.insert(provider.into(), matches);
        Ok(true)
    }

    pub fn command_matches(&self) -> Result<Vec<CommandMatch>, Error> {
        self.ensure_open()?;
        Ok(self
            .palette
            .providers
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
            .collect())
    }

    /// Consume the active query on success so one selection yields one action.
    pub fn invoke_command(&mut self, provider: &str, id: &str) -> Result<Option<Event>, Error> {
        self.ensure_open()?;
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
            Ok(Some(Event::Action(action)))
        } else {
            Ok(None)
        }
    }

    pub fn cancel_command_query(&mut self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.palette.cancel())
    }
}
