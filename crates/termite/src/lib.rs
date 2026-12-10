//! A caller-driven terminal UI with a native Rust component API.
//!
//! Termite draws declarative views in a terminal, a browser page or memory.
//! The application owns the loop: it builds a tree of [`Node`]s, hands it to
//! a [`Session`] with [`Session::submit`], draws with [`Session::draw`] and
//! reads routed input with [`Session::poll_interaction`], or every kind of
//! event with [`Session::next_event`]. Components
//! keep their state across submissions while their [`Key`] stays mounted, so
//! a view is cheap to rebuild after every change. The same runtime backs the
//! C, C++, Python, Go and Lua bindings through `termite-tui-ffi`.
//!
//! # Quick start
//!
//! A counter with two buttons. [`Session::live`] opens the terminal; this
//! example uses a headless session and injected keys so it runs anywhere.
//!
//! ```
//! use std::time::Duration;
//! use termite::{Event, InteractionInput, KeySymbol, Node, Session, Size, Theme};
//!
//! fn view(count: i64) -> Node {
//!     let buttons = vec![Node::button(4, "[-]", 1), Node::button(5, "[+]", 2)];
//!     Node::column(1, vec![Node::label(2, format!("Count: {count}")), Node::row(3, buttons)])
//! }
//!
//! # fn main() -> Result<(), termite::Error> {
//! let mut session = Session::headless(Size::new(20, 2), Theme::default())?;
//! let mut count = 0;
//! session.submit(view(count))?;
//! // Focus starts on the first button: Tab moves it to "[+]" and Enter presses it.
//! for key in [KeySymbol::Tab, KeySymbol::Enter] {
//!     session.inject_interaction(InteractionInput::key(key))?;
//! }
//! loop {
//!     session.draw()?;
//!     let routed = session.poll_interaction(Duration::ZERO)?;
//!     match routed.map(|routed| routed.outcome) {
//!         Some(Event::Action(1)) => count -= 1,
//!         Some(Event::Action(2)) => count += 1,
//!         None | Some(Event::Quit) => break,
//!         _ => continue,
//!     }
//!     session.submit(view(count))?;
//! }
//! assert_eq!(count, 1);
//! session.close()
//! # }
//! ```
//!
//! The `quickstart` example runs the same counter in a terminal:
//! `cargo run -p termite-tui --example quickstart`.
//!
//! # Module map
//!
//! The crate root holds the retained runtime; a few areas live in modules.
//!
//! | Area | Where to start |
//! | --- | --- |
//! | Sessions and the event loop | [`Session`], [`SessionOptions`], [`InteractionInput`], [`RoutedInput`], [`Event`], [`Session::next_event`], [`SessionEvent`], [`Waker`] |
//! | Views and layout | [`Node`], [`Grid`], [`Dock`], [`Layer`], [`Split`], [`Pane`], [`Breakpoints`] |
//! | Stateful widgets | [`Widget`], [`Editor`], [`Choice`], [`Table`], [`Tree`], [`Calendar`], [`LogView`], [`MarkdownView`], [`StructuredList`] |
//! | Charts and plots | [`ChartPresentation`], [`InteractiveChart`], [`BarChart`], [`Histogram`], [`Heatmap`], [`PieChart`], [`Chart`], [`Drawing`] |
//! | Styling | [`Session::set_stylesheet`], [`Style`], [`TextStyle`], [`Theme`], [`ThemePalette`], [`ColorPolicy`] |
//! | Text | [`RichText`], [`AttributedRichText`], [`TextWidth`], [`text`], [`bidi`] |
//! | Motion and time | [`Motion`], [`ScrollMotion`], [`TimerOptions`], [`WorkerOptions`] |
//! | Key bindings and commands | [`KeyBinding`], [`Keymap`], [`CommandEntry`], [`Message`] |
//! | Accessibility | [`accessibility`], [`contrast`] |
//! | Immediate mode | [`immediate`] |
//! | Third-party widgets | [`widget_api`] |
//! | Tests and snapshots | [`testing`] |
//! | Inspector | [`devtools`] |
//! | Dashboard documents | [`document`] |
//! | Browser transport | `browser` (feature `web`) |
//!
//! # Cargo features
//!
//! None are enabled by default.
//!
//! - `web`: the browser frame and input protocol for in-process hosts such
//!   as WebAssembly (`browser::BrowserPage`).
//! - `browser`: `web` plus the local HTTP transport (`browser::BrowserHost`)
//!   and the inspector server.
//! - `devtools`: the live inspector's local browser server.
//! - `futures`: `futures_core::Stream` for [`Session::events`].
//! - `tokio`: `AsyncSession` and task spawning on a Tokio runtime.
//! - `syntax`: grammar-backed editor syntax profiles with the packaged
//!   Tree-sitter catalog.
//! - `backend-termina`, `backend-termion`, `backend-termwiz`: alternative
//!   terminal backends on Unix.
#![deny(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]
pub mod accessibility;
mod authoring;
#[cfg(not(target_arch = "wasm32"))]
mod backend_output;
mod big_text;
mod border_merge;
mod breakpoints;
#[cfg(feature = "web")]
#[cfg_attr(docsrs, doc(cfg(feature = "web")))]
pub mod browser;
mod calendar;
mod cell_plot;
mod chart;
// Categorical bars and histograms (ABI 1.131).
mod chart_axes;
mod chart_bars;
mod chart_interaction;
mod chart_live;
mod chart_presentation;
mod choice;
mod chrome;
mod color_policy;
mod component;
mod component_notifications;
mod container_focus;
pub mod contrast;
mod decoration;
mod deferred_mount;
pub mod devtools;
pub mod document;
mod drawing;
mod editor;
mod effects;
mod event_loop;
mod field_completion;
mod field_restriction;
mod field_suggestion_menu;
mod field_validation;
mod image;
pub mod immediate;
mod input;
mod input_template;
mod item_grid;
// Only Unix live terminals read through the decoder; its tests run everywhere.
#[cfg(not(target_arch = "wasm32"))]
#[cfg_attr(not(unix), allow(dead_code))]
mod kitty_input;
mod label;
mod layout;
mod list;
mod loading;
mod log_view;
mod markdown;
mod maximize;
mod message;
mod motion;
mod navigation;
mod notification;
mod output;
mod overlay;
mod palette;
#[cfg(not(target_arch = "wasm32"))]
mod panel;
mod panes;
mod parts;
mod progress_bar;
// Heatmaps (ABI 1.131).
mod heatmap;
mod raster;
mod reactive;
mod render;
mod routing;
mod scheduler;
mod scroll;
mod scroll_motion;
mod select_menu;
mod selection;
mod shortcuts;
mod split;
mod structural;
mod stylesheet;
mod syntax;
mod syntax_profile;
mod system_commands;
mod table;
// WebAssembly has no terminal: an uninhabited stand-in keeps the live paths compiling.
#[cfg(not(target_arch = "wasm32"))]
mod terminal;
#[cfg(target_arch = "wasm32")]
#[path = "terminal_wasm.rs"]
mod terminal;
pub mod testing;
mod text_bidi;
mod text_width;
mod theme;
#[cfg(all(feature = "tokio", not(target_arch = "wasm32")))]
mod tokio_session;
mod tooltip;
mod tree;
mod view;
mod viewport;
mod wall_clock;
mod widget;
pub mod widget_api;
// The width probe reads terminal replies from a Unix descriptor.
#[cfg(unix)]
mod width_probe;

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    error::Error as StdError,
    fmt, io,
    time::Duration,
};

pub use authoring::{Diagnostic, DiagnosticLevel};
pub use breakpoints::{Breakpoint, Breakpoints};
pub use calendar::{Calendar, CalendarDate, CalendarEventStyle, CalendarPresentation};
pub use cell_plot::PlotContext;
pub use chart::{Chart, ChartPoint, ChartRange, ChartSeries, SeriesKind};
pub use chart_axes::{
    ChartAnnotation, ChartAxisSide, ChartLineStyle, ChartMark, ChartNumberFormat, ChartScale,
    ChartTickFormat, ChartTicks,
};
pub use chart_bars::{
    BarChart, BarLayout, BarOrientation, BarSeries, Histogram, HistogramBinning, HistogramBins,
    MAX_HISTOGRAM_BINS,
};
pub use chart_interaction::{
    ChartCrosshair, ChartCursor, ChartDrag, ChartInteraction, ChartInteractionState, ChartView,
    ChartZoom, DEFAULT_MAX_ZOOM, InteractiveChart,
};
pub use chart_live::{ChartDatasetSelector, ChartLive, ChartTimeLabels, SeriesAppend};
pub use chart_presentation::{
    ChartAlignment, ChartAxis, ChartDataset, ChartDatasetKind, ChartLegend, ChartLegendLimit,
    ChartLegendPosition, ChartPresentation,
};
// Candlestick, box plot and pie charts (ABI 1.135).
// Also `accessibility::AccessibilityOptions`; the root path is kept on purpose for `SessionOptions`.
#[doc(no_inline)]
pub use accessibility::AccessibilityOptions;
pub use chart_presentation::{
    BoxStats, Candle, CandleDirection, ChartBox, ChartBoxData, ChartOrientation, PieChart, PieFill,
    PieLegendPosition, PieShare, PieSlice,
};
pub use choice::{
    Choice, ChoiceItem, ChoiceKind, FLOATING_SELECT_ROWS, RadioMode, SELECT_SEARCH_TIMEOUT,
    SelectAppearance, SelectPresentation, SelectValuePolicy,
};
pub use chrome::{
    Chrome, ChromeTextStyle, FooterGroup, FooterHintStyles, FooterOptions, FooterPalette,
    FooterPresentation, FooterRunStyle, HeaderAction, HeaderClock, HeaderOptions,
    HeaderTitleStyles,
};
pub use color_policy::{ColorPolicy, ColorPolicyState, NoColorPreference, PaletteHandling};
use component::Components;
pub use component::{ComponentId, ComponentKind, Lifecycle, MountedComponent};
pub use component_notifications::{ComponentNotification, MAX_COMPONENT_NOTIFICATIONS};
pub use deferred_mount::MountMode;
pub use drawing::{
    Drawing, DrawingCommand, DrawingShape, DrawingStep, MarkerBatch, MarkerShape, Point,
};
pub use editor::{DocumentTabMode, EditEvent, EditMode, Editor, Preedit, Validation};
pub use effects::{EffectUnavailable, TransportEffect};
#[cfg(any(unix, windows))]
#[cfg_attr(docsrs, doc(cfg(any(unix, windows))))]
pub use event_loop::RawWaitHandle;
pub use event_loop::{
    ANIMATION_FRAME_INTERVAL, Events, MAX_POSTED_MESSAGES, MAX_POSTED_PAYLOAD, NextEvent,
    PostError, PostedMessage, SessionEvent, Waker,
};
pub use field_completion::{
    FieldCompletion, FieldCompletionRequest, FieldCompletionState, FieldCompletionTicket,
    MAX_COMPLETION_CACHE,
};
pub use field_restriction::{FieldInputType, FieldRestriction};
pub use field_suggestion_menu::{
    DEFAULT_SUGGESTION_MENU_ROWS, FieldSuggestionMenu, FieldSuggestionMenuState,
};
pub use field_validation::{
    FieldPattern, FieldValidationRequest, FieldValidationResult, FieldValidationTicket,
    FieldValidator, NumberBound, PatternError, ValidationFailure, ValidationTrigger,
};
pub use heatmap::{HEATMAP_SHADES, Heatmap, HeatmapCells, HeatmapShading};
pub use image::{
    DEFAULT_CELL_PIXELS, Image, ImageAlign, ImageCellMode, ImageError, ImageFit, ImageFormat,
    ImageLayout, ImageProtocol, ImageState, ImageView, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS,
    MAX_IMAGE_SIDE, RgbaImage, iterm2_sequence, kitty_delete, kitty_sequence, sixel_sequence,
};
pub use input::{
    ComposePhase, InputModes, InteractionInput, KeyPhase, KeySymbol, Modifiers, PointerBoundary,
    PointerButton, PointerClick, PointerKind, RoutedInput, TerminalCaret,
};
pub use input_template::InputTemplate;
pub use item_grid::ItemGrid;
pub use layout::{Dock, DrawText, Edge, Geometry, Grid, GridItem, Layer, Track};
pub use list::{ListItem, StructuredList};
pub use loading::LoadingCover;
use log_view::display_value;
pub use log_view::{LogScroll, LogView, LogWidth, WriteLogOptions};
pub use markdown::{Heading, MarkdownDocument, MarkdownView};
pub use message::{Message, MessageControl, MessageDelivery, MessageDeliveryKind};
use motion::Timeline;
pub use motion::{
    Easing, Motion, MotionEvent, MotionProperty, MotionTiming, MotionValue, TransitionId,
};
use navigation::Navigation;
pub use navigation::{NavigationEvent, ScreenKind, ScreenTitles};
pub use notification::{
    DEFAULT_NOTIFICATION_TIMEOUT, Notification, NotificationClick, NotificationInfo,
    NotificationSender, NotificationSeverity,
};
pub use output::{OutputDelivery, OutputSender, OutputStream, OutputSubscription, OutputWriter};
use overlay::Overlays;
pub use overlay::{Overlay, OverlayKind};
use palette::Palette;
pub use palette::{CommandEntry, CommandMatch, CommandMatchMode, CommandQuery, fuzzy_match};
pub use panes::{CollapsibleSymbols, Pane, PaneMode, TabStrip, TabTrack};
pub use progress_bar::{GradientStop, ProgressBar, ProgressBarSegment};
pub use raster::MarkerMode;
pub use reactive::{
    Changes, Invalidation, Property, ReactiveEdit, ReactiveEffect, ReactiveError,
    ReactiveExpression, ReactiveNotification, ReactiveRule, ReactiveTerm, Update,
};
#[allow(deprecated)]
pub use render::Frame;
pub use render::{FrameCaret, RenderedFrame};
pub use routing::FocusEvent;
use routing::{QueuedInput, Routing};
use scheduler::Scheduler;
pub use scheduler::{
    Cancellation, RuntimeEvent, TaskId, TimerControl, TimerInfo, TimerMissedTicks, TimerOptions,
    TimerTick, WorkResult, WorkerContext, WorkerInfo, WorkerLaunch, WorkerOptions, WorkerProgress,
    WorkerStatus, WorkerStatusEvent, WorkerTotal,
};
pub use scroll::{ScrollAnchor, ScrollState, ScrollbarAxis, ScrollbarVisibility, Scrollbars};
pub use scroll_motion::{RevealAlignment, RevealPlacement, ScrollMotion, ScrollOptions};
pub use selection::{TextSelection, TextSelectionPoint};
use shortcuts::Shortcuts;
pub use shortcuts::{
    BindingAvailability, BindingRegistration, BindingScope, BindingTableRow, BindingTableSection,
    KeyBinding, Keymap, Shortcut,
};
pub use split::{Split, SplitLength, SplitOrientation, SplitPane, SplitSnapshot};
pub use structural::{Rule, RuleOrientation, RuleStroke};
use stylesheet::Styles;
pub use stylesheet::{ColorDepth, StyleError};
pub use syntax::{EditorSyntax, LogHighlight, LogHighlightRule};
pub use syntax_profile::{
    SyntaxCatalog, SyntaxGrammarInfo, SyntaxProfile, SyntaxStyle, SyntaxTheme,
    syntax_highlighting_available,
};
#[cfg(feature = "syntax")]
#[allow(deprecated)]
pub use syntax_profile::{SyntaxLanguage, SyntaxLanguageFn};
pub use system_commands::{CommandInvocation, SYSTEM_COMMAND_PROVIDER, SystemCommands};
pub use table::{
    Table, TableColumn, TableCursorPriority, TableCursorStyle, TableOptions, TablePosition,
    TableRow, TableRowHeight, TableRowLabels, TableRowStyles, TableSelection, TableSort,
};
use terminal::LiveTerminal;
/// Bidirectional text: paragraph direction, the bidi layout context and the
/// visual order of display lines (`termite_render::bidi`).
pub use termite_render::bidi;
/// Grapheme clusters, cell widths and width profiles shared by every widget
/// (`termite_render::text`).
pub use termite_render::text;
pub use termite_render::{
    AttributedRichText, AttributedStyle, AttributedTextSpan, Blink, Cell, CellBuffer, ClockFormat,
    ClockFormatError, Color, LineGauge, LineGaugeSegment, MarkupError, Progress, ProgressKind,
    Rect, RichText, Size, Sparkline, SparklineDirection, SparklineSample, SparklineSummary, Style,
    TextAlign, TextAttributeOverrides, TextAttributes, TextFlow, TextGlyph, TextOverflow, TextSpan,
    TextStyle, TextTarget, Underline, WallTime, WallTimeError, escape_markup, sparkline,
    sparkline_buckets,
};
pub use termite_render::{BigText, BigTextFont};
#[allow(deprecated)]
pub use text_bidi::Direction;
pub use text_bidi::{BIDI_ENV, BidiMode, BidiState, CaretMovement};
// Also `bidi::TextDirection`; the root path is kept on purpose for the `direction` style.
#[doc(no_inline)]
pub use text_bidi::TextDirection;
pub use text_width::{
    DEFAULT_PROBE_TIMEOUT, Mode2027, ProbeReport, TEXT_WIDTH_ENV, TerminalInfo, TextWidth,
    TextWidthBase, TextWidthState, WidthFallbackRow,
};
pub use theme::{BUILT_IN_THEMES, Theme, ThemeAppearance, ThemePalette, ThemeState};
#[cfg(all(feature = "tokio", not(target_arch = "wasm32")))]
#[cfg_attr(docsrs, doc(cfg(all(feature = "tokio", not(target_arch = "wasm32")))))]
pub use tokio_session::AsyncSession;
pub use tooltip::{TooltipOptions, TooltipState};
pub use tree::{Tree, TreeChildren, TreeEntry};
pub use view::{ActionId, Key, Node, ViewError};
pub use viewport::{Backend, Cursor, SessionOptions, TransportCapabilities, Viewport};
pub use widget::{EditorWidget, Widget, WidgetEvent, WidgetOutcome};

/// Why a session operation failed.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The view is not valid, or a key or property does not apply to it.
    InvalidView(ViewError),
    /// The stylesheet or a style value could not be parsed.
    InvalidStyle(StyleError),
    /// Markup text could not be parsed.
    InvalidMarkup(MarkupError),
    /// An unknown theme name, token name or palette selection.
    InvalidTheme,
    /// A size with no cells or too many cells.
    InvalidSize,
    /// The operation is not available in this session or build;
    /// [`Unsupported::operation`] names it.
    UnsupportedOperation(Unsupported),
    /// An unknown timer or worker, or an owner that is not mounted.
    InvalidTask,
    /// An invalid transition value or timing.
    InvalidMotion,
    /// The component cannot receive focus.
    InvalidFocus(Key),
    /// An invalid screen name, result or stack operation.
    InvalidScreen,
    /// An invalid command provider, match or search.
    InvalidCommand,
    /// An invalid binding identifier or keymap entry.
    InvalidKeymap,
    /// Breakpoint thresholds do not ascend, or a class is not a unique identifier.
    InvalidBreakpoints,
    /// A reactive definition, edit or expression was rejected.
    InvalidReactive(ReactiveError),
    /// An invalid or rejected syntax grammar, theme, query or profile operation.
    InvalidSyntax(SyntaxProblem),
    /// An image that could not be decoded, loaded or accepted.
    InvalidImage(ImageError),
    /// The session reached its worker limit.
    WorkerLimit,
    /// The session is closed.
    Closed,
    /// Input injection needs a headless session.
    NotHeadless,
    /// Another live session already owns the terminal.
    TerminalInUse,
    /// Live mode needs a terminal for input and output.
    NoTerminal,
    /// Terminal or file input or output failed.
    Io(io::Error),
}

impl fmt::Display for Error {
    /// A short context message. The wrapped error of `InvalidView`,
    /// `InvalidStyle`, `InvalidMarkup`, `InvalidReactive`, `InvalidImage` and
    /// `Io` is not repeated here: it is the [`source`](StdError::source), so
    /// error reporters such as `anyhow` print each message once.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidView(_) => f.write_str("invalid view"),
            Self::InvalidStyle(_) => f.write_str("invalid stylesheet or style value"),
            Self::InvalidMarkup(_) => f.write_str("invalid markup"),
            Self::InvalidReactive(_) => f.write_str("invalid reactive definition or edit"),
            Self::InvalidImage(_) => f.write_str("invalid image"),
            Self::Io(_) => f.write_str("terminal or file input or output failed"),
            Self::InvalidTheme => {
                f.write_str("invalid theme name, token name or palette selection")
            }
            Self::InvalidSize => f.write_str("invalid viewport dimensions"),
            Self::UnsupportedOperation(unsupported) => unsupported.fmt(f),
            Self::InvalidCommand => f.write_str("invalid command provider, match, or search"),
            Self::InvalidKeymap => f.write_str("invalid binding identifier or keymap entry"),
            Self::InvalidBreakpoints => f.write_str(
                "breakpoint thresholds must ascend and classes must be unique identifiers",
            ),
            Self::InvalidScreen => f.write_str("invalid screen name, result, or stack operation"),
            Self::InvalidFocus(key) => write!(f, "component {key} cannot receive focus"),
            Self::InvalidMotion => f.write_str("invalid transition value or timing"),
            Self::InvalidTask => f.write_str("invalid timer, worker, or component owner"),
            Self::InvalidSyntax(problem) => problem.fmt(f),
            Self::WorkerLimit => f.write_str("session has reached its worker limit"),
            Self::Closed => f.write_str("session is closed"),
            Self::NotHeadless => f.write_str("input injection requires a headless session"),
            Self::TerminalInUse => f.write_str("a live session already owns the terminal"),
            Self::NoTerminal => f.write_str("live mode requires terminal input and output"),
        }
    }
}

impl Error {
    /// An [`Error::UnsupportedOperation`] naming `operation`.
    pub(crate) const fn unsupported(operation: &'static str) -> Self {
        Self::UnsupportedOperation(Unsupported { operation })
    }

    /// An [`Error::InvalidSyntax`] with `message`.
    pub(crate) fn invalid_syntax(message: impl Into<String>) -> Self {
        Self::InvalidSyntax(SyntaxProblem {
            message: message.into(),
        })
    }

    /// The most specific message: the wrapped error's text for the wrapper
    /// variants, otherwise the [`Display`](fmt::Display) text. Scene protocol
    /// replies and diagnostics carry this text, which is unchanged since 0.5.
    pub(crate) fn detail(&self) -> String {
        match self {
            Self::InvalidView(error) => error.to_string(),
            Self::InvalidStyle(error) => error.to_string(),
            Self::InvalidMarkup(error) => error.to_string(),
            Self::InvalidReactive(error) => error.to_string(),
            Self::InvalidImage(error) => error.to_string(),
            Self::Io(error) => error.to_string(),
            other => other.to_string(),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::InvalidView(error) => Some(error),
            Self::InvalidStyle(error) => Some(error),
            Self::InvalidMarkup(error) => Some(error),
            Self::InvalidReactive(error) => Some(error),
            Self::InvalidImage(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

/// The payload of [`Error::UnsupportedOperation`]: which operation this
/// session or build does not support.
///
/// ```
/// use termite::{Error, Session, Size, Theme};
///
/// # fn main() -> Result<(), Error> {
/// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
/// match session.suspend_terminal() {
///     Err(Error::UnsupportedOperation(unsupported)) => {
///         assert_eq!(unsupported.operation(), "terminal suspension");
///         assert_eq!(unsupported.to_string(), "unsupported operation: terminal suspension");
///     }
///     other => panic!("{other:?}"),
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    operation: &'static str,
}

impl Unsupported {
    /// A short name of the operation, such as `"terminal suspension"`. The
    /// text is for people and may change in any release.
    pub fn operation(&self) -> &str {
        self.operation
    }
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unsupported operation: {}", self.operation)
    }
}

/// The payload of [`Error::InvalidSyntax`]: why a syntax grammar, theme,
/// query or profile operation was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxProblem {
    message: String,
}

impl SyntaxProblem {
    /// What was wrong, such as `unknown profile "x"`. The text is for people
    /// and may change in any release.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for SyntaxProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid syntax profile: {}", self.message)
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ReactiveError> for Error {
    fn from(error: ReactiveError) -> Self {
        Self::InvalidReactive(error)
    }
}

fn cell_count(size: Size) -> Result<usize, Error> {
    size.cell_count().ok_or(Error::InvalidSize)
}

fn contextual_help<'a>(
    root: Option<&'a Node>,
    components: &Components,
    focus: Option<Key>,
) -> Option<&'a str> {
    let root = root?;
    components.ancestors_including(focus).find_map(|component| {
        root.find(component.id.key)?
            .help
            .as_deref()
            .filter(|help| !help.trim().is_empty())
    })
}

/// A key input in the basic event model that [`Session::poll`] reads.
///
/// Deprecated since 0.6: inject an [`InteractionInput`] with
/// [`Session::inject_interaction`] (for example
/// `InteractionInput::key(KeySymbol::Tab)`) and read it with
/// [`Session::poll_interaction`] or [`Session::next_event`]. Removal is
/// planned for 0.7.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
#[deprecated(
    since = "0.6.0",
    note = "use `InteractionInput` with `Session::inject_interaction`"
)]
pub enum Input {
    /// Tab: focus the next component.
    Tab,
    /// Shift+Tab: focus the previous component.
    BackTab,
    /// Enter: press the focused button.
    Enter,
    /// Escape.
    Escape,
    /// Ctrl+C.
    Interrupt,
    /// The terminal changed size.
    Resize(Size),
    /// The pointer at a cell.
    Pointer {
        /// The column, from zero.
        column: u16,
        /// The row, from zero.
        row: u16,
    },
    /// Any other input.
    Other,
}

/// What a routed input did: the [`RoutedInput::outcome`] of
/// [`Session::poll_interaction`] and [`SessionEvent::Input`].
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// No input arrived before the timeout.
    Idle,
    /// An input was handled and the view may need a redraw.
    Updated,
    /// The terminal changed to this size.
    Resized(Size),
    /// A button with this action was pressed.
    Action(ActionId),
    /// The pointer is over the component with this key.
    Targeted(Key),
    /// The user asked to quit, by Escape or Ctrl+C.
    Quit,
}

/// A running Termite application: the mounted view, its state, input,
/// timers and the terminal or memory screen it draws to.
///
/// Open one with [`Session::live`], [`Session::headless`] or
/// [`Session::open`]. Session state belongs to its creating thread.
///
/// ```
/// use std::time::Duration;
/// use termite::{Event, InteractionInput, KeySymbol, Node, Session, Size, Theme};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
/// session.submit(Node::button(1, "OK", 7))?;
/// session.inject_interaction(InteractionInput::key(KeySymbol::Tab))?;
/// session.inject_interaction(InteractionInput::key(KeySymbol::Enter))?;
/// let outcome = |session: &mut Session| session.poll_interaction(Duration::ZERO).map(|routed| routed.map(|routed| routed.outcome));
/// assert_eq!(outcome(&mut session)?, Some(Event::Updated));
/// assert_eq!(session.focused_key(), Some(1));
/// assert_eq!(outcome(&mut session)?, Some(Event::Action(7)));
/// # Ok(())
/// # }
/// ```
pub struct Session {
    size: Size,
    theme: Theme,
    theme_name: Option<String>,
    themes: BTreeMap<String, ThemePalette>,
    styles: Styles,
    root: Option<Node>,
    frame: Option<RenderedFrame>,
    stream_cache: std::cell::RefCell<render::StreamCache>,
    dirty: Invalidation,
    components: Components,
    scheduler: Scheduler,
    output: output::Output,
    title: String,
    subtitle: String,
    timeline: Timeline,
    motion_frame_time: Option<Duration>,
    /// Set while a paint re-arranges after following scroll anchors, so it follows once.
    following_anchors: bool,
    has_widget_motion: bool,
    /// The blink phase of the focused editor's caret in the painted frame,
    /// or `None` when no caret blinks.
    caret_blink_painted: Option<bool>,
    scroll_motion: scroll_motion::ScrollMotions,
    buttons: HashMap<Key, ActionId>,
    widget_events: VecDeque<WidgetEvent>,
    clipboard: Option<String>,
    clipboard_export: bool,
    browser_effects: Option<effects::BrowserEffects>,
    hyperlinks: bool,
    terminal_pointer_shapes: bool,
    terminal_caret: TerminalCaret,
    next_directory_ticket: u64,
    focus: Option<Key>,
    maximized: Option<ComponentId>,
    deferred: deferred_mount::DeferredMounts,
    mount_events: deferred_mount::MountEvents,
    /// Whether the active screen shows the system help panel.
    help_panel: bool,
    loading: loading::LoadingCovers,
    loading_sample: Option<u64>,
    messages: message::Messages,
    reactive: reactive::ReactiveState,
    focus_notifications: routing::FocusNotifications,
    component_notifications: component_notifications::ComponentNotifications,
    clicks: routing::Clicks,
    focus_reveal: bool,
    input: VecDeque<QueuedInput>,
    routing: Routing,
    shortcuts: Shortcuts,
    navigation: Navigation,
    breakpoints: Breakpoints,
    overlays: Overlays,
    notifications: notification::Notifications,
    tooltip: tooltip::AutomaticTooltip,
    palette: Palette,
    headless_modes: InputModes,
    requested_input: InputModes,
    cursor: Option<Cursor>,
    authoring: authoring::Authoring,
    syntax: syntax_profile::SyntaxRegistry,
    wall_clock: wall_clock::WallClock,
    /// The wall time painted into the current frame's clocks, if any.
    clock_sample: Option<WallTime>,
    /// The source of the applied stylesheet, which the inspector shows.
    stylesheet_source: String,
    /// The live inspector, absent unless the application starts it.
    devtools: Option<Box<devtools::Devtools>>,
    /// Announcement history, and the semantic tree while a consumer polls events.
    accessibility: accessibility::SessionAccessibility,
    /// The transcript state while the screen-reader mode is active.
    screen_reader: Option<Box<accessibility::ScreenReader>>,
    /// A graphics protocol forced for every image that does not force one.
    image_protocol_override: Option<ImageProtocol>,
    /// The directory scene image paths may read, when file access is enabled.
    image_file_root: Option<std::path::PathBuf>,
    /// The image protocol a browser transport reports instead of cells.
    browser_images: bool,
    mode: Mode,
    /// Cross-thread wakeups, posted messages and the readiness handle.
    event_loop: event_loop::LoopState,
    /// Whether the last input poll found its source empty, as opposed to
    /// reading an input that routing then dropped.
    input_idle: bool,
    /// The width profile layout and painting use, and how it was chosen.
    text_width: text_width::TextWidthState,
    /// Whether layout reorders bidirectional text.
    bidi: BidiMode,
    /// A live session runs in Konsole, which reorders by itself.
    konsole: bool,
    // In particular, live input and restoration must stay on the owner thread.
    owner_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

enum Mode {
    Headless,
    Live(LiveTerminal),
    Suspended(LiveTerminal),
    Closed,
}

impl Session {
    /// Open a session without a terminal, `size` cells large, that reads input only from [`Session::inject`] and the other injection methods.
    ///
    /// Every optional input mode is on. Headless sessions back tests, snapshots and browser hosts.
    pub fn headless(size: Size, theme: Theme) -> Result<Self, Error> {
        Self::headless_session(size, theme, InputModes::ALL)
    }

    /// Open a headless session that accepts only the input reports `modes` enables.
    #[deprecated(
        since = "0.6.0",
        note = "use `Session::open(SessionOptions::headless(size).with_input(modes), theme)`"
    )]
    pub fn headless_with_input(size: Size, theme: Theme, modes: InputModes) -> Result<Self, Error> {
        Self::headless_session(size, theme, modes)
    }

    pub(crate) fn headless_session(
        size: Size,
        theme: Theme,
        modes: InputModes,
    ) -> Result<Self, Error> {
        cell_count(size)?;
        let mut session = Self::new(size, theme, Mode::Headless);
        session.headless_modes = modes;
        session.requested_input = modes;
        Ok(session)
    }

    /// Open a live, full-screen session on the process's terminal with the default input modes.
    ///
    /// Fails with [`Error::NoTerminal`] without a terminal and with [`Error::TerminalInUse`] when another live session is open.
    ///
    /// [`Session::open`] takes the other options: the backend, an inline
    /// viewport, the input reports and accessibility.
    pub fn live(theme: Theme) -> Result<Self, Error> {
        Self::open(SessionOptions::new(), theme)
    }

    /// Open a live terminal, requesting only the selected optional reports.
    #[deprecated(
        since = "0.6.0",
        note = "use `Session::open(SessionOptions::new().with_input(modes), theme)`"
    )]
    pub fn live_with_input(theme: Theme, modes: InputModes) -> Result<Self, Error> {
        Self::open(SessionOptions::new().with_input(modes), theme)
    }

    fn new(size: Size, theme: Theme, mode: Mode) -> Self {
        let event_loop = event_loop::LoopState::default();
        let mut scheduler = Scheduler::new(matches!(&mode, Mode::Headless));
        scheduler.set_notifier(event_loop.shared());
        Self {
            size,
            theme,
            theme_name: None,
            themes: theme::built_in_themes(),
            styles: Styles::default(),
            scheduler,
            event_loop,
            input_idle: true,
            text_width: Default::default(),
            wall_clock: if matches!(&mode, Mode::Headless) {
                wall_clock::WallClock::headless()
            } else {
                wall_clock::WallClock::Host
            },
            clock_sample: None,
            stylesheet_source: String::new(),
            devtools: None,
            accessibility: accessibility::SessionAccessibility::default(),
            screen_reader: None,
            image_protocol_override: None,
            image_file_root: None,
            browser_images: false,
            output: output::Output::default(),
            title: "Termite".into(),
            subtitle: String::new(),
            timeline: Timeline::default(),
            motion_frame_time: None,
            following_anchors: false,
            has_widget_motion: false,
            caret_blink_painted: None,
            scroll_motion: Default::default(),
            mode,
            root: None,
            frame: None,
            stream_cache: Default::default(),
            dirty: Invalidation::Layout,
            components: Components::default(),
            buttons: HashMap::new(),
            widget_events: VecDeque::new(),
            clipboard: None,
            clipboard_export: false,
            browser_effects: None,
            hyperlinks: false,
            terminal_pointer_shapes: false,
            terminal_caret: TerminalCaret::Off,
            bidi: BidiMode::Off,
            konsole: false,
            next_directory_ticket: 1,
            focus: None,
            maximized: None,
            deferred: Default::default(),
            mount_events: Default::default(),
            help_panel: false,
            loading: loading::LoadingCovers::default(),
            loading_sample: None,
            messages: message::Messages::default(),
            reactive: reactive::ReactiveState::default(),
            focus_notifications: routing::FocusNotifications::default(),
            component_notifications: Default::default(),
            clicks: routing::Clicks::default(),
            focus_reveal: false,
            input: VecDeque::new(),
            routing: Routing::default(),
            shortcuts: Shortcuts::default(),
            navigation: Navigation::default(),
            breakpoints: Breakpoints::default(),
            overlays: Overlays::default(),
            notifications: notification::Notifications::default(),
            tooltip: tooltip::AutomaticTooltip::default(),
            palette: Palette::default(),
            headless_modes: InputModes::default(),
            requested_input: InputModes::default(),
            cursor: None,
            authoring: authoring::Authoring::default(),
            syntax: Default::default(),
            owner_thread: std::marker::PhantomData,
        }
    }

    /// Validate `root` and make it the view, mounting and unmounting components by key.
    ///
    /// An invalid view leaves the previous one in place.
    pub fn submit(&mut self, root: Node) -> Result<(), Error> {
        self.submit_with_lifecycle(root).map(|_| ())
    }

    /// Atomically replace the view and report unmounts followed by mounts.
    /// Deferred and staged nodes that are not mounted yet are held back and
    /// reported later through [`Session::poll_deferred_mounts`].
    pub fn submit_with_lifecycle(&mut self, mut root: Node) -> Result<Vec<Lifecycle>, Error> {
        self.ensure_open()?;
        let mut validated = root.validate().map_err(Error::InvalidView)?;
        self.check_syntax_profiles(&root)?;
        let deferred = deferred_mount::DeferredMounts::strip(&mut root, &self.components);
        if !deferred.is_empty() {
            validated = root.validate().map_err(Error::InvalidView)?;
        }
        let changes = self.install_root(root, validated)?;
        self.deferred.adopt(deferred, &self.components);
        Ok(changes)
    }

    /// Replace the active tree with a validated root.
    pub(crate) fn install_root(
        &mut self,
        mut root: Node,
        validated: view::ValidatedView,
    ) -> Result<Vec<Lifecycle>, Error> {
        let view::ValidatedView {
            buttons,
            components,
        } = validated;
        if !self.styles.rule_margins
            && components
                .iter()
                .any(|component| component.kind == ComponentKind::Rule)
        {
            self.styles.rule_margins = true;
        }
        if let Some(previous) = &self.root {
            root.retain_widgets(previous);
        }
        root.observe_progress(self.scheduler.now());
        let changes = self
            .components
            .reconcile(components)
            .map_err(Error::InvalidView)?;
        for change in &changes {
            if let Lifecycle::Unmounted(component) = change {
                self.stream_cache.get_mut().unmount(component.id);
                self.syntax.forget(component.id.key);
                self.scheduler.unmount(component.id);
                self.scroll_motion.unmount(component.id);
                self.output.unmount(component.id);
                self.messages.unmount(component.id);
                self.reactive.unmount(component.id);
                self.routing.unmount(component.id);
                self.shortcuts.unmount(component.id);
                self.overlays.unmount(component.id);
                self.unmount_notifications(component.id);
                self.component_notifications.unmount(component.id);
                self.loading.unmount(component.id);
                if self.focus == Some(component.id.key) {
                    self.focus = None;
                }
            }
        }
        self.buttons = buttons.into_iter().collect();
        let previous = self.root.replace(root);
        self.open_initial_trees();
        self.reactive.acknowledge_composition(&self.components);
        self.mount_loading(&changes);
        self.reconcile_maximized();
        self.release_covered_capture();
        self.reconcile_focus();
        if self.focus_reveal
            && let (Some(previous), Some(current), Some(key), Some(frame)) = (
                previous.as_ref(),
                self.root.as_ref(),
                self.focus,
                self.frame.as_ref(),
            )
            && render::appended_stream_focus(previous, current, key, frame)
        {
            self.focus_reveal = false;
        }
        self.reconcile_tooltip();
        self.invalidate(Invalidation::Layout);
        Ok(changes)
    }

    /// Open declared tree branches on the active view and queue the
    /// directory requests they issue. A suspended view waits until it is
    /// active again, so its requests reach the host with live generations.
    pub(crate) fn open_initial_trees(&mut self) {
        if self.navigation.editing_inactive {
            return;
        }
        let Some(root) = self.root.as_mut() else {
            return;
        };
        let mut ticket = self.next_directory_ticket;
        let mut requests = Vec::new();
        root.open_initial_trees(&mut ticket, &mut requests);
        self.next_directory_ticket = ticket;
        for (key, outcome) in requests {
            self.queue_widget(key, outcome);
        }
    }

    /// Mounted components in view traversal order.
    pub fn components(&self) -> &[MountedComponent] {
        self.components.list()
    }

    /// The mounted component with `key`, if any.
    pub fn component(&self, key: Key) -> Option<MountedComponent> {
        self.components.get(key)
    }

    /// Select mounted components by stylesheet selector, in traversal order.
    pub fn query(&self, selector: &str) -> Result<Vec<Key>, Error> {
        self.query_components(selector, None, false)
    }

    /// Select mounted nodes in tree order, optionally limiting the search to descendants.
    /// With a parent and `children_only`, only immediate children are considered.
    pub fn query_components(
        &self,
        selector: &str,
        parent: Option<Key>,
        children_only: bool,
    ) -> Result<Vec<Key>, Error> {
        let mut keys = Vec::new();
        self.visit_component_query(selector, parent, children_only, |key, _| keys.push(key))?;
        Ok(keys)
    }

    /// Return the first matching component in breadth-first order, or report no match.
    pub fn query_one(
        &self,
        selector: &str,
        parent: Option<Key>,
        expected: Option<ComponentKind>,
    ) -> Result<MountedComponent, Error> {
        self.query_one_optional(selector, parent, expected)?
            .ok_or(Error::InvalidView(ViewError::QueryNoMatch))
    }

    /// Return the first breadth-first match when one exists.
    pub fn query_one_optional(
        &self,
        selector: &str,
        parent: Option<Key>,
        expected: Option<ComponentKind>,
    ) -> Result<Option<MountedComponent>, Error> {
        let mut first = None;
        self.visit_component_query(selector, parent, false, |key, depth| {
            if first.is_none_or(|(_, best_depth)| depth < best_depth) {
                first = Some((key, depth));
            }
        })?;
        let node = first.and_then(|(key, _)| self.component(key));
        if let (Some(node), Some(expected)) = (node, expected)
            && node.kind != expected
        {
            return Err(Error::InvalidView(ViewError::QueryKind {
                key: node.id.key,
                expected,
                actual: node.kind,
            }));
        }
        Ok(node)
    }

    fn visit_component_query(
        &self,
        selector: &str,
        parent: Option<Key>,
        children_only: bool,
        matched: impl FnMut(Key, usize),
    ) -> Result<(), Error> {
        self.ensure_open()?;
        if let Some(parent) = parent
            && self.component(parent).is_none()
        {
            return Err(Error::InvalidView(ViewError::UnknownComponent(parent)));
        }
        self.root.as_ref().map_or_else(
            || Ok(()),
            |root| {
                let scope = parent.or(children_only.then_some(root.key));
                stylesheet::visit_query(
                    &self.styles,
                    root,
                    selector,
                    self.selector_context(),
                    scope.map(|parent| (parent, children_only)),
                    matched,
                )
                .map_err(Error::InvalidStyle)
            },
        )
    }

    /// Atomically apply changes and report the affected keys once in submission order.
    pub fn update(&mut self, updates: &[Update]) -> Result<Changes, Error> {
        self.update_with(updates, |update| update.key, Node::apply_update)
    }

    pub(crate) fn update_with<U>(
        &mut self,
        updates: &[U],
        key_of: impl Fn(&U) -> Key,
        apply: impl Fn(&mut Node, &U, Invalidation) -> Result<Invalidation, ViewError>,
    ) -> Result<Changes, Error> {
        self.ensure_open()?;
        if updates.is_empty() {
            return Ok(Changes::default());
        }
        let mut root = self
            .root
            .clone()
            .ok_or(Error::InvalidView(ViewError::UnknownComponent(key_of(
                &updates[0],
            ))))?;
        let mut changes = Changes::default();
        let mut seen = std::collections::HashSet::new();
        let text_invalidation = self.styles.state_invalidation();
        for update in updates {
            let invalidation =
                apply(&mut root, update, text_invalidation).map_err(Error::InvalidView)?;
            changes.invalidation = changes.invalidation.max(invalidation);
            let key = key_of(update);
            if invalidation != Invalidation::None && seen.insert(key) {
                changes.keys.push(key);
            }
        }
        if changes.invalidation != Invalidation::None {
            self.root = Some(root);
            self.invalidate(changes.invalidation);
            self.reconcile_tooltip();
        }
        Ok(changes)
    }

    /// Advance the virtual time of a headless session.
    pub fn advance_clock(&mut self, elapsed: Duration) -> Result<(), Error> {
        self.ensure_open()?;
        self.scheduler.advance(elapsed)?;
        self.release_deferred_mounts(false)
    }

    /// Schedule a timer for the current generation of an owner node.
    ///
    /// The timer fires `action` after `delay`, then every `repeat` if given.
    /// [`Session::schedule_timer_with`] takes the other options.
    pub fn schedule_timer(
        &mut self,
        owner: Key,
        delay: Duration,
        repeat: Option<Duration>,
        action: ActionId,
    ) -> Result<TaskId, Error> {
        let mut options = TimerOptions::new(delay);
        options.repeat = repeat;
        self.schedule_timer_with(owner, options, action)
    }

    /// Schedule a timer with every option: an initial pause, a finite tick
    /// count, the missed-tick policy and a diagnostic name.
    ///
    /// ```
    /// use std::time::Duration;
    /// use termite::{Node, Session, Size, Theme, TimerMissedTicks, TimerOptions};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
    /// session.submit(Node::label(1, "clock"))?;
    /// let options = TimerOptions::new(Duration::from_secs(1))
    ///     .with_repeat(Duration::from_secs(1))
    ///     .with_missed_ticks(TimerMissedTicks::Skip)
    ///     .with_name("clock");
    /// let timer = session.schedule_timer_with(1, options, 9)?;
    /// assert_eq!(session.timer_info(timer)?.unwrap().name.as_deref(), Some("clock"));
    /// # Ok(())
    /// # }
    /// ```
    pub fn schedule_timer_with(
        &mut self,
        owner: Key,
        options: TimerOptions,
        action: ActionId,
    ) -> Result<TaskId, Error> {
        let owner = self.task_owner(owner)?;
        let missed_ticks = options.missed_ticks;
        let name = options.name.clone();
        self.scheduler
            .timer(owner, options, missed_ticks, action, name)
    }

    /// Schedule a timer with an optional initial pause and finite tick count.
    #[deprecated(since = "0.6.0", note = "use `schedule_timer_with`")]
    pub fn schedule_timer_with_options(
        &mut self,
        owner: Key,
        options: TimerOptions,
        action: ActionId,
    ) -> Result<TaskId, Error> {
        self.schedule_timer_with(owner, options, action)
    }

    /// Schedule a timer with an explicit missed-tick policy.
    #[deprecated(
        since = "0.6.0",
        note = "use `schedule_timer_with` and `TimerOptions::with_missed_ticks`"
    )]
    pub fn schedule_timer_with_policy(
        &mut self,
        owner: Key,
        options: TimerOptions,
        missed_ticks: TimerMissedTicks,
        action: ActionId,
    ) -> Result<TaskId, Error> {
        self.schedule_timer_with(owner, options.with_missed_ticks(missed_ticks), action)
    }

    /// Schedule a timer with an optional name for diagnostics.
    #[deprecated(
        since = "0.6.0",
        note = "use `schedule_timer_with`, `TimerOptions::with_missed_ticks` and `TimerOptions::with_name`"
    )]
    pub fn schedule_timer_named(
        &mut self,
        owner: Key,
        mut options: TimerOptions,
        missed_ticks: TimerMissedTicks,
        action: ActionId,
        name: Option<String>,
    ) -> Result<TaskId, Error> {
        options.missed_ticks = missed_ticks;
        options.name = name;
        self.schedule_timer_with(owner, options, action)
    }

    /// Inspect a pending timer without consuming a runtime event.
    pub fn timer_info(&self, ticket: TaskId) -> Result<Option<TimerInfo>, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.timer_info(ticket))
    }

    /// Pause, resume, or reset a pending timer. An expired or cancelled ticket returns false.
    pub fn control_timer(&mut self, id: TaskId, control: TimerControl) -> Result<bool, Error> {
        self.ensure_open()?;
        self.scheduler.control_timer(id, control)
    }

    /// Start background work on a native thread. The closure can observe
    /// cooperative cancellation. A nonempty group replaces earlier running
    /// work in the same owner and group.
    ///
    /// The closure returns `Ok(value)` or `Err(message)`, which
    /// [`Session::poll_runtime`] reports as [`WorkResult::Completed`] or
    /// [`WorkResult::Failed`]. The `u64` value is a status by design: it is
    /// the shape every binding and the C ABI share. Keep larger results on
    /// the application side (for example behind an `Arc<Mutex<_>>` or a
    /// channel) and use the value to find them.
    pub fn spawn_worker(
        &mut self,
        owner: Key,
        group: Option<u64>,
        work: impl FnOnce(Cancellation) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        let mut options = WorkerOptions::new();
        options.group = group;
        options.exclusive = group.is_some();
        self.spawn_worker_with(owner, options, move |context| work(context.cancellation()))
    }

    /// Start a native thread worker with every option: the group, the
    /// replacement policy and state notifications. The closure gets a
    /// thread-safe [`WorkerContext`] for progress and cancellation. The
    /// result shape is described at [`Session::spawn_worker`].
    ///
    /// ```
    /// use termite::{Node, Session, Size, Theme, WorkerOptions};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
    /// session.submit(Node::label(1, "busy"))?;
    /// let options = WorkerOptions::new().with_group(2).with_exclusive(true);
    /// let worker = session.spawn_worker_with(1, options, |context| {
    ///     if context.cancellation().is_cancelled() {
    ///         return Err("cancelled".into());
    ///     }
    ///     Ok(42)
    /// })?;
    /// assert_eq!(worker.get(), 1);
    /// # Ok(())
    /// # }
    /// ```
    pub fn spawn_worker_with(
        &mut self,
        owner: Key,
        options: WorkerOptions,
        work: impl FnOnce(WorkerContext) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        let owner = self.task_owner(owner)?;
        self.scheduler.worker(owner, options, options.notify, work)
    }

    /// Start a native thread worker with an explicit group replacement policy.
    #[deprecated(since = "0.6.0", note = "use `spawn_worker_with`")]
    pub fn spawn_worker_with_options(
        &mut self,
        owner: Key,
        options: WorkerOptions,
        work: impl FnOnce(Cancellation) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        self.spawn_worker_with(owner, options, move |context| work(context.cancellation()))
    }

    /// Start a native worker with a thread-safe progress and cancellation context.
    #[deprecated(since = "0.6.0", note = "use `spawn_worker_with`")]
    pub fn spawn_worker_with_context(
        &mut self,
        owner: Key,
        options: WorkerOptions,
        work: impl FnOnce(WorkerContext) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        self.spawn_worker_with(owner, options, work)
    }

    /// Spawn a worker and optionally publish status changes to the session queue.
    #[deprecated(
        since = "0.6.0",
        note = "use `spawn_worker_with` and `WorkerOptions::with_notify`"
    )]
    pub fn spawn_worker_with_notifications(
        &mut self,
        owner: Key,
        options: WorkerOptions,
        notify: bool,
        work: impl FnOnce(WorkerContext) -> Result<u64, String> + Send + 'static,
    ) -> Result<TaskId, Error> {
        self.spawn_worker_with(owner, options.with_notify(notify), work)
    }

    /// Register work performed by the host and return its generation-scoped ticket.
    pub fn begin_host_worker(&mut self, owner: Key, group: Option<u64>) -> Result<TaskId, Error> {
        let mut options = WorkerOptions::new();
        options.group = group;
        options.exclusive = group.is_some();
        self.begin_host_worker_with_options(owner, options)
    }

    /// Track a worker run by the host with an explicit group replacement policy.
    pub fn begin_host_worker_with_options(
        &mut self,
        owner: Key,
        options: WorkerOptions,
    ) -> Result<TaskId, Error> {
        self.register_host_worker(owner, options, WorkerLaunch::default())
    }

    /// Register host work, optionally waiting for an explicit start.
    pub fn register_host_worker(
        &mut self,
        owner: Key,
        options: WorkerOptions,
        launch: WorkerLaunch,
    ) -> Result<TaskId, Error> {
        let owner = self.task_owner(owner)?;
        self.scheduler.begin_host_worker(owner, options, launch)
    }

    /// Mark a pending host worker as running.
    pub fn start_host_worker(&mut self, ticket: TaskId) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.start_host_worker(ticket))
    }

    /// Inspect the status of an active worker.
    pub fn worker_status(&mut self, ticket: TaskId) -> Result<Option<WorkerStatusEvent>, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.worker_status(ticket))
    }

    /// Read one opted-in worker state change without consuming a runtime outcome.
    pub fn poll_worker_state(&mut self) -> Result<Option<WorkerStatusEvent>, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.poll_worker_state())
    }

    /// List active workers in ticket order. Completed and cancelled workers
    /// report their outcomes through `poll_runtime`.
    pub fn workers(&mut self) -> Result<Vec<WorkerInfo>, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.workers())
    }

    /// Read the current progress of an active worker.
    pub fn worker_progress(&mut self, id: TaskId) -> Result<Option<WorkerProgress>, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.worker_progress(id))
    }

    /// Update progress for an active host worker from the session owner thread.
    pub fn update_host_worker_progress(
        &mut self,
        id: TaskId,
        advance: u64,
        total: Option<WorkerTotal>,
    ) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self
            .scheduler
            .update_host_worker_progress(id, advance, total))
    }

    /// Cancel workers in a group, or all workers of the current owner if the
    /// group is omitted. The returned tickets are in creation order.
    pub fn cancel_workers(&mut self, owner: Key, group: Option<u64>) -> Result<Vec<TaskId>, Error> {
        let owner = self.task_owner(owner)?;
        Ok(self.scheduler.cancel_workers(owner, group))
    }

    /// Publish a host worker result on the owner thread. Stale tickets return false.
    pub fn finish_host_worker(&mut self, id: TaskId, result: WorkResult) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.finish_host_worker(id, result))
    }

    /// Cancel a timer or worker. Returns `false` when `id` names no running task.
    ///
    /// A cancelled worker reports [`WorkResult::Cancelled`].
    pub fn cancel_task(&mut self, id: TaskId) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.scheduler.cancel(id))
    }

    /// Read one ready timer or worker event without blocking terminal input.
    pub fn poll_runtime(&mut self) -> Result<Option<RuntimeEvent>, Error> {
        self.ensure_open()?;
        self.event_loop.clear_runtime_pending();
        self.advance_scroll_motion(self.scheduler.now(), false);
        let event = self.scheduler.poll();
        if event.is_none() {
            self.rearm_idle()?;
        }
        Ok(event)
    }

    /// Read the next runtime event with timing information for timer ticks.
    pub fn poll_runtime_with_timer_tick(
        &mut self,
    ) -> Result<Option<(RuntimeEvent, Option<TimerTick>)>, Error> {
        self.ensure_open()?;
        self.event_loop.clear_runtime_pending();
        self.advance_scroll_motion(self.scheduler.now(), false);
        let event = self.scheduler.poll_detailed(true);
        if event.is_none() {
            self.rearm_idle()?;
        }
        Ok(event)
    }

    fn task_owner(&self, key: Key) -> Result<ComponentId, Error> {
        self.ensure_open()?;
        self.component(key)
            .map(|value| value.id)
            .ok_or(Error::InvalidTask)
    }

    /// Replace the stylesheet with `css`.
    ///
    /// A stylesheet that fails to parse leaves the previous one in place and returns [`Error::InvalidStyle`].
    ///
    /// ```
    /// use termite::{Color, Node, Session, Size, Theme};
    ///
    /// # fn main() -> Result<(), termite::Error> {
    /// let mut session = Session::headless(Size::new(10, 1), Theme::default())?;
    /// session.submit(Node::label(1, "Saved").with_class("ok"))?;
    /// session.set_stylesheet(".ok { color: #00ff00; text-style: bold; }")?;
    /// let frame = session.draw()?;
    /// let cell = frame.cell(0, 0).unwrap();
    /// assert_eq!(cell.style.foreground, Color::Rgb(0, 255, 0));
    /// assert!(cell.style.bold);
    /// assert!(session.set_stylesheet(".ok { color: ").is_err());
    /// # Ok(())
    /// # }
    /// ```
    pub fn set_stylesheet(&mut self, css: &str) -> Result<(), Error> {
        self.with_text_width(|session| session.apply_stylesheet(css))
    }

    fn apply_stylesheet(&mut self, css: &str) -> Result<(), Error> {
        self.ensure_open()?;
        let filtered_presentation = self.styles.filters_presentation();
        let had_overflow = self.styles.uses_overflow;
        let invalidation = self.styles.replace(css).map_err(Error::InvalidStyle)?;
        css.clone_into(&mut self.stylesheet_source);
        self.stream_cache.get_mut().clear();
        self.invalidate(invalidation);
        if filtered_presentation || self.styles.filters_presentation() {
            self.reconcile_visibility();
        } else if had_overflow || self.styles.uses_overflow {
            self.reconcile_focus();
        }
        Ok(())
    }

    /// Replace the theme the view paints with.
    pub fn set_theme(&mut self, theme: Theme) -> Result<(), Error> {
        self.ensure_open()?;
        self.theme = theme;
        self.invalidate(Invalidation::Paint);
        Ok(())
    }

    /// Set the color token `name`, which stylesheets read as `$name`. Explicit tokens override every palette.
    pub fn set_color_token(&mut self, name: impl Into<String>, color: Color) -> Result<(), Error> {
        self.ensure_open()?;
        self.styles.tokens.insert(name.into(), color);
        self.styles.refresh_tokens();
        self.invalidate(self.styles.state_invalidation());
        Ok(())
    }

    /// Register a fallback color token, used until a palette that defines the name is selected.
    ///
    /// Unlike [`Session::set_color_token`], whose explicit tokens override every
    /// palette, a fallback sits below the selected palette: `switch_theme`
    /// replaces it with the palette's value. Application layers register their
    /// default colors this way, so switching between the `dark` and `light`
    /// palettes changes every token. Explicit tokens still take precedence.
    pub fn set_fallback_color_token(
        &mut self,
        name: impl Into<String>,
        color: Color,
    ) -> Result<(), Error> {
        self.ensure_open()?;
        self.styles.fallback_tokens.insert(name.into(), color);
        self.styles.refresh_tokens();
        self.invalidate(self.styles.state_invalidation());
        Ok(())
    }

    fn selector_context(&self) -> stylesheet::SelectorContext<'_> {
        stylesheet::SelectorContext {
            focus: self.focus,
            hovered: self.routing.hovered_key(),
            components: &self.components,
            routing: &self.routing,
            siblings: None,
            visible_parity: true,
            appearance: self.styles.appearance,
            inline: self.inline_viewport(),
            ansi: self.styles.ansi_state(),
            no_color: self.styles.no_color_state(),
            maximized_view: self.maximized.is_some(),
            screen: self.active_screen_classes(),
            motion: true,
        }
    }

    fn inline_viewport(&self) -> bool {
        match &self.mode {
            Mode::Live(terminal) | Mode::Suspended(terminal) => {
                matches!(terminal.viewport(), Viewport::Inline { .. })
            }
            Mode::Headless | Mode::Closed => false,
        }
    }

    /// Start, retarget and sample stylesheet transitions for the next frame.
    fn sync_style_transitions(&mut self, now: Duration) {
        if !self.styles.has_transition_state() {
            return;
        }
        let inline = self.inline_viewport();
        let ansi = self.styles.ansi_state();
        let no_color = self.styles.no_color_state();
        let context = stylesheet::SelectorContext {
            focus: self.focus,
            hovered: self.routing.hovered_key(),
            components: &self.components,
            routing: &self.routing,
            siblings: None,
            visible_parity: true,
            appearance: self.styles.appearance,
            inline,
            ansi,
            no_color,
            maximized_view: self.maximized.is_some(),
            screen: self.navigation.screen_classes(
                &self.breakpoints,
                self.root.as_ref().map(|root| root.key),
                self.size,
            ),
            motion: true,
        };
        if self.styles.sync_transitions(
            self.root.as_ref(),
            context,
            now,
            self.timeline.reduced_motion,
        ) {
            self.stream_cache.get_mut().clear();
            self.invalidate(Invalidation::Layout);
        }
    }

    /// The key of the focused component, if any.
    pub fn focused_key(&self) -> Option<Key> {
        self.focus
    }

    /// Queue a basic input for the next [`Session::poll`]. Fails with [`Error::NotHeadless`] on a live session.
    #[deprecated(
        since = "0.6.0",
        note = "use `inject_interaction` with an `InteractionInput`"
    )]
    #[allow(deprecated)]
    pub fn inject(&mut self, input: Input) -> Result<(), Error> {
        self.ensure_open()?;
        if !matches!(&self.mode, Mode::Headless) {
            return Err(Error::NotHeadless);
        }
        self.input.push_back(QueuedInput::Legacy(input));
        self.event_loop.input_queued();
        Ok(())
    }

    /// Wait up to `timeout` for one input, route it and return what it did.
    ///
    /// Returns [`Event::Idle`] when nothing arrived in time.
    ///
    /// Deprecated since 0.6: [`Session::poll_interaction`] reads the same
    /// input with its target and outcome, and [`Session::next_event`] also
    /// reads timers, workers and posted messages. Removal is planned for 0.7.
    #[deprecated(
        since = "0.6.0",
        note = "use `poll_interaction` (its `outcome` is this event) or `next_event`"
    )]
    pub fn poll(&mut self, timeout: Duration) -> Result<Event, Error> {
        self.with_text_width(|session| session.poll_with_profile(timeout))
    }

    fn poll_with_profile(&mut self, timeout: Duration) -> Result<Event, Error> {
        if !matches!(&self.mode, Mode::Closed) {
            self.expire_notifications();
        }
        self.reconcile_hidden_focus();
        let event = match self.next_input(timeout)? {
            None | Some(QueuedInput::OutsidePointer(_)) => Ok(Event::Idle),
            Some(QueuedInput::Legacy(input)) => self.dispatch_legacy(input),
            Some(QueuedInput::Interaction(input)) => {
                let target = match &input {
                    InteractionInput::Pointer { column, row, .. } if self.devtools.is_some() => {
                        self.refresh_frame()?.hit_test(*column, *row)
                    }
                    _ => None,
                };
                match self.devtools_intercept(&input, target) {
                    Some(event) => Ok(event),
                    None => self.dispatch_legacy(input.legacy()),
                }
            }
        };
        if self.devtools.is_some()
            && let Ok(event) = &event
        {
            if *event != Event::Idle {
                let outcome = *event;
                self.record_devtools(
                    devtools::DevtoolsEventKind::Input,
                    None,
                    || serde_json::json!({ "outcome": document::event(outcome) }),
                );
            }
            self.record_devtools_outcome(*event);
        }
        event
    }

    fn next_input(&mut self, timeout: Duration) -> Result<Option<QueuedInput>, Error> {
        if self.devtools.is_some() && !matches!(&self.mode, Mode::Closed) {
            self.service_devtools()?;
        }
        let input = match &mut self.mode {
            Mode::Closed => return Err(Error::Closed),
            Mode::Suspended(_) => None,
            Mode::Live(_) => self.next_live_input(timeout)?,
            Mode::Headless => {
                let input = self.input.pop_front();
                if input.is_none() && !timeout.is_zero() {
                    self.headless_wait(timeout)?;
                }
                input
            }
        };
        self.input_idle = input.is_none();
        if input.is_none() {
            // An idle poll observes a pending wake and re-arms the handle.
            self.event_loop.take_woken();
            self.rearm_idle()?;
        }
        Ok(input)
    }

    /// Sleep for a headless poll, answering inspector requests while it
    /// waits. Once a waker exists, a wake or post ends the wait early.
    fn headless_wait(&mut self, timeout: Duration) -> Result<(), Error> {
        let wakeable = self.event_loop.enabled();
        if !self.devtools_serving() {
            if wakeable {
                self.event_loop.wait_headless(timeout);
            } else {
                std::thread::sleep(timeout);
            }
            return Ok(());
        }
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() || self.service_devtools()? {
                return Ok(());
            }
            let slice = remaining.min(devtools::SERVICE_INTERVAL);
            if wakeable {
                if self.event_loop.wait_headless(slice) {
                    return Ok(());
                }
            } else {
                std::thread::sleep(slice);
            }
        }
    }

    /// Wait for live input, repainting a displayed clock at each second boundary
    /// that passes while the terminal is idle.
    fn next_live_input(&mut self, timeout: Duration) -> Result<Option<QueuedInput>, Error> {
        let deadline = std::time::Instant::now().checked_add(timeout);
        loop {
            let remaining = deadline.map_or(timeout, |deadline| {
                deadline.saturating_duration_since(std::time::Instant::now())
            });
            let boundary = self
                .clock_refresh_wait()
                .into_iter()
                .chain(self.loading_refresh_wait())
                .chain(
                    self.devtools_serving()
                        .then_some(devtools::SERVICE_INTERVAL),
                )
                .min()
                .filter(|wait| *wait < remaining);
            let wake = self.event_loop.blocking();
            let Mode::Live(terminal) = &mut self.mode else {
                return Ok(None);
            };
            let result = terminal.poll(boundary.unwrap_or(remaining), wake.as_deref());
            if matches!(result, Err(Error::Io(_))) {
                let _ = self.close();
            }
            let input = result?;
            let refocused = matches!(
                &input,
                Some(QueuedInput::Interaction(InteractionInput::TerminalFocus {
                    focused: true
                }))
            );
            if input.is_none() || refocused {
                self.refresh_due_clock()?;
                self.refresh_due_loading()?;
            }
            // An inspector change ends the wait so the application redraws.
            if input.is_none() && self.devtools.is_some() && self.service_devtools()? {
                return Ok(None);
            }
            if input.is_some() || boundary.is_none() || self.event_loop.interrupt_pending() {
                return Ok(input);
            }
        }
    }

    #[allow(deprecated)]
    fn dispatch_legacy(&mut self, input: Input) -> Result<Event, Error> {
        match input {
            Input::Tab | Input::BackTab => {
                self.step_focus(input == Input::BackTab);
                Ok(Event::Updated)
            }
            Input::Enter => Ok(self
                .focus
                .and_then(|key| self.buttons.get(&key))
                .map_or(Event::Updated, |&action| Event::Action(action))),
            Input::Escape => Ok(Event::Quit),
            Input::Interrupt => self.interrupt(),
            Input::Resize(size) => {
                cell_count(size)?;
                self.size = size;
                self.settle_tab_tracks();
                self.invalidate(Invalidation::Layout);
                Ok(Event::Resized(size))
            }
            Input::Pointer { column, row } => self
                .refresh_frame()?
                .hit_test(column, row)
                .map_or(Ok(Event::Updated), |key| Ok(Event::Targeted(key))),
            Input::Other => Ok(Event::Updated),
        }
    }

    fn invalidate(&mut self, kind: Invalidation) {
        self.dirty = self.dirty.max(kind);
    }

    /// Set the session title, which the header shows.
    pub fn set_title(&mut self, title: impl Into<String>) -> Result<(), Error> {
        self.ensure_open()?;
        self.title = title.into();
        self.invalidate_header();
        Ok(())
    }

    /// Set the text after the session title. Pass an empty string to clear it.
    pub fn set_subtitle(&mut self, subtitle: impl Into<String>) -> Result<(), Error> {
        self.ensure_open()?;
        self.subtitle = subtitle.into();
        self.invalidate_header();
        Ok(())
    }

    fn invalidate_header(&mut self) {
        self.invalidate(
            if self
                .frame
                .as_ref()
                .is_some_and(|frame| frame.chrome_measurements.header)
            {
                Invalidation::Layout
            } else {
                Invalidation::Paint
            },
        );
    }

    /// The session title.
    pub fn title(&self) -> Result<&str, Error> {
        self.ensure_open()?;
        Ok(&self.title)
    }

    /// Read the current session subtitle.
    pub fn subtitle(&self) -> Result<&str, Error> {
        self.ensure_open()?;
        Ok(&self.subtitle)
    }

    /// Read the title overrides of the active screen.
    pub fn screen_titles(&self) -> Result<&ScreenTitles, Error> {
        self.ensure_open()?;
        Ok(&self.navigation.titles)
    }

    /// Replace the active screen's title overrides. A missing value inherits the session value.
    pub fn set_screen_titles(&mut self, titles: ScreenTitles) -> Result<(), Error> {
        self.ensure_open()?;
        if self.navigation.titles != titles {
            self.navigation.titles = titles;
            self.invalidate_header();
        }
        Ok(())
    }

    fn refresh_frame(&mut self) -> Result<&RenderedFrame, Error> {
        let mut painted = self.paint_frame_cache()?;
        if std::mem::take(&mut self.focus_reveal)
            && let Some(key) = self.focus
        {
            painted |= self.reveal_list_descendant(key)?;
            let moves = self.reveal_arranged_component(key, RevealAlignment::NEAREST, false)?;
            self.supersede_reveal(&moves);
            painted |= !moves.is_empty();
        }
        if painted {
            self.flush_log_writes()?;
        }
        // A painted frame releases deferred nodes; any refresh is also a clock
        // step for stages, which matters for the realtime clock of a live session.
        let released = std::mem::take(&mut self.deferred.painted);
        self.release_deferred_mounts(released)?;
        if painted && self.accessibility.consumer.is_some() {
            self.observe_accessibility();
        }
        if painted && self.screen_reader.is_some() {
            self.observe_screen_reader();
        }
        Ok(self.frame.as_ref().expect("frame refreshed"))
    }

    fn paint_frame_cache(&mut self) -> Result<bool, Error> {
        self.paint_frame_at(self.scheduler.now())
    }

    fn motion_layout_changed(&self, now: Duration) -> bool {
        (self.timeline.active() || self.styles.motion.active())
            && self.motion_frame_time != Some(now)
    }

    fn paint_frame_at(&mut self, now: Duration) -> Result<bool, Error> {
        self.with_text_width(|session| session.paint_frame_with_profile(now))
    }

    fn paint_frame_with_profile(&mut self, now: Duration) -> Result<bool, Error> {
        self.expire_notifications();
        self.advance_scroll_motion(now, false);
        self.reconcile_maximized();
        self.reconcile_hidden_focus();
        self.reconcile_hidden_capture();
        self.sync_capture_notifications();
        self.sync_style_transitions(now);
        if self.motion_layout_changed(now) {
            self.invalidate(Invalidation::Layout);
        }
        let caret_blink = self.caret_blink_phase(now);
        if caret_blink != self.caret_blink_painted {
            self.invalidate(Invalidation::Paint);
        }
        self.reveal_due_tooltip(now);
        let wall_time = self.invalidate_stale_clock(now);
        self.invalidate_stale_loading(now);
        let layout_changed = self.dirty == Invalidation::Layout || self.frame.is_none();
        if self.has_widget_motion || layout_changed {
            self.advance_widget_motion(now, !layout_changed);
        }
        if self.dirty != Invalidation::None || self.frame.is_none() {
            self.routing.text_selection.refresh(self.root.as_ref());
            self.ensure_open()?;
            let hints = self
                .shortcuts
                .chrome_hints(&self.components, self.focused_key());
            let binding_table = self.binding_table()?;
            let (title, subtitle) = self.navigation.titles.resolve(&self.title, &self.subtitle);
            let details = render::Details {
                title,
                subtitle,
                hints: &hints,
                binding_table: &binding_table,
                contextual_help: contextual_help(self.root.as_ref(), &self.components, self.focus),
                selectors: self.selector_context(),
                hover_cell: self.routing.hover_cell,
                table_hover: self.routing.table_hover,
                scroll_pointer: self.routing.scroll_pointer,
                timeline: &self.timeline,
                now,
                stream_cache: Some(&self.stream_cache),
                syntax: Some(&self.syntax),
                maximized: self.maximized.map(|id| id.key),
                wall_time: &wall_time,
                loading: Some(&self.loading),
            };
            let mut frame = if self.navigation.is_modal() {
                self.draw_modal_stack(details)?
            } else {
                let mut frame = if let (Invalidation::Paint, Some(previous)) =
                    (self.dirty, &self.frame)
                    && !self.styles.uses_visibility
                    && !self.styles.uses_shadows
                    && !self.styles.uses_flow_edges
                    && !self.styles.uses_screen_overlays
                    && self.maximized.is_none()
                    && self.loading.is_empty()
                    // List paint measures items and places the cursor highlight.
                    // A paint-only change keeps the tree, so the previous
                    // frame records every mounted list.
                    && previous.list_layouts().is_empty()
                {
                    render::repaint(
                        previous,
                        self.theme,
                        &self.styles,
                        self.root.as_ref(),
                        details,
                    )
                } else {
                    render::draw(
                        self.size,
                        self.theme,
                        &self.styles,
                        self.root.as_ref(),
                        details,
                    )?
                };
                self.compose_select_menu(&mut frame, self.focus, self.transient_viewport());
                self.overlays.paint(&mut frame, None);
                frame
            };
            if self.help_panel
                && let Some(root) = self.root.as_ref()
            {
                render::paint_help_panel(&mut frame, self.theme, &self.styles, root, details);
            }
            self.compose_notifications(&mut frame);
            self.paint_tooltip(&mut frame);
            frame.quantize(&self.styles);
            self.routing.scroll_pointer.retain_visible_bars(&frame);
            if self.routing.split.retain_hover(
                self.root.as_ref(),
                &frame,
                self.routing.pointer_cell,
            ) {
                self.invalidate(Invalidation::Paint);
            }
            self.clock_sample = frame.chrome_measurements.clock.then_some(wall_time);
            self.loading_sample = frame
                .chrome_measurements
                .loading_animated
                .then(|| loading::phase(now));
            self.frame = Some(frame);
            self.deferred.painted = !self.deferred.is_empty();
            self.clamp_scroll_offsets();
            if !self.following_anchors && self.follow_scroll_anchors() {
                // A following region moved to its new end; arrange it at that offset.
                // One pass is enough, and a layout that ignores the offset cannot loop.
                self.invalidate(Invalidation::Layout);
                self.following_anchors = true;
                let painted = self.paint_frame_at(now);
                self.following_anchors = false;
                return painted;
            }
            self.sync_list_offsets();
            self.sync_markdown_viewports();
            self.sync_editor_scrolls();
            self.motion_frame_time = Some(now);
            self.caret_blink_painted = caret_blink;
            self.dirty = Invalidation::None;
            self.reconcile_select_menu();
            if layout_changed && self.has_widget_motion {
                // Resizing can change the destination of an in-flight log scroll.
                // Sample against the newly arranged viewport before returning.
                self.advance_widget_motion(now, true);
                if self.dirty != Invalidation::None {
                    self.paint_frame_at(now)?;
                }
            }
            self.sync_geometry_notifications();
            if let Some(devtools) = self.devtools.as_deref_mut() {
                // A draw that repaints after a layout pass still reports the layout.
                devtools.pending_pass = Some(if layout_changed {
                    devtools::FramePass::Layout
                } else {
                    devtools.pending_pass.unwrap_or(devtools::FramePass::Paint)
                });
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// The blink phase of the focused editor's caret at `now`: `Some(true)`
    /// while visible, `Some(false)` while hidden, and `None` without blinking.
    pub(crate) fn caret_blink_phase(&self, now: Duration) -> Option<bool> {
        let Some(Widget::Editor(widget)) = self.focus.and_then(|key| self.widget(key)) else {
            return None;
        };
        widget
            .editor
            .caret_blinks(self.timeline.reduced_motion)
            .then(|| editor::caret_blink_visible(self.timeline.caret_epoch, now))
    }

    /// Restart the caret blink in its visible phase.
    pub(crate) fn restart_caret_blink(&mut self) {
        self.timeline.caret_epoch = self.scheduler.now();
    }

    /// Opt into OSC 8 output when the application knows its terminal supports it.
    /// Semantic links remain available through input and frame targets in either mode.
    pub fn set_hyperlinks(&mut self, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        self.hyperlinks = enabled;
        Ok(())
    }

    /// Whether link text is written as terminal hyperlinks.
    pub fn hyperlinks(&self) -> Result<bool, Error> {
        self.ensure_open()?;
        Ok(self.hyperlinks)
    }

    /// Opt into Kitty OSC 22 output when the application knows the terminal supports it.
    /// Browser and headless sessions can resolve pointer styles without terminal output.
    pub fn set_terminal_pointer_shapes(&mut self, enabled: bool) -> Result<(), Error> {
        self.ensure_open()?;
        self.terminal_pointer_shapes = enabled;
        Ok(())
    }

    /// Choose whether a live terminal's cursor follows the focused field or
    /// editor caret (ABI 1.141). With [`TerminalCaret::Follow`], every
    /// draw moves the hidden terminal cursor to the caret cell, so terminal
    /// input methods draw their preedit and candidate window there. A
    /// cursor set with [`Session::set_cursor`] keeps priority. The default,
    /// [`TerminalCaret::Off`], leaves terminal output unchanged.
    pub fn set_terminal_caret(&mut self, mode: TerminalCaret) -> Result<(), Error> {
        self.ensure_open()?;
        self.terminal_caret = mode;
        Ok(())
    }

    /// Whether the terminal cursor follows the focused caret.
    pub fn terminal_caret(&self) -> Result<TerminalCaret, Error> {
        self.ensure_open()?;
        Ok(self.terminal_caret)
    }

    /// The resolved mouse pointer name, or no override for the transport's default.
    pub fn pointer_shape(&mut self) -> Result<Option<&'static str>, Error> {
        self.ensure_open()?;
        self.refresh_stylesheet();
        if self.routing.pointer_cell.is_none() && self.routing.capture_owner().is_none() {
            return Ok(None);
        }
        self.refresh_frame()?;
        Ok(self.pointer_shape_for(self.frame.as_ref().expect("frame refreshed")))
    }

    fn pointer_shape_for(&self, frame: &RenderedFrame) -> Option<&'static str> {
        if !self.input_modes().ok()?.mouse {
            return None;
        }
        if self.routing.scroll_pointer.capture().is_some() {
            return Some("grabbing");
        }
        let root = self.root.as_ref()?;
        let cell = self.routing.pointer_cell;
        let target = if let Some(owner) = self.routing.capture_owner() {
            owner.key
        } else {
            let (column, row) = cell?;
            if frame.notification_at(column, row).is_some()
                || !self.navigation.permits_pointer(frame.size(), column, row)
            {
                return None;
            }
            match self.popover_hit(column, row) {
                Some(hit) => hit?,
                None => frame.hit_test(column, row)?,
            }
        };
        let mut path = Vec::new();
        if !root.find_displayed_path(target, &mut path) {
            return None;
        }
        self.styles
            .pointer_shape(&path, self.selector_context(), |node| {
                node.default_pointer_shape(frame, &self.routing, cell)
            })
    }

    /// Lay out and paint the view, write the changes to a live terminal, and return the painted frame.
    pub fn draw(&mut self) -> Result<RenderedFrame, Error> {
        self.ensure_open()?;
        if self.devtools.is_some() {
            self.service_devtools()?;
        }
        let started = self.devtools_clock();
        if let Some(devtools) = self.devtools.as_deref_mut() {
            // Report only the passes this draw runs.
            devtools.pending_pass = None;
        }
        self.deliver_output()?;
        self.refresh_stylesheet();
        if let Mode::Live(terminal) = &mut self.mode {
            let size = match terminal.refresh_panel() {
                Ok(size) => size,
                Err(error) => {
                    let _ = self.close();
                    return Err(error);
                }
            };
            if let Some(size) = size.filter(|size| *size != self.size) {
                self.size = size;
                self.invalidate(Invalidation::Layout);
            }
        }
        let frame = self.refresh_frame()?.clone();
        let rendered = started.map(|started| started.elapsed());
        let frame = self.present_devtools(frame);
        let pointer = if self.terminal_pointer_shapes && matches!(&self.mode, Mode::Live(_)) {
            self.pointer_shape_for(&frame)
        } else {
            None
        };
        let flushing = self.devtools_clock();
        // Reduced motion keeps SGR blink out of every terminal backend; the
        // frame itself keeps the attribute for inspection and snapshots.
        let still = if self.timeline.reduced_motion && matches!(&self.mode, Mode::Live(_)) {
            frame.without_blink()
        } else {
            None
        };
        let caret = frame
            .caret
            .filter(|_| self.terminal_caret == TerminalCaret::Follow)
            .map(|caret| Cursor {
                column: caret.column,
                row: caret.row,
            });
        if let Mode::Live(terminal) = &mut self.mode
            && self.screen_reader.is_none()
            && let Err(error) = terminal.draw(
                still.as_ref().unwrap_or(&frame),
                self.hyperlinks,
                terminal::DrawCursors {
                    cursor: self.cursor,
                    caret,
                },
                pointer,
                self.image_protocol_override
                    .unwrap_or_else(|| terminal.image_protocol()),
                self.text_width.resync,
            )
        {
            let _ = self.close();
            return Err(error);
        }
        // The screen-reader mode writes its transcript instead of cells.
        self.write_screen_reader()?;
        if let Some(rendered) = rendered {
            let flush = flushing
                .filter(|_| matches!(&self.mode, Mode::Live(_)))
                .map(|flushing| flushing.elapsed());
            self.record_frame_timing(rendered, flush);
            self.observe_devtools_focus();
        }
        Ok(frame)
    }

    /// Close the session: drop the view, cancel tasks and restore a live terminal. Later calls fail with [`Error::Closed`].
    pub fn close(&mut self) -> Result<(), Error> {
        self.devtools = None;
        self.input.clear();
        self.widget_events.clear();
        self.clipboard = None;
        self.browser_effects = None;
        self.authoring = authoring::Authoring::default();
        self.routing = Routing::default();
        self.clicks.ready.clear();
        self.shortcuts = Shortcuts::default();
        self.navigation = Navigation::default();
        self.overlays = Overlays::default();
        self.notifications = notification::Notifications::default();
        self.tooltip = tooltip::AutomaticTooltip::default();
        self.palette = Palette::default();
        self.root = None;
        self.frame = None;
        self.scroll_motion.clear();
        self.stream_cache.get_mut().clear();
        self.components.clear();
        self.scheduler.close();
        self.output.close();
        self.timeline = Timeline::default();
        self.focus = None;
        self.maximized = None;
        self.deferred = Default::default();
        self.mount_events.clear();
        self.help_panel = false;
        self.loading = loading::LoadingCovers::default();
        self.loading_sample = None;
        self.messages = message::Messages::default();
        self.reactive = reactive::ReactiveState::default();
        self.focus_notifications = routing::FocusNotifications::default();
        self.component_notifications = Default::default();
        self.focus_reveal = false;
        self.buttons.clear();
        self.event_loop.close();
        if let Mode::Live(mut terminal) | Mode::Suspended(mut terminal) =
            std::mem::replace(&mut self.mode, Mode::Closed)
        {
            terminal.restore()?;
        }
        Ok(())
    }

    fn ensure_open(&self) -> Result<(), Error> {
        if matches!(&self.mode, Mode::Closed) {
            Err(Error::Closed)
        } else {
            Ok(())
        }
    }
}
