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

/// How a command query selects and orders provider entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandMatchMode {
    /// Every whitespace-separated term must appear, ignoring case, in the label or
    /// description. Matches keep provider and entry order.
    #[default]
    Terms,
    /// The trimmed query characters must appear in order, ignoring case, in the label.
    /// Matches are ranked by descending score and report the matched offsets. An empty
    /// query keeps every entry in provider and entry order.
    Fuzzy,
}

impl CommandMatchMode {
    fn is_terms(&self) -> bool {
        *self == Self::Terms
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandQuery {
    pub ticket: u64,
    pub text: String,
    pub providers: Vec<String>,
    #[serde(skip_serializing_if = "CommandMatchMode::is_terms")]
    pub mode: CommandMatchMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandMatch {
    pub provider: String,
    pub entry: CommandEntry,
    /// Matched character offsets in the lowercase label, present for fuzzy queries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offsets: Option<Vec<usize>>,
}

struct Ranked {
    entry: CommandEntry,
    score: f64,
    offsets: Option<Vec<usize>>,
}

#[derive(Default)]
pub(crate) struct Palette {
    providers: Vec<String>,
    generation: u64,
    active: Option<CommandQuery>,
    results: BTreeMap<String, Vec<Ranked>>,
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
        self.begin_command_query_with(text, CommandMatchMode::Terms)
    }

    /// Start a search that selects and orders the published entries with `mode`.
    pub fn begin_command_query_with(
        &mut self,
        text: impl Into<String>,
        mode: CommandMatchMode,
    ) -> Result<CommandQuery, Error> {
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
            mode,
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
        let matches = match query.mode {
            CommandMatchMode::Terms => {
                let terms: Vec<_> = query
                    .text
                    .split_whitespace()
                    .map(str::to_lowercase)
                    .collect();
                entries
                    .into_iter()
                    .filter(|entry| {
                        let label = entry.label.to_lowercase();
                        let description = entry.description.to_lowercase();
                        terms
                            .iter()
                            .all(|term| label.contains(term) || description.contains(term))
                    })
                    .map(|entry| Ranked {
                        entry,
                        score: 0.0,
                        offsets: None,
                    })
                    .collect()
            }
            CommandMatchMode::Fuzzy => {
                let text = query.text.trim();
                entries
                    .into_iter()
                    .filter_map(|entry| {
                        let (score, offsets) = if text.is_empty() {
                            (0.0, Vec::new())
                        } else {
                            fuzzy_match(text, &entry.label)?
                        };
                        Some(Ranked {
                            entry,
                            score,
                            offsets: Some(offsets),
                        })
                    })
                    .collect()
            }
        };
        self.palette.results.insert(provider.into(), matches);
        Ok(true)
    }

    /// Return the matches in provider and entry order, ranked by descending score
    /// for a fuzzy query.
    pub fn command_matches(&self) -> Result<Vec<CommandMatch>, Error> {
        self.ensure_open()?;
        let mut ranked: Vec<_> = self
            .palette
            .providers
            .iter()
            .flat_map(|provider| {
                self.palette
                    .results
                    .get(provider)
                    .into_iter()
                    .flatten()
                    .map(move |ranked| (provider, ranked))
            })
            .collect();
        // A stable sort keeps provider and entry order among equal scores.
        ranked.sort_by(|(_, left), (_, right)| right.score.total_cmp(&left.score));
        Ok(ranked
            .into_iter()
            .map(|(provider, ranked)| CommandMatch {
                provider: provider.clone(),
                entry: ranked.entry.clone(),
                offsets: ranked.offsets.clone(),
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
                    .map(|ranked| &ranked.entry)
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

/// Score `candidate` against a nonempty `query` like the pinned Textual matcher.
///
/// Returns `None` unless every query character appears in order, ignoring case.
/// Otherwise returns the best score with its character offsets into the lowercase
/// candidate. Among equal scores the lexicographically first offsets win, which is
/// the order in which Textual enumerates them.
pub fn fuzzy_match(query: &str, candidate: &str) -> Option<(f64, Vec<usize>)> {
    let query: Vec<char> = query.to_lowercase().chars().collect();
    let candidate: Vec<char> = candidate.to_lowercase().chars().collect();
    let count = query.len();
    if count == 0 {
        return None;
    }
    let word = |character: char| character.is_alphanumeric() || character == '_';
    let first: Vec<bool> = candidate
        .iter()
        .enumerate()
        .map(|(index, &character)| word(character) && (index == 0 || !word(candidate[index - 1])))
        .collect();
    let score = |offsets: &[usize]| {
        let starts = offsets.iter().filter(|&&offset| first[offset]).count();
        let groups = 1 + offsets
            .windows(2)
            .filter(|pair| pair[1] != pair[0] + 1)
            .count();
        let normalized = (count - (groups - 1)) as f64 / count as f64;
        (count + starts) as f64 * (1.0 + normalized * normalized)
    };
    if let Some(start) = candidate
        .windows(count)
        .position(|window| window == query.as_slice())
    {
        let offsets: Vec<usize> = (start..start + count).collect();
        let boost = if candidate == query { 2.0 } else { 1.5 };
        return Some((score(&offsets) * boost, offsets));
    }
    // Candidate positions per query character, bounded as in the pinned matcher.
    let mut letters: Vec<Vec<usize>> = Vec::with_capacity(count);
    let mut position = 0;
    for (offset, letter) in query.iter().enumerate() {
        let last_index = candidate.len() as isize - offset as isize;
        let mut positions = Vec::new();
        let mut index = position;
        while let Some(location) =
            (index..candidate.len()).find(|&location| candidate[location] == *letter)
        {
            positions.push(location);
            index = location + 1;
            if index as isize >= last_index {
                break;
            }
        }
        position = *positions.first()? + 1;
        letters.push(positions);
    }
    // best[i][j][g] holds the most word starts for query[i..] beginning at
    // letters[i][j] in g + 1 groups, with the earliest next position reaching it.
    type Groups = Vec<Option<(usize, usize)>>;
    let mut best: Vec<Vec<Groups>> = vec![Vec::new(); count];
    for index in (0..count).rev() {
        let states = letters[index]
            .iter()
            .map(|&location| {
                let mut groups = vec![None; count - index];
                let starts = usize::from(first[location]);
                if index + 1 == count {
                    groups[0] = Some((starts, 0));
                    return groups;
                }
                for (next, &following) in letters[index + 1].iter().enumerate() {
                    if following <= location {
                        continue;
                    }
                    let split = usize::from(following != location + 1);
                    for (rest, entry) in best[index + 1][next].iter().enumerate() {
                        let Some((rest_starts, _)) = entry else {
                            continue;
                        };
                        let total = starts + rest_starts;
                        let slot = &mut groups[rest + split];
                        if slot.is_none_or(|(current, _)| total > current) {
                            *slot = Some((total, next));
                        }
                    }
                }
                groups
            })
            .collect();
        best[index] = states;
    }
    let rebuild = |mut position: usize, mut group: usize| {
        let mut offsets = Vec::with_capacity(count);
        for index in 0..count {
            let location = letters[index][position];
            offsets.push(location);
            if index + 1 < count {
                let (_, next) = best[index][position][group].expect("reachable state");
                group -= usize::from(letters[index + 1][next] != location + 1);
                position = next;
            }
        }
        offsets
    };
    let mut winner: Option<(f64, Vec<usize>)> = None;
    for (position, groups) in best[0].iter().enumerate() {
        for (group, state) in groups.iter().enumerate() {
            if state.is_none() {
                continue;
            }
            let offsets = rebuild(position, group);
            let value = score(&offsets);
            let better = winner.as_ref().is_none_or(|(current, existing)| {
                value > *current || (value == *current && offsets < *existing)
            });
            if better {
                winner = Some((value, offsets));
            }
        }
    }
    winner
}
