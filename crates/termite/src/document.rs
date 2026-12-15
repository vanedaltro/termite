//! Versioned dashboard documents used by the foreign bindings.

use std::{collections::BTreeMap, fmt::Write, io, num::NonZeroU16, time::Duration};

use serde::Deserialize;

// Bar chart, histogram and heatmap scene nodes (ABI 1.131).
#[path = "document_plots.rs"]
mod plots;
use serde_json::{Value, json};

use crate::{
    Calendar, CalendarDate, Chart, Chrome, DrawingCommand, DrawingShape, Pane, PaneMode, Progress,
    ProgressKind, ScreenTitles, Table, TableColumn, TableOptions, TableRow, Tree, TreeEntry,
    sparkline,
};

use crate::{
    AttributedRichText, AttributedTextSpan, Blink, Choice, ChoiceItem, ChoiceKind, Easing,
    EditMode, Editor, EditorSyntax, FLOATING_SELECT_ROWS, ListItem, LogHighlight, LogHighlightRule,
    LogScroll, LogView, LogWidth, MarkdownDocument, MarkdownView, Motion, MotionProperty,
    MotionTiming, MotionValue, RadioMode, RichText, SelectAppearance, SelectPresentation,
    SelectValuePolicy, StructuredList, TextAlign, TextAttributeOverrides, TextOverflow, TextSpan,
    TextStyle, TextTarget, Underline, Validation, ViewError, Widget,
};
use crate::{
    BindingScope, Color, ColorDepth, CommandEntry, Cursor, DiagnosticLevel, Dock, DrawText, Edge,
    Error, Event, Geometry, Grid, GridItem, InputModes, InteractionInput, Invalidation, Key,
    KeyBinding, Layer, LegacyInput, Lifecycle, MountedComponent, Node, Overlay, OverlayKind,
    Property, Rect, RoutedInput, RuntimeEvent, ScreenKind, Session, SessionOptions, Size, Style,
    Theme, ThemeAppearance, ThemePalette, Track, Update, WorkResult,
};

/// A malformed dashboard document or a failed runtime operation.
///
/// New variants may be added in a minor release, so a `match` needs a
/// wildcard arm.
#[derive(Debug)]
#[non_exhaustive]
pub enum DocumentError {
    /// The document is not valid JSON or does not match the schema.
    Syntax(serde_json::Error),
    /// A runtime operation the document requested failed.
    Runtime(Error),
    /// Markup text in the document could not be parsed.
    Markup(crate::MarkupError),
    /// A color code does not name a color.
    InvalidColor(u32),
    /// A log highlight rule's regular expression is invalid.
    InvalidLogHighlight(crate::PatternError),
}

impl From<Error> for DocumentError {
    fn from(value: Error) -> Self {
        Self::Runtime(value)
    }
}

impl std::fmt::Display for DocumentError {
    /// A short context message; the wrapped error is the
    /// [`source`](std::error::Error::source), so error reporters print each
    /// message once.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(_) => formatter.write_str("invalid scene document"),
            Self::Runtime(_) => formatter.write_str("scene operation failed"),
            Self::Markup(_) => formatter.write_str("invalid markup in scene document"),
            Self::InvalidColor(color) => write!(formatter, "invalid dashboard color code {color}"),
            Self::InvalidLogHighlight(_) => formatter.write_str("invalid log highlight pattern"),
        }
    }
}

impl std::error::Error for DocumentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Syntax(error) => Some(error),
            Self::Runtime(error) => Some(error),
            Self::Markup(error) => Some(error),
            Self::InvalidLogHighlight(error) => Some(error),
            Self::InvalidColor(_) => None,
        }
    }
}

impl DocumentError {
    /// The most specific message, which scene protocol replies carry.
    pub(crate) fn detail(&self) -> String {
        match self {
            Self::Syntax(error) => error.to_string(),
            Self::Runtime(error) => error.detail(),
            Self::Markup(error) => error.to_string(),
            Self::InvalidColor(_) => self.to_string(),
            Self::InvalidLogHighlight(error) => error.to_string(),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Submit {
        root: SceneNode,
    },
    Query {
        selector: String,
        parent: Option<Key>,
        #[serde(default)]
        children_only: bool,
    },
    QueryOne {
        selector: String,
        parent: Option<Key>,
        expect_kind: Option<crate::ComponentKind>,
        #[serde(default)]
        optional: bool,
    },
    Update {
        changes: Vec<SceneUpdate>,
    },
    Stylesheet {
        css: String,
    },
    Theme {
        theme: SceneTheme,
    },
    RegisterTheme {
        name: String,
        appearance: ThemeAppearance,
        styles: SceneTheme,
        #[serde(default)]
        tokens: BTreeMap<String, u32>,
    },
    SwitchTheme {
        name: String,
    },
    ThemeNames {},
    ThemeContrast {
        theme: String,
        #[serde(default)]
        level: crate::contrast::Level,
    },
    ContrastAudit {
        #[serde(default)]
        level: crate::contrast::Level,
    },
    SyntaxCatalog {},
    DefineSyntaxTheme {
        name: String,
        styles: BTreeMap<String, SceneSyntaxStyle>,
    },
    RemoveSyntaxTheme {
        name: String,
    },
    DefineSyntaxProfile {
        name: String,
        grammar: String,
        theme: String,
        query: Option<String>,
    },
    RemoveSyntaxProfile {
        name: String,
    },
    RemoveSyntaxGrammar {
        name: String,
    },
    ThemeState {},
    Token {
        name: String,
        color: u32,
        #[serde(default)]
        fallback: bool,
    },
    ColorDepth {
        depth: SceneDepth,
    },
    ColorPolicy {
        #[serde(default)]
        palette: ScenePaletteHandling,
        #[serde(default)]
        no_color: SceneNoColor,
        ansi_palette: Option<[u32; 16]>,
    },
    ColorPolicyState {},
    TextWidth {
        #[serde(default)]
        profile: SceneTextWidthBase,
        #[serde(default)]
        ambiguous: crate::text::AmbiguousWidth,
        #[serde(default)]
        overrides: BTreeMap<SceneClusterClass, SceneClassWidth>,
        #[serde(default)]
        probe: bool,
        probe_timeout_ms: Option<u64>,
        resync: Option<bool>,
    },
    TextWidthState {},
    AdvanceClock {
        millis: u64,
    },
    Post {
        tag: u64,
        payload: Option<String>,
    },
    PollPosted {},
    Wake {},
    NextDeadline {},
    Timer {
        owner: Key,
        delay_ms: u64,
        repeat_ms: Option<u64>,
        ticks: Option<u64>,
        #[serde(default)]
        paused: bool,
        #[serde(default)]
        missed_ticks: crate::TimerMissedTicks,
        action: u64,
        name: Option<String>,
    },
    ControlTimer {
        ticket: u64,
        control: crate::TimerControl,
    },
    TimerState {
        ticket: u64,
    },
    BeginWorker {
        owner: Key,
        group: Option<u64>,
        exclusive: Option<bool>,
        #[serde(default)]
        deferred: bool,
        #[serde(default)]
        notify: bool,
    },
    StartWorker {
        ticket: u64,
    },
    WorkerState {
        ticket: u64,
    },
    PollWorkerState {},
    Workers {},
    WorkerProgress {
        ticket: u64,
    },
    UpdateWorkerProgress {
        ticket: u64,
        #[serde(default)]
        advance: u64,
        total: Option<crate::WorkerTotal>,
    },
    CancelWorkers {
        owner: Key,
        group: Option<u64>,
    },
    FinishWorker {
        ticket: u64,
        outcome: WorkerOutcome,
    },
    CancelTask {
        ticket: u64,
    },
    PollRuntime {
        #[serde(default)]
        timer_details: bool,
    },
    DefineReactive {
        name: String,
        value: Value,
        #[serde(default)]
        rule: crate::ReactiveRule,
    },
    DeriveReactive {
        name: String,
        expression: crate::ReactiveExpression,
    },
    ReactiveValue {
        name: String,
    },
    SetReactive {
        edits: Vec<crate::ReactiveEdit>,
    },
    WatchReactive {
        owner: Key,
        name: String,
        action: u64,
        #[serde(default)]
        refresh: crate::ReactiveEffect,
    },
    PollReactive {},
    RefreshComponent {
        key: Key,
        refresh: crate::ReactiveEffect,
    },
    PendingRecomposition {},
    ScrollState {
        key: Key,
    },
    AnchorScroll {
        key: Key,
        #[serde(default = "default_true")]
        anchor: bool,
    },
    ScrollTo {
        key: Key,
        x: Option<u16>,
        y: Option<u16>,
        #[serde(default)]
        force: bool,
        motion: Option<SceneScrollMotion>,
    },
    ScrollBy {
        key: Key,
        x: Option<i32>,
        y: Option<i32>,
        #[serde(default)]
        force: bool,
        motion: Option<SceneScrollMotion>,
    },
    RevealComponent {
        key: Key,
        #[serde(default)]
        force: bool,
        #[serde(default)]
        align: crate::RevealAlignment,
        motion: Option<SceneScrollMotion>,
    },
    Input {
        input: SceneInput,
    },
    Poll {
        timeout_ms: u32,
    },
    InputModes {},
    ConfigureInputModes {
        modes: InputModes,
    },
    SetHeadlessInputModes {
        modes: InputModes,
    },
    InjectInteraction {
        input: InteractionInput,
    },
    PollInteraction {
        timeout_ms: u32,
    },
    PollInteractionWithPointerBoundaries {
        timeout_ms: u32,
    },
    Focus {
        key: Key,
    },
    Maximize {
        key: Key,
        #[serde(default)]
        container: bool,
    },
    RestoreMaximized {},
    Maximized {},
    PollDeferredMounts {},
    SetEscapeToRestore {
        enabled: bool,
    },
    EscapeToRestore {},
    PollFocusEvents {},
    PollClick {},
    SetClickInterval {
        interval_ms: u64,
    },
    BindMessage {
        owner: Key,
        name: String,
        action: u64,
    },
    BindNamedAction {
        scope: BindingScope,
        name: String,
        action: u64,
    },
    BeginMessage {
        target: Option<Key>,
        message: crate::Message,
    },
    AdvanceMessage {
        ticket: u64,
        sequence: u16,
        #[serde(default)]
        control: crate::MessageControl,
    },
    CancelMessage {
        ticket: u64,
    },
    TextRecipient {
        key: Key,
        enabled: bool,
    },
    CapturePointer {
        owner: Option<Key>,
    },
    ComponentNotifications {
        key: Key,
        enabled: bool,
    },
    PollComponentNotification {},
    BindKey {
        scope: BindingScope,
        binding: KeyBinding,
    },
    KeyHints {},
    SetKeymap {
        keymap: crate::Keymap,
    },
    UpdateKeymap {
        keymap: crate::Keymap,
    },
    Keymap {},
    RegisterBinding {
        scope: BindingScope,
        binding: KeyBinding,
        #[serde(default)]
        presentation: SceneBindingPresentation,
        #[serde(default)]
        availability: crate::BindingAvailability,
    },
    SetBindingAvailability {
        scope: BindingScope,
        shortcut: crate::Shortcut,
        availability: crate::BindingAvailability,
    },
    SetBindingHeading {
        scope: BindingScope,
        heading: Option<String>,
    },
    BindingTable {},
    HeaderTall {
        key: Key,
    },
    SetHeaderTall {
        key: Key,
        tall: bool,
    },
    SetDigits {
        key: Key,
        text: String,
    },
    SetBigText {
        key: Key,
        text: String,
    },
    AppendChartPoints {
        key: Key,
        dataset: SceneDatasetSelector,
        #[serde(default)]
        points: Vec<SceneChartPoint>,
    },
    AppendSparklineSamples {
        key: Key,
        #[serde(default)]
        samples: Vec<Option<SceneSparklineSample>>,
        capacity: Option<usize>,
    },
    SetLoading {
        key: Key,
        loading: SceneLoading,
    },
    Loading {
        key: Key,
    },
    HeaderClock {
        key: Key,
    },
    SetHeaderClock {
        key: Key,
        clock: Option<SceneHeaderClock>,
    },
    WallTime {},
    SetWallTime {
        #[serde(deserialize_with = "wall_time")]
        time: crate::WallTime,
    },
    NameScreen {
        name: String,
    },
    PushScreen {
        name: String,
        screen: ScreenKind,
        root: SceneNode,
        #[serde(default)]
        titles: ScreenTitles,
    },
    ReplaceScreen {
        name: String,
        root: SceneNode,
    },
    PopScreen {
        result: Option<String>,
    },
    ScreenStack {},
    AddScreenMode {
        name: String,
        root: SceneNode,
        #[serde(default)]
        titles: ScreenTitles,
    },
    SwitchScreenMode {
        name: String,
    },
    RemoveScreenMode {
        name: String,
    },
    ActiveScreenMode {},
    ScreenModes {},
    PollNavigation {},
    ShowOverlay {
        id: u64,
        overlay: OverlayKind,
        bounds: Rect,
        text: String,
        style: SceneStyle,
        owner: Option<Key>,
    },
    DismissOverlay {
        id: u64,
    },
    Overlays {},
    Notify {
        title: Option<String>,
        #[serde(default)]
        severity: crate::NotificationSeverity,
        body: Option<SceneNotificationBody>,
        timeout_ms: Option<u64>,
        owner: Option<Key>,
    },
    DismissNotification {
        id: u64,
    },
    ClearNotifications {},
    Notifications {},
    PollNotification {},
    TooltipOptions {
        delay_ms: Option<u64>,
        max_width: Option<u16>,
    },
    Tooltip {},
    SetCommandProviders {
        providers: Vec<String>,
    },
    BeginCommandQuery {
        text: String,
        #[serde(default)]
        mode: crate::CommandMatchMode,
    },
    PublishCommands {
        ticket: u64,
        provider: String,
        entries: Vec<CommandEntry>,
    },
    CommandMatches {},
    InvokeCommand {
        provider: String,
        id: String,
    },
    CancelCommandQuery {},
    SetSystemCommands {
        #[serde(default)]
        provider: bool,
        #[serde(default)]
        quit_action: Option<crate::ActionId>,
    },
    SystemCommands {},
    HelpPanel {},
    SetHelpPanel {
        shown: bool,
    },
    TextAt {
        column: u16,
        row: u16,
    },
    MarkdownHeadings {
        source: String,
    },
    StartTransition {
        id: u64,
        from: MotionValue,
        to: MotionValue,
        timing: SceneMotionTiming,
        #[serde(default)]
        delay_ms: u64,
        #[serde(default)]
        easing: Easing,
    },
    TransitionValue {
        id: u64,
    },
    CancelTransition {
        id: u64,
    },
    /// Set reduced motion, or read it when `enabled` is omitted.
    ReducedMotion {
        enabled: Option<bool>,
    },
    PollMotion {},
    Hyperlinks {},
    SetHyperlinks {
        enabled: bool,
    },
    PointerShape {},
    SetTerminalPointerShapes {
        enabled: bool,
    },
    TerminalCaret {},
    SetTerminalCaret {
        mode: crate::TerminalCaret,
    },
    /// Read the bidi setting (ABI 1.145).
    Bidi {},
    /// Choose whether layout reorders bidirectional text (ABI 1.145).
    SetBidi {
        mode: crate::BidiMode,
    },
    SuspendTerminal {},
    ResumeTerminal {},
    TerminalSuspended {},
    Clipboard {},
    SetClipboard {
        value: Option<String>,
    },
    TextSelection {},
    CopyTextSelection {},
    ClearTextSelection {},
    SetScreenSelection {
        enabled: bool,
    },
    ScreenSelection {},
    ClipboardExport {},
    SetClipboardExport {
        enabled: bool,
    },
    CopyToClipboard {
        text: String,
    },
    Bell {},
    JumpMarkdown {
        key: Key,
        heading: usize,
    },
    AppendMarkdown {
        key: Key,
        source: String,
    },
    FinishMarkdown {
        key: Key,
    },
    SetTitle {
        title: String,
    },
    Subtitle {},
    SetSubtitle {
        subtitle: String,
    },
    ScreenTitles {},
    SetScreenTitles {
        titles: ScreenTitles,
    },
    SetBreakpoints {
        horizontal: Option<Vec<crate::Breakpoint>>,
        vertical: Option<Vec<crate::Breakpoint>>,
    },
    Breakpoints {},
    SetScreenBreakpoints {
        horizontal: Option<Vec<crate::Breakpoint>>,
        vertical: Option<Vec<crate::Breakpoint>>,
    },
    ScreenBreakpoints {},
    BreakpointClasses {},
    SetPane {
        key: Key,
        pane: Option<Key>,
    },
    ActivePane {
        key: Key,
    },
    SetSplitSizes {
        key: Key,
        sizes: Vec<crate::SplitLength>,
    },
    SetSplitCollapsed {
        key: Key,
        pane: Key,
        collapsed: bool,
    },
    /// ABI 1.133: set or reset an interactive chart's view.
    SetChartView {
        key: Key,
        #[serde(default)]
        view: Option<SceneChartView>,
    },
    FinishDirectory {
        key: Key,
        ticket: u64,
        result: SceneDirectoryResult,
    },
    AppendLog {
        key: Key,
        spans: Vec<SceneAttributedSpan>,
        scroll_end: Option<bool>,
        #[serde(default)]
        animate: bool,
    },
    AppendWrappedLog {
        key: Key,
        spans: Vec<SceneAttributedSpan>,
        width: Option<NonZeroU16>,
        expand: Option<bool>,
        shrink: Option<bool>,
        scroll_end: Option<bool>,
        #[serde(default)]
        animate: bool,
    },
    AppendLogNode {
        key: Key,
        node: SceneNode,
        width: Option<NonZeroU16>,
        expand: Option<bool>,
        shrink: Option<bool>,
        rows: NonZeroU16,
        scroll_end: Option<bool>,
        #[serde(default)]
        animate: bool,
    },
    WriteLog {
        key: Key,
        text: String,
        #[serde(default)]
        wrap: bool,
        width: Option<NonZeroU16>,
        expand: Option<bool>,
        shrink: Option<bool>,
        scroll_end: Option<bool>,
        #[serde(default)]
        animate: bool,
    },
    AppendLogLines {
        key: Key,
        lines: Vec<String>,
        scroll_end: Option<bool>,
        #[serde(default)]
        animate: bool,
    },
    AppendLogValue {
        key: Key,
        value: Value,
        scroll_end: Option<bool>,
        #[serde(default)]
        animate: bool,
    },
    ClearLog {
        key: Key,
    },
    RouteOutput {
        stream: crate::OutputStream,
        key: Option<Key>,
    },
    WriteOutput {
        stream: crate::OutputStream,
        text: String,
    },
    SubscribeOutput {
        key: Key,
        streams: Vec<crate::OutputStream>,
        #[serde(default)]
        delivery: crate::OutputDelivery,
    },
    UnsubscribeOutput {
        key: Key,
    },
    ScrollLog {
        key: Key,
        x: u16,
        y: usize,
    },
    PollWidget {},
    WidgetState {
        key: Key,
    },
    SetRadioValue {
        key: Key,
        item: Key,
        value: bool,
        generation: Option<u64>,
    },
    ValidateField {
        key: Key,
    },
    BeginFieldValidation {
        key: Key,
    },
    FinishFieldValidation {
        key: Key,
        ticket: crate::FieldValidationTicket,
        results: Vec<crate::FieldValidationResult>,
    },
    BeginFieldCompletion {
        key: Key,
    },
    FinishFieldCompletion {
        key: Key,
        ticket: crate::FieldCompletionTicket,
        completion: Option<String>,
    },
    SortTable {
        key: Key,
        columns: Vec<crate::TableSort>,
    },
    MoveTableCursor {
        key: Key,
        row: Option<Key>,
        column: Option<Key>,
        reveal: Option<bool>,
        #[serde(default)]
        animate: bool,
    },
    ApplyEditorSuggestion {
        key: Key,
        index: usize,
    },
    Inspect {
        selector: Option<String>,
    },
    DevtoolsStart {
        #[serde(default = "default_true")]
        server: bool,
        event_limit: Option<usize>,
    },
    DevtoolsStop {},
    DevtoolsStatus {},
    DevtoolsTree {},
    /// ABI 1.140: the semantic accessibility tree of the active screen.
    AccessibilityTree {
        root: Option<Key>,
        bounds: Option<bool>,
    },
    /// ABI 1.140: the linear screen-reader rendering of the active screen.
    AccessibilityText {
        width: Option<u16>,
    },
    /// ABI 1.140: tree changes and announcements since the previous call.
    AccessibilityEvents {},
    /// ABI 1.140: queue a message for assistive technology.
    Announce {
        text: String,
        #[serde(default)]
        politeness: crate::accessibility::Politeness,
    },
    /// ABI 1.146: turn the screen-reader mode of a headless session on or
    /// off, or read it when `enabled` is omitted.
    ScreenReader {
        enabled: Option<bool>,
    },
    /// ABI 1.146: the screen-reader transcript lines since the previous call.
    ScreenReaderTranscript {},
    DevtoolsStyle {
        key: Key,
    },
    DevtoolsEvents {
        #[serde(default)]
        since: u64,
        #[serde(default)]
        kinds: Vec<crate::devtools::DevtoolsEventKind>,
    },
    DevtoolsTimings {},
    DevtoolsSelect {
        key: Option<Key>,
    },
    DevtoolsInspectMode {
        enabled: bool,
    },
    DevtoolsContrastOverlay {
        level: Option<crate::contrast::Level>,
    },
    DevtoolsStylesheet {},
    DevtoolsApplyStylesheet {
        css: String,
    },
    InspectCell {
        column: u16,
        row: u16,
        #[serde(default)]
        attributes: bool,
    },
    SnapshotAttributed {},
    SnapshotSvg {},
    SnapshotText {},
    FrameState {},
    SnapshotDiff {
        expected: String,
        actual: Option<String>,
        #[serde(default)]
        name: Option<String>,
    },
    WatchStylesheet {
        path: String,
    },
    UnwatchStylesheet {},
    PollDiagnostic {},
    ReportDiagnostic {
        level: DiagnosticLevel,
        message: String,
        key: Option<Key>,
    },
    TransportCapabilities {},
    /// Force an image protocol for the session and enable image file paths.
    ImageOptions {
        protocol: Option<crate::ImageProtocol>,
        file_root: Option<String>,
    },
    BackendProfiles {},
    FeatureCapabilities {},
    Cursor {},
    SetCursor {
        cursor: Option<Cursor>,
    },
    ClearViewport {},
    ScrollRows {
        top: u16,
        bottom: u16,
        amount: i16,
    },
    InsertBefore {
        text: String,
    },
    Draw {},
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneDirectoryResult {
    Entries(Vec<TreeEntry>),
    Error(String),
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum WorkerOutcome {
    Completed { value: u64 },
    Failed { message: String },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SceneInput {
    Tab {},
    BackTab {},
    Enter {},
    Escape {},
    Interrupt {},
    Resize { columns: u16, rows: u16 },
    Pointer { column: u16, row: u16 },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneMotionTiming {
    Millis(u64),
    Speed(f64),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneScrollMotion {
    timing: SceneMotionTiming,
    #[serde(default)]
    easing: Easing,
    action: Option<u64>,
}

fn scroll_options(force: bool, motion: Option<SceneScrollMotion>) -> crate::ScrollOptions {
    crate::ScrollOptions {
        force,
        motion: motion.map(|motion| crate::ScrollMotion {
            timing: motion.timing.into(),
            easing: motion.easing,
            action: motion.action,
        }),
    }
}

impl From<SceneMotionTiming> for MotionTiming {
    fn from(timing: SceneMotionTiming) -> Self {
        match timing {
            SceneMotionTiming::Millis(ms) => Self::Duration(Duration::from_millis(ms)),
            SceneMotionTiming::Speed(units_per_second) => Self::Speed(units_per_second),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum ScenePaletteHandling {
    #[default]
    Native,
    Rgb,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SceneNoColor {
    Explicit(bool),
    Sample(SceneNoColorSource),
}

impl Default for SceneNoColor {
    fn default() -> Self {
        Self::Explicit(false)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneNoColorSource {
    Environment,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum SceneTextWidthBase {
    #[default]
    Unicode,
    Grapheme,
    Codepoints,
    Fallback,
}

/// The cluster classes that take a width override (every class but `other`).
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
enum SceneClusterClass {
    EmojiVs16,
    EmojiVs15,
    EmojiZwj,
    EmojiModifier,
    Flag,
    LoneRegional,
    Keycap,
    EmojiTag,
    HangulJamo,
    IndicSpacing,
    IndicConjunct,
    Ambiguous,
}

impl SceneClusterClass {
    fn class(self) -> crate::text::ClusterClass {
        use crate::text::ClusterClass;
        match self {
            Self::EmojiVs16 => ClusterClass::EmojiVs16,
            Self::EmojiVs15 => ClusterClass::EmojiVs15,
            Self::EmojiZwj => ClusterClass::EmojiZwj,
            Self::EmojiModifier => ClusterClass::EmojiModifier,
            Self::Flag => ClusterClass::Flag,
            Self::LoneRegional => ClusterClass::LoneRegional,
            Self::Keycap => ClusterClass::Keycap,
            Self::EmojiTag => ClusterClass::EmojiTag,
            Self::HangulJamo => ClusterClass::HangulJamo,
            Self::IndicSpacing => ClusterClass::IndicSpacing,
            Self::IndicConjunct => ClusterClass::IndicConjunct,
            Self::Ambiguous => ClusterClass::Ambiguous,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum SceneClassWidth {
    Cells(u8),
    Rule(SceneCodepoints),
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum SceneCodepoints {
    Codepoints,
}

fn class_width_value(width: crate::text::ClassWidth) -> Value {
    match width {
        crate::text::ClassWidth::Cells(cells) => json!(cells),
        crate::text::ClassWidth::Codepoints => json!("codepoints"),
    }
}

fn ambiguous_name(ambiguous: crate::text::AmbiguousWidth) -> &'static str {
    match ambiguous {
        crate::text::AmbiguousWidth::Narrow => "narrow",
        crate::text::AmbiguousWidth::Wide => "wide",
    }
}

/// The `text_width` and `text_width_state` reply.
fn text_width_state(state: &crate::TextWidthState) -> Value {
    let profile = state.profile;
    let overrides: serde_json::Map<String, Value> = profile
        .overrides()
        .map(|(class, width)| (class.name().to_owned(), class_width_value(width)))
        .collect();
    let setting = &state.setting;
    let requested: serde_json::Map<String, Value> = setting
        .overrides
        .iter()
        .map(|&(class, width)| (class.name().to_owned(), class_width_value(width)))
        .collect();
    json!({
        "base": match profile.base {
            crate::text::WidthBase::Unicode => "unicode",
            crate::text::WidthBase::Grapheme => "grapheme",
            crate::text::WidthBase::Codepoints => "codepoints",
        },
        "ambiguous": ambiguous_name(profile.ambiguous),
        "overrides": overrides,
        "default": profile.is_default(),
        "resync": state.resync,
        "fallback": state.fallback,
        "setting": {
            "profile": setting.base.name(),
            "ambiguous": ambiguous_name(setting.ambiguous),
            "overrides": requested,
            "probe": setting.probe,
            "probe_timeout_ms": u64::try_from(setting.probe_timeout.as_millis()).unwrap_or(u64::MAX),
            "resync": setting.resync,
        },
        "terminal": state.terminal.as_ref().map(|terminal| json!({
            "term_program": terminal.term_program,
            "term": terminal.term,
            "vte": terminal.vte,
            "windows_terminal": terminal.windows_terminal,
            "xtversion": terminal.xtversion,
        })),
        "probe": state.probe.as_ref().map(|probe| json!({
            "ran": probe.ran,
            "skipped": probe.skipped,
            "widths": probe
                .widths
                .iter()
                .map(|(class, width)| (class.name().to_owned(), json!(width)))
                .collect::<serde_json::Map<String, Value>>(),
            "missing": probe.missing.iter().map(|class| class.name()).collect::<Vec<_>>(),
            "mode_2027_before": probe.mode_2027_before.name(),
            "mode_2027": probe.mode_2027.name(),
            "mode_2027_enabled": probe.mode_2027_enabled,
            "timed_out": probe.timed_out,
        })),
    })
}

fn color_policy_state(state: crate::ColorPolicyState) -> Value {
    let policy = state.policy;
    json!({
        "palette": match policy.palette {
            crate::PaletteHandling::Native => "native",
            crate::PaletteHandling::Rgb => "rgb",
        },
        "no_color": match policy.no_color {
            crate::NoColorPreference::Disabled => json!(false),
            crate::NoColorPreference::Enabled => json!(true),
            crate::NoColorPreference::Environment => json!("environment"),
        },
        "ansi_palette": policy.ansi_palette.map(|palette| {
            palette.map(|rgb| crate::render::encode_color(Color::Rgb(rgb[0], rgb[1], rgb[2])))
        }),
        "no_color_preference": state.no_color_preference,
        "ansi": state.ansi,
        "nocolor": state.no_color,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneDepth {
    TrueColor,
    Indexed,
    Monochrome,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTheme {
    text: SceneStyle,
    button: SceneStyle,
    focused_button: SceneStyle,
    disabled_button: SceneStyle,
}

impl SceneTheme {
    fn build(self) -> Result<Theme, DocumentError> {
        Ok(Theme {
            text: self.text.build()?,
            button: self.button.build()?,
            focused_button: self.focused_button.build()?,
            disabled_button: self.disabled_button.build()?,
        })
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct SceneStyle {
    foreground: u32,
    background: u32,
    bold: bool,
}

impl SceneStyle {
    fn build(self) -> Result<Style, DocumentError> {
        Ok(Style::new()
            .with_foreground(color(self.foreground)?)
            .with_background(color(self.background)?)
            .with_bold(self.bold))
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct SceneTextStyle {
    foreground: Option<u32>,
    background: Option<u32>,
    bold: Option<bool>,
}

impl SceneTextStyle {
    fn build(self) -> Result<TextStyle, DocumentError> {
        Ok({
            let mut value = TextStyle::new();
            value.foreground = self.foreground.map(color).transpose()?;
            value.background = self.background.map(color).transpose()?;
            value.bold = self.bold;
            value
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTextSpan {
    text: String,
    #[serde(default)]
    style: SceneTextStyle,
    target: Option<TextTarget>,
}

impl SceneTextSpan {
    fn build(self) -> Result<TextSpan, DocumentError> {
        Ok(TextSpan {
            text: self.text,
            style: self.style.build()?,
            target: self.target,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneAttributedSpan {
    text: String,
    #[serde(default)]
    style: SceneTextStyle,
    target: Option<TextTarget>,
    #[serde(default)]
    attributes: SceneTextAttributes,
}

/// Style fields for one syntax capture.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneSyntaxStyle {
    foreground: Option<u32>,
    background: Option<u32>,
    bold: Option<bool>,
    dim: Option<bool>,
    italic: Option<bool>,
    underline: Option<Underline>,
    strike: Option<bool>,
    reverse: Option<bool>,
}

impl SceneSyntaxStyle {
    fn build(self) -> Result<crate::SyntaxStyle, DocumentError> {
        Ok(crate::SyntaxStyle {
            foreground: self.foreground.map(color).transpose()?,
            background: self.background.map(color).transpose()?,
            bold: self.bold,
            dim: self.dim,
            italic: self.italic,
            underline: self.underline,
            strike: self.strike,
            reverse: self.reverse,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTextAttributes {
    dim: Option<bool>,
    italic: Option<bool>,
    overline: Option<bool>,
    underline: Option<Underline>,
    underline_color: Option<u32>,
    blink: Option<Blink>,
    reverse: Option<bool>,
    hidden: Option<bool>,
    strike: Option<bool>,
}

impl SceneAttributedSpan {
    fn build(self) -> Result<AttributedTextSpan, DocumentError> {
        Ok(AttributedTextSpan {
            span: SceneTextSpan {
                text: self.text,
                style: self.style,
                target: self.target,
            }
            .build()?,
            attributes: self.attributes.build()?,
        })
    }
}

impl SceneTextAttributes {
    fn build(self) -> Result<TextAttributeOverrides, DocumentError> {
        Ok({
            let mut value = TextAttributeOverrides::NONE;
            value.dim = self.dim;
            value.italic = self.italic;
            value.overline = self.overline;
            value.underline = self.underline;
            value.underline_color = self.underline_color.map(color).transpose()?;
            value.blink = self.blink;
            value.reverse = self.reverse;
            value.hidden = self.hidden;
            value.strike = self.strike;
            value
        })
    }
}

fn attributed_spans(spans: Vec<SceneAttributedSpan>) -> Result<AttributedRichText, DocumentError> {
    Ok(AttributedRichText::new(
        spans
            .into_iter()
            .map(SceneAttributedSpan::build)
            .collect::<Result<_, _>>()?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTableSpan {
    text: String,
    #[serde(default)]
    style: SceneTextStyle,
    #[serde(default)]
    attributes: SceneTextAttributes,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneCalendarEvent {
    date: CalendarDate,
    #[serde(default)]
    style: SceneTextStyle,
    #[serde(default)]
    attributes: SceneTextAttributes,
}

impl SceneCalendarEvent {
    fn build(self) -> Result<(CalendarDate, crate::CalendarEventStyle), DocumentError> {
        Ok((
            self.date,
            crate::CalendarEventStyle {
                style: self.style.build()?,
                attributes: self.attributes.build()?,
            },
        ))
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneCalendarStyle {
    style: SceneTextStyle,
    attributes: SceneTextAttributes,
}

impl SceneCalendarStyle {
    fn build(self) -> Result<crate::CalendarEventStyle, DocumentError> {
        Ok(crate::CalendarEventStyle {
            style: self.style.build()?,
            attributes: self.attributes.build()?,
        })
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneCalendarPresentation {
    month_header: Option<SceneCalendarStyle>,
    weekday_header: Option<SceneCalendarStyle>,
    surrounding: Option<SceneCalendarStyle>,
    day_style: SceneCalendarStyle,
    compact: bool,
}

impl Default for SceneCalendarPresentation {
    fn default() -> Self {
        fn header() -> Option<SceneCalendarStyle> {
            Some(SceneCalendarStyle {
                style: SceneTextStyle {
                    bold: Some(true),
                    ..SceneTextStyle::default()
                },
                ..SceneCalendarStyle::default()
            })
        }
        Self {
            month_header: header(),
            weekday_header: header(),
            surrounding: None,
            day_style: SceneCalendarStyle::default(),
            compact: false,
        }
    }
}

impl SceneCalendarPresentation {
    fn build(self) -> Result<crate::CalendarPresentation, DocumentError> {
        Ok(crate::CalendarPresentation {
            month_header: self
                .month_header
                .map(SceneCalendarStyle::build)
                .transpose()?,
            weekday_header: self
                .weekday_header
                .map(SceneCalendarStyle::build)
                .transpose()?,
            surrounding: self
                .surrounding
                .map(SceneCalendarStyle::build)
                .transpose()?,
            day_style: self.day_style.build()?,
            compact: self.compact,
        })
    }
}

impl SceneTableSpan {
    fn build(self) -> Result<AttributedTextSpan, DocumentError> {
        Ok(AttributedTextSpan {
            span: TextSpan::plain(self.text).styled(self.style.build()?),
            attributes: self.attributes.build()?,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneLogHighlightRule {
    pattern: String,
    style: SceneTextStyle,
}

impl SceneLogHighlightRule {
    fn build(self) -> Result<LogHighlightRule, DocumentError> {
        LogHighlightRule::new(&self.pattern, self.style.build()?)
            .map_err(DocumentError::InvalidLogHighlight)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTableColumn {
    key: Key,
    header: String,
    width: Option<u16>,
    footer: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTableCell {
    row: Key,
    column: Key,
    spans: Vec<SceneTableSpan>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTableRowHeight {
    row: Key,
    lines: Option<u16>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneTableRowStyles {
    even: SceneTextStyle,
    odd: SceneTextStyle,
    pinned: SceneTextStyle,
}

impl SceneTableRowStyles {
    fn build(self) -> Result<crate::TableRowStyles, DocumentError> {
        Ok(crate::TableRowStyles {
            even: self.even.build()?,
            odd: self.odd.build()?,
            pinned: self.pinned.build()?,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneTableCursorStyle {
    style: Option<SceneTextStyle>,
    foreground_priority: Option<crate::TableCursorPriority>,
    background_priority: Option<crate::TableCursorPriority>,
}

impl SceneTableCursorStyle {
    fn build(self) -> Result<crate::TableCursorStyle, DocumentError> {
        let default = crate::TableCursorStyle::default();
        Ok(crate::TableCursorStyle {
            style: self
                .style
                .map(SceneTextStyle::build)
                .transpose()?
                .unwrap_or(default.style),
            foreground_priority: self
                .foreground_priority
                .unwrap_or(default.foreground_priority),
            background_priority: self
                .background_priority
                .unwrap_or(default.background_priority),
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneBindingPresentation {
    display: Option<String>,
    description: Option<SceneInlineText>,
    tooltip: Option<String>,
    #[serde(default)]
    system: bool,
}

fn binding_table_reply(sections: &[crate::BindingTableSection]) -> Value {
    Value::Array(
        sections
            .iter()
            .map(|section| {
                json!({
                    "heading": section.heading,
                    "rows": section.rows.iter().map(|row| json!({
                        "action": row.action,
                        "keys": row.keys,
                        "description": row
                            .description
                            .as_text()
                            .spans
                            .iter()
                            .map(|span| span.text.as_str())
                            .collect::<String>(),
                        "tooltip": row.tooltip,
                        "available": row.available,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SceneInlineText {
    Plain(String),
    Styled(Vec<SceneAttributedSpan>),
}

/// A notification body: plain text, attributed spans or explicit markup.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneNotificationBody {
    Plain(String),
    Styled(Vec<SceneAttributedSpan>),
    Markup(SceneMarkup),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneMarkup {
    markup: String,
}

impl SceneNotificationBody {
    fn build(self) -> Result<AttributedRichText, DocumentError> {
        match self {
            Self::Plain(text) => Ok(RichText::plain(text).into()),
            Self::Styled(spans) => attributed_spans(spans),
            Self::Markup(SceneMarkup { markup }) => {
                AttributedRichText::from_markup(&markup).map_err(DocumentError::Markup)
            }
        }
    }
}

impl SceneInlineText {
    fn build(self) -> Result<AttributedRichText, DocumentError> {
        match self {
            Self::Plain(text) => Ok(RichText::plain(text).into()),
            Self::Styled(spans) => attributed_spans(spans),
        }
    }
}

/// A pie or donut chart. See `PieChart`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenePieChart {
    rows: u16,
    #[serde(default)]
    slices: Vec<ScenePieSlice>,
    #[serde(default)]
    hole: f64,
    #[serde(default)]
    start_angle: f64,
    #[serde(default = "default_pie_marker")]
    marker: crate::MarkerMode,
    #[serde(default)]
    fill: crate::PieFill,
    #[serde(default)]
    legend: crate::PieLegendPosition,
    center_label: Option<String>,
    #[serde(default)]
    other_threshold: f64,
    other_label: Option<String>,
    #[serde(default = "default_cell_aspect")]
    cell_aspect: f64,
}

fn default_pie_marker() -> crate::MarkerMode {
    crate::MarkerMode::Braille
}

fn default_cell_aspect() -> f64 {
    2.0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenePieSlice {
    label: String,
    value: f64,
    style: Option<SceneTextStyle>,
}

impl ScenePieChart {
    fn build(self) -> Result<crate::PieChart, DocumentError> {
        let slices = self
            .slices
            .into_iter()
            .map(|slice| {
                Ok(crate::PieSlice {
                    label: slice.label,
                    value: slice.value,
                    style: slice.style.map(SceneTextStyle::build).transpose()?,
                })
            })
            .collect::<Result<_, DocumentError>>()?;
        let mut chart = crate::PieChart::new(self.rows, std::iter::empty())
            .with_hole(self.hole)
            .with_start_angle(self.start_angle)
            .with_marker(self.marker)
            .with_fill(self.fill)
            .with_legend(self.legend)
            .with_cell_aspect(self.cell_aspect);
        chart.slices = slices;
        chart.center_label = self.center_label;
        chart.other_threshold = self.other_threshold;
        if let Some(label) = self.other_label {
            chart.other_label = label;
        }
        Ok(chart)
    }
}

/// The opt-in chart presentation. See `ChartPresentation`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartPresentation {
    rows: u16,
    x: SceneChartAxis,
    y: SceneChartAxis,
    #[serde(default)]
    datasets: Vec<SceneChartDataset>,
    #[serde(default = "default_chart_legend")]
    legend: Option<SceneChartLegend>,
    live: Option<SceneChartLive>,
    /// The second Y axis (ABI 1.134).
    y2: Option<SceneChartAxis>,
    /// Reference lines and bands (ABI 1.134).
    #[serde(default)]
    annotations: Vec<SceneChartAnnotation>,
}

/// The rolling-buffer and sliding-axis policy of a live chart (ABI 1.132).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartLive {
    capacity: Option<usize>,
    window: Option<f64>,
    #[serde(default)]
    follow: bool,
    time_labels: Option<crate::ChartTimeLabels>,
    tick_count: Option<u16>,
}

impl SceneChartLive {
    fn build(self) -> crate::ChartLive {
        let default = crate::ChartLive::default();
        crate::ChartLive {
            capacity: self.capacity,
            window: self.window,
            follow: self.follow,
            time_labels: self.time_labels,
            tick_count: self.tick_count.unwrap_or(default.tick_count),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartTicks {
    #[serde(default)]
    format: SceneChartTickFormat,
    #[serde(default)]
    values: Vec<f64>,
    #[serde(default)]
    minor: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneChartTickFormat {
    number: crate::ChartNumberFormat,
    decimals: Option<u8>,
    prefix: String,
    suffix: String,
}

impl SceneChartTicks {
    fn build(self) -> crate::ChartTicks {
        crate::ChartTicks {
            format: crate::ChartTickFormat {
                number: self.format.number,
                decimals: self.format.decimals,
                prefix: self.format.prefix,
                suffix: self.format.suffix,
            },
            values: self.values,
            minor: self.minor,
        }
    }
}

/// A dataset of a chart presentation, by position or legend name.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneDatasetSelector {
    Index(usize),
    Name(String),
}

impl SceneDatasetSelector {
    fn build(self) -> crate::ChartDatasetSelector {
        match self {
            Self::Index(index) => crate::ChartDatasetSelector::Index(index),
            Self::Name(name) => crate::ChartDatasetSelector::Name(name),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneChartMarkKind {
    HorizontalLine,
    VerticalLine,
    HorizontalBand,
    VerticalBand,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartAnnotation {
    kind: SceneChartMarkKind,
    /// The line position. Lines need it; bands use `from` and `to`.
    value: Option<f64>,
    from: Option<f64>,
    to: Option<f64>,
    label: Option<SceneInlineText>,
    #[serde(default)]
    line: crate::ChartLineStyle,
    #[serde(default = "default_annotation_label_position")]
    label_position: crate::ChartAlignment,
    #[serde(default)]
    y_axis: crate::ChartAxisSide,
    style: Option<SceneTextStyle>,
}

fn default_annotation_label_position() -> crate::ChartAlignment {
    crate::ChartAlignment::End
}

impl SceneChartAnnotation {
    fn build(self) -> Result<crate::ChartAnnotation, DocumentError> {
        // A missing coordinate makes the chart invalid, so the scene is
        // rejected like any other invalid chart.
        let value = |value: Option<f64>| value.unwrap_or(f64::NAN);
        let mark = match self.kind {
            SceneChartMarkKind::HorizontalLine => {
                crate::ChartMark::HorizontalLine(value(self.value))
            }
            SceneChartMarkKind::VerticalLine => crate::ChartMark::VerticalLine(value(self.value)),
            SceneChartMarkKind::HorizontalBand => {
                crate::ChartMark::HorizontalBand(value(self.from), value(self.to))
            }
            SceneChartMarkKind::VerticalBand => {
                crate::ChartMark::VerticalBand(value(self.from), value(self.to))
            }
        };
        let misplaced = match self.kind {
            SceneChartMarkKind::HorizontalLine | SceneChartMarkKind::VerticalLine => {
                self.from.is_some() || self.to.is_some()
            }
            _ => self.value.is_some(),
        };
        Ok(crate::ChartAnnotation {
            mark: if misplaced {
                crate::ChartMark::HorizontalLine(f64::NAN)
            } else {
                mark
            },
            label: self.label.map(SceneInlineText::build).transpose()?,
            line: self.line,
            label_position: self.label_position,
            axis: self.y_axis,
            style: self.style.map(SceneTextStyle::build).transpose()?,
        })
    }
}

fn default_chart_legend() -> Option<SceneChartLegend> {
    Some(SceneChartLegend::default())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartAxis {
    min: f64,
    max: f64,
    title: Option<SceneInlineText>,
    #[serde(default)]
    ticks: Vec<SceneInlineText>,
    #[serde(default)]
    alignment: crate::ChartAlignment,
    #[serde(default)]
    style: SceneTextStyle,
    /// Linear, log10 or log2 (ABI 1.134).
    #[serde(default)]
    scale: crate::ChartScale,
    /// Ticks at data values with formatted labels (ABI 1.134).
    value_ticks: Option<SceneChartTicks>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartPoint {
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartDataset {
    name: Option<SceneInlineText>,
    kind: crate::ChartDatasetKind,
    #[serde(default)]
    points: Vec<SceneChartPoint>,
    style: Option<SceneTextStyle>,
    marker: Option<crate::MarkerMode>,
    #[serde(default)]
    baseline: f64,
    /// The Y axis the dataset uses (ABI 1.134).
    #[serde(default)]
    y_axis: crate::ChartAxisSide,
    /// Candlestick samples (ABI 1.135).
    #[serde(default)]
    candles: Vec<SceneCandle>,
    /// Box plot boxes (ABI 1.135).
    #[serde(default)]
    boxes: Vec<SceneChartBox>,
    #[serde(default)]
    orientation: crate::ChartOrientation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneCandle {
    x: f64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: Option<f64>,
}

/// A box with raw `samples` or the precomputed `min`, `q1`, `median`, `q3`,
/// `max` and optional `outliers`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartBox {
    position: f64,
    label: Option<String>,
    samples: Option<Vec<f64>>,
    min: Option<f64>,
    q1: Option<f64>,
    median: Option<f64>,
    q3: Option<f64>,
    max: Option<f64>,
    outliers: Option<Vec<f64>>,
}

impl SceneChartBox {
    fn build(self) -> Result<crate::ChartBox, DocumentError> {
        let data = match (
            self.samples,
            [self.min, self.q1, self.median, self.q3, self.max],
            self.outliers,
        ) {
            (Some(samples), [None, None, None, None, None], None) => {
                crate::ChartBoxData::Samples(samples)
            }
            (None, [Some(min), Some(q1), Some(median), Some(q3), Some(max)], outliers) => {
                crate::ChartBoxData::Stats(
                    crate::BoxStats::new(min, q1, median, q3, max)
                        .with_outliers(outliers.unwrap_or_default()),
                )
            }
            _ => {
                return Err(DocumentError::Syntax(serde::de::Error::custom(
                    "a box takes either samples or min, q1, median, q3 and max",
                )));
            }
        };
        Ok(crate::ChartBox {
            position: self.position,
            label: self.label,
            data,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneChartLegend {
    position: crate::ChartLegendPosition,
    width: SceneChartLegendLimit,
    height: SceneChartLegendLimit,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum SceneChartLegendLimit {
    Cells(u16),
    Fraction(f64),
    Uncapped,
}

impl Default for SceneChartLegendLimit {
    fn default() -> Self {
        Self::Fraction(0.25)
    }
}

impl SceneChartLegendLimit {
    fn build(self) -> crate::ChartLegendLimit {
        match self {
            Self::Cells(cells) => crate::ChartLegendLimit::Cells(cells),
            Self::Fraction(fraction) => crate::ChartLegendLimit::Fraction(fraction),
            Self::Uncapped => crate::ChartLegendLimit::Uncapped,
        }
    }
}

impl SceneChartAxis {
    fn build(self) -> Result<crate::ChartAxis, DocumentError> {
        Ok(crate::ChartAxis {
            min: self.min,
            max: self.max,
            title: self.title.map(SceneInlineText::build).transpose()?,
            ticks: self
                .ticks
                .into_iter()
                .map(SceneInlineText::build)
                .collect::<Result<_, _>>()?,
            alignment: self.alignment,
            style: self.style.build()?,
            scale: self.scale,
            value_ticks: self.value_ticks.map(SceneChartTicks::build),
        })
    }
}

impl SceneChartPresentation {
    fn build(self) -> Result<crate::ChartPresentation, DocumentError> {
        let datasets = self
            .datasets
            .into_iter()
            .map(|dataset| {
                Ok(crate::ChartDataset {
                    name: dataset.name.map(SceneInlineText::build).transpose()?,
                    kind: dataset.kind,
                    points: dataset
                        .points
                        .iter()
                        .map(|point| (point.x, point.y))
                        .collect(),
                    style: dataset.style.map(SceneTextStyle::build).transpose()?,
                    marker: dataset.marker,
                    baseline: dataset.baseline,
                    axis: dataset.y_axis,
                    candles: dataset
                        .candles
                        .into_iter()
                        .map(|candle| crate::Candle {
                            x: candle.x,
                            open: candle.open,
                            high: candle.high,
                            low: candle.low,
                            close: candle.close,
                            volume: candle.volume,
                        })
                        .collect(),
                    boxes: dataset
                        .boxes
                        .into_iter()
                        .map(SceneChartBox::build)
                        .collect::<Result<_, _>>()?,
                    orientation: dataset.orientation,
                })
            })
            .collect::<Result<_, DocumentError>>()?;
        Ok(crate::ChartPresentation {
            rows: self.rows,
            x: self.x.build()?,
            y: self.y.build()?,
            datasets,
            legend: self.legend.map(|legend| crate::ChartLegend {
                position: legend.position,
                width: legend.width.build(),
                height: legend.height.build(),
            }),
            live: self.live.map(SceneChartLive::build),
            y2: self.y2.map(SceneChartAxis::build).transpose()?,
            annotations: self
                .annotations
                .into_iter()
                .map(SceneChartAnnotation::build)
                .collect::<Result<_, _>>()?,
        })
    }
}

/// `true`, `false`, or interaction options for a chart presentation.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneChartInteraction {
    Enabled(bool),
    Options(SceneChartInteractionOptions),
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneChartInteractionOptions {
    crosshair: crate::ChartCrosshair,
    tooltip: bool,
    zoom: crate::ChartZoom,
    drag: crate::ChartDrag,
    max_zoom: f64,
}

impl Default for SceneChartInteractionOptions {
    fn default() -> Self {
        let defaults = crate::ChartInteraction::default();
        Self {
            crosshair: defaults.crosshair,
            tooltip: defaults.tooltip,
            zoom: defaults.zoom,
            drag: defaults.drag,
            max_zoom: defaults.max_zoom,
        }
    }
}

impl SceneChartInteraction {
    /// The interaction options, or `None` when interaction is off.
    fn build(self) -> Option<crate::ChartInteraction> {
        match self {
            Self::Enabled(false) => None,
            Self::Enabled(true) => Some(crate::ChartInteraction::default()),
            Self::Options(options) => Some(crate::ChartInteraction {
                crosshair: options.crosshair,
                tooltip: options.tooltip,
                zoom: options.zoom,
                drag: options.drag,
                max_zoom: options.max_zoom,
            }),
        }
    }
}

/// A view for `set_chart_view`. Omitted bounds keep the current view.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChartView {
    x_min: Option<f64>,
    x_max: Option<f64>,
    y_min: Option<f64>,
    y_max: Option<f64>,
}

impl SceneChartView {
    fn over(self, current: crate::ChartView) -> crate::ChartView {
        crate::ChartView::new(
            self.x_min.unwrap_or(current.x_min),
            self.x_max.unwrap_or(current.x_max),
            self.y_min.unwrap_or(current.y_min),
            self.y_max.unwrap_or(current.y_max),
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneGaugeSegment {
    symbol: Option<char>,
    style: Option<SceneTextStyle>,
    attributes: Option<SceneTextAttributes>,
}

impl SceneGaugeSegment {
    fn build(
        self,
        default: crate::LineGaugeSegment,
    ) -> Result<crate::LineGaugeSegment, DocumentError> {
        Ok(crate::LineGaugeSegment {
            symbol: self.symbol.unwrap_or(default.symbol),
            style: self
                .style
                .map(SceneTextStyle::build)
                .transpose()?
                .unwrap_or(default.style),
            attributes: self
                .attributes
                .map(SceneTextAttributes::build)
                .transpose()?
                .unwrap_or(default.attributes),
        })
    }
}

/// A gradient stop: a bare color code (evenly spaced) or a positioned stop.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneGradientStop {
    Color(u32),
    Positioned(ScenePositionedStop),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenePositionedStop {
    position: f64,
    color: u32,
}

fn gradient_stops(
    key: Key,
    stops: Vec<SceneGradientStop>,
) -> Result<Vec<crate::GradientStop>, DocumentError> {
    if stops
        .iter()
        .all(|stop| matches!(stop, SceneGradientStop::Color(_)))
    {
        let colors = stops
            .into_iter()
            .map(|stop| match stop {
                SceneGradientStop::Color(code) => color(code),
                SceneGradientStop::Positioned(_) => unreachable!("bare colors"),
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(crate::GradientStop::even(&colors));
    }
    stops
        .into_iter()
        .map(|stop| match stop {
            SceneGradientStop::Positioned(stop) => {
                Ok(crate::GradientStop::new(stop.position, color(stop.color)?))
            }
            // Mixing bare and positioned stops is ambiguous.
            SceneGradientStop::Color(_) => {
                Err(Error::InvalidView(ViewError::InvalidWidget(key)).into())
            }
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneProgressSegment {
    style: Option<SceneTextStyle>,
    attributes: Option<SceneTextAttributes>,
}

impl SceneProgressSegment {
    fn build(
        self,
        default: crate::ProgressBarSegment,
    ) -> Result<crate::ProgressBarSegment, DocumentError> {
        Ok(crate::ProgressBarSegment {
            style: self
                .style
                .map(SceneTextStyle::build)
                .transpose()?
                .unwrap_or(default.style),
            attributes: self
                .attributes
                .map(SceneTextAttributes::build)
                .transpose()?
                .unwrap_or(default.attributes),
        })
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SceneSparklineSamples {
    Integers(Vec<i64>),
    Mixed(Vec<Option<SceneSparklineSample>>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SceneSparklineSample {
    Number(i64),
    Styled(SceneStyledSparklineSample),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneStyledSparklineSample {
    value: i64,
    #[serde(default)]
    style: SceneTextStyle,
    #[serde(default)]
    attributes: SceneTextAttributes,
}

impl SceneSparklineSample {
    fn build(self) -> Result<crate::SparklineSample, DocumentError> {
        Ok(match self {
            Self::Number(value) => value.into(),
            Self::Styled(sample) => crate::SparklineSample {
                value: Some(sample.value),
                style: sample.style.build()?,
                attributes: sample.attributes.build()?,
            },
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneSparklinePresentation {
    rows: Option<u16>,
    #[serde(default)]
    direction: crate::SparklineDirection,
    symbols: Option<[char; 9]>,
    absent_symbol: Option<char>,
    #[serde(default)]
    absent_style: SceneTextStyle,
    #[serde(default)]
    absent_attributes: SceneTextAttributes,
    summary: Option<crate::SparklineSummary>,
}

impl SceneSparklinePresentation {
    fn build(
        self,
        columns: u16,
        bounds: Option<(i64, i64)>,
        samples: Vec<crate::SparklineSample>,
    ) -> Result<crate::Sparkline, DocumentError> {
        let default = crate::Sparkline::default();
        Ok(crate::Sparkline {
            samples,
            columns,
            bounds,
            rows: self.rows.unwrap_or(default.rows),
            direction: self.direction,
            symbols: self.symbols.unwrap_or(default.symbols),
            absent_symbol: self.absent_symbol.unwrap_or(default.absent_symbol),
            absent_style: self.absent_style.build()?,
            absent_attributes: self.absent_attributes.build()?,
            summary: self.summary,
        })
    }
}

/// A header clock slot; formats are validated while the request is parsed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneHeaderClock {
    #[serde(default, deserialize_with = "clock_format")]
    format: crate::ClockFormat,
    #[serde(default = "default_clock_width")]
    width: NonZeroU16,
    #[serde(default = "default_true")]
    show: bool,
}

impl SceneHeaderClock {
    fn build(self) -> crate::HeaderClock {
        crate::HeaderClock {
            format: self.format,
            width: self.width,
            show: self.show,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_clock_width() -> NonZeroU16 {
    crate::HeaderClock::DEFAULT_WIDTH
}

fn clock_format<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<crate::ClockFormat, D::Error> {
    let source = String::deserialize(deserializer)?;
    crate::ClockFormat::parse(&source).map_err(serde::de::Error::custom)
}

fn wall_time<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<crate::WallTime, D::Error> {
    let source = String::deserialize(deserializer)?;
    crate::WallTime::parse(&source).map_err(serde::de::Error::custom)
}

fn header_clock_json(clock: Option<crate::HeaderClock>) -> Value {
    clock.map_or(Value::Null, |clock| {
        json!({ "format": clock.format.source(), "width": clock.width, "show": clock.show })
    })
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneFooterOptions {
    animated_scroll: bool,
    compact: bool,
    deduplicate_actions: bool,
    groups: Vec<crate::FooterGroup>,
    palette: Option<crate::FooterPalette>,
    key_style: Option<SceneFooterRunStyle>,
    description_style: Option<SceneFooterRunStyle>,
}

impl SceneFooterOptions {
    fn hint_styles(
        key: Option<SceneFooterRunStyle>,
        description: Option<SceneFooterRunStyle>,
    ) -> Result<Option<crate::FooterHintStyles>, DocumentError> {
        if key.is_none() && description.is_none() {
            return Ok(None);
        }
        Ok(Some(crate::FooterHintStyles {
            key: key.unwrap_or_default().build()?,
            description: description.unwrap_or_default().build()?,
        }))
    }
}

/// Colors and inline attributes for a header or footer run, without text.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneChromeTextStyle {
    style: SceneTextStyle,
    attributes: SceneTextAttributes,
}

impl SceneChromeTextStyle {
    fn build(self) -> Result<crate::ChromeTextStyle, DocumentError> {
        Ok(crate::ChromeTextStyle {
            style: self.style.build()?,
            attributes: self.attributes.build()?,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneFooterRunStyle {
    style: SceneTextStyle,
    attributes: SceneTextAttributes,
    padding: SceneHorizontalPadding,
}

/// One cell count for both sides, or `[left, right]`.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneHorizontalPadding {
    Both(u16),
    Sides([u16; 2]),
}

impl Default for SceneHorizontalPadding {
    fn default() -> Self {
        Self::Both(0)
    }
}

impl SceneFooterRunStyle {
    fn build(self) -> Result<crate::FooterRunStyle, DocumentError> {
        let [left, right] = match self.padding {
            SceneHorizontalPadding::Both(cells) => [cells, cells],
            SceneHorizontalPadding::Sides(sides) => sides,
        };
        Ok(crate::FooterRunStyle {
            text: SceneChromeTextStyle {
                style: self.style,
                attributes: self.attributes,
            }
            .build()?,
            padding_left: left,
            padding_right: right,
        })
    }
}

/// A plain choice item with an optional attributed label, or a structured
/// list item that owns mounted children.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneChoiceItem {
    key: Key,
    /// Absent, explicit `null`, or a label. A plain item rejects `null` with
    /// the type error it had before items could own children.
    #[serde(default, deserialize_with = "explicit_option")]
    label: Option<Option<String>>,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    separator: bool,
    styled_label: Option<SceneNotificationBody>,
    children: Option<Vec<SceneNode>>,
}

/// A scene node: the keys every kind shares, and the fields of its `kind`.
///
/// A node does not flatten its kind's fields, because a flattened struct
/// cannot deny unknown keys. Deserialization splits the object instead: the
/// shared keys go to [`SceneNodeShared`], and the rest, `kind` included, to
/// [`SceneLayout`]. Both reject keys they do not define (API-05).
struct SceneNode {
    shared: SceneNodeShared,
    layout: SceneLayout,
}

impl SceneNode {
    /// The keys of [`SceneNodeShared`], which every node kind accepts.
    const SHARED_KEYS: [&'static str; 16] = [
        "key",
        "id",
        "classes",
        "style",
        "help",
        "maximizable",
        "border_title",
        "border_subtitle",
        "selectable",
        "tooltip",
        "mount",
        "stage_interval_ms",
        "item_grid",
        "loading",
        "focusable",
        "accessible",
    ];
}

impl<'de> Deserialize<'de> for SceneNode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        let mut layout = serde_json::Map::<String, Value>::deserialize(deserializer)?;
        let mut shared = serde_json::Map::new();
        for name in Self::SHARED_KEYS {
            if let Some((name, value)) = layout.remove_entry(name) {
                shared.insert(name, value);
            }
        }
        let shared =
            SceneNodeShared::deserialize(Value::Object(shared)).map_err(D::Error::custom)?;
        let layout = SceneLayout::deserialize(Value::Object(layout))
            .map_err(|error| D::Error::custom(node_key_error(&error.to_string())))?;
        Ok(Self { shared, layout })
    }
}

/// A kind's unknown-field message lists only that kind's fields; name the
/// shared node keys too, so `"toltip"` on a label does not read as if a
/// label accepted nothing but `text`.
fn node_key_error(message: &str) -> String {
    if !message.starts_with("unknown field") {
        return message.to_owned();
    }
    match message.strip_suffix(", there are no fields") {
        Some(field) => format!("{field}, expected a key every node accepts"),
        None => format!("{message}, or a key every node accepts"),
    }
}

/// The keys every node kind shares.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneNodeShared {
    key: Key,
    id: Option<String>,
    #[serde(default)]
    classes: Vec<String>,
    style: Option<SceneStyle>,
    help: Option<String>,
    maximizable: Option<bool>,
    border_title: Option<SceneInlineText>,
    border_subtitle: Option<SceneInlineText>,
    #[serde(default)]
    selectable: bool,
    tooltip: Option<SceneInlineText>,
    #[serde(default)]
    mount: SceneMount,
    stage_interval_ms: Option<u64>,
    item_grid: Option<SceneItemGrid>,
    loading: Option<SceneLoading>,
    focusable: Option<SceneFocusable>,
    /// ABI 1.140: accessibility overrides.
    accessible: Option<SceneAccessible>,
}

/// Overrides of a node's accessibility semantics (ABI 1.140).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneAccessible {
    role: Option<String>,
    name: Option<String>,
    description: Option<String>,
    value_text: Option<String>,
    live: Option<String>,
    role_description: Option<String>,
    labelled_by: Option<Key>,
    described_by: Option<Key>,
    controls: Option<Key>,
    #[serde(default)]
    hidden: bool,
}

impl SceneAccessible {
    fn build(self, key: Key) -> Result<crate::accessibility::Accessible, DocumentError> {
        use crate::accessibility::{Accessible, Live, Role};
        let invalid = || DocumentError::from(Error::InvalidView(ViewError::InvalidWidget(key)));
        let mut accessible = Accessible::new().hidden(self.hidden);
        accessible.role = self
            .role
            .map(|role| Role::from_name(&role).ok_or_else(invalid))
            .transpose()?;
        accessible.live = self
            .live
            .map(|live| Live::from_name(&live).ok_or_else(invalid))
            .transpose()?;
        accessible.name = self.name;
        accessible.description = self.description;
        accessible.value_text = self.value_text;
        accessible.role_description = self.role_description;
        accessible.labelled_by = self.labelled_by;
        accessible.described_by = self.described_by;
        accessible.controls = self.controls;
        Ok(accessible)
    }
}

/// Container focus: `true` or `false`, or options that also make the
/// container focusable.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneFocusable {
    Flag(bool),
    Options(SceneFocusOptions),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneFocusOptions {
    action: Option<crate::ActionId>,
    #[serde(default)]
    disabled: bool,
}

impl SceneFocusable {
    fn apply(self, node: Node) -> Node {
        match self {
            Self::Flag(enabled) => node.with_focusable(enabled),
            Self::Options(SceneFocusOptions { action, disabled }) => {
                let node = match action {
                    Some(action) => node.with_activation(action),
                    None => node.with_focusable(true),
                };
                if disabled { node.disabled() } else { node }
            }
        }
    }
}

/// A loading state: `true` for the default indicator, `false` for none, or a
/// custom visual cover.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneLoading {
    Flag(bool),
    Cover(SceneLoadingCover),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneLoadingCover {
    cover: Box<SceneNode>,
}

impl SceneLoading {
    fn build(self) -> Result<Option<crate::LoadingCover>, DocumentError> {
        Ok(match self {
            Self::Flag(false) => None,
            Self::Flag(true) => Some(crate::LoadingCover::Indicator),
            Self::Cover(SceneLoadingCover { cover }) => {
                Some(crate::LoadingCover::Custom(Box::new(cover.build()?)))
            }
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneItemGrid {
    min_column_width: u16,
    #[serde(default = "default_true")]
    stretch_height: bool,
}

impl SceneItemGrid {
    fn build(self) -> crate::ItemGrid {
        crate::ItemGrid::new(self.min_column_width).stretch_height(self.stretch_height)
    }
}

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum SceneMount {
    #[default]
    Immediate,
    Deferred,
    Staged,
}

/// Textual's Reveal schedules each later child 20 ms after the previous one.
const DEFAULT_STAGE_INTERVAL_MS: u64 = 20;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum SceneLayout {
    Row {
        children: Vec<SceneNode>,
    },
    Column {
        children: Vec<SceneNode>,
    },
    Label {
        text: String,
    },
    RichText {
        spans: Vec<SceneAttributedSpan>,
        #[serde(default)]
        align: TextAlign,
        #[serde(default)]
        overflow: TextOverflow,
        #[serde(default)]
        trim_wrap: bool,
        #[serde(default)]
        scroll_x: u16,
        #[serde(default)]
        scroll_y: u16,
        rows: Option<u16>,
    },
    Markup {
        source: String,
        rows: Option<u16>,
    },
    MarkdownViewer {
        source: String,
        #[serde(default = "one")]
        rows: u16,
        #[serde(default)]
        tail_anchor: bool,
    },
    Markdown {
        source: String,
        rows: Option<u16>,
        heading: Option<usize>,
        viewport_columns: Option<u16>,
    },
    Animated {
        transition: u64,
        property: MotionProperty,
        child: Box<SceneNode>,
    },
    Header {
        #[serde(default)]
        options: crate::HeaderOptions,
        action: Option<crate::HeaderAction>,
        title_style: Option<SceneChromeTextStyle>,
        subtitle_style: Option<SceneChromeTextStyle>,
        clock: Option<SceneHeaderClock>,
    },
    Footer {
        #[serde(default)]
        options: SceneFooterOptions,
    },
    KeyPanel {
        rows: u16,
        #[serde(default)]
        table: bool,
    },
    HelpPanel {
        rows: u16,
        #[serde(default)]
        table: bool,
    },
    Separator {},
    LoadingIndicator {},
    Rule {
        #[serde(default)]
        orientation: crate::RuleOrientation,
        #[serde(default)]
        stroke: crate::RuleStroke,
    },
    Placeholder {
        text: String,
    },
    Digits {
        value: Option<i64>,
        text: Option<String>,
    },
    BigText {
        text: String,
        #[serde(default)]
        font: crate::BigTextFont,
        #[serde(default)]
        align: TextAlign,
    },
    Welcome {
        title: String,
        subtitle: String,
    },
    Split {
        #[serde(default)]
        orientation: crate::SplitOrientation,
        panes: Vec<SceneSplitPane>,
        #[serde(default = "one")]
        step: u16,
        #[serde(default = "default_true")]
        keyboard: bool,
    },
    Panes {
        mode: PaneMode,
        active: Option<Key>,
        items: Vec<ScenePane>,
        tab_strip: Option<SceneTabStrip>,
        collapsible_symbols: Option<crate::CollapsibleSymbols>,
        #[serde(default)]
        allow_empty_selection: bool,
    },
    Progress {
        label: String,
        #[serde(default)]
        position: u64,
        total: Option<u64>,
        #[serde(default)]
        phase: u64,
        #[serde(default = "default_progress_columns")]
        columns: u16,
        #[serde(default)]
        indicator: ProgressKind,
    },
    ProgressBar {
        #[serde(default)]
        progress: f64,
        #[serde(default)]
        total: Option<f64>,
        #[serde(default)]
        phase: u64,
        #[serde(default)]
        gradient: Vec<SceneGradientStop>,
        bar: Option<SceneProgressSegment>,
        track: Option<SceneProgressSegment>,
        #[serde(default = "default_true")]
        show_bar: bool,
        #[serde(default = "default_true")]
        show_percentage: bool,
        #[serde(default = "default_true")]
        show_eta: bool,
    },
    LineGauge {
        #[serde(default)]
        position: u64,
        total: Option<u64>,
        label: Option<SceneInlineText>,
        filled: Option<SceneGaugeSegment>,
        unfilled: Option<SceneGaugeSegment>,
    },
    Sparkline {
        samples: SceneSparklineSamples,
        columns: u16,
        bounds: Option<(i64, i64)>,
        presentation: Option<Box<SceneSparklinePresentation>>,
    },
    Chart {
        #[serde(default)]
        chart: Option<Chart>,
        #[serde(default)]
        marker_modes: Vec<Option<crate::MarkerMode>>,
        #[serde(default)]
        presentation: Option<Box<SceneChartPresentation>>,
        /// ABI 1.133: opt-in crosshair, tooltip, zoom and pan.
        #[serde(default)]
        interactive: Option<SceneChartInteraction>,
    },
    // Categorical plots (ABI 1.131).
    BarChart(Box<plots::SceneBarChart>),
    Histogram(Box<plots::SceneHistogram>),
    Heatmap(Box<plots::SceneHeatmap>),
    Calendar {
        date: CalendarDate,
        #[serde(default)]
        featured: Vec<CalendarDate>,
        #[serde(default)]
        events: Vec<SceneCalendarEvent>,
        presentation: Option<Box<SceneCalendarPresentation>>,
    },
    Drawing {
        columns: u16,
        rows: u16,
        commands: Vec<SceneDrawingStep>,
    },
    /// A third-party widget painted by the application with drawing
    /// commands; its inputs are queued as `custom_event` outcomes (ABI 1.138).
    Custom {
        widget: String,
        columns: u16,
        rows: u16,
        #[serde(default)]
        commands: Vec<SceneDrawingStep>,
        #[serde(default)]
        can_focus: bool,
        accessibility: Option<crate::widget_api::Accessibility>,
    },
    /// A pie or donut chart (ABI 1.135).
    Pie(Box<ScenePieChart>),
    Image {
        /// Base64 PNG or JPEG bytes.
        data: Option<String>,
        /// A file inside the session's image file root.
        path: Option<String>,
        #[serde(default)]
        fit: crate::ImageFit,
        #[serde(default)]
        align: crate::ImageAlign,
        #[serde(default)]
        vertical_align: crate::ImageAlign,
        #[serde(default)]
        alt: String,
        #[serde(default)]
        protocol: crate::ImageProtocol,
        #[serde(default)]
        fallback: crate::ImageCellMode,
        columns: Option<u16>,
        rows: Option<u16>,
    },
    Table {
        columns: Vec<SceneTableColumn>,
        rows: Vec<TableRow>,
        #[serde(default)]
        options: TableOptions,
        header_height: Option<NonZeroU16>,
        cell_padding: Option<u16>,
        #[serde(default)]
        row_labels: crate::TableRowLabels,
        show_cursor: Option<bool>,
        #[serde(default)]
        activate_on_cursor_click: bool,
        #[serde(default)]
        cursor_style: SceneTableCursorStyle,
        #[serde(default)]
        styled_cells: Vec<SceneTableCell>,
        #[serde(default)]
        row_heights: Vec<SceneTableRowHeight>,
        #[serde(default)]
        row_styles: SceneTableRowStyles,
    },
    Tree {
        entries: Vec<SceneTreeEntry>,
        #[serde(default = "one")]
        rows: u16,
        /// Configured branch keys that start expanded on first mount.
        #[serde(default)]
        expanded: Vec<Key>,
    },
    Log {
        limit: Option<usize>,
        max_lines: Option<usize>,
        min_width: Option<NonZeroU16>,
        #[serde(default)]
        markup: bool,
        highlight: Option<LogHighlight>,
        #[serde(default)]
        highlight_rules: Vec<SceneLogHighlightRule>,
        #[serde(default)]
        follow_tail: bool,
        #[serde(default = "one")]
        rows: u16,
    },
    Value {
        value: Value,
        rows: Option<u16>,
        #[serde(default)]
        scroll_x: u16,
        #[serde(default)]
        scroll_y: u16,
    },
    Editor {
        mode: EditMode,
        #[serde(default)]
        value: String,
        #[serde(default = "one")]
        rows: u16,
        #[serde(default)]
        options: SceneEditorOptions,
    },
    Choice {
        control: ChoiceKind,
        items: Vec<SceneChoiceItem>,
        rows: Option<u16>,
        selected: Option<Vec<Key>>,
        button_first: Option<bool>,
        presentation: Option<SelectPresentation>,
        appearance: Option<SelectAppearance>,
        value_policy: Option<SelectValuePolicy>,
        #[serde(default)]
        search: bool,
        prompt: Option<String>,
        radio_mode: Option<RadioMode>,
        styled_prompt: Option<SceneNotificationBody>,
    },
    Button {
        text: String,
        action: u64,
        #[serde(default)]
        disabled: bool,
        styled_label: Option<SceneNotificationBody>,
    },
    Grid {
        columns: Vec<SceneTrack>,
        rows: Vec<SceneTrack>,
        #[serde(default)]
        column_gap: u16,
        #[serde(default)]
        row_gap: u16,
        children: Vec<SceneGridItem>,
    },
    Dock {
        docks: Vec<SceneDock>,
        content: Box<SceneNode>,
    },
    Layers {
        base: Box<SceneNode>,
        overlays: Vec<SceneLayer>,
    },
    Scroll {
        columns: u16,
        rows: u16,
        #[serde(default)]
        x: u16,
        #[serde(default)]
        y: u16,
        #[serde(default)]
        scrollbars: SceneScrollbars,
        content: Box<SceneNode>,
    },
    Canvas {
        commands: Vec<SceneDraw>,
    },
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct SceneEditorOptions {
    read_only: bool,
    validation: Validation,
    validators: Vec<crate::FieldValidator>,
    allow_empty: bool,
    validate_on: Vec<crate::ValidationTrigger>,
    placeholder: String,
    mask: Option<char>,
    template: Option<String>,
    line_numbers: bool,
    soft_wrap: bool,
    word_movement: bool,
    tab_width: Option<std::num::NonZeroU16>,
    tab_mode: Option<crate::DocumentTabMode>,
    syntax: Option<EditorSyntax>,
    syntax_profile: Option<String>,
    indent: Option<String>,
    suggestions: Vec<String>,
    completion: Option<crate::FieldCompletion>,
    cursor_line: Option<SceneTextStyle>,
    matching_bracket: Option<SceneTextStyle>,
    caret_blink: bool,
    restrict: Option<crate::FieldRestriction>,
    suggestion_menu: Option<SceneSuggestionMenu>,
    caret_movement: crate::CaretMovement,
}

/// `true` enables a field's suggestion menu with default options; an object
/// sets them.
#[derive(Deserialize)]
#[serde(untagged)]
enum SceneSuggestionMenu {
    Enabled(bool),
    Options(crate::FieldSuggestionMenu),
}

impl SceneEditorOptions {
    fn build(self, mode: EditMode, value: String) -> Result<Editor, &'static str> {
        let mut editor = Editor::new(mode, value);
        editor.read_only = self.read_only;
        editor.validation = self.validation;
        editor.set_validators(self.validators, self.allow_empty)?;
        editor.set_validation_triggers(self.validate_on)?;
        editor.placeholder = self.placeholder;
        editor.mask = self.mask;
        if let Some(template) = self.template {
            editor.set_template(crate::InputTemplate::parse(&template)?)?;
        }
        editor.line_numbers = self.line_numbers;
        editor.soft_wrap = self.soft_wrap;
        editor.word_movement = self.word_movement;
        if self.tab_width.is_some() || self.tab_mode.is_some() {
            editor.set_document_tabs(
                self.tab_width
                    .unwrap_or(crate::editor::DEFAULT_DOCUMENT_TAB_WIDTH),
                self.tab_mode.unwrap_or_default(),
            )?;
        }
        if self.syntax.is_some() && self.syntax_profile.is_some() {
            return Err("syntax and syntax_profile are exclusive");
        }
        editor.syntax = self.syntax;
        editor.syntax_profile = self.syntax_profile;
        if let Some(indent) = self.indent {
            editor.indent = indent;
        }
        editor.set_suggestions(self.suggestions);
        editor.set_completion(self.completion)?;
        let style = |style: Option<SceneTextStyle>| {
            style
                .map(SceneTextStyle::build)
                .transpose()
                .map_err(|_| "invalid editor decoration color")
        };
        editor.set_cursor_decorations(style(self.cursor_line)?, style(self.matching_bracket)?)?;
        editor.caret_blink = self.caret_blink;
        editor.caret_movement = self.caret_movement;
        editor.set_restriction(self.restrict)?;
        editor.set_suggestion_menu(match self.suggestion_menu {
            None | Some(SceneSuggestionMenu::Enabled(false)) => None,
            Some(SceneSuggestionMenu::Enabled(true)) => Some(crate::FieldSuggestionMenu::new()),
            Some(SceneSuggestionMenu::Options(menu)) => Some(menu),
        })?;
        Ok(editor)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneTrack {
    Cells(u16),
    Fraction(u16),
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneScrollbars {
    horizontal: crate::ScrollbarAxis,
    vertical: crate::ScrollbarAxis,
    stable_gutter: bool,
    track: Option<SceneStyle>,
    thumb: Option<SceneStyle>,
    corner: Option<SceneStyle>,
    hover_track: Option<SceneStyle>,
    hover_thumb: Option<SceneStyle>,
    active_track: Option<SceneStyle>,
    active_thumb: Option<SceneStyle>,
}

impl SceneScrollbars {
    fn build(self) -> Result<crate::Scrollbars, DocumentError> {
        let defaults = crate::Scrollbars::default();
        Ok(crate::Scrollbars {
            horizontal: self.horizontal,
            vertical: self.vertical,
            stable_gutter: self.stable_gutter,
            track: self
                .track
                .map(SceneStyle::build)
                .transpose()?
                .unwrap_or(defaults.track),
            thumb: self
                .thumb
                .map(SceneStyle::build)
                .transpose()?
                .unwrap_or(defaults.thumb),
            corner: self
                .corner
                .map(SceneStyle::build)
                .transpose()?
                .unwrap_or(defaults.corner),
            hover_track: self.hover_track.map(SceneStyle::build).transpose()?,
            hover_thumb: self.hover_thumb.map(SceneStyle::build).transpose()?,
            active_track: self.active_track.map(SceneStyle::build).transpose()?,
            active_thumb: self.active_thumb.map(SceneStyle::build).transpose()?,
        })
    }
}

impl From<SceneTrack> for Track {
    fn from(value: SceneTrack) -> Self {
        match value {
            SceneTrack::Cells(cells) => Self::Cells(cells),
            SceneTrack::Fraction(weight) => Self::Fraction(weight),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneGridItem {
    column: u16,
    row: u16,
    #[serde(default = "one")]
    column_span: u16,
    #[serde(default = "one")]
    row_span: u16,
    node: SceneNode,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct SceneTabStrip {
    divider: Option<String>,
    active_underline: crate::Underline,
    track: Option<crate::TabTrack>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneSplitPane {
    node: SceneNode,
    size: Option<crate::SplitLength>,
    min: Option<crate::SplitLength>,
    max: Option<crate::SplitLength>,
    #[serde(default)]
    collapsible: bool,
    #[serde(default)]
    collapsed: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenePane {
    label: String,
    node: SceneNode,
    styled_label: Option<SceneNotificationBody>,
}

/// A tree entry with an optional attributed label.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneTreeEntry {
    key: Key,
    label: String,
    #[serde(default)]
    children: SceneTreeChildren,
    styled_label: Option<SceneNotificationBody>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneTreeChildren {
    #[default]
    Leaf,
    Branch(Vec<SceneTreeEntry>),
    Directory(String),
}

type StyledLabels = Vec<(Key, AttributedRichText)>;

impl SceneTreeEntry {
    fn build(self, labels: &mut StyledLabels) -> Result<TreeEntry, DocumentError> {
        if let Some(label) = self.styled_label {
            labels.push((self.key, label.build()?));
        }
        Ok(TreeEntry {
            key: self.key,
            label: self.label,
            children: match self.children {
                SceneTreeChildren::Leaf => crate::TreeChildren::Leaf,
                SceneTreeChildren::Branch(entries) => crate::TreeChildren::Branch(
                    entries
                        .into_iter()
                        .map(|entry| entry.build(labels))
                        .collect::<Result<_, _>>()?,
                ),
                SceneTreeChildren::Directory(path) => crate::TreeChildren::Directory(path),
            },
        })
    }
}

const fn default_progress_columns() -> u16 {
    10
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneDrawingCommand {
    geometry: DrawingShape,
    marker: Option<char>,
    #[serde(default)]
    style: SceneTextStyle,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SceneDrawingStep {
    Command(SceneDrawingCommand),
    Markers(SceneMarkerBatchCommand),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneMarkerBatchCommand {
    marker_batch: SceneMarkerBatch,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneMarkerBatch {
    mode: crate::MarkerMode,
    shapes: Vec<SceneMarkerShape>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneMarkerShape {
    geometry: DrawingShape,
    #[serde(default)]
    style: SceneTextStyle,
}

impl SceneDrawingStep {
    fn build(self) -> Result<crate::DrawingStep, DocumentError> {
        Ok(match self {
            Self::Command(command) => crate::DrawingStep::Command(command.build()?),
            Self::Markers(command) => crate::DrawingStep::Markers(crate::MarkerBatch {
                mode: command.marker_batch.mode,
                shapes: command
                    .marker_batch
                    .shapes
                    .into_iter()
                    .map(|shape| {
                        Ok(crate::MarkerShape {
                            geometry: shape.geometry,
                            style: shape.style.build()?,
                        })
                    })
                    .collect::<Result<_, DocumentError>>()?,
            }),
        })
    }
}

impl SceneDrawingCommand {
    fn build(self) -> Result<DrawingCommand, DocumentError> {
        let mut command = DrawingCommand::new(self.geometry);
        if let Some(marker) = self.marker {
            command.marker = marker;
        }
        command.style = self.style.build()?;
        Ok(command)
    }
}

const fn one() -> u16 {
    1
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SceneEdge {
    Top,
    Right,
    Bottom,
    Left,
}

impl From<SceneEdge> for Edge {
    fn from(value: SceneEdge) -> Self {
        match value {
            SceneEdge::Top => Self::Top,
            SceneEdge::Right => Self::Right,
            SceneEdge::Bottom => Self::Bottom,
            SceneEdge::Left => Self::Left,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneDock {
    edge: SceneEdge,
    length: u16,
    node: SceneNode,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneLayer {
    x: i16,
    y: i16,
    columns: u16,
    rows: u16,
    node: SceneNode,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneDraw {
    x: i16,
    y: i16,
    text: String,
    style: SceneStyle,
}

impl SceneNode {
    fn build(self) -> Result<Node, DocumentError> {
        let Self {
            shared:
                SceneNodeShared {
                    key,
                    id,
                    classes,
                    style,
                    help,
                    maximizable,
                    border_title,
                    border_subtitle,
                    selectable,
                    tooltip,
                    mount,
                    stage_interval_ms,
                    item_grid,
                    loading,
                    focusable,
                    accessible,
                },
            layout,
        } = self;
        let mut node = layout.build(key)?;
        node = node.with_mount(match (mount, stage_interval_ms) {
            (SceneMount::Immediate, None) => crate::MountMode::Immediate,
            (SceneMount::Deferred, None) => crate::MountMode::Deferred,
            (SceneMount::Staged, interval) => crate::MountMode::Staged {
                interval: Duration::from_millis(interval.unwrap_or(DEFAULT_STAGE_INTERVAL_MS)),
            },
            (_, Some(_)) => {
                return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)).into());
            }
        });
        if let Some(grid) = item_grid {
            node = node.with_item_grid(grid.build());
        }
        if let Some(id) = id {
            node = node.with_id(id);
        }
        for class in classes {
            node = node.with_class(class);
        }
        if let Some(style) = style {
            node = node.with_style(style.build()?);
        }
        if let Some(help) = help {
            node = node.with_help(help);
        }
        if let Some(allowed) = maximizable {
            node = node.with_maximizable(allowed);
        }
        if let Some(title) = border_title {
            node = node.with_attributed_border_title(title.build()?);
        }
        if let Some(subtitle) = border_subtitle {
            node = node.with_attributed_border_subtitle(subtitle.build()?);
        }
        if selectable {
            node = node.with_text_selection(true);
        }
        if let Some(tooltip) = tooltip {
            node = node.with_tooltip(tooltip.build()?);
        }
        if let Some(cover) = loading.map(SceneLoading::build).transpose()?.flatten() {
            node = node.with_loading(cover);
        }
        if let Some(focusable) = focusable {
            node = focusable.apply(node);
        }
        if let Some(accessible) = accessible {
            node = node.with_accessible(accessible.build(key)?);
        }
        Ok(node)
    }
}

impl SceneLayout {
    fn build(self, key: Key) -> Result<Node, DocumentError> {
        Ok(match self {
            Self::Row { children } => Node::row(key, build_nodes(children)?),
            Self::Column { children } => Node::column(key, build_nodes(children)?),
            Self::Label { text } => Node::label(key, text),
            Self::RichText {
                spans,
                align,
                overflow,
                trim_wrap,
                scroll_x,
                scroll_y,
                rows,
            } => Node::attributed_text(
                key,
                attributed_spans(spans)?
                    .with_flow(align, overflow)
                    .with_wrap_trim(trim_wrap)
                    .with_viewport(scroll_x, scroll_y, rows),
            ),
            Self::Markup { source, rows } => {
                let text =
                    AttributedRichText::from_markup(&source).map_err(DocumentError::Markup)?;
                Node::attributed_text(key, text.with_viewport(0, 0, rows))
            }
            Self::MarkdownViewer {
                source,
                rows,
                tail_anchor,
            } => Node::widget(
                key,
                Widget::markdown(
                    MarkdownView::new(MarkdownDocument::parse(&source), rows)
                        .with_tail_anchor(tail_anchor),
                ),
            ),
            Self::Markdown {
                source,
                rows,
                heading,
                viewport_columns,
            } => {
                let mut document = MarkdownDocument::parse(&source);
                if let Some(index) = heading
                    && !document.reveal_heading(index, viewport_columns.unwrap_or_default())
                {
                    return Err(Error::InvalidView(crate::ViewError::InvalidTextTarget).into());
                }
                let scroll = document.text().scroll_y;
                let (text, regions) = document.into_regions();
                Node::attributed_text(key, text.with_viewport(0, scroll, rows))
                    .with_markdown_regions(regions)
            }
            Self::Animated {
                transition,
                property,
                child,
            } => Node::animated(key, transition, property, child.build()?),
            Self::Header {
                options,
                action,
                title_style,
                subtitle_style,
                clock,
            } => {
                let styles = if title_style.is_none() && subtitle_style.is_none() {
                    None
                } else {
                    Some(crate::HeaderTitleStyles {
                        title: title_style.unwrap_or_default().build()?,
                        subtitle: subtitle_style.unwrap_or_default().build()?,
                    })
                };
                Node::header_with_action(key, options, action)
                    .with_header_title_styles(styles)
                    .with_header_clock(clock.map(SceneHeaderClock::build))
            }
            Self::Footer { options } => Node::footer_with_groups(
                key,
                crate::FooterOptions {
                    animated_scroll: options.animated_scroll,
                },
                crate::FooterPresentation {
                    compact: options.compact,
                    deduplicate_actions: options.deduplicate_actions,
                },
                options.groups,
            )
            .with_footer_palette(options.palette)
            .with_footer_hint_styles(SceneFooterOptions::hint_styles(
                options.key_style,
                options.description_style,
            )?),
            Self::KeyPanel { rows, table } => Node::chrome(
                key,
                if table {
                    Chrome::BindingTable { rows, help: false }
                } else {
                    Chrome::KeyPanel { rows }
                },
            ),
            Self::HelpPanel { rows, table } => Node::chrome(
                key,
                if table {
                    Chrome::BindingTable { rows, help: true }
                } else {
                    Chrome::HelpPanel { rows }
                },
            ),
            Self::Separator {} => Node::chrome(key, Chrome::Separator),
            Self::LoadingIndicator {} => Node::loading_indicator(key),
            Self::Placeholder { text } => Node::chrome(key, Chrome::Placeholder(text)),
            Self::Rule {
                orientation,
                stroke,
            } => Node::rule(
                key,
                crate::Rule {
                    orientation,
                    stroke,
                },
            ),
            Self::Digits { value, text } => match (value, text) {
                (Some(value), None) => Node::chrome(key, Chrome::Digits(value)),
                (None, Some(text)) => Node::formatted_digits(key, text),
                _ => return Err(Error::InvalidView(ViewError::InvalidWidget(key)).into()),
            },
            Self::BigText { text, font, align } => Node::big_text(
                key,
                crate::BigText::new(text).with_font(font).with_align(align),
            ),
            Self::Welcome { title, subtitle } => {
                Node::chrome(key, Chrome::Welcome { title, subtitle })
            }
            Self::Split {
                orientation,
                panes,
                step,
                keyboard,
            } => {
                let panes = panes
                    .into_iter()
                    .map(|pane| {
                        Ok(crate::SplitPane {
                            node: pane.node.build()?,
                            size: pane.size,
                            min: pane.min,
                            max: pane.max,
                            collapsible: pane.collapsible,
                            collapsed: pane.collapsed,
                        })
                    })
                    .collect::<Result<_, DocumentError>>()?;
                Node::split(
                    key,
                    crate::Split::new(orientation, panes)
                        .with_step(step)
                        .with_keyboard(keyboard),
                )
            }
            Self::Panes {
                mode,
                active,
                items,
                tab_strip,
                collapsible_symbols,
                allow_empty_selection,
            } => {
                let mut labels = Vec::new();
                let items = items
                    .into_iter()
                    .map(|pane| {
                        let node = pane.node.build()?;
                        if let Some(label) = pane.styled_label {
                            labels.push((node.key, label.build()?));
                        }
                        Ok(Pane {
                            label: pane.label,
                            node,
                        })
                    })
                    .collect::<Result<_, DocumentError>>()?;
                let node = if allow_empty_selection {
                    if mode != PaneMode::Switcher || tab_strip.is_some() {
                        return Err(Error::InvalidView(ViewError::InvalidWidget(key)).into());
                    }
                    Node::switcher_allowing_empty(key, items, active)
                } else if let Some(strip) = tab_strip {
                    if mode != PaneMode::Tabs {
                        return Err(Error::InvalidView(ViewError::InvalidWidget(key)).into());
                    }
                    let node = Node::tabs_with_strip(
                        key,
                        items,
                        active,
                        crate::TabStrip {
                            divider: strip.divider,
                            active_underline: strip.active_underline,
                        },
                    );
                    match strip.track {
                        Some(track) => node.with_tab_track(track),
                        None => node,
                    }
                } else {
                    Node::panes(key, mode, items, active)
                };
                let node = labels.into_iter().fold(node, |node, (pane, label)| {
                    node.with_pane_styled_label(pane, label)
                });
                if let Some(symbols) = collapsible_symbols {
                    node.with_collapsible_symbols(symbols)
                } else {
                    node
                }
            }
            Self::Progress {
                label,
                position,
                total,
                phase,
                columns,
                indicator,
            } => Node::rich_text(
                key,
                Progress::default()
                    .with_label(label)
                    .with_position(position)
                    .with_total(total)
                    .with_phase(phase)
                    .with_columns(columns)
                    .with_kind(indicator)
                    .display(),
            ),
            Self::ProgressBar {
                progress,
                total,
                phase,
                gradient,
                bar,
                track,
                show_bar,
                show_percentage,
                show_eta,
            } => {
                let default = crate::ProgressBar::default();
                let mut widget = crate::ProgressBar::new(progress, total)
                    .with_gradient(gradient_stops(key, gradient)?)
                    .with_slots(show_bar, show_percentage, show_eta)
                    .with_segments(
                        bar.map(|segment| segment.build(default.bar))
                            .transpose()?
                            .unwrap_or(default.bar),
                        track
                            .map(|segment| segment.build(default.track))
                            .transpose()?
                            .unwrap_or(default.track),
                    );
                widget.phase = phase;
                Node::progress_bar(key, widget)
            }
            Self::LineGauge {
                position,
                total,
                label,
                filled,
                unfilled,
            } => {
                let default = crate::LineGauge::default();
                Node::line_gauge(
                    key,
                    crate::LineGauge {
                        position,
                        total: total.unwrap_or(default.total),
                        label: label.map(SceneInlineText::build).transpose()?,
                        filled: filled
                            .map(|segment| segment.build(default.filled))
                            .transpose()?
                            .unwrap_or(default.filled),
                        unfilled: unfilled
                            .map(|segment| segment.build(default.unfilled))
                            .transpose()?
                            .unwrap_or(default.unfilled),
                    },
                )
            }
            Self::Sparkline {
                samples,
                columns,
                bounds,
                presentation,
            } => match (samples, presentation) {
                (SceneSparklineSamples::Integers(samples), None) => {
                    Node::rich_text(key, sparkline(&samples, columns, bounds))
                }
                (SceneSparklineSamples::Integers(samples), Some(presentation)) => Node::sparkline(
                    key,
                    presentation.build(
                        columns,
                        bounds,
                        samples.into_iter().map(Into::into).collect(),
                    )?,
                ),
                (SceneSparklineSamples::Mixed(samples), presentation) => {
                    let samples = samples
                        .into_iter()
                        .map(|sample| {
                            sample
                                .map(SceneSparklineSample::build)
                                .transpose()
                                .map(Option::unwrap_or_default)
                        })
                        .collect::<Result<_, _>>()?;
                    Node::sparkline(
                        key,
                        presentation
                            .unwrap_or_default()
                            .build(columns, bounds, samples)?,
                    )
                }
            },
            Self::Chart {
                chart,
                marker_modes,
                presentation,
                interactive,
            } => match (
                chart,
                presentation,
                interactive.and_then(SceneChartInteraction::build),
            ) {
                (Some(chart), None, None) if marker_modes.is_empty() => {
                    Node::widget(key, Widget::chart(chart))
                }
                (Some(chart), None, None) => Node::chart_with_markers(key, chart, marker_modes),
                (None, Some(presentation), None) if marker_modes.is_empty() => {
                    Node::chart_presentation(key, presentation.build()?)
                }
                (None, Some(presentation), Some(interaction)) if marker_modes.is_empty() => {
                    Node::interactive_chart(key, presentation.build()?, interaction)
                }
                _ => return Err(Error::InvalidView(ViewError::InvalidWidget(key)).into()),
            },
            Self::BarChart(chart) => chart.build(key)?,
            Self::Histogram(histogram) => histogram.build(key)?,
            Self::Heatmap(heatmap) => heatmap.build(key)?,
            Self::Calendar {
                date,
                featured,
                events,
                presentation,
            } => {
                let events = events
                    .into_iter()
                    .map(SceneCalendarEvent::build)
                    .collect::<Result<Vec<_>, _>>()?;
                let mut calendar = Calendar::new(date, featured)
                    .and_then(|calendar| calendar.with_event_styles(events))
                    .ok_or(Error::InvalidView(ViewError::InvalidWidget(key)))?;
                if let Some(presentation) = presentation {
                    calendar = calendar.with_presentation(presentation.build()?);
                }
                Node::widget(key, Widget::Calendar(calendar))
            }
            Self::Image {
                data,
                path,
                fit,
                align,
                vertical_align,
                alt,
                protocol,
                fallback,
                columns,
                rows,
            } => {
                let image = match (data, path) {
                    (Some(data), None) => crate::Image::decode_base64(&data),
                    (None, Some(path)) => crate::image::open_scene_file(&path),
                    _ => Err(crate::ImageError::Malformed(
                        "an image needs exactly one of data or path".into(),
                    )),
                }
                .map_err(Error::InvalidImage)?;
                Node::image(
                    key,
                    crate::ImageView::new(image)
                        .with_fit(fit)
                        .with_align(align, vertical_align)
                        .with_alt(alt)
                        .with_protocol(protocol)
                        .with_fallback(fallback)
                        .with_size(columns, rows),
                )
            }
            Self::Pie(pie) => Node::pie_chart(key, pie.build()?),
            Self::Drawing {
                columns,
                rows,
                commands,
            } => Node::drawing_with_steps(
                key,
                Size::new(columns, rows),
                commands
                    .into_iter()
                    .map(SceneDrawingStep::build)
                    .collect::<Result<_, _>>()?,
            ),
            Self::Custom {
                widget,
                columns,
                rows,
                commands,
                can_focus,
                accessibility,
            } => Node::custom_drawing(
                key,
                widget,
                Size::new(columns, rows),
                commands
                    .into_iter()
                    .map(SceneDrawingStep::build)
                    .collect::<Result<_, _>>()?,
                can_focus,
            )
            .with_custom_accessibility(accessibility.unwrap_or_default()),
            Self::Table {
                columns,
                rows,
                options,
                header_height,
                cell_padding,
                row_labels,
                show_cursor,
                activate_on_cursor_click,
                cursor_style,
                styled_cells,
                row_heights,
                row_styles,
            } => {
                let mut cells = BTreeMap::new();
                for cell in styled_cells {
                    let spans = cell
                        .spans
                        .into_iter()
                        .map(SceneTableSpan::build)
                        .collect::<Result<Vec<_>, DocumentError>>()?;
                    if cells.insert((cell.row, cell.column), spans).is_some() {
                        return Err(Error::InvalidView(ViewError::InvalidWidget(key)).into());
                    }
                }
                let mut heights = BTreeMap::new();
                for item in row_heights {
                    let height = item
                        .lines
                        .map_or(crate::TableRowHeight::Auto, crate::TableRowHeight::Fixed);
                    if heights.insert(item.row, height).is_some() {
                        return Err(Error::InvalidView(ViewError::InvalidWidget(key)).into());
                    }
                }
                let auto: Vec<_> = columns
                    .iter()
                    .filter(|column| column.width.is_none())
                    .map(|column| column.key)
                    .collect();
                let columns = columns
                    .into_iter()
                    .map(|column| TableColumn {
                        key: column.key,
                        header: column.header,
                        width: column.width.unwrap_or(1),
                        footer: column.footer,
                    })
                    .collect();
                let mut table = Table::new(columns, rows, options)
                    .with_header_height(header_height.unwrap_or(NonZeroU16::MIN))
                    .with_row_labels(row_labels)
                    .with_cursor_visible(show_cursor.unwrap_or(true))
                    .with_cursor_click_activation(activate_on_cursor_click)
                    .with_cursor_style(cursor_style.build()?)
                    .with_attributed_cells(cells)
                    .with_auto_columns(auto)
                    .with_row_heights(heights)
                    .with_row_styles(row_styles.build()?);
                if let Some(padding) = cell_padding {
                    table = table.with_cell_padding(padding);
                }
                Node::widget(key, Widget::table(table))
            }
            Self::Tree {
                entries,
                rows,
                expanded,
            } => {
                let mut labels = Vec::new();
                let entries = entries
                    .into_iter()
                    .map(|entry| entry.build(&mut labels))
                    .collect::<Result<_, _>>()?;
                let tree = labels.into_iter().fold(
                    Tree::new(entries, rows).with_expanded(expanded),
                    |tree, (key, label)| tree.with_styled_label(key, label),
                );
                Node::widget(key, Widget::tree(tree))
            }
            Self::Log {
                limit,
                max_lines,
                min_width,
                markup,
                highlight,
                highlight_rules,
                follow_tail,
                rows,
            } => {
                let rules = highlight_rules
                    .into_iter()
                    .map(SceneLogHighlightRule::build)
                    .collect::<Result<_, _>>()?;
                let view = LogView::new(limit.unwrap_or(usize::MAX), follow_tail)
                    .with_max_lines(max_lines)
                    .with_min_width(min_width)
                    .with_highlight(markup, highlight)
                    .with_highlight_rules(rules);
                Node::widget(key, Widget::log(view, rows))
            }
            Self::Value {
                value,
                rows,
                scroll_x,
                scroll_y,
            } => {
                let mut text = crate::display_value(&value);
                text.rows = rows;
                text.scroll_x = scroll_x;
                text.scroll_y = scroll_y;
                Node::rich_text(key, text)
            }
            Self::Editor {
                mode,
                value,
                rows,
                options,
            } => {
                let editor = options
                    .build(mode, value)
                    .map_err(|_| Error::InvalidView(ViewError::InvalidWidget(key)))?;
                Node::widget(key, Widget::editor(editor, rows))
            }
            Self::Choice {
                control,
                items,
                rows,
                selected,
                button_first,
                presentation,
                appearance,
                value_policy,
                search,
                prompt,
                radio_mode,
                styled_prompt,
            } => {
                let select_options = presentation.is_some()
                    || appearance.is_some()
                    || value_policy.is_some()
                    || search
                    || prompt.is_some()
                    || styled_prompt.is_some();
                let invalid = || Error::InvalidView(ViewError::InvalidWidget(key));
                let structured = items.iter().any(|item| item.children.is_some());
                // Other controls keep rejecting `children` as an unknown field,
                // ahead of option checks, as when items could not own children.
                if structured && control != ChoiceKind::List {
                    return Err(DocumentError::Syntax(serde::de::Error::unknown_field(
                        "children",
                        &["key", "label", "disabled", "separator", "styled_label"],
                    )));
                }
                if (select_options && control != ChoiceKind::Select)
                    || (radio_mode.is_some() && control != ChoiceKind::Radio)
                {
                    return Err(invalid().into());
                }
                if structured {
                    // Opt-in structured list: every item has a label or children, not both.
                    // Structured items carry their styling in their children.
                    if button_first.is_some()
                        || selected.as_ref().is_some_and(|keys| keys.len() > 1)
                        || items
                            .iter()
                            .any(|item| item.styled_label.is_some() || item.separator)
                    {
                        return Err(invalid().into());
                    }
                    let items = items
                        .into_iter()
                        .map(|item| {
                            let entry = match (item.label.flatten(), item.children) {
                                (Some(label), None) => ListItem::label(item.key, label),
                                (None, Some(children)) => {
                                    ListItem::new(item.key, build_nodes(children)?)
                                }
                                _ => return Err(invalid().into()),
                            };
                            Ok(if item.disabled {
                                entry.disabled()
                            } else {
                                entry
                            })
                        })
                        .collect::<Result<Vec<_>, DocumentError>>()?;
                    let mut list = StructuredList::new(items, rows.unwrap_or(1));
                    if let Some(&key) = selected.as_ref().and_then(|keys| keys.first()) {
                        list = list.initially_selected(key);
                    }
                    return Ok(Node::structured_list(key, list));
                }
                let mut labels = Vec::new();
                let items = items
                    .into_iter()
                    .map(|item| {
                        // A plain item keeps the syntax errors it had before items could own children.
                        let label = match item.label {
                            Some(Some(label)) => label,
                            // A separator row draws a rule and needs no label.
                            None if item.separator => String::new(),
                            Some(None) => {
                                return Err(DocumentError::Syntax(serde::de::Error::invalid_type(
                                    serde::de::Unexpected::Unit,
                                    &"a string",
                                )));
                            }
                            None => {
                                return Err(DocumentError::Syntax(
                                    serde::de::Error::missing_field("label"),
                                ));
                            }
                        };
                        if let Some(label) = item.styled_label {
                            labels.push((item.key, label.build()?));
                        }
                        Ok(ChoiceItem {
                            key: item.key,
                            label,
                            disabled: item.disabled,
                            separator: item.separator,
                        })
                    })
                    .collect::<Result<Vec<_>, DocumentError>>()?;
                let presentation = presentation.unwrap_or_default();
                // A required select cannot be submitted with an explicitly empty value.
                if value_policy == Some(SelectValuePolicy::Required)
                    && selected.as_ref().is_some_and(Vec::is_empty)
                {
                    return Err(invalid().into());
                }
                let rows = rows.unwrap_or(match presentation {
                    SelectPresentation::Floating => FLOATING_SELECT_ROWS,
                    SelectPresentation::Inline => 1,
                });
                let mut choice = Choice::new(control, items, rows)
                    .with_button_first(button_first.unwrap_or(true))
                    .with_presentation(presentation)
                    .with_appearance(appearance.unwrap_or_default())
                    .with_search(search)
                    .with_radio_mode(radio_mode.unwrap_or_default());
                if let Some(prompt) = prompt {
                    choice = choice.with_prompt(prompt);
                }
                if let Some(prompt) = styled_prompt {
                    choice = choice.with_styled_prompt(prompt.build()?);
                }
                for (item, label) in labels {
                    choice = choice.with_styled_label(item, label);
                }
                if let Some(keys) = selected {
                    choice = choice.initially_selected(keys);
                }
                let choice = choice.with_value_policy(value_policy.unwrap_or_default());
                Node::widget(key, Widget::Choice(choice))
            }
            Self::Button {
                text,
                action,
                disabled,
                styled_label,
            } => {
                let mut button = Node::button(key, text, action);
                if let Some(label) = styled_label {
                    button = button.with_styled_label(label.build()?);
                }
                if disabled { button.disabled() } else { button }
            }
            Self::Grid {
                columns,
                rows,
                column_gap,
                row_gap,
                children,
            } => {
                let children = children
                    .into_iter()
                    .map(|child| {
                        Ok(GridItem {
                            column: child.column,
                            row: child.row,
                            column_span: child.column_span,
                            row_span: child.row_span,
                            node: child.node.build()?,
                        })
                    })
                    .collect::<Result<_, DocumentError>>()?;
                Node::grid(
                    key,
                    Grid {
                        columns: columns.into_iter().map(Track::from).collect(),
                        rows: rows.into_iter().map(Track::from).collect(),
                        column_gap,
                        row_gap,
                        children,
                    },
                )
            }
            Self::Dock { docks, content } => {
                let docks = docks
                    .into_iter()
                    .map(|dock| {
                        Ok(Dock {
                            edge: dock.edge.into(),
                            length: dock.length,
                            node: dock.node.build()?,
                        })
                    })
                    .collect::<Result<_, DocumentError>>()?;
                Node::dock(key, docks, content.build()?)
            }
            Self::Layers { base, overlays } => {
                let overlays = overlays
                    .into_iter()
                    .map(|layer| {
                        Ok(Layer {
                            x: layer.x,
                            y: layer.y,
                            size: Size::new(layer.columns, layer.rows),
                            node: layer.node.build()?,
                        })
                    })
                    .collect::<Result<_, DocumentError>>()?;
                Node::layers(key, base.build()?, overlays)
            }
            Self::Scroll {
                columns,
                rows,
                x,
                y,
                scrollbars,
                content,
            } => Node::scroll_with_scrollbars(
                key,
                Size::new(columns, rows),
                x,
                y,
                content.build()?,
                scrollbars.build()?,
            ),
            Self::Canvas { commands } => {
                let commands = commands
                    .into_iter()
                    .map(|draw| {
                        Ok(DrawText {
                            x: draw.x,
                            y: draw.y,
                            text: draw.text,
                            style: draw.style.build()?,
                        })
                    })
                    .collect::<Result<_, DocumentError>>()?;
                Node::canvas(key, commands)
            }
        })
    }
}

/// Keep an explicit `null` apart from an absent field.
fn explicit_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

fn build_nodes(nodes: Vec<SceneNode>) -> Result<Vec<Node>, DocumentError> {
    nodes.into_iter().map(SceneNode::build).collect()
}

#[derive(Deserialize)]
#[serde(tag = "property", rename_all = "snake_case", deny_unknown_fields)]
enum SceneUpdate {
    Text {
        key: Key,
        value: String,
    },
    Style {
        key: Key,
        value: Option<SceneStyle>,
    },
    BorderTitle {
        key: Key,
        value: Option<SceneInlineText>,
    },
    BorderSubtitle {
        key: Key,
        value: Option<SceneInlineText>,
    },
    Scroll {
        key: Key,
        x: u16,
        y: u16,
    },
    Tooltip {
        key: Key,
        value: Option<SceneInlineText>,
    },
}

enum BuiltSceneUpdate {
    Standard(Update),
    Caption {
        key: Key,
        title: bool,
        text: Option<AttributedRichText>,
    },
}

impl BuiltSceneUpdate {
    fn key(&self) -> Key {
        match self {
            Self::Standard(update) => update.key,
            Self::Caption { key, .. } => *key,
        }
    }

    fn apply(
        node: &mut Node,
        update: &Self,
        text_invalidation: Invalidation,
    ) -> Result<Invalidation, ViewError> {
        match update {
            Self::Standard(update) => node.apply_update(update, text_invalidation),
            Self::Caption { key, title, text } => node.apply_attributed_caption(*key, *title, text),
        }
    }
}

impl SceneUpdate {
    fn build(self) -> Result<BuiltSceneUpdate, DocumentError> {
        let title = matches!(&self, Self::BorderTitle { .. });
        let (key, property) = match self {
            Self::Text { key, value } => (key, Property::Text(value)),
            Self::Style { key, value } => (
                key,
                Property::Style(value.map(SceneStyle::build).transpose()?),
            ),
            Self::BorderTitle { key, value } | Self::BorderSubtitle { key, value } => {
                return Ok(BuiltSceneUpdate::Caption {
                    key,
                    title,
                    text: value.map(SceneInlineText::build).transpose()?,
                });
            }
            Self::Scroll { key, x, y } => (key, Property::Scroll { x, y }),
            Self::Tooltip { key, value } => (
                key,
                Property::Tooltip(value.map(SceneInlineText::build).transpose()?),
            ),
        };
        Ok(BuiltSceneUpdate::Standard(Update { key, property }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenRequest {
    version: u16,
    options: SessionOptions,
}

/// Names of the ABI 1 capability mask bits, indexed by bit position.
///
/// Each name is the lowercase form of the C header constant without its
/// `TERMITE_CAP_` prefix. The `feature_capabilities` document operation
/// reports every one of them.
pub const LEGACY_FEATURES: &[&str] = &[
    "dashboard_document",
    "interaction_document",
    "content_document",
    "transport_options",
    "pointer_boundaries",
    "focus_events",
    "screen_modes",
    "help_panels",
    "message_routing",
    "reactive_state",
    "scroll_regions",
    "scrollbars",
    "scrollbar_interaction",
    "scrollbar_stylesheet",
    "theme_palettes",
    "border_captions",
    "pointer_shapes",
    "force_scroll",
    "session_subtitle",
    "terminal_suspension",
    "output_routing",
    "timer_control",
    "worker_groups",
    "worker_progress",
    "table_labels",
    "styled_table_cells",
    "table_row_heights",
    "table_row_styles",
    "table_sort_and_widths",
    "field_validators",
    "input_templates",
    "validation_events",
    "pattern_validators",
    "host_validators",
    "log_operations",
    "log_wrap",
    "log_line_limit",
    "log_text_format",
    "log_repr_highlight",
    "log_highlight_rules",
    "log_renderable",
    "log_write_scroll",
    "log_width_options",
    "log_deferred_writes",
    "log_animated_scroll",
    "component_queries",
    "timer_missed_ticks",
    "timer_diagnostics",
    "worker_states",
    "reactive_refresh",
    "table_cell_geometry",
    "table_cursor_style",
    "table_cursor_movement",
    "table_click_activation",
    "table_animated_reveal",
    "attributed_snapshot",
    "attributed_text",
    "tab_strip",
    "calendar_events",
    "calendar_presentation",
    "line_gauge",
    "sparkline_presentation",
    "footer_actions",
];

// The ABI 1 mask has 63 named bits; bit 63 stays reserved.
const _: () = assert!(LEGACY_FEATURES.len() == 63);

/// Named document features without a bit in the ABI 1 capability mask,
/// with the ABI minor version that first supported each one.
///
/// The list is ordered by ABI minor. Every user-visible feature since ABI
/// 1.64, the minor after the last mask bit, has at least one name here,
/// except ABI 1.100, which added the `feature_capabilities` operation
/// itself. A name keeps its first minor for the life of ABI 1.
///
/// A consumer that loads a library older than the `feature_capabilities`
/// operation can compare the loaded ABI minor with these versions instead.
pub const NAMED_FEATURES: &[(&str, u16)] = &[
    ("screen_titles", 64),
    ("footer_scrolling", 65),
    ("header_options", 66),
    ("footer_animated_scroll", 67),
    ("footer_compact_hints", 68),
    ("header_actions", 69),
    ("footer_groups", 70),
    ("footer_palette_hint", 71),
    ("paragraph_trimming", 72),
    ("editor_tab_width", 72),
    ("chart_marker_modes", 72),
    ("collapsible_symbols", 73),
    ("switcher_empty_selection", 74),
    ("option_list_paging", 75),
    ("choice_indicator_position", 76),
    ("tree_navigation", 77),
    ("select_presentation", 78),
    ("click_chains", 79),
    ("screen_maximize", 80),
    ("incremental_markdown", 81),
    ("notifications", 82),
    ("selectable_text", 83),
    ("tooltips", 84),
    ("output_subscriptions", 85),
    ("transport_effects", 86),
    ("aligned_reveal", 87),
    ("template_placeholders", 88),
    ("template_groups", 89),
    ("completion_providers", 90),
    ("color_policy", 91),
    ("footer_key_styles", 92),
    ("header_title_styles", 92),
    ("radio_modes", 93),
    ("oriented_rules", 94),
    ("formatted_digits", 94),
    ("header_clock", 95),
    ("tree_sibling_expansion", 96),
    ("tab_strip_track", 97),
    ("chart_bucket_summary", 98),
    ("chart_presentation", 99),
    ("progress_bar", 101),
    ("component_notifications", 102),
    ("keymaps", 103),
    ("mount_modes", 104),
    ("fuzzy_command_search", 105),
    ("maximize_escape", 106),
    ("system_commands", 107),
    ("item_grids", 108),
    ("breakpoint_classes", 109),
    ("screen_selection", 110),
    ("editor_cursor_decorations", 111),
    ("styled_labels", 112),
    ("loading_indicators", 113),
    ("style_transitions", 114),
    ("binding_tables", 115),
    ("structured_list_items", 116),
    ("anchor_scroll", 117),
    ("widget_parts", 118),
    ("option_separators", 118),
    ("syntax_highlighting", 119),
    ("input_restrictions", 120),
    ("markdown_parts", 121),
    ("tree_expanded_keys", 122),
    ("syntax_token_parts", 123),
    ("cursor_parts", 124),
    ("suggestion_menus", 125),
    ("focusable_containers", 126),
    ("snapshot_testing", 127),
    ("live_inspector", 128),
    ("images", 129),
    ("split_panes", 130),
    ("bar_charts", 131),
    ("live_series", 132),
    ("big_text", 132),
    ("interactive_charts", 133),
    ("chart_annotations", 134),
    ("candlestick_charts", 135),
    ("pie_charts", 135),
    ("event_loop", 136),
    ("fallback_tokens", 137),
    ("custom_widgets", 138),
    ("contrast_checks", 139),
    ("accessibility_tree", 140),
    ("text_input", 141),
    ("input_composition", 141),
    ("text_width_probe", 142),
    ("text_width_profiles", 142),
    ("cluster_editing", 143),
    ("frame_caret", 144),
    ("bidi_text", 145),
    ("screen_reader_mode", 146),
    ("unicode_line_breaks", 147),
    ("timer_continue", 148),
    ("choice_mode_names", 149),
    ("protocol_warnings", 149),
    ("error_details", 150),
];

/// Return the sorted, stable, lowercase names of the document features the
/// shared runtime supports.
///
/// The catalog does not depend on a session, its backend or its terminal.
/// Query the transport capabilities of a session for options that depend on
/// the active backend.
pub fn feature_capabilities() -> Vec<&'static str> {
    let mut names: Vec<_> = LEGACY_FEATURES
        .iter()
        .copied()
        .chain(NAMED_FEATURES.iter().map(|&(name, _)| name))
        .collect();
    names.sort_unstable();
    names
}

/// Open a session from a versioned JSON options document.
pub fn open(request: &str) -> Result<Session, DocumentError> {
    let request: OpenRequest = serde_json::from_str(request).map_err(DocumentError::Syntax)?;
    if request.version != 1 {
        return Err(Error::unsupported("session options version").into());
    }
    Ok(Session::open(request.options, Theme::default())?)
}

/// Whole milliseconds, rounded up so a loop that sleeps this long finds the
/// deadline due.
fn deadline_millis(deadline: Duration) -> u64 {
    let millis = deadline.as_millis();
    let rounded = millis + u128::from(!deadline.subsec_nanos().is_multiple_of(1_000_000));
    u64::try_from(rounded).unwrap_or(u64::MAX)
}

/// Execute one UTF-8 JSON dashboard command on the session owner.
///
/// See the dashboard document protocol for request fields and response shapes.
pub fn execute(session: &mut Session, request: &str) -> Result<Value, DocumentError> {
    let command: Request = serde_json::from_str(request).map_err(DocumentError::Syntax)?;
    let file_root = session.image_file_root().map(std::path::Path::to_path_buf);
    crate::image::with_file_root(file_root.as_deref(), || {
        session.with_text_width(|session| command.execute(session))
    })
}

/// The document operations the browser inspector may run.
const INSPECTOR_OPERATIONS: [&str; 14] = [
    "accessibility_tree",
    "accessibility_text",
    "devtools_status",
    "devtools_tree",
    "devtools_style",
    "devtools_events",
    "devtools_timings",
    "devtools_select",
    "devtools_inspect_mode",
    "devtools_contrast_overlay",
    "contrast_audit",
    "devtools_stylesheet",
    "devtools_apply_stylesheet",
    "widget_state",
];

/// Answer one browser inspector request with `{"ok": reply}` or
/// `{"error": message}`, and report whether it changed what the terminal shows.
#[cfg_attr(not(feature = "devtools"), allow(dead_code))]
pub(crate) fn execute_inspector(session: &mut Session, request: &str) -> (Value, bool) {
    let operation = serde_json::from_str::<Value>(request)
        .ok()
        .and_then(|value| value.get("op").and_then(Value::as_str).map(str::to_owned));
    let Some(operation) = operation.filter(|op| INSPECTOR_OPERATIONS.contains(&op.as_str())) else {
        return (json!({ "error": "unsupported inspector operation" }), false);
    };
    let mutates = matches!(
        operation.as_str(),
        "devtools_select"
            | "devtools_inspect_mode"
            | "devtools_contrast_overlay"
            | "devtools_apply_stylesheet"
    );
    match execute(session, request) {
        Ok(reply) => (json!({ "ok": reply }), mutates),
        Err(error) => (json!({ "error": error.detail() }), false),
    }
}

/// `theme_contrast`'s reply: every checked pair with its ratio.
fn contrast_report(theme: &str, report: &crate::contrast::ContrastReport) -> Value {
    let encode = crate::render::encode_color;
    let pairs: Vec<_> = report
        .pairs
        .iter()
        .map(|pair| {
            let mut value = json!({
                "foreground": pair.foreground,
                "background": pair.background,
                "foreground_color": encode(pair.foreground_color),
                "background_color": encode(pair.background_color),
                "ratio": pair.ratio,
                "pass": pair.pass,
            });
            if pair.exempt {
                value["exempt"] = json!(true);
            }
            value
        })
        .collect();
    json!({
        "theme": theme,
        "level": report.level,
        "pass": report.pass,
        "pairs": pairs,
        "separation": report.separation.map(|separation| json!({
            "distance": (separation.distance * 1000.0).round() / 1000.0,
            "deficiency": separation.deficiency,
            "pair": separation.pair,
        })),
    })
}

/// `contrast_audit`'s reply: low-contrast and unknown runs of text.
fn contrast_audit(audit: &crate::contrast::ContrastAudit) -> Value {
    let encode = crate::render::encode_color;
    let finding = |finding: &crate::contrast::ContrastFinding| {
        let rect = finding.rect;
        json!({
            "key": finding.key,
            "rect": [rect.x, rect.y, rect.width, rect.height],
            "foreground": encode(finding.foreground),
            "background": encode(finding.background),
            "ratio": finding.ratio,
            "text": finding.text,
        })
    };
    json!({
        "level": audit.level,
        "pass": audit.findings.is_empty(),
        "findings": audit.findings.iter().map(finding).collect::<Vec<_>>(),
        "unknown": audit.unknown.iter().map(finding).collect::<Vec<_>>(),
    })
}

/// Run newline-delimited commands and emit one JSON reply per line.
pub fn replay(
    session: &mut Session,
    mut input: impl io::BufRead,
    mut output: impl io::Write,
) -> io::Result<()> {
    use std::io::{BufRead, Read};

    const MAX_LINE: u64 = 1_048_576;
    let mut request = String::new();
    for line in 1.. {
        request.clear();
        let bytes = input.by_ref().take(MAX_LINE + 1).read_line(&mut request)?;
        if bytes == 0 {
            break;
        }
        if bytes as u64 > MAX_LINE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("request on line {line} exceeds 1 MiB"),
            ));
        }
        let reply = execute(session, &request).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("request on line {line}: {}", error.detail()),
            )
        })?;
        writeln!(output, "{reply}")?;
        output.flush()?;
    }
    output.flush()
}

impl Request {
    fn execute(self, session: &mut Session) -> Result<Value, DocumentError> {
        Ok(match self {
            Self::Submit { root } => {
                let changes = session.submit_with_lifecycle(root.build()?)?;
                json!({ "lifecycle": lifecycle(changes) })
            }
            Self::Query { selector, parent, children_only } => {
                json!({ "keys": session.query_components(&selector, parent, children_only)? })
            }
            Self::QueryOne { selector, parent, expect_kind, optional } => {
                let matched = if optional {
                    session.query_one_optional(&selector, parent, expect_kind)?
                } else {
                    Some(session.query_one(&selector, parent, expect_kind)?)
                };
                json!({ "component": matched.map(component) })
            }
            Self::Update { changes } => {
                let updates = changes
                    .into_iter()
                    .map(SceneUpdate::build)
                    .collect::<Result<Vec<_>, _>>()?;
                let changes = session.update_with(&updates, BuiltSceneUpdate::key, BuiltSceneUpdate::apply)?;
                let invalidation = match changes.invalidation {
                    Invalidation::None => "none",
                    Invalidation::Paint => "paint",
                    Invalidation::Layout => "layout",
                };
                json!({ "keys": changes.keys, "invalidation": invalidation })
            }
            Self::Stylesheet { css } => match session.set_stylesheet(&css) {
                Ok(()) => json!(null),
                Err(Error::InvalidStyle(error)) => {
                    json!({ "diagnostic": { "offset": error.offset, "message": error.message } })
                }
                Err(error) => return Err(error.into()),
            },
            Self::Theme { theme } => {
                session.set_theme(theme.build()?)?;
                json!(null)
            }
            Self::RegisterTheme {
                name,
                appearance,
                styles,
                tokens,
            } => {
                let tokens = tokens
                    .into_iter()
                    .map(|(name, code)| color(code).map(|color| (name, color)))
                    .collect::<Result<_, _>>()?;
                session.register_theme(
                    &name,
                    ThemePalette {
                        appearance,
                        styles: styles.build()?,
                        tokens,
                    },
                )?;
                json!(null)
            }
            Self::SwitchTheme { name } => {
                session.switch_theme(&name)?;
                json!(null)
            }
            Self::ThemeNames {} => json!({ "names": session.theme_names()? }),
            Self::ThemeContrast { theme, level } => {
                let report = session.theme_contrast(&theme, level)?;
                contrast_report(&theme, &report)
            }
            Self::ContrastAudit { level } => contrast_audit(&session.contrast_audit(level)?),
            Self::SyntaxCatalog {} => {
                let catalog = session.syntax_catalog()?;
                let grammars: Vec<_> = catalog
                    .grammars
                    .iter()
                    .map(|grammar| {
                        json!({
                            "name": grammar.name,
                            "abi": grammar.abi,
                            "packaged": grammar.packaged,
                            "packaged_query": grammar.packaged_query,
                        })
                    })
                    .collect();
                json!({
                    "available": catalog.available,
                    "grammars": grammars,
                    "themes": catalog.themes,
                    "profiles": catalog.profiles,
                })
            }
            Self::DefineSyntaxTheme { name, styles } => {
                let theme = styles.into_iter().try_fold(
                    crate::SyntaxTheme::new(),
                    |theme, (capture, style)| -> Result<_, DocumentError> {
                        Ok(theme.style(capture, style.build()?))
                    },
                )?;
                session.define_syntax_theme(&name, theme)?;
                json!(null)
            }
            Self::RemoveSyntaxTheme { name } => {
                session.remove_syntax_theme(&name)?;
                json!(null)
            }
            Self::DefineSyntaxProfile { name, grammar, theme, query } => {
                let mut profile = crate::SyntaxProfile::new(grammar, theme);
                profile.query = query;
                session.define_syntax_profile(&name, profile)?;
                json!(null)
            }
            Self::RemoveSyntaxProfile { name } => {
                session.remove_syntax_profile(&name)?;
                json!(null)
            }
            Self::RemoveSyntaxGrammar { name } => {
                session.remove_syntax_grammar(&name)?;
                json!(null)
            }
            Self::ThemeState {} => {
                let state = session.theme_state()?;
                let encode = crate::render::encode_color;
                let tokens: BTreeMap<_, _> = state
                    .tokens
                    .into_iter()
                    .map(|(name, color)| (name, encode(color)))
                    .collect();
                let style = |style: Style| json!({
                    "foreground": encode(style.foreground),
                    "background": encode(style.background),
                    "bold": style.bold
                });
                json!({
                    "name": state.name,
                    "appearance": state.appearance,
                    "styles": {
                        "text": style(state.styles.text),
                        "button": style(state.styles.button),
                        "focused_button": style(state.styles.focused_button),
                        "disabled_button": style(state.styles.disabled_button),
                    },
                    "tokens": tokens,
                })
            }
            Self::Token {
                name,
                color: code,
                fallback,
            } => {
                if fallback {
                    session.set_fallback_color_token(name, color(code)?)?;
                } else {
                    session.set_color_token(name, color(code)?)?;
                }
                json!(null)
            }
            Self::ColorDepth { depth } => {
                session.set_color_depth(match depth {
                    SceneDepth::TrueColor => ColorDepth::TrueColor,
                    SceneDepth::Indexed => ColorDepth::Indexed,
                    SceneDepth::Monochrome => ColorDepth::Monochrome,
                })?;
                json!(null)
            }
            Self::ColorPolicy { palette, no_color, ansi_palette } => {
                let ansi_palette = ansi_palette
                    .map(|codes| {
                        let mut palette = [[0; 3]; 16];
                        for (slot, code) in palette.iter_mut().zip(codes) {
                            let Color::Rgb(red, green, blue) = color(code)? else {
                                return Err(DocumentError::InvalidColor(code));
                            };
                            *slot = [red, green, blue];
                        }
                        Ok(palette)
                    })
                    .transpose()?;
                let policy = crate::ColorPolicy {
                    palette: match palette {
                        ScenePaletteHandling::Native => crate::PaletteHandling::Native,
                        ScenePaletteHandling::Rgb => crate::PaletteHandling::Rgb,
                    },
                    no_color: match no_color {
                        SceneNoColor::Explicit(false) => crate::NoColorPreference::Disabled,
                        SceneNoColor::Explicit(true) => crate::NoColorPreference::Enabled,
                        SceneNoColor::Sample(SceneNoColorSource::Environment) => {
                            crate::NoColorPreference::Environment
                        }
                    },
                    ansi_palette,
                };
                color_policy_state(session.set_color_policy(policy)?)
            }
            Self::ColorPolicyState {} => color_policy_state(session.color_policy()?),
            Self::TextWidth {
                profile,
                ambiguous,
                overrides,
                probe,
                probe_timeout_ms,
                resync,
            } => {
                let probe_timeout = match probe_timeout_ms {
                    None => crate::DEFAULT_PROBE_TIMEOUT,
                    Some(millis @ 1..=5000) => Duration::from_millis(millis),
                    Some(_) => {
                        return Err(Error::unsupported("text width probe timeout").into());
                    }
                };
                let setting = crate::TextWidth {
                    base: match profile {
                        SceneTextWidthBase::Unicode => crate::TextWidthBase::Unicode,
                        SceneTextWidthBase::Grapheme => crate::TextWidthBase::Grapheme,
                        SceneTextWidthBase::Codepoints => crate::TextWidthBase::Codepoints,
                        SceneTextWidthBase::Fallback => crate::TextWidthBase::Fallback,
                    },
                    ambiguous,
                    overrides: overrides
                        .into_iter()
                        .map(|(class, width)| {
                            (
                                class.class(),
                                match width {
                                    SceneClassWidth::Cells(cells) => {
                                        crate::text::ClassWidth::Cells(cells)
                                    }
                                    SceneClassWidth::Rule(SceneCodepoints::Codepoints) => {
                                        crate::text::ClassWidth::Codepoints
                                    }
                                },
                            )
                        })
                        .collect(),
                    probe,
                    probe_timeout,
                    resync,
                };
                text_width_state(&session.set_text_width(setting)?)
            }
            Self::TextWidthState {} => text_width_state(&session.text_width_state()?),
            Self::AdvanceClock { millis } => {
                session.advance_clock(Duration::from_millis(millis))?;
                json!(null)
            }
            Self::Post { tag, payload } => {
                session.post(tag, payload)?;
                json!(null)
            }
            Self::PollPosted {} => session.poll_posted()?.map_or(Value::Null, |message| {
                let mut reply = json!({ "tag": message.tag });
                if let Some(payload) = message.payload {
                    reply["payload"] = json!(payload);
                }
                reply
            }),
            Self::Wake {} => {
                session.wake()?;
                json!(null)
            }
            Self::NextDeadline {} => json!({
                "deadline_ms": session.next_deadline()?.map(deadline_millis),
            }),
            Self::Timer {
                owner,
                delay_ms,
                repeat_ms,
                ticks,
                paused,
                missed_ticks,
                action,
                name,
            } => json!({
                "ticket": session.schedule_timer_with(owner, crate::TimerOptions {
                    delay: Duration::from_millis(delay_ms),
                    repeat: repeat_ms.map(Duration::from_millis),
                    ticks,
                    paused,
                    missed_ticks,
                    name,
                }, action)?
            }),
            Self::ControlTimer { ticket, control } => json!({"changed": session.control_timer(crate::TaskId::from_raw(ticket), control)?}),
            Self::TimerState { ticket } => json!(session.timer_info(crate::TaskId::from_raw(ticket))?),
            Self::BeginWorker { owner, group, exclusive, deferred, notify } => json!({
                "ticket": session.register_host_worker(owner, crate::WorkerOptions {
                    group,
                    exclusive: exclusive.unwrap_or(group.is_some()),
                    notify: false,
                }, crate::WorkerLaunch { deferred, notify })?
            }),
            Self::StartWorker { ticket } => json!({"started": session.start_host_worker(crate::TaskId::from_raw(ticket))?}),
            Self::WorkerState { ticket } => json!(session.worker_status(crate::TaskId::from_raw(ticket))?),
            Self::PollWorkerState {} => json!(session.poll_worker_state()?),
            Self::Workers {} => json!({ "workers": session.workers()? }),
            Self::WorkerProgress { ticket } => session.worker_progress(crate::TaskId::from_raw(ticket))?.map_or(Value::Null, |progress| json!({
                "completed_steps": progress.completed_steps,
                "total_steps": progress.total_steps,
                "percent": progress.percent(),
            })),
            Self::UpdateWorkerProgress { ticket, advance, total } => json!({
                "accepted": session.update_host_worker_progress(crate::TaskId::from_raw(ticket), advance, total)?,
            }),
            Self::CancelWorkers { owner, group } => json!({ "tickets": session.cancel_workers(owner, group)? }),
            Self::FinishWorker { ticket, outcome } => {
                let result = match outcome {
                    WorkerOutcome::Completed { value } => WorkResult::Completed(value),
                    WorkerOutcome::Failed { message } => WorkResult::Failed(message),
                };
                json!({ "accepted": session.finish_host_worker(crate::TaskId::from_raw(ticket), result)? })
            }
            Self::CancelTask { ticket } => json!({ "cancelled": session.cancel_task(crate::TaskId::from_raw(ticket))? }),
            Self::PollRuntime { timer_details: false } => session.poll_runtime()?.map_or(Value::Null, runtime_event),
            Self::PollRuntime { timer_details: true } => {
                session.poll_runtime_with_timer_tick()?.map_or(Value::Null, |(event, tick)| {
                    let mut reply = runtime_event(event);
                    if let Some(tick) = tick {
                        reply["timer"] = json!(tick);
                    }
                    reply
                })
            }
            Self::DefineReactive { name, value, rule } => {
                session.define_reactive(name, value, rule)?;
                Value::Null
            }
            Self::DeriveReactive { name, expression } => {
                session.derive_reactive(name, expression)?;
                Value::Null
            }
            Self::ReactiveValue { name } => session.reactive_value(&name)?.clone(),
            Self::SetReactive { edits } => json!({ "changed": session.set_reactive(&edits)? }),
            Self::WatchReactive { owner, name, action, refresh } => {
                session.watch_reactive_with_effect(owner, &name, action, refresh)?;
                Value::Null
            }
            Self::PollReactive {} => json!(session.poll_reactive()?),
            Self::RefreshComponent { key, refresh } => {
                session.refresh_component(key, refresh)?;
                Value::Null
            }
            Self::PendingRecomposition {} => json!(session.pending_recomposition()?),
            Self::ScrollState { key } => {
                let mut state = json!(session.scroll_state(key)?);
                // Only anchored regions report an anchor, so other replies stay unchanged.
                if let Some(anchor) = session.scroll_anchor(key)? {
                    state["anchor"] = json!(anchor);
                }
                state
            }
            Self::AnchorScroll { key, anchor } => {
                session.anchor_scroll(key, anchor)?;
                Value::Null
            }
            Self::ScrollTo { key, x, y, force, motion } => {
                session.scroll_to_with(key, x, y, scroll_options(force, motion))?;
                Value::Null
            }
            Self::ScrollBy { key, x, y, force, motion } => {
                session.scroll_by(key, x, y, scroll_options(force, motion))?;
                Value::Null
            }
            Self::RevealComponent { key, force, align, motion } => {
                let changed =
                    session.reveal_component_with(key, align, scroll_options(force, motion))?;
                json!({ "changed": changed })
            }
            Self::Input { input } => {
                session.inject_legacy(input.into())?;
                json!(null)
            }
            Self::Poll { timeout_ms } => {
                event(session.poll_legacy(Duration::from_millis(u64::from(timeout_ms)))?)
            }
            Self::InputModes {} => json!(session.input_modes()?),
            Self::ConfigureInputModes { modes } => json!(session.configure_input_modes(modes)?),
            Self::SetHeadlessInputModes { modes } => {
                session.set_headless_input_modes(modes)?;
                json!(null)
            }
            Self::InjectInteraction { input } => {
                json!({ "accepted": session.inject_interaction(input)? })
            }
            Self::PollInteraction { timeout_ms } => session
                .poll_interaction(Duration::from_millis(u64::from(timeout_ms)))?
                .map_or(Value::Null, routed_input),
            Self::PollInteractionWithPointerBoundaries { timeout_ms } => session
                .poll_interaction_with_pointer_boundaries(Duration::from_millis(u64::from(timeout_ms)))?
                .map_or(Value::Null, |(routed, boundaries)| {
                    json!({ "routed": routed_input(routed), "pointer_boundaries": boundaries })
                }),
            Self::Focus { key } => {
                session.focus(key)?;
                json!(null)
            }
            Self::Maximize { key, container } => {
                let maximized = if container {
                    session.maximize_container(key)?
                } else {
                    session.maximize(key)?
                };
                json!({ "maximized": maximized })
            }
            Self::RestoreMaximized {} => json!({ "restored": session.restore_maximized()? }),
            Self::Maximized {} => json!(session.maximized()?),
            Self::PollDeferredMounts {} => {
                let changes = session.poll_deferred_mounts()?;
                json!({ "lifecycle": lifecycle(changes), "pending": session.pending_mounts()? })
            }
            Self::SetEscapeToRestore { enabled } => {
                session.set_escape_to_restore(enabled)?;
                json!({ "escape_to_restore": enabled })
            }
            Self::EscapeToRestore {} => json!(session.escape_to_restore()?),
            Self::PollFocusEvents {} => json!(session.poll_focus_events()?),
            Self::PollClick {} => json!(session.poll_click()?),
            Self::SetClickInterval { interval_ms } => {
                session.set_click_interval(Duration::from_millis(interval_ms))?;
                json!(null)
            }
            Self::BindMessage { owner, name, action } => {
                session.bind_message(owner, name, action)?;
                Value::Null
            }
            Self::BindNamedAction { scope, name, action } => {
                session.bind_named_action(scope, name, action)?;
                Value::Null
            }
            Self::BeginMessage { target, message } => json!(session.begin_message(target, message)?),
            Self::AdvanceMessage { ticket, sequence, control } => {
                json!(session.advance_message(ticket, sequence, control)?)
            }
            Self::CancelMessage { ticket } => json!({ "cancelled": session.cancel_message(ticket)? }),
            Self::TextRecipient { key, enabled } => {
                session.set_text_recipient(key, enabled)?;
                json!(null)
            }
            Self::CapturePointer { owner } => {
                session.capture_pointer(owner)?;
                json!(null)
            }
            Self::ComponentNotifications { key, enabled } => {
                session.set_component_notifications(key, enabled)?;
                json!(null)
            }
            Self::PollComponentNotification {} => json!(session.poll_component_notification()?),
            Self::BindKey { scope, binding } => {
                session.bind_key(scope, binding)?;
                json!(null)
            }
            Self::KeyHints {} => json!(session.key_hints()?),
            Self::SetKeymap { keymap } => json!({ "shadowed": session.set_keymap(keymap)? }),
            Self::UpdateKeymap { keymap } => json!({ "shadowed": session.update_keymap(keymap)? }),
            Self::Keymap {} => json!(session.keymap()?),
            Self::RegisterBinding {
                scope,
                binding,
                presentation,
                availability,
            } => {
                let mut registration = crate::BindingRegistration::new(binding)
                    .system(presentation.system)
                    .availability(availability);
                registration.display = presentation.display;
                registration.tooltip = presentation.tooltip;
                registration.description = presentation
                    .description
                    .map(SceneInlineText::build)
                    .transpose()?;
                session.register_binding(scope, registration)?;
                json!(null)
            }
            Self::SetBindingAvailability {
                scope,
                shortcut,
                availability,
            } => {
                session.set_binding_availability(scope, &shortcut, availability)?;
                json!(null)
            }
            Self::SetBindingHeading { scope, heading } => {
                session.set_binding_heading(scope, heading)?;
                json!(null)
            }
            Self::BindingTable {} => binding_table_reply(&session.binding_table()?),
            Self::HeaderTall { key } => json!(session.header_tall(key)?),
            Self::SetHeaderTall { key, tall } => json!({"changed": session.set_header_tall(key, tall)?}),
            Self::SetDigits { key, text } => json!({"changed": session.set_digits(key, text)?}),
            Self::SetBigText { key, text } => json!({"changed": session.set_big_text(key, text)?}),
            Self::AppendChartPoints { key, dataset, points } => {
                let points: Vec<_> = points.iter().map(|point| (point.x, point.y)).collect();
                json!(session.append_chart_points(key, dataset.build(), &points)?)
            }
            Self::AppendSparklineSamples { key, samples, capacity } => {
                let samples = samples
                    .into_iter()
                    .map(|sample| sample.map(SceneSparklineSample::build).transpose().map(Option::unwrap_or_default))
                    .collect::<Result<Vec<_>, _>>()?;
                json!(session.append_sparkline_samples(key, &samples, capacity)?)
            }
            Self::SetLoading { key, loading } => {
                json!({"changed": session.set_loading(key, loading.build()?)?})
            }
            Self::Loading { key } => json!({"loading": session.loading(key)?}),
            Self::HeaderClock { key } => header_clock_json(session.header_clock(key)?),
            Self::SetHeaderClock { key, clock } => json!({
                "changed": session.set_header_clock(key, clock.map(SceneHeaderClock::build))?
            }),
            Self::WallTime {} => {
                let time = session.wall_time()?;
                json!({ "time": time.to_rfc3339(), "zone": time.zone() })
            }
            Self::SetWallTime { time } => {
                session.set_wall_time(time)?;
                Value::Null
            }
            Self::NameScreen { name } => {
                session.name_screen(name)?;
                json!(null)
            }
            Self::PushScreen { name, screen, root, titles } => {
                session.push_screen_with_titles(name, screen, root.build()?, titles)?;
                json!(null)
            }
            Self::ReplaceScreen { name, root } => {
                session.replace_screen(&name, root.build()?)?;
                json!(null)
            }
            Self::PopScreen { result } => {
                session.pop_screen(result)?;
                json!(null)
            }
            Self::ScreenStack {} => json!(session.screen_stack()?),
            Self::AddScreenMode { name, root, titles } => {
                session.add_screen_mode_with_titles(name, root.build()?, titles)?;
                Value::Null
            }
            Self::SwitchScreenMode { name } => {
                session.switch_screen_mode(&name)?;
                Value::Null
            }
            Self::RemoveScreenMode { name } => {
                session.remove_screen_mode(&name)?;
                Value::Null
            }
            Self::ActiveScreenMode {} => json!(session.active_screen_mode()?),
            Self::ScreenModes {} => json!(session.screen_modes()?),
            Self::PollNavigation {} => json!(session.poll_navigation()?),
            Self::ShowOverlay {
                id,
                overlay,
                bounds,
                text,
                style,
                owner,
            } => {
                session.show_overlay(Overlay {
                    id,
                    kind: overlay,
                    bounds,
                    text,
                    owner,
                    style: style.build()?,
                })?;
                json!(null)
            }
            Self::DismissOverlay { id } => json!({ "removed": session.dismiss_overlay(id)? }),
            Self::Notify {
                title,
                severity,
                body,
                timeout_ms,
                owner,
            } => {
                let body = body
                    .map(SceneNotificationBody::build)
                    .transpose()?
                    .unwrap_or_default();
                let notification = crate::Notification {
                    title,
                    severity,
                    body,
                    timeout: timeout_ms.map(Duration::from_millis),
                    owner,
                };
                json!({ "id": session.notify(notification)? })
            }
            Self::DismissNotification { id } => {
                json!({ "removed": session.dismiss_notification(id)? })
            }
            Self::ClearNotifications {} => json!({ "cleared": session.clear_notifications()? }),
            Self::Notifications {} => json!(session.notifications()?),
            Self::PollNotification {} => json!(session.poll_notification()?),
            Self::TooltipOptions {
                delay_ms,
                max_width,
            } => {
                let current = session.tooltip_options()?;
                let options = crate::TooltipOptions {
                    delay: delay_ms.map_or(current.delay, Duration::from_millis),
                    max_width: max_width.unwrap_or(current.max_width),
                };
                session.set_tooltip_options(options)?;
                json!({
                    "delay_ms": u64::try_from(options.delay.as_millis()).unwrap_or(u64::MAX),
                    "max_width": options.max_width,
                })
            }
            Self::Tooltip {} => json!(session.tooltip()?),
            Self::Overlays {} => {
                let rows: Vec<_> = session
                    .overlays()?
                    .map(|surface| {
                        json!({
                            "id": surface.id, "kind": surface.kind, "bounds": surface.bounds,
                            "text": surface.text, "owner": surface.owner,
                        })
                    })
                    .collect();
                json!(rows)
            }
            Self::SetCommandProviders { providers } => {
                session.set_command_providers(providers)?;
                json!(null)
            }
            Self::BeginCommandQuery { text, mode } => {
                json!(session.begin_command_query_with(text, mode)?)
            }
            Self::PublishCommands {
                ticket,
                provider,
                entries,
            } => {
                json!({ "accepted": session.publish_commands(ticket, &provider, entries)? })
            }
            Self::CommandMatches {} => json!(session.command_matches()?),
            Self::InvokeCommand { provider, id } => session
                .run_command(&provider, &id)?
                .map_or(Value::Null, command_invocation),
            Self::SetSystemCommands {
                provider,
                quit_action,
            } => {
                session.set_system_commands(crate::SystemCommands {
                    provider,
                    quit_action,
                })?;
                Value::Null
            }
            Self::SystemCommands {} => json!(session.system_commands()?),
            Self::HelpPanel {} => json!({ "shown": session.help_panel()? }),
            Self::SetHelpPanel { shown } => {
                session.set_help_panel(shown)?;
                Value::Null
            }
            Self::CancelCommandQuery {} => json!({ "cancelled": session.cancel_command_query()? }),
            Self::StartTransition {
                id,
                from,
                to,
                timing,
                delay_ms,
                easing,
            } => {
                session.start_transition(
                    id,
                    Motion {
                        from,
                        to,
                        timing: timing.into(),
                        delay: Duration::from_millis(delay_ms),
                        easing,
                    },
                )?;
                Value::Null
            }
            Self::TransitionValue { id } => json!(session.transition_value(id)?),
            Self::CancelTransition { id } => json!({"cancelled": session.cancel_transition(id)?}),
            Self::ReducedMotion { enabled: Some(enabled) } => {
                session.set_reduced_motion(enabled)?;
                Value::Null
            }
            Self::ReducedMotion { enabled: None } => {
                json!({ "enabled": session.reduced_motion()? })
            }
            Self::PollMotion {} => json!(session.poll_motion()?),
            Self::Hyperlinks {} => json!({"enabled":session.hyperlinks()?}),
            Self::SetHyperlinks { enabled } => {
                session.set_hyperlinks(enabled)?;
                Value::Null
            }
            Self::PointerShape {} => json!({"shape":session.pointer_shape()?}),
            Self::SetTerminalPointerShapes { enabled } => {
                session.set_terminal_pointer_shapes(enabled)?;
                Value::Null
            }
            Self::TerminalCaret {} => json!({ "mode": session.terminal_caret()? }),
            Self::SetTerminalCaret { mode } => {
                session.set_terminal_caret(mode)?;
                Value::Null
            }
            Self::Bidi {} => json!(session.bidi_state()?),
            Self::SetBidi { mode } => json!(session.set_bidi(mode)?),
            Self::Clipboard {} => json!(session.clipboard()?),
            Self::TextSelection {} => json!({ "selection": session.text_selection()? }),
            Self::CopyTextSelection {} => json!({ "text": session.copy_text_selection()? }),
            Self::ClearTextSelection {} => json!({ "cleared": session.clear_text_selection()? }),
            Self::SetScreenSelection { enabled } => {
                session.set_screen_selection(enabled)?;
                json!({ "screen_selection": enabled })
            }
            Self::ScreenSelection {} => json!(session.screen_selection()?),
            Self::SuspendTerminal {} => json!({"changed": session.suspend_terminal()?}),
            Self::ResumeTerminal {} => json!({"changed": session.resume_terminal()?}),
            Self::TerminalSuspended {} => json!({"suspended": session.terminal_suspended()?}),
            Self::SetClipboard { value } => {
                session.set_clipboard(value)?;
                Value::Null
            }
            Self::ClipboardExport {} => json!({"enabled": session.clipboard_export()?}),
            Self::SetClipboardExport { enabled } => {
                session.set_clipboard_export(enabled)?;
                Value::Null
            }
            Self::CopyToClipboard { text } => transport_effect(session.copy_to_clipboard(text)?),
            Self::Bell {} => transport_effect(session.bell()?),
            Self::JumpMarkdown { key, heading } => {
                json!({"scroll":session.jump_markdown(key, heading)?})
            }
            Self::AppendMarkdown { key, source } => {
                json!({"retained_bytes":session.append_markdown(key, &source)?})
            }
            Self::FinishMarkdown { key } => json!({"changed":session.finish_markdown(key)?}),
            Self::SetTitle { title } => {
                session.set_title(title)?;
                Value::Null
            }
            Self::Subtitle {} => json!(session.subtitle()?),
            Self::SetSubtitle { subtitle } => {
                session.set_subtitle(subtitle)?;
                Value::Null
            }
            Self::ScreenTitles {} => json!(session.screen_titles()?),
            Self::SetBreakpoints { horizontal, vertical } => {
                session.set_breakpoints(crate::Breakpoints { horizontal, vertical })?;
                json!({ "classes": session.breakpoint_classes()? })
            }
            Self::Breakpoints {} => json!(session.breakpoints()?),
            Self::SetScreenBreakpoints { horizontal, vertical } => {
                session.set_screen_breakpoints(crate::Breakpoints { horizontal, vertical })?;
                json!({ "classes": session.breakpoint_classes()? })
            }
            Self::ScreenBreakpoints {} => json!(session.screen_breakpoints()?),
            Self::BreakpointClasses {} => json!({ "classes": session.breakpoint_classes()? }),
            Self::SetScreenTitles { titles } => {
                session.set_screen_titles(titles)?;
                Value::Null
            }
            Self::SetPane { key, pane } => json!({"changed":session.set_active_pane(key, pane)?}),
            Self::ActivePane { key } => json!({"pane":session.active_pane(key)?}),
            Self::SetSplitSizes { key, sizes } => {
                json!({"changed": session.set_split_sizes(key, &sizes)?})
            }
            Self::SetSplitCollapsed {
                key,
                pane,
                collapsed,
            } => json!({"changed": session.set_split_collapsed(key, pane, collapsed)?}),
            Self::SetChartView { key, view } => {
                let current = session.chart_state(key)?.view;
                let changed = session.set_chart_view(key, view.map(|view| view.over(current)))?;
                json!({"changed": changed, "view": session.chart_state(key)?.view})
            }
            Self::FinishDirectory {
                key,
                ticket,
                result,
            } => {
                let result = match result {
                    SceneDirectoryResult::Entries(entries) => Ok(entries),
                    SceneDirectoryResult::Error(message) => Err(message),
                };
                json!({"accepted":session.finish_directory(key, ticket, result)?})
            }
            Self::AppendLog { key, spans, scroll_end, animate } => {
                let spans = spans
                    .into_iter()
                    .map(SceneAttributedSpan::build)
                    .collect::<Result<Vec<_>, _>>()?;
                session.append_attributed_log_entries(key, [spans], LogScroll { scroll_end, animate })?;
                Value::Null
            }
            Self::AppendWrappedLog { key, spans, width, expand, shrink, scroll_end, animate } => {
                let spans = spans
                    .into_iter()
                    .map(SceneAttributedSpan::build)
                    .collect::<Result<Vec<_>, _>>()?;
                session.append_wrapped_attributed_log(key, spans, LogWidth { width, expand, shrink }, LogScroll { scroll_end, animate })?;
                Value::Null
            }
            Self::AppendLogNode { key, node, width, expand, shrink, rows, scroll_end, animate } => {
                session.append_log_node_with_options(key, node.build()?, LogWidth { width, expand, shrink }, rows, LogScroll { scroll_end, animate })?;
                Value::Null
            }
            Self::WriteLog { key, text, wrap, width, expand, shrink, scroll_end, animate } => {
                let options = crate::WriteLogOptions::new()
                    .with_wrap(wrap)
                    .with_width(LogWidth { width, expand, shrink })
                    .with_scroll(LogScroll { scroll_end, animate });
                session.write_log_with(key, &text, options)?;
                Value::Null
            }
            Self::AppendLogLines { key, lines, scroll_end, animate } => {
                session.append_log_entries(key, lines.into_iter().map(|line| vec![TextSpan::plain(line)]), LogScroll { scroll_end, animate })?;
                Value::Null
            }
            Self::AppendLogValue { key, value, scroll_end, animate } => {
                session.append_log_entries(key, [crate::display_value(&value).spans], LogScroll { scroll_end, animate })?;
                Value::Null
            }
            Self::ClearLog { key } => {
                session.clear_log(key)?;
                Value::Null
            }
            Self::RouteOutput { stream, key } => {
                session.route_output(stream, key)?;
                Value::Null
            }
            Self::WriteOutput { stream, text } => json!({"accepted":session.write_output(stream, &text)?}),
            Self::SubscribeOutput {
                key,
                streams,
                delivery,
            } => {
                let subscription = crate::OutputSubscription::new(&streams).delivery(delivery);
                session.subscribe_output(key, subscription)?;
                Value::Null
            }
            Self::UnsubscribeOutput { key } => {
                json!({ "removed": session.unsubscribe_output(key)? })
            }
            Self::ScrollLog { key, x, y } => {
                session.scroll_log(key, x, y)?;
                Value::Null
            }
            Self::PollWidget {} => json!(session.poll_widget()?),
            Self::WidgetState { key } if session.image_view(key).is_some() => {
                let state = session.image_state(key)?.expect("image node was checked");
                let mut state = serde_json::to_value(state).expect("image state JSON");
                state["kind"] = json!("image");
                state
            }
            Self::WidgetState { key } if session.cell_plot(key).is_some() => {
                let no_color = session.plot_no_color();
                session.cell_plot(key).expect("plot was checked").state(no_color)
            }
            Self::WidgetState { key } if session.big_text(key).is_some() => {
                let frame = session.inspect_frame()?;
                let bounds = frame.content_geometry(key).map(|geometry| geometry.bounds);
                let big = session.big_text(key).expect("big text was checked");
                json!({
                    "kind": "big_text", "text": big.text, "font": big_text_font(big.font),
                    "columns": big.columns(), "rows": big.rows(),
                    "fallback": bounds.is_some_and(|bounds| !big.fits(bounds.width, bounds.height)),
                })
            }
            Self::WidgetState { key } if session.chart_presentation(key).is_some() => {
                // The plot, axes and annotations (ABI 1.134) follow the
                // last painted size; the live fields (ABI 1.132) do not.
                let bounds = session
                    .inspect_frame()?
                    .widget_geometry(key)
                    .map(|geometry| geometry.bounds);
                let chart = session.chart_presentation(key).expect("chart was checked");
                let mut state = bounds.map_or_else(
                    || json!({}),
                    |bounds| chart.axes_report(bounds.width, bounds.height),
                );
                let x = chart.displayed_x_axis();
                state["kind"] = json!("chart");
                state["presentation"] = json!(true);
                state["x"] = json!([x.min, x.max]);
                state["datasets"] = chart
                    .datasets
                    .iter()
                    .map(|dataset| {
                        // Each dataset's kind, with candle counts and box
                        // statistics for the summary kinds (ABI 1.135).
                        let mut entry =
                            crate::chart_presentation::box_plot::dataset_state(dataset);
                        entry["points"] = json!(dataset.points.len());
                        entry["newest"] =
                            json!(dataset.points.last().map(|&(x, y)| json!([x, y])));
                        entry
                    })
                    .collect();
                state
            }
            Self::WidgetState { key } if session.is_split(key) => {
                let mut state = serde_json::to_value(session.split_state(key)?)
                    .expect("split state serializes");
                state["kind"] = json!("split");
                state
            }
            Self::WidgetState { key } if session.structured_list(key).is_some() => {
                let frame = session.inspect_frame()?;
                let layout = frame.list_layout(key).cloned();
                let list = session.structured_list(key).expect("list was checked");
                json!({
                    "kind": "choice", "control": "list", "structured": true,
                    "cursor": list.cursor(), "selected": list.selected().into_iter().collect::<Vec<_>>(),
                    "expanded": false, "scroll": list.scroll(),
                    "items": layout.map_or_else(Vec::new, |layout| layout.items.iter().map(|item| {
                        json!([item.key, item.top, item.height])
                    }).collect()),
                })
            }
            Self::WidgetState { key } if session.pie_chart(key).is_some() => {
                let no_color = session.color_policy()?.no_color;
                let chart = session.pie_chart(key).expect("pie chart was checked");
                crate::chart_presentation::pie::state(chart, no_color)
            }
            Self::WidgetState { key } => {
                let widget_bounds = if matches!(session.widget(key), Some(Widget::Log { .. } | Widget::Table(_))) {
                    session.inspect_frame()?.widget_geometry(key).map(|geometry| geometry.bounds)
                } else {
                    None
                };
                if matches!(session.widget(key), Some(Widget::Markdown(_) | Widget::Editor(_))) {
                    session.inspect_frame()?;
                }
                let suggestion_menu = match session.widget(key) {
                    Some(Widget::Editor(_)) => session
                        .field_suggestion_menu(key)?
                        .map(|menu| Ok::<_, Error>((menu, session.select_menu_bounds(key)?)))
                        .transpose()?,
                    _ => None,
                };
                match session.widget(key) {
                Some(Widget::Editor(widget)) => {
                    let editor = &widget.editor;
                    let graphemes = editor.selection_graphemes();
                    let mut state = json!({
                        "kind": "editor", "value": editor.value(), "cursor": editor.cursor(),
                        "selection": [editor.selection().start, editor.selection().end],
                        "cursor_grapheme": editor.cursor_grapheme(),
                        "selection_graphemes": [graphemes.start, graphemes.end],
                        "cursor_column": editor.cursor_column(),
                        "scroll": [widget.scroll_x, widget.scroll_y],
                        "suggestions": editor.suggestions().collect::<Vec<_>>(),
                    });
                    if let Some(preedit) = editor.preedit() {
                        state["preedit"] = json!({"text": preedit.text, "caret": preedit.caret});
                    }
                    if let Some(completion) = editor.completion_state() {
                        state["completion"] = json!(completion);
                    }
                    if let Some((menu, bounds)) = suggestion_menu {
                        state["suggestion_menu"] = json!({
                            "open": menu.open, "highlighted": menu.highlighted,
                            "scroll": menu.scroll, "candidates": menu.candidates,
                            "bounds": bounds.map(|menu| {
                                json!({"x": menu.x, "y": menu.y, "width": menu.width, "height": menu.height})
                            }),
                        });
                    }
                    state
                }
                Some(Widget::Choice(choice)) => {
                    let mut state = json!({
                        "kind": "choice", "control": choice.kind(), "cursor": choice.cursor(),
                        "selected": choice.selected().collect::<Vec<_>>(), "expanded": choice.expanded(),
                    });
                    // ABI 1.149 reports the default modes too, so a reply
                    // names the behavior of every radio and select.
                    match choice.kind() {
                        ChoiceKind::Radio => state["radio_mode"] = json!(choice.radio_mode()),
                        ChoiceKind::Select => state["value_policy"] = json!(choice.value_policy()),
                        _ => {}
                    }
                    if choice.value_policy() == SelectValuePolicy::Clearable {
                        state["blank_highlighted"] = json!(choice.blank_highlighted());
                    }
                    if choice.search_enabled() {
                        state["query"] = json!(choice.search_query(session.scheduler.now()));
                    }
                    if choice.presentation() == SelectPresentation::Floating {
                        state["menu"] = json!(session.select_menu_bounds(key)?.map(|menu| {
                            json!({"x": menu.x, "y": menu.y, "width": menu.width, "height": menu.height})
                        }));
                    }
                    state
                }
                Some(Widget::Markdown(view)) => {
                    let mut state = json!({
                        "kind":"markdown_viewer", "scroll":view.scroll(), "headings":headings(view.headings()),
                        "finished":view.document().is_finished(),
                    });
                    if let Some(engaged) = view.tail_engaged() {
                        state["tail_engaged"] = json!(engaged);
                    }
                    state
                }
                Some(Widget::Calendar(calendar)) => {
                    json!({"kind":"calendar", "date":calendar.date()})
                }
                Some(Widget::Chart(_)) => json!({"kind":"chart"}),
                Some(Widget::InteractiveChart(chart)) => {
                    let mut state = serde_json::to_value(chart.state()).expect("chart state JSON");
                    state["kind"] = json!("chart");
                    state["interactive"] = json!(true);
                    state
                }
                Some(Widget::Table(table)) => json!({
                    "kind": "table", "selection": table.selection(),
                    "scroll": widget_bounds.map_or_else(|| table.offsets(), |bounds| table.offsets_in(bounds)),
                    "column_widths": table.columns().iter().map(|column| column.width).collect::<Vec<_>>(),
                }),
                Some(Widget::Tree(tree)) => json!({
                    "kind": "tree", "cursor": tree.cursor(), "expanded": tree.expanded().collect::<Vec<_>>(),
                }),
                Some(Widget::Log { view, rows }) => json!({
                    "kind": "log", "entries": view.len(), "following": view.following(),
                    "scroll": view.offset(widget_bounds.map_or(*rows, |bounds| (*rows).min(bounds.height))),
                }),
                None => return Err(Error::InvalidView(ViewError::UnsupportedProperty(key)).into()),
                }
            }
            Self::SetRadioValue { key, item, value, generation } => {
                json!({"changed": session.set_radio_value(key, item, value, generation)?})
            }
            Self::SortTable { key, columns } => json!({"changed": session.sort_table(key, &columns)?}),
            Self::MoveTableCursor { key, row, column, reveal, animate } => {
                let position = crate::TablePosition { row, column };
                let reveal = reveal.unwrap_or(true);
                let changed = if reveal && animate {
                    session.move_table_cursor_animated(key, position)?
                } else {
                    session.move_table_cursor(key, position, reveal)?
                };
                json!({"changed": changed})
            }
            Self::ValidateField { key } => {
                let failures = session.validate_field(key)?;
                json!({"valid": failures.is_empty(), "failures": failures})
            }
            Self::BeginFieldValidation { key } => json!(session.begin_field_validation(key)?),
            Self::FinishFieldValidation { key, ticket, results } => json!({
                "accepted": session.finish_field_validation(key, ticket, results)?,
            }),
            Self::BeginFieldCompletion { key } => json!(session.begin_field_completion(key)?),
            Self::FinishFieldCompletion {
                key,
                ticket,
                completion,
            } => json!({
                "accepted": session.finish_field_completion(key, ticket, completion)?,
            }),
            Self::ApplyEditorSuggestion { key, index } => {
                json!(session.apply_editor_suggestion(key, index)?)
            }
            Self::TextAt { column, row } => session.draw()?.text_target(column, row).map_or(
                Value::Null,
                |(key, target)| json!({"key": key, "target": target}),
            ),
            Self::MarkdownHeadings { source } => {
                let document = MarkdownDocument::parse(&source);
                json!(headings(document.headings()))
            }
            Self::DevtoolsStart { server, event_limit } => {
                let status = session.start_devtools(crate::devtools::DevtoolsOptions {
                    server,
                    event_limit: event_limit.unwrap_or(crate::devtools::DEFAULT_EVENT_LIMIT),
                })?;
                json!(status)
            }
            Self::DevtoolsStop {} => json!({ "stopped": session.stop_devtools()? }),
            Self::DevtoolsStatus {} => {
                session.ensure_open()?;
                json!(session.devtools_status())
            }
            Self::DevtoolsTree {} => {
                let nodes = session.devtools_tree()?;
                json!({ "nodes": nodes, "focus": session.focused_key(),
                        "selected": session.devtools_status().selected })
            }
            Self::AccessibilityTree { root, bounds } => {
                let mut tree = match root {
                    Some(key) => session.accessibility_subtree(key)?,
                    None => session.accessibility_tree()?,
                };
                if bounds == Some(false) {
                    for node in &mut tree.nodes {
                        node.bounds = None;
                    }
                }
                json!(tree)
            }
            Self::AccessibilityText { width } => {
                json!({ "text": session.accessibility_text(width.filter(|&width| width > 0))? })
            }
            Self::AccessibilityEvents {} => {
                let mut events = Vec::new();
                let mut announcements = Vec::new();
                while let Some(event) = session.poll_accessibility_event()? {
                    match event {
                        crate::accessibility::AccessibilityEvent::Announcement(announcement) => {
                            announcements.push(announcement);
                        }
                        event => events.push(event),
                    }
                }
                json!({ "events": events, "announcements": announcements })
            }
            Self::Announce { text, politeness } => {
                session.announce(text, politeness)?;
                Value::Null
            }
            Self::ScreenReader {
                enabled: Some(enabled),
            } => {
                session.set_screen_reader(enabled)?;
                Value::Null
            }
            Self::ScreenReader { enabled: None } => {
                json!({ "enabled": session.screen_reader()? })
            }
            Self::ScreenReaderTranscript {} => {
                json!({ "lines": session.take_screen_reader_lines()? })
            }
            Self::DevtoolsStyle { key } => json!(session.computed_style(key)?),
            Self::DevtoolsEvents { since, kinds } => {
                let events = session.devtools_events(since, &kinds)?;
                let status = session.devtools_status();
                json!({ "events": events, "retained": status.events, "dropped": status.dropped })
            }
            Self::DevtoolsTimings {} => json!({ "frames": session.frame_timings()? }),
            Self::DevtoolsSelect { key } => {
                session.devtools_select(key)?;
                json!({ "selected": key })
            }
            Self::DevtoolsInspectMode { enabled } => {
                session.set_inspect_mode(enabled)?;
                json!({ "inspect_mode": enabled })
            }
            Self::DevtoolsContrastOverlay { level } => {
                session.set_contrast_overlay(level)?;
                json!({ "contrast_overlay": level })
            }
            Self::DevtoolsStylesheet {} => json!({ "css": session.stylesheet_source()? }),
            Self::DevtoolsApplyStylesheet { css } => {
                let diagnostic = session.apply_devtools_stylesheet(&css)?;
                let applied = diagnostic.level != DiagnosticLevel::Error;
                json!({
                    "applied": applied,
                    "diagnostic": (!applied).then(|| json!({
                        "message": diagnostic.message, "line": diagnostic.line,
                        "column": diagnostic.column,
                    })),
                })
            }
            Self::Inspect { selector } => {
                let frame = session.inspect_frame()?.clone();
                let selected = selector
                    .as_deref()
                    .map(|selector| session.query(selector))
                    .transpose()?;
                let includes = |key| selected.as_ref().is_none_or(|keys| keys.contains(&key));
                let components: Vec<_> = session
                    .components()
                    .iter()
                    .copied()
                    .filter(|node| includes(node.id.key))
                    .map(component)
                    .collect();
                let positions: Vec<_> = frame
                    .geometry()
                    .iter()
                    .filter(|entry| includes(entry.key))
                    .map(|entry| geometry(&frame, entry))
                    .collect();
                json!({
                    "components": components, "geometry": positions, "focus": session.focused_key(),
                    "cursor": session.cursor()?, "columns": frame.size().columns, "rows": frame.size().rows,
                })
            }
            Self::InspectCell { column, row, attributes } => {
                let frame = session.inspect_frame()?;
                frame.cell(column, row).map_or(Value::Null, |cell| {
                    let target = frame
                        .text_target(column, row)
                        .map(|(key, target)| json!({"key":key,"target":target}));
                    let mut result = json!({
                        "symbol": cell.symbol(), "width": cell.width(),
                        "foreground": crate::render::encode_color(cell.style().foreground),
                        "background": crate::render::encode_color(cell.style().background),
                        "bold": cell.style().bold,
                        "owner": frame.hit_test(column, row), "text_target": target,
                    });
                    if let Some((id, target)) = frame.notification_hit(column, row) {
                        result["notification"] = json!({ "id": id, "target": target });
                    }
                    if attributes {
                        let attr = frame.text_attributes(column, row).expect("visible frame cell");
                        result["attributes"] = json!({
                            "dim": attr.dim, "italic": attr.italic, "overline": attr.overline,
                            "reverse": attr.reverse, "hidden": attr.hidden, "strike": attr.strike,
                            "underline": match attr.underline { crate::Underline::None => "none", crate::Underline::Single => "single", crate::Underline::Double => "double", _ => "single" },
                            "blink": match attr.blink { crate::Blink::None => "none", crate::Blink::Slow => "slow", crate::Blink::Rapid => "rapid", _ => "slow" },
                            "underline_color": crate::render::encode_color(attr.underline_color),
                        });
                    }
                    result
                })
            }
            Self::SnapshotAttributed {} => {
                let frame = session.inspect_frame()?;
                json!({ "version": 1, "snapshot": snapshot_hex(&frame.snapshot_attributed_bytes()) })
            }
            Self::SnapshotSvg {} => json!({"svg": session.inspect_frame()?.snapshot_svg()}),
            Self::SnapshotText {} => {
                json!({"version": 1, "text": session.inspect_frame()?.snapshot_text()})
            }
            Self::FrameState {} => {
                let frame = session.inspect_frame()?;
                let (size, caret) = (frame.size(), frame.caret());
                json!({
                    "columns": size.columns, "rows": size.rows, "cursor": session.cursor()?,
                    "caret": caret.map(|caret| {
                        json!({"column": caret.column, "row": caret.row, "width": caret.width})
                    }),
                })
            }
            Self::SnapshotDiff { expected, actual, name } => {
                let actual = match actual {
                    Some(actual) => actual,
                    None => session.inspect_frame()?.snapshot_text(),
                };
                let comparison = crate::testing::compare_snapshots(&expected, &actual);
                let name = name.as_deref().unwrap_or("snapshot");
                json!({
                    "equal": comparison.equal,
                    "differing_cells": comparison.differing_cells,
                    "diff": comparison.diff,
                    "report": crate::testing::snapshot_report(name, &expected, &actual),
                })
            }
            Self::WatchStylesheet { path } => {
                session.watch_stylesheet(path)?;
                Value::Null
            }
            Self::UnwatchStylesheet {} => {
                session.unwatch_stylesheet()?;
                Value::Null
            }
            Self::PollDiagnostic {} => json!(session.poll_diagnostic()?),
            Self::ReportDiagnostic {
                level,
                message,
                key,
            } => {
                session.report_diagnostic(level, message, key)?;
                Value::Null
            }
            Self::BackendProfiles {} => {
                let profiles: Vec<_> = crate::Backend::ALL.iter().map(|&backend| json!({
                    "backend": backend,
                    "available": backend.available(),
                    "headless": backend.accepts(crate::Viewport::Headless { columns: 1, rows: 1 }),
                    "fullscreen": backend.accepts(crate::Viewport::Fullscreen),
                    "inline": backend.accepts(crate::Viewport::Inline { rows: 1 }),
                    "fixed": backend.accepts(crate::Viewport::Fixed { x: 0, y: 0, columns: 1, rows: 1 }),
                })).collect();
                json!(profiles)
            }
            Self::TransportCapabilities {} => json!(session.transport_capabilities()?),
            Self::FeatureCapabilities {} => json!({ "features": feature_capabilities() }),
            Self::ImageOptions { protocol, file_root } => {
                session.set_image_protocol(protocol)?;
                session.set_image_file_root(file_root.as_deref().map(std::path::Path::new))?;
                json!({
                    "protocol": session.image_protocol(),
                    "detected": session.detected_image_protocol(),
                    "file_access": session.image_file_root().is_some(),
                })
            }
            Self::Cursor {} => json!(session.cursor()?),
            Self::SetCursor { cursor } => {
                session.set_cursor(cursor)?;
                Value::Null
            }
            Self::ScrollRows {
                top,
                bottom,
                amount,
            } => {
                session.scroll_rows(top, bottom, amount)?;
                Value::Null
            }
            Self::ClearViewport {} => {
                session.clear_viewport()?;
                Value::Null
            }
            Self::InsertBefore { text } => {
                session.insert_before(&text)?;
                Value::Null
            }
            Self::Draw {} => {
                let frame = session.draw()?;
                let snapshot = snapshot_hex(&frame.snapshot_bytes());
                let positions: Vec<_> = frame.geometry().iter().map(|entry| geometry(&frame, entry)).collect();
                let components: Vec<_> = session
                    .components()
                    .iter()
                    .copied()
                    .map(component)
                    .collect();
                json!({ "snapshot": snapshot, "geometry": positions, "components": components,
                        "focus": session.focused_key() })
            }
        })
    }
}

fn big_text_font(font: crate::BigTextFont) -> &'static str {
    match font {
        crate::BigTextFont::Block => "block",
        crate::BigTextFont::Half => "half",
        _ => "block",
    }
}

pub(crate) fn transport_effect(effect: crate::TransportEffect) -> Value {
    match effect {
        crate::TransportEffect::Emitted => json!({"effect": "emitted"}),
        crate::TransportEffect::Unavailable(reason) => {
            json!({"effect": "unavailable", "reason": reason})
        }
    }
}

fn lifecycle(changes: Vec<Lifecycle>) -> Vec<Value> {
    changes
        .into_iter()
        .map(|change| {
            let (event, node) = match change {
                Lifecycle::Mounted(node) => ("mounted", node),
                Lifecycle::Unmounted(node) => ("unmounted", node),
            };
            json!({ "event": event, "component": component(node) })
        })
        .collect()
}

fn snapshot_hex(bytes: &[u8]) -> String {
    let mut snapshot = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut snapshot, "{byte:02x}").expect("string formatting");
    }
    snapshot
}

impl From<SceneInput> for LegacyInput {
    fn from(value: SceneInput) -> Self {
        match value {
            SceneInput::Tab {} => Self::Tab,
            SceneInput::BackTab {} => Self::BackTab,
            SceneInput::Enter {} => Self::Enter,
            SceneInput::Escape {} => Self::Escape,
            SceneInput::Interrupt {} => Self::Interrupt,
            SceneInput::Resize { columns, rows } => Self::Resize(Size::new(columns, rows)),
            SceneInput::Pointer { column, row } => Self::Pointer { column, row },
        }
    }
}

fn headings(headings: &[crate::Heading]) -> Vec<Value> {
    headings
        .iter()
        .map(|heading| json!({"level": heading.level, "title": heading.title}))
        .collect()
}

fn color(code: u32) -> Result<Color, DocumentError> {
    match code {
        0 => Ok(Color::Default),
        1 => Ok(Color::BrightWhite),
        2 => Ok(Color::BrightCyan),
        0x100..=0x1ff => Ok(Color::Indexed(code as u8)),
        0x01000000..=0x01ffffff => {
            let [_, red, green, blue] = code.to_be_bytes();
            Ok(Color::Rgb(red, green, blue))
        }
        _ => Err(DocumentError::InvalidColor(code)),
    }
}

fn component(node: MountedComponent) -> Value {
    json!({ "key": node.id.key, "generation": node.id.generation,
            "kind": node.kind.as_str(), "parent": node.parent })
}

fn geometry(frame: &crate::RenderedFrame, entry: &Geometry) -> Value {
    fn rect(rect: Rect) -> [i64; 4] {
        [
            rect.x.into(),
            rect.y.into(),
            rect.width.into(),
            rect.height.into(),
        ]
    }
    let mut value =
        json!({ "key": entry.key, "bounds": rect(entry.bounds), "clip": rect(entry.clip) });
    let content = frame.content_geometry_for(*entry);
    if content.bounds != entry.bounds {
        value["content_bounds"] = json!(rect(content.bounds));
        value["content_clip"] = json!(rect(content.clip));
    }
    value
}

fn routed_input(routed: RoutedInput) -> Value {
    json!({ "input": routed.input, "target": routed.target, "outcome": event(routed.outcome) })
}

pub(crate) fn event(value: Event) -> Value {
    match value {
        Event::Idle => json!({ "kind": "idle" }),
        Event::Updated => json!({ "kind": "updated" }),
        Event::Resized(size) => {
            json!({ "kind": "resized", "columns": size.columns, "rows": size.rows })
        }
        Event::Action(action) => json!({ "kind": "action", "action": action }),
        Event::Targeted(key) => json!({ "kind": "targeted", "key": key }),
        Event::Quit => json!({ "kind": "quit" }),
    }
}

/// Application entries reply with their action event. System commands add
/// the command name and the state their session operation produced.
fn command_invocation(invocation: crate::CommandInvocation) -> Value {
    use crate::CommandInvocation as Invocation;
    let mut value = event(invocation.event());
    let (command, detail) = match invocation {
        Invocation::Action(_) => return value,
        Invocation::Quit => ("quit", None),
        Invocation::HelpPanel(shown) => ("keys", Some(("help_panel", json!(shown)))),
        Invocation::Maximized(Some(key)) => ("maximize", Some(("maximized", json!(key)))),
        Invocation::Maximized(None) => ("minimize", Some(("maximized", Value::Null))),
        Invocation::ThemeQuery(query) => ("theme", Some(("query", json!(query)))),
        Invocation::Theme(name) => ("theme", Some(("theme", json!(name)))),
        Invocation::Screenshot(svg) => ("screenshot", Some(("svg", json!(svg)))),
    };
    value["system"] = json!(command);
    if let Some((name, detail)) = detail {
        value[name] = detail;
    }
    value
}

fn runtime_event(event: RuntimeEvent) -> Value {
    match event {
        RuntimeEvent::Timer { id, owner, action } => json!({
            "kind": "timer", "ticket": id, "owner": owner.key,
            "generation": owner.generation, "action": action
        }),
        RuntimeEvent::Worker { id, owner, result } => {
            let outcome = match result {
                WorkResult::Completed(value) => json!({ "kind": "completed", "value": value }),
                WorkResult::Failed(message) => json!({ "kind": "failed", "message": message }),
                WorkResult::Cancelled => json!({ "kind": "cancelled" }),
            };
            json!({ "kind": "worker", "ticket": id, "owner": owner.key,
                    "generation": owner.generation, "outcome": outcome })
        }
        RuntimeEvent::ScrollComplete { owner, action } => json!({
            "kind": "scroll_complete", "owner": owner.key,
            "generation": owner.generation, "action": action
        }),
    }
}
