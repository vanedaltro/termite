//! Opt-in live inspector for a running session.
//!
//! Nothing here runs until the application starts the inspector with
//! [`Session::start_devtools`], a `devtools_start` document request, or the
//! `TERMITE_DEVTOOLS=1` environment variable for a live terminal. While it is
//! stopped the session keeps no event log, takes no frame timings, paints no
//! overlay and runs no server thread.

use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    Color, Error, Event, InteractionInput, Key, KeyPhase, KeySymbol, Modifiers, PointerButton,
    PointerKind, Rect, RenderedFrame, RoutedInput, Session, Style, WidgetEvent,
};

#[cfg(feature = "devtools")]
mod server;

/// The event log size when the options do not choose one.
pub const DEFAULT_EVENT_LIMIT: usize = 256;
/// The largest event log a session keeps.
pub const MAX_EVENT_LIMIT: usize = 4096;
/// The key that toggles terminal inspect mode while the inspector runs.
pub const INSPECT_KEY: u8 = 12;
/// The number of recent frames whose timings the inspector keeps.
pub const FRAME_TIMING_LIMIT: usize = 32;

/// The environment variable that starts the inspector for a live terminal.
pub const DEVTOOLS_ENV: &str = "TERMITE_DEVTOOLS";
/// The environment variable naming a file that receives the inspector URL.
pub const DEVTOOLS_URL_FILE_ENV: &str = "TERMITE_DEVTOOLS_URL_FILE";

const SELECTED_OUTLINE: Color = Color::Indexed(5);
const HOVER_OUTLINE: Color = Color::Indexed(13);
/// The background of text the contrast overlay reports.
const CONTRAST_FINDING: Color = Color::Indexed(11);
const LABEL_STYLE: Style = Style::new()
    .with_foreground(Color::Indexed(0))
    .with_background(Color::Indexed(13))
    .with_bold(false);
/// How often a waiting session answers inspector requests.
pub(crate) const SERVICE_INTERVAL: Duration = Duration::from_millis(40);

/// How to start the live inspector.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DevtoolsOptions {
    /// Serve the browser inspector on 127.0.0.1. Needs the `devtools` feature.
    pub server: bool,
    /// How many events the ring buffer keeps, from 1 to [`MAX_EVENT_LIMIT`].
    pub event_limit: usize,
}

impl Default for DevtoolsOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl DevtoolsOptions {
    /// Serve the browser inspector with the default event limit, the same as
    /// `Default`.
    pub const fn new() -> Self {
        Self {
            server: true,
            event_limit: DEFAULT_EVENT_LIMIT,
        }
    }

    /// Serve the browser inspector, or keep the inspector in the terminal.
    pub const fn with_server(mut self, server: bool) -> Self {
        self.server = server;
        self
    }

    /// Keep up to `limit` events, from 1 to [`MAX_EVENT_LIMIT`].
    pub const fn with_event_limit(mut self, limit: usize) -> Self {
        self.event_limit = limit;
        self
    }
}

/// The state of the live inspector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DevtoolsStatus {
    /// Whether the inspector is running.
    pub active: bool,
    /// Whether this session serves the browser inspector.
    pub server: bool,
    /// The inspector URL with its access token, while the server runs.
    pub url: Option<String>,
    /// Whether terminal inspect mode is on.
    pub inspect_mode: bool,
    /// The component selected in the inspector.
    pub selected: Option<Key>,
    /// The level whose contrast findings the terminal overlay marks.
    pub contrast_overlay: Option<crate::contrast::Level>,
    /// The most events the log keeps.
    pub event_limit: usize,
    /// Events currently retained in the log.
    pub events: usize,
    /// Events dropped from the front of the full log.
    pub dropped: u64,
    /// Inspector server threads running in this process.
    pub servers: usize,
}

/// The kind of an event in the inspector log.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DevtoolsEventKind {
    /// An input the session routed, with its target and outcome.
    Input,
    /// An application action an input produced.
    Action,
    /// The focused component changed.
    Focus,
    /// A widget reported an outcome such as an edit or a selection.
    Widget,
    /// The inspector selection or terminal inspect mode changed.
    Inspect,
    /// The inspector applied a stylesheet edit.
    Stylesheet,
    /// A request carried keys the runtime ignored (ABI 1.149). Since 0.7 the
    /// runtime rejects every key a request does not define, so it no longer
    /// records this kind; it stays so filters that name it keep working.
    Protocol,
}

/// One entry in the inspector event log.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DevtoolsEvent {
    /// A number that increases by one for every recorded event.
    pub sequence: u64,
    /// The session clock in milliseconds when the event was recorded.
    pub time_ms: u64,
    /// What happened.
    pub kind: DevtoolsEventKind,
    /// The component involved, if any.
    pub key: Option<Key>,
    /// Details of the event as JSON.
    pub detail: Value,
}

/// How a frame was produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FramePass {
    /// The tree was arranged and painted. Termite lays out and paints in one pass.
    Layout,
    /// The previous arrangement was repainted.
    Paint,
    /// The cached frame was presented again.
    Cached,
}

/// The timings of one drawn frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FrameTiming {
    /// The frame's number since the inspector started.
    pub sequence: u64,
    /// How the frame was produced.
    pub pass: FramePass,
    /// Microseconds spent arranging and painting the frame.
    pub render_us: u64,
    /// Microseconds spent writing the frame to the terminal; absent without one.
    pub flush_us: Option<u64>,
}

/// A mounted component in the inspector tree, in depth-first order.
///
/// New fields may be added in a minor release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct DevtoolsNode {
    /// The component's key.
    pub key: Key,
    /// The component's mount generation.
    pub generation: u64,
    /// The component's kind, as a lowercase name.
    pub kind: &'static str,
    /// The component's stylesheet id.
    pub id: Option<String>,
    /// The component's stylesheet classes.
    pub classes: Vec<String>,
    /// The parent's key, or `None` for the root.
    pub parent: Option<Key>,
    /// The depth in the tree; the root is 0.
    pub depth: usize,
    /// The arranged bounds as `[x, y, width, height]`, while displayed.
    pub bounds: Option<[i64; 4]>,
}

/// One declaration of a matched stylesheet rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleDeclaration {
    /// The property name.
    pub property: String,
    /// The declared value.
    pub value: String,
    /// Whether the declaration is `!important`.
    pub important: bool,
    /// Whether this declaration supplies the final value of its property.
    pub applied: bool,
}

/// A stylesheet rule that matches the inspected component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleRule {
    /// The rule's position in the stylesheet, which breaks specificity ties.
    pub index: usize,
    /// The rule's most specific selector that matches.
    pub selector: String,
    /// Selector specificity as `[ids, classes and states, kinds]`.
    pub specificity: [usize; 3],
    /// The rule's declarations.
    pub declarations: Vec<StyleDeclaration>,
}

/// The final value of one authored property.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleValue {
    /// The property name.
    pub property: String,
    /// The winning value.
    pub value: String,
    /// Whether the winning declaration is `!important`.
    pub important: bool,
    /// The selector of the rule that supplied it.
    pub selector: String,
    /// The rule's position in the stylesheet.
    pub rule: usize,
}

/// How the stylesheet styles one component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComputedStyle {
    /// The component's key.
    pub key: Key,
    /// The component's kind, as a lowercase name.
    pub kind: &'static str,
    /// The component's stylesheet id.
    pub id: Option<String>,
    /// The component's stylesheet classes.
    pub classes: Vec<String>,
    /// Whether the component carries an inline style, which only
    /// `!important` declarations override.
    pub inline: bool,
    /// The matching rules in cascade order: lowest priority first.
    pub rules: Vec<StyleRule>,
    /// The winning value of each authored property, by property name.
    pub values: Vec<StyleValue>,
    /// The painted style of the component's first visible cell.
    pub cell: Option<PaintedCell>,
}

/// The colors and weight of a painted cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PaintedCell {
    /// The cell's column.
    pub column: u16,
    /// The cell's row.
    pub row: u16,
    /// The cell's text.
    pub symbol: String,
    /// The encoded color, as `inspect_cell` reports it.
    pub foreground: u32,
    /// The encoded background color.
    pub background: u32,
    /// The color as a CSS hex value for display.
    pub foreground_css: String,
    /// The background color as a CSS hex value.
    pub background_css: String,
    /// Whether the cell is bold.
    pub bold: bool,
}

pub(crate) struct Devtools {
    events: VecDeque<DevtoolsEvent>,
    event_limit: usize,
    next_sequence: u64,
    dropped: u64,
    frames: VecDeque<FrameTiming>,
    frame_count: u64,
    pub(crate) pending_pass: Option<FramePass>,
    selected: Option<Key>,
    inspect_mode: bool,
    contrast: Option<crate::contrast::Level>,
    pointer: Option<(u16, u16)>,
    /// Whether inspect mode consumed the last left press, so it also
    /// consumes the matching release.
    consumed_press: bool,
    focus: Option<Key>,
    /// The last presented frame with its overlay, for frame inspection.
    pub(crate) presented: Option<RenderedFrame>,
    #[cfg(feature = "devtools")]
    server: Option<server::Server>,
}

impl Devtools {
    fn new(options: DevtoolsOptions, focus: Option<Key>) -> Self {
        Self {
            events: VecDeque::with_capacity(options.event_limit.min(64)),
            event_limit: options.event_limit,
            next_sequence: 1,
            dropped: 0,
            frames: VecDeque::with_capacity(FRAME_TIMING_LIMIT),
            frame_count: 0,
            pending_pass: None,
            selected: None,
            inspect_mode: false,
            contrast: None,
            pointer: None,
            consumed_press: false,
            focus,
            presented: None,
            #[cfg(feature = "devtools")]
            server: None,
        }
    }

    fn push(&mut self, now: Duration, kind: DevtoolsEventKind, key: Option<Key>, detail: Value) {
        if self.events.len() == self.event_limit {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events.push_back(DevtoolsEvent {
            sequence: self.next_sequence,
            time_ms: now.as_millis().try_into().unwrap_or(u64::MAX),
            kind,
            key,
            detail,
        });
        self.next_sequence += 1;
    }

    fn has_overlay(&self) -> bool {
        self.selected.is_some() || self.inspect_mode || self.contrast.is_some()
    }

    fn server_url(&self) -> Option<String> {
        #[cfg(feature = "devtools")]
        {
            self.server.as_ref().map(server::Server::url)
        }
        #[cfg(not(feature = "devtools"))]
        {
            None
        }
    }

    pub(crate) fn serving(&self) -> bool {
        #[cfg(feature = "devtools")]
        {
            self.server.is_some()
        }
        #[cfg(not(feature = "devtools"))]
        {
            false
        }
    }
}

/// Inspector server threads running in this process. For tests; not part
/// of the stable API.
#[doc(hidden)]
pub fn running_servers() -> usize {
    #[cfg(feature = "devtools")]
    {
        server::running()
    }
    #[cfg(not(feature = "devtools"))]
    {
        0
    }
}

/// Whether this build can serve the browser inspector.
pub const fn server_available() -> bool {
    cfg!(feature = "devtools")
}

fn inactive() -> Error {
    Error::unsupported("devtools is not active")
}

fn rect(rect: Rect) -> [i64; 4] {
    [
        rect.x.into(),
        rect.y.into(),
        rect.width.into(),
        rect.height.into(),
    ]
}

impl Session {
    /// Start the live inspector. Starting it again keeps the event log and
    /// starts the server if it was not running and the options ask for it.
    ///
    /// Fails with an unsupported operation when the options ask for the
    /// browser inspector and this build lacks the `devtools` feature.
    pub fn start_devtools(&mut self, options: DevtoolsOptions) -> Result<DevtoolsStatus, Error> {
        self.ensure_open()?;
        if !(1..=MAX_EVENT_LIMIT).contains(&options.event_limit) {
            return Err(Error::unsupported("devtools event limit"));
        }
        if options.server && !server_available() {
            return Err(Error::unsupported(
                "devtools server needs the devtools feature",
            ));
        }
        let was_active = self.devtools.is_some();
        let mut devtools = self
            .devtools
            .take()
            .unwrap_or_else(|| Box::new(Devtools::new(options, self.focus)));
        devtools.event_limit = options.event_limit;
        while devtools.events.len() > devtools.event_limit {
            devtools.events.pop_front();
            devtools.dropped += 1;
        }
        #[cfg(feature = "devtools")]
        if options.server && devtools.server.is_none() {
            match server::Server::start() {
                Ok(server) => devtools.server = Some(server),
                Err(error) => {
                    // A failed start leaves the session as it was.
                    if was_active {
                        self.devtools = Some(devtools);
                    }
                    return Err(Error::Io(error));
                }
            }
        }
        let _ = was_active;
        self.devtools = Some(devtools);
        Ok(self.devtools_status())
    }

    /// Stop the inspector, its server thread and its overlay. Returns
    /// whether it was running.
    pub fn stop_devtools(&mut self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.devtools.take().is_some())
    }

    /// The inspector's state.
    pub fn devtools_status(&self) -> DevtoolsStatus {
        let servers = running_servers();
        match self.devtools.as_deref() {
            None => DevtoolsStatus {
                active: false,
                server: false,
                url: None,
                inspect_mode: false,
                selected: None,
                contrast_overlay: None,
                event_limit: 0,
                events: 0,
                dropped: 0,
                servers,
            },
            Some(devtools) => DevtoolsStatus {
                active: true,
                server: devtools.serving(),
                url: devtools.server_url(),
                inspect_mode: devtools.inspect_mode,
                selected: devtools.selected,
                contrast_overlay: devtools.contrast,
                event_limit: devtools.event_limit,
                events: devtools.events.len(),
                dropped: devtools.dropped,
                servers,
            },
        }
    }

    /// Events recorded after `since`, oldest first, limited to `kinds`
    /// unless it is empty.
    pub fn devtools_events(
        &self,
        since: u64,
        kinds: &[DevtoolsEventKind],
    ) -> Result<Vec<DevtoolsEvent>, Error> {
        self.ensure_open()?;
        let devtools = self.devtools.as_deref().ok_or_else(inactive)?;
        Ok(devtools
            .events
            .iter()
            .filter(|event| event.sequence > since)
            .filter(|event| kinds.is_empty() || kinds.contains(&event.kind))
            .cloned()
            .collect())
    }

    /// The timings of the most recent drawn frames, oldest first.
    pub fn frame_timings(&self) -> Result<Vec<FrameTiming>, Error> {
        self.ensure_open()?;
        let devtools = self.devtools.as_deref().ok_or_else(inactive)?;
        Ok(devtools.frames.iter().copied().collect())
    }

    /// Outline a mounted component in the terminal, or clear the outline.
    pub fn devtools_select(&mut self, key: Option<Key>) -> Result<(), Error> {
        self.ensure_open()?;
        if let Some(key) = key
            && self.component(key).is_none()
        {
            return Err(Error::InvalidFocus(key));
        }
        let now = self.scheduler.now();
        let devtools = self.devtools.as_deref_mut().ok_or_else(inactive)?;
        if devtools.selected != key {
            devtools.selected = key;
            devtools.push(
                now,
                DevtoolsEventKind::Inspect,
                key,
                json!({ "selected": key }),
            );
        }
        Ok(())
    }

    /// Turn terminal inspect mode on or off. While it is on, the component
    /// under the pointer is outlined and named, and a left click selects it.
    pub fn set_inspect_mode(&mut self, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        let now = self.scheduler.now();
        let devtools = self.devtools.as_deref_mut().ok_or_else(inactive)?;
        if devtools.inspect_mode != enabled {
            devtools.inspect_mode = enabled;
            devtools.consumed_press = false;
            devtools.push(
                now,
                DevtoolsEventKind::Inspect,
                None,
                json!({ "inspect_mode": enabled }),
            );
        }
        Ok(())
    }

    /// Mark the text that [`Session::contrast_audit`] reports at a level in
    /// the terminal, or clear the marks with `None`. Each low-contrast run
    /// is painted on a highlighted background over the presented frame;
    /// the session's own frame keeps its cells.
    pub fn set_contrast_overlay(
        &mut self,
        level: Option<crate::contrast::Level>,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        let now = self.scheduler.now();
        let devtools = self.devtools.as_deref_mut().ok_or_else(inactive)?;
        if devtools.contrast != level {
            devtools.contrast = level;
            devtools.push(
                now,
                DevtoolsEventKind::Inspect,
                None,
                json!({ "contrast_overlay": level }),
            );
        }
        Ok(())
    }

    /// The mounted component tree in depth-first order with each component's
    /// selector identity and arranged bounds.
    pub fn devtools_tree(&mut self) -> Result<Vec<DevtoolsNode>, Error> {
        let frame = self.inspect_frame()?.clone();
        let bounds: HashMap<Key, Rect> = frame
            .geometry()
            .iter()
            .map(|entry| (entry.key, entry.bounds))
            .collect();
        let mut nodes = Vec::new();
        if let Some(root) = self.root.as_ref() {
            let mut stack = vec![(root, None, 0)];
            while let Some((node, parent, depth)) = stack.pop() {
                let generation = self
                    .components
                    .get(node.key)
                    .map_or(0, |component| component.id.generation);
                nodes.push(DevtoolsNode {
                    key: node.key,
                    generation,
                    kind: node.component_kind().as_str(),
                    id: node.selector_id.clone(),
                    classes: node.classes.clone(),
                    parent,
                    depth,
                    bounds: bounds.get(&node.key).copied().map(rect),
                });
                let mut children = Vec::new();
                node.visit_children(|child| children.push(child));
                for child in children.into_iter().rev() {
                    stack.push((child, Some(node.key), depth + 1));
                }
            }
        }
        Ok(nodes)
    }

    /// The stylesheet rules that match a mounted component, their
    /// specificity, which declarations win, and the painted result.
    pub fn computed_style(&mut self, key: Key) -> Result<ComputedStyle, Error> {
        let frame = self.inspect_frame()?.clone();
        let root = self.root.as_ref().ok_or(Error::InvalidFocus(key))?;
        let mut path = Vec::new();
        if !find_path(root, key, &mut path) {
            return Err(Error::InvalidFocus(key));
        }
        let node = *path.last().expect("path ends at the node");
        let context = self.selector_context();
        let siblings = self.styles.sibling_positions(root, context);
        let context = crate::stylesheet::SelectorContext {
            siblings: siblings.as_ref(),
            ..context
        };
        let matched = self.styles.matched_rules(&path, context);
        // The cascade order of authored declarations, as the stylesheet ranks them.
        type Rank = (bool, (usize, usize, usize), usize, usize);
        let mut winners: HashMap<&str, (Rank, usize, usize)> = HashMap::new();
        for (position, rule) in matched.iter().enumerate() {
            for (order, declaration) in rule.declarations.iter().enumerate() {
                let rank = (declaration.important, rule.specificity, rule.index, order);
                let entry = winners
                    .entry(declaration.property.as_str())
                    .or_insert((rank, position, order));
                if entry.0 <= rank {
                    *entry = (rank, position, order);
                }
            }
        }
        let mut order: Vec<usize> = (0..matched.len()).collect();
        order.sort_by_key(|&position| (matched[position].specificity, matched[position].index));
        let rules = order
            .iter()
            .map(|&position| {
                let rule = &matched[position];
                StyleRule {
                    index: rule.index,
                    selector: rule.selector.to_owned(),
                    specificity: [rule.specificity.0, rule.specificity.1, rule.specificity.2],
                    declarations: rule
                        .declarations
                        .iter()
                        .enumerate()
                        .map(|(index, declaration)| StyleDeclaration {
                            property: declaration.property.clone(),
                            value: declaration.value.clone(),
                            important: declaration.important,
                            applied: winners.get(declaration.property.as_str()).is_some_and(
                                |(_, winner, order)| *winner == position && *order == index,
                            ),
                        })
                        .collect(),
                }
            })
            .collect();
        let mut values: Vec<_> = winners
            .iter()
            .map(|(property, (_, position, order))| {
                let rule = &matched[*position];
                let declaration = &rule.declarations[*order];
                StyleValue {
                    property: (*property).to_owned(),
                    value: declaration.value.clone(),
                    important: declaration.important,
                    selector: rule.selector.to_owned(),
                    rule: rule.index,
                }
            })
            .collect();
        values.sort_by(|left, right| left.property.cmp(&right.property));
        let cell = frame
            .geometry()
            .iter()
            .find(|entry| entry.key == key)
            .map(|entry| entry.clip)
            .filter(|clip| clip.width > 0 && clip.height > 0)
            .and_then(|clip| {
                let (column, row) = (u16::try_from(clip.x).ok()?, u16::try_from(clip.y).ok()?);
                let cell = frame.cell(column, row)?;
                Some(PaintedCell {
                    column,
                    row,
                    symbol: cell.symbol().to_string(),
                    foreground: crate::render::encode_color(cell.style().foreground),
                    background: crate::render::encode_color(cell.style().background),
                    foreground_css: crate::authoring::css_color(cell.style().foreground, true),
                    background_css: crate::authoring::css_color(cell.style().background, false),
                    bold: cell.style().bold,
                })
            });
        Ok(ComputedStyle {
            key,
            kind: node.component_kind().as_str(),
            id: node.selector_id.clone(),
            classes: node.classes.clone(),
            inline: node.style.is_some(),
            rules,
            values,
            cell,
        })
    }

    /// Apply an edited stylesheet through the same path as a watched file
    /// reload. An invalid edit keeps the last valid stylesheet. Either way
    /// the session queues the returned diagnostic for `poll_diagnostic`.
    pub fn apply_devtools_stylesheet(&mut self, css: &str) -> Result<crate::Diagnostic, Error> {
        self.ensure_open()?;
        let diagnostic = self.reload_stylesheet(Ok(css), None);
        self.record_devtools(DevtoolsEventKind::Stylesheet, None, || {
            json!({
                "applied": diagnostic.level != crate::DiagnosticLevel::Error,
                "message": diagnostic.message, "line": diagnostic.line,
                "column": diagnostic.column,
            })
        });
        Ok(diagnostic)
    }

    /// The source of the stylesheet the session currently applies.
    pub fn stylesheet_source(&self) -> Result<&str, Error> {
        self.ensure_open()?;
        Ok(&self.stylesheet_source)
    }

    /// Answer the requests the browser inspector has sent since the last
    /// call. Returns whether an answer changed what the terminal shows.
    ///
    /// The session answers automatically while it polls or draws, so only a
    /// host loop that does neither for long needs to call this.
    pub fn service_devtools(&mut self) -> Result<bool, Error> {
        self.ensure_open()?;
        #[cfg(feature = "devtools")]
        {
            let mut changed = false;
            loop {
                let Some(call) = self
                    .devtools
                    .as_deref()
                    .and_then(|devtools| devtools.server.as_ref())
                    .and_then(server::Server::next_call)
                else {
                    break;
                };
                let (reply, mutated) = crate::document::execute_inspector(self, call.body());
                changed |= mutated;
                call.respond(reply);
            }
            Ok(changed)
        }
        #[cfg(not(feature = "devtools"))]
        Ok(false)
    }

    /// Whether the session serves the browser inspector, so waits must stay short.
    pub(crate) fn devtools_serving(&self) -> bool {
        self.devtools.as_deref().is_some_and(Devtools::serving)
    }

    /// Start the inspector for a live terminal when `TERMITE_DEVTOOLS=1`.
    pub(crate) fn start_devtools_from_environment(&mut self) {
        if std::env::var_os(DEVTOOLS_ENV).is_none_or(|value| value != "1") {
            return;
        }
        let options = DevtoolsOptions {
            server: server_available(),
            ..DevtoolsOptions::default()
        };
        // A server that cannot bind still leaves capture and inspect mode.
        if self.start_devtools(options).is_err() {
            let _ = self.start_devtools(DevtoolsOptions {
                server: false,
                ..options
            });
        }
        if let (Some(url), Some(path)) = (
            self.devtools_status().url,
            std::env::var_os(DEVTOOLS_URL_FILE_ENV),
        ) {
            let _ = write_private(std::path::Path::new(&path), &url);
        }
    }

    pub(crate) fn record_devtools(
        &mut self,
        kind: DevtoolsEventKind,
        key: Option<Key>,
        detail: impl FnOnce() -> Value,
    ) {
        if self.devtools.is_none() {
            return;
        }
        let now = self.scheduler.now();
        if let Some(devtools) = self.devtools.as_deref_mut() {
            devtools.push(now, kind, key, detail());
        }
    }

    /// Record a focus change since the last observation.
    pub(crate) fn observe_devtools_focus(&mut self) {
        let focus = self.focus;
        let Some(devtools) = self.devtools.as_deref() else {
            return;
        };
        let from = devtools.focus;
        if from == focus {
            return;
        }
        self.record_devtools(
            DevtoolsEventKind::Focus,
            focus,
            || json!({ "from": from, "to": focus }),
        );
        if let Some(devtools) = self.devtools.as_deref_mut() {
            devtools.focus = focus;
        }
    }

    pub(crate) fn record_devtools_routed(&mut self, routed: &RoutedInput) {
        if self.devtools.is_none()
            || matches!(
                routed.input,
                InteractionInput::Pointer {
                    pointer: PointerKind::Move,
                    ..
                }
            )
        {
            self.observe_devtools_focus();
            return;
        }
        self.record_devtools(DevtoolsEventKind::Input, routed.target, || {
            json!({
                "input": routed.input, "target": routed.target,
                "outcome": crate::document::event(routed.outcome),
            })
        });
        self.record_devtools_outcome(routed.outcome);
    }

    pub(crate) fn record_devtools_outcome(&mut self, outcome: Event) {
        if let Event::Action(action) = outcome {
            let focus = self.focus;
            self.record_devtools(
                DevtoolsEventKind::Action,
                focus,
                || json!({ "action": action }),
            );
        }
        self.observe_devtools_focus();
    }

    pub(crate) fn record_devtools_widget(&mut self, event: &WidgetEvent) {
        self.record_devtools(DevtoolsEventKind::Widget, Some(event.key), || {
            serde_json::to_value(event).unwrap_or(Value::Null)
        });
    }

    /// Handle the inspect key and inspect mode pointer input. Returns the
    /// outcome when the inspector consumes the input.
    pub(crate) fn devtools_intercept(
        &mut self,
        input: &InteractionInput,
        target: Option<Key>,
    ) -> Option<Event> {
        let devtools = self.devtools.as_deref_mut()?;
        let inspecting = devtools.inspect_mode;
        match *input {
            InteractionInput::Key {
                key: KeySymbol::Function(INSPECT_KEY),
                phase,
                modifiers,
            } if modifiers == Modifiers::default() => {
                if phase == KeyPhase::Press {
                    let _ = self.set_inspect_mode(!inspecting);
                }
                Some(Event::Updated)
            }
            InteractionInput::Key {
                key: KeySymbol::Escape,
                phase,
                ..
            } if inspecting => {
                if phase == KeyPhase::Press {
                    let _ = self.set_inspect_mode(false);
                }
                Some(Event::Updated)
            }
            InteractionInput::Pointer {
                column,
                row,
                pointer,
                ..
            } if inspecting => {
                devtools.pointer = Some((column, row));
                match pointer {
                    PointerKind::Down(PointerButton::Left) => {
                        devtools.consumed_press = true;
                        let _ = self.devtools_select(target);
                        Some(Event::Updated)
                    }
                    PointerKind::Up(PointerButton::Left)
                    | PointerKind::Drag(PointerButton::Left)
                        if devtools.consumed_press =>
                    {
                        if matches!(pointer, PointerKind::Up(_)) {
                            devtools.consumed_press = false;
                        }
                        Some(Event::Updated)
                    }
                    PointerKind::Move => Some(Event::Updated),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Record the timings of a drawn frame.
    pub(crate) fn record_frame_timing(&mut self, render: Duration, flush: Option<Duration>) {
        let Some(devtools) = self.devtools.as_deref_mut() else {
            return;
        };
        devtools.frame_count += 1;
        if devtools.frames.len() == FRAME_TIMING_LIMIT {
            devtools.frames.pop_front();
        }
        let micros = |duration: Duration| duration.as_micros().try_into().unwrap_or(u64::MAX);
        devtools.frames.push_back(FrameTiming {
            sequence: devtools.frame_count,
            pass: devtools.pending_pass.take().unwrap_or(FramePass::Cached),
            render_us: micros(render),
            flush_us: flush.map(micros),
        });
    }

    pub(crate) fn devtools_clock(&self) -> Option<Stopwatch> {
        self.devtools.is_some().then(Stopwatch::start)
    }

    /// Whether the inspector paints over the frame.
    pub(crate) fn devtools_overlay(&self) -> bool {
        self.devtools.as_deref().is_some_and(Devtools::has_overlay)
    }

    /// Paint the selection outline and inspect mode label over a copy of
    /// the frame. The session's own frame keeps its cells.
    pub(crate) fn present_devtools(&self, mut frame: RenderedFrame) -> RenderedFrame {
        let Some(devtools) = self
            .devtools
            .as_deref()
            .filter(|devtools| devtools.has_overlay())
        else {
            return frame;
        };
        let bounds_of = |frame: &RenderedFrame, key: Key| {
            frame
                .geometry()
                .iter()
                .find(|entry| entry.key == key)
                .map(|entry| entry.bounds)
        };
        if let Some(level) = devtools.contrast {
            let audit = crate::contrast::audit_frame(&frame, level, |key| self.disabled_text(key));
            for finding in &audit.findings {
                frame.paint_devtools_outline(finding.rect, CONTRAST_FINDING);
            }
        }
        if let Some(bounds) = devtools.selected.and_then(|key| bounds_of(&frame, key)) {
            frame.paint_devtools_outline(bounds, SELECTED_OUTLINE);
        }
        if !devtools.inspect_mode {
            return frame;
        }
        let size = frame.size();
        let hovered = devtools
            .pointer
            .and_then(|(column, row)| Some(((column, row), frame.hit_test(column, row)?)));
        match hovered {
            Some(((column, row), key)) => {
                let bounds = bounds_of(&frame, key);
                if let Some(bounds) = bounds {
                    frame.paint_devtools_outline(bounds, HOVER_OUTLINE);
                }
                let label = self.describe_component(key, bounds);
                let width = crate::render::text_columns(&label);
                let x = i32::from(column)
                    .min(i32::from(size.columns) - i32::from(width))
                    .max(0);
                let y = if row + 1 < size.rows {
                    i32::from(row) + 1
                } else {
                    i32::from(row) - 1
                };
                frame.paint_devtools_label(x, y.max(0), &label, LABEL_STYLE);
            }
            None => {
                let mut banner =
                    format!(" Inspect mode (F{INSPECT_KEY} exits): point at a component ");
                if let Some(url) = devtools.server_url() {
                    banner.push_str(&url);
                    banner.push(' ');
                }
                frame.paint_devtools_label(0, 0, &banner, LABEL_STYLE);
            }
        }
        frame
    }

    /// `kind#id.class key=K WxH`, the label inspect mode shows.
    fn describe_component(&self, key: Key, bounds: Option<Rect>) -> String {
        let mut label = String::from(" ");
        if let Some(node) = self.root.as_ref().and_then(|root| root.find(key)) {
            label.push_str(node.component_kind().as_str());
            if let Some(id) = &node.selector_id {
                label.push('#');
                label.push_str(id);
            }
            for class in &node.classes {
                label.push('.');
                label.push_str(class);
            }
            label.push(' ');
        }
        label.push_str(&format!("key={key}"));
        if let Some(bounds) = bounds {
            label.push_str(&format!(" {}x{}", bounds.width, bounds.height));
        }
        label.push(' ');
        label
    }
}

/// The path from `node` to the mounted component `key`, including
/// components that are mounted but not displayed, such as inactive panes.
fn find_path<'a>(node: &'a crate::Node, key: Key, path: &mut Vec<&'a crate::Node>) -> bool {
    path.push(node);
    if node.key == key {
        return true;
    }
    let mut found = false;
    node.visit_children(|child| {
        found = found || find_path(child, key, path);
    });
    if !found {
        path.pop();
    }
    found
}

/// Write the inspector URL to a file only the current user can read.
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    writeln!(file, "{text}")
}

/// Measures frame timings. WebAssembly has no monotonic clock in the
/// standard library, so its timings read zero instead of panicking.
pub(crate) struct Stopwatch {
    #[cfg(not(target_arch = "wasm32"))]
    started: std::time::Instant,
}

impl Stopwatch {
    fn start() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            started: std::time::Instant::now(),
        }
    }

    pub(crate) fn elapsed(&self) -> Duration {
        #[cfg(not(target_arch = "wasm32"))]
        return self.started.elapsed();
        #[cfg(target_arch = "wasm32")]
        Duration::ZERO
    }
}
