//! The semantic accessibility tree of a session.
//!
//! A session derives the tree on demand from the arranged frame and the node
//! tree of its active screen: [`Session::accessibility_tree`] returns the
//! nodes in depth-first order, [`Session::accessibility_text`] the linear
//! screen-reader rendering, and [`Session::poll_accessibility_event`] the
//! focus, name, value and state changes and announcements since the previous
//! poll. Nothing is derived or retained until something asks: a session that
//! never queries the tree or polls its events pays nothing.
//!
//! Roles follow WAI-ARIA 1.2 so the browser mirror can map them one to one.
//! Applications refine the built-in mapping with [`Node::with_accessible`]
//! and an [`Accessible`] override, or the scene protocol's `accessible` node
//! field.
//!
//! [`Session::accessibility_tree`]: crate::Session::accessibility_tree
//! [`Session::accessibility_text`]: crate::Session::accessibility_text
//! [`Session::poll_accessibility_event`]: crate::Session::poll_accessibility_event
//! [`Node::with_accessible`]: crate::Node::with_accessible

mod derive;
mod events;
mod screen_reader;
mod session;
mod text;

use serde::Serialize;

use crate::Key;

pub use events::{ANNOUNCEMENT_HISTORY, AccessibilityEvent, Announcement, LIVE_COALESCE};
pub(crate) use events::{Consumer, History};
pub(crate) use screen_reader::ScreenReader;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use screen_reader::plain_line;
pub use screen_reader::{
    ACCESSIBILITY_ENV, AccessibilityOptions, AnnouncementSink, REVIEW_ANNOUNCEMENTS,
    REVIEW_ANNOUNCEMENTS_ACTION, REVIEW_ANNOUNCEMENTS_BINDING, REVIEW_FOCUS_ACTION,
    REVIEW_FOCUS_BINDING, REVIEW_SCREEN_ACTION, REVIEW_SCREEN_BINDING, Review, SCREEN_READER_ENV,
    TranscriptKind, TranscriptLine,
};

/// A WAI-ARIA 1.2 role.
///
/// The set is closed: an unknown role name is rejected by the scene
/// protocol. New roles may be added, so matches outside this crate need a
/// wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Role {
    /// The whole application (the screen root).
    Application,
    /// A dialog over the rest of the screen.
    Dialog,
    /// A dialog that reports an alert, such as a confirmation.
    #[serde(rename = "alertdialog")]
    AlertDialog,
    /// A named region of the screen.
    Region,
    /// A group of related nodes.
    Group,
    /// The application's header.
    Banner,
    /// The application's footer.
    #[serde(rename = "contentinfo")]
    ContentInfo,
    /// A heading, with its level in [`AccessibleNode::level`].
    Heading,
    /// Static text.
    Text,
    /// A paragraph of text.
    Paragraph,
    /// A button.
    Button,
    /// A check box.
    Checkbox,
    /// An on/off switch.
    Switch,
    /// A radio button.
    Radio,
    /// A group of radio buttons.
    #[serde(rename = "radiogroup")]
    RadioGroup,
    /// A combo box: a select or a field with a suggestion menu.
    #[serde(rename = "combobox")]
    ComboBox,
    /// A list box of selectable options.
    #[serde(rename = "listbox")]
    ListBox,
    /// One option in a list box or combo box.
    #[serde(rename = "option")]
    ListOption,
    /// A list.
    List,
    /// One item in a list.
    #[serde(rename = "listitem")]
    ListItem,
    /// A tree.
    Tree,
    /// One item in a tree.
    #[serde(rename = "treeitem")]
    TreeItem,
    /// A table.
    Table,
    /// An interactive grid, such as a calendar or an item grid.
    Grid,
    /// A row in a table or grid.
    Row,
    /// A column header.
    #[serde(rename = "columnheader")]
    ColumnHeader,
    /// A row header.
    #[serde(rename = "rowheader")]
    RowHeader,
    /// A cell in a table.
    Cell,
    /// A cell in an interactive grid.
    #[serde(rename = "gridcell")]
    GridCell,
    /// A list of tabs.
    #[serde(rename = "tablist")]
    TabList,
    /// One tab.
    Tab,
    /// The panel a tab shows.
    #[serde(rename = "tabpanel")]
    TabPanel,
    /// A text field or editor.
    #[serde(rename = "textbox")]
    TextBox,
    /// A search field.
    #[serde(rename = "searchbox")]
    SearchBox,
    /// A document, such as a Markdown view.
    Document,
    /// A log whose new entries are announced.
    Log,
    /// A status message.
    Status,
    /// An alert.
    Alert,
    /// A timer or clock.
    Timer,
    /// A progress bar.
    #[serde(rename = "progressbar")]
    ProgressBar,
    /// A meter: a value within a known range.
    Meter,
    /// A slider.
    Slider,
    /// An image.
    #[serde(rename = "img")]
    Image,
    /// A figure, such as a chart.
    Figure,
    /// A separator.
    Separator,
    /// A scroll bar.
    Scrollbar,
    /// A toolbar.
    Toolbar,
    /// A menu.
    Menu,
    /// One item in a menu.
    #[serde(rename = "menuitem")]
    MenuItem,
    /// A tooltip.
    Tooltip,
    /// Presentational: the node is folded into its parent.
    None,
}

impl Role {
    /// Deprecated spelling of [`Role::AlertDialog`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::AlertDialog`")]
    #[allow(non_upper_case_globals)]
    pub const Alertdialog: Self = Self::AlertDialog;

    /// Deprecated spelling of [`Role::ContentInfo`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::ContentInfo`")]
    #[allow(non_upper_case_globals)]
    pub const Contentinfo: Self = Self::ContentInfo;

    /// Deprecated spelling of [`Role::RadioGroup`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::RadioGroup`")]
    #[allow(non_upper_case_globals)]
    pub const Radiogroup: Self = Self::RadioGroup;

    /// Deprecated spelling of [`Role::ComboBox`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::ComboBox`")]
    #[allow(non_upper_case_globals)]
    pub const Combobox: Self = Self::ComboBox;

    /// Deprecated spelling of [`Role::ListBox`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::ListBox`")]
    #[allow(non_upper_case_globals)]
    pub const Listbox: Self = Self::ListBox;

    /// Deprecated spelling of [`Role::ListOption`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::ListOption`")]
    #[allow(non_upper_case_globals)]
    pub const Option: Self = Self::ListOption;

    /// Deprecated spelling of [`Role::ListItem`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::ListItem`")]
    #[allow(non_upper_case_globals)]
    pub const Listitem: Self = Self::ListItem;

    /// Deprecated spelling of [`Role::TreeItem`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::TreeItem`")]
    #[allow(non_upper_case_globals)]
    pub const Treeitem: Self = Self::TreeItem;

    /// Deprecated spelling of [`Role::ColumnHeader`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::ColumnHeader`")]
    #[allow(non_upper_case_globals)]
    pub const Columnheader: Self = Self::ColumnHeader;

    /// Deprecated spelling of [`Role::RowHeader`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::RowHeader`")]
    #[allow(non_upper_case_globals)]
    pub const Rowheader: Self = Self::RowHeader;

    /// Deprecated spelling of [`Role::GridCell`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::GridCell`")]
    #[allow(non_upper_case_globals)]
    pub const Gridcell: Self = Self::GridCell;

    /// Deprecated spelling of [`Role::TabList`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::TabList`")]
    #[allow(non_upper_case_globals)]
    pub const Tablist: Self = Self::TabList;

    /// Deprecated spelling of [`Role::TabPanel`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::TabPanel`")]
    #[allow(non_upper_case_globals)]
    pub const Tabpanel: Self = Self::TabPanel;

    /// Deprecated spelling of [`Role::TextBox`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::TextBox`")]
    #[allow(non_upper_case_globals)]
    pub const Textbox: Self = Self::TextBox;

    /// Deprecated spelling of [`Role::SearchBox`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::SearchBox`")]
    #[allow(non_upper_case_globals)]
    pub const Searchbox: Self = Self::SearchBox;

    /// Deprecated spelling of [`Role::ProgressBar`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::ProgressBar`")]
    #[allow(non_upper_case_globals)]
    pub const Progressbar: Self = Self::ProgressBar;

    /// Deprecated spelling of [`Role::Image`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::Image`")]
    #[allow(non_upper_case_globals)]
    pub const Img: Self = Self::Image;

    /// Deprecated spelling of [`Role::MenuItem`].
    #[deprecated(since = "0.6.0", note = "renamed to `Role::MenuItem`")]
    #[allow(non_upper_case_globals)]
    pub const Menuitem: Self = Self::MenuItem;

    const ALL: [Self; 51] = [
        Self::Application,
        Self::Dialog,
        Self::AlertDialog,
        Self::Region,
        Self::Group,
        Self::Banner,
        Self::ContentInfo,
        Self::Heading,
        Self::Text,
        Self::Paragraph,
        Self::Button,
        Self::Checkbox,
        Self::Switch,
        Self::Radio,
        Self::RadioGroup,
        Self::ComboBox,
        Self::ListBox,
        Self::ListOption,
        Self::List,
        Self::ListItem,
        Self::Tree,
        Self::TreeItem,
        Self::Table,
        Self::Grid,
        Self::Row,
        Self::ColumnHeader,
        Self::RowHeader,
        Self::Cell,
        Self::GridCell,
        Self::TabList,
        Self::Tab,
        Self::TabPanel,
        Self::TextBox,
        Self::SearchBox,
        Self::Document,
        Self::Log,
        Self::Status,
        Self::Alert,
        Self::Timer,
        Self::ProgressBar,
        Self::Meter,
        Self::Slider,
        Self::Image,
        Self::Figure,
        Self::Separator,
        Self::Scrollbar,
        Self::Toolbar,
        Self::Menu,
        Self::MenuItem,
        Self::Tooltip,
        Self::None,
    ];

    /// The ARIA name of the role, such as `"checkbox"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::Dialog => "dialog",
            Self::AlertDialog => "alertdialog",
            Self::Region => "region",
            Self::Group => "group",
            Self::Banner => "banner",
            Self::ContentInfo => "contentinfo",
            Self::Heading => "heading",
            Self::Text => "text",
            Self::Paragraph => "paragraph",
            Self::Button => "button",
            Self::Checkbox => "checkbox",
            Self::Switch => "switch",
            Self::Radio => "radio",
            Self::RadioGroup => "radiogroup",
            Self::ComboBox => "combobox",
            Self::ListBox => "listbox",
            Self::ListOption => "option",
            Self::List => "list",
            Self::ListItem => "listitem",
            Self::Tree => "tree",
            Self::TreeItem => "treeitem",
            Self::Table => "table",
            Self::Grid => "grid",
            Self::Row => "row",
            Self::ColumnHeader => "columnheader",
            Self::RowHeader => "rowheader",
            Self::Cell => "cell",
            Self::GridCell => "gridcell",
            Self::TabList => "tablist",
            Self::Tab => "tab",
            Self::TabPanel => "tabpanel",
            Self::TextBox => "textbox",
            Self::SearchBox => "searchbox",
            Self::Document => "document",
            Self::Log => "log",
            Self::Status => "status",
            Self::Alert => "alert",
            Self::Timer => "timer",
            Self::ProgressBar => "progressbar",
            Self::Meter => "meter",
            Self::Slider => "slider",
            Self::Image => "img",
            Self::Figure => "figure",
            Self::Separator => "separator",
            Self::Scrollbar => "scrollbar",
            Self::Toolbar => "toolbar",
            Self::Menu => "menu",
            Self::MenuItem => "menuitem",
            Self::Tooltip => "tooltip",
            Self::None => "none",
        }
    }

    /// The role with the ARIA name `name`, or `None` for an unknown name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.as_str() == name)
    }

    /// Landmarks and containers that the screen outline names.
    pub(crate) fn landmark(self) -> bool {
        matches!(
            self,
            Self::Banner
                | Self::ContentInfo
                | Self::Region
                | Self::Dialog
                | Self::AlertDialog
                | Self::Toolbar
                | Self::TabPanel
                | Self::Document
                | Self::Log
                | Self::Figure
        )
    }
}

/// Whether and how a node announces its own changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Live {
    /// Changes are not announced.
    #[default]
    Off,
    /// Changes are announced when the user is idle.
    Polite,
    /// Changes are announced at once, interrupting other speech.
    Assertive,
}

impl Live {
    fn is_off(&self) -> bool {
        *self == Self::Off
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "off" => Some(Self::Off),
            "polite" => Some(Self::Polite),
            "assertive" => Some(Self::Assertive),
            _ => None,
        }
    }
}

/// How urgently an announcement interrupts the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Politeness {
    /// Read when the user is idle.
    #[default]
    Polite,
    /// Read at once, interrupting other speech.
    Assertive,
}

/// A checked state that can also be mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Checked {
    /// Not checked.
    False,
    /// Checked.
    True,
    /// Partly checked, as for a parent of checked and unchecked children.
    Mixed,
}

impl Serialize for Checked {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::False => serializer.serialize_bool(false),
            Self::True => serializer.serialize_bool(true),
            Self::Mixed => serializer.serialize_str("mixed"),
        }
    }
}

/// The axis along which a node is laid out or moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    /// Left to right.
    Horizontal,
    /// Top to bottom.
    Vertical,
}

/// A node's value: a text, and a numeric value within a range.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AccessibleValue {
    /// The value as text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The current numeric value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<f64>,
    /// The smallest numeric value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The largest numeric value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

impl AccessibleValue {
    pub(crate) fn text(text: impl Into<String>) -> Self {
        Self {
            text: Some(text.into()),
            ..Self::default()
        }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The states of a semantic node. Absent optional states do not apply.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct AccessibleStates {
    /// The node has keyboard focus.
    #[serde(skip_serializing_if = "is_false")]
    pub focused: bool,
    /// The node can take keyboard focus.
    #[serde(skip_serializing_if = "is_false")]
    pub focusable: bool,
    /// The node is disabled.
    #[serde(skip_serializing_if = "is_false")]
    pub disabled: bool,
    /// Whether the node is selected, when it can be selected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<bool>,
    /// Whether the node is expanded, when it can expand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    /// The checked state, when the node can be checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<Checked>,
    /// Whether a toggle button is pressed, when it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressed: Option<bool>,
    /// The node's value cannot be edited.
    #[serde(skip_serializing_if = "is_false")]
    pub read_only: bool,
    /// The node needs a value.
    #[serde(skip_serializing_if = "is_false")]
    pub required: bool,
    /// The node's value failed validation.
    #[serde(skip_serializing_if = "is_false")]
    pub invalid: bool,
    /// The node is loading or updating.
    #[serde(skip_serializing_if = "is_false")]
    pub busy: bool,
    /// The node is a modal dialog.
    #[serde(skip_serializing_if = "is_false")]
    pub modal: bool,
    /// A text node accepts more than one line.
    #[serde(skip_serializing_if = "is_false")]
    pub multiline: bool,
    /// More than one item can be selected.
    #[serde(skip_serializing_if = "is_false")]
    pub multiselectable: bool,
}

impl AccessibleStates {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Relationships to other semantic nodes, by node id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Relations {
    /// Ids of the nodes that name this node.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub labelled_by: Vec<String>,
    /// Ids of the nodes that describe this node.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub described_by: Vec<String>,
    /// Ids of the nodes this node controls.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<String>,
    /// The id of the focused descendant of a composite node, such as the cursor row of a list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_descendant: Option<String>,
}

impl Relations {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// One node of the semantic tree.
///
/// `id` is unique in the tree: the component key for a component, the
/// component key and an item key or index for a synthetic child such as a
/// tree item, a tab or a table cell (`"7:3"`), and `"screen"` for the root.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccessibleNode {
    /// The node's unique id in the tree.
    pub id: String,
    /// The component that owns the node; `None` for the screen root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
    /// The item key of a synthetic child, such as a tree entry or a table row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<Key>,
    /// The node's role.
    pub role: Role,
    /// A spoken name for the role that replaces the built-in one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role_description: Option<String>,
    /// The accessible name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The accessible description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The node's value, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<AccessibleValue>,
    /// The node's states.
    #[serde(skip_serializing_if = "AccessibleStates::is_empty")]
    pub states: AccessibleStates,
    /// The heading or tree level, from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// The position in the set, from 1, and the set size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<[u64; 2]>,
    /// The node's orientation, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<Orientation>,
    /// Whether the node announces its own changes.
    #[serde(skip_serializing_if = "Live::is_off")]
    pub live: Live,
    /// Relationships to other nodes.
    #[serde(skip_serializing_if = "Relations::is_empty")]
    pub relations: Relations,
    /// The arranged cell bounds as `[x, y, width, height]`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[i64; 4]>,
    /// The parent node's id; `None` for the root.
    pub parent: Option<String>,
    /// The node's depth in the tree; the root is 0.
    pub depth: usize,
}

impl AccessibleNode {
    pub(crate) fn new(id: String, key: Option<Key>, role: Role) -> Self {
        Self {
            id,
            key,
            item: None,
            role,
            role_description: None,
            name: None,
            description: None,
            value: None,
            states: AccessibleStates::default(),
            level: None,
            position: None,
            orientation: None,
            live: Live::Off,
            relations: Relations::default(),
            bounds: None,
            parent: None,
            depth: 0,
        }
    }

    /// The value text, or the numeric value when there is no text.
    pub fn value_text(&self) -> Option<String> {
        let value = self.value.as_ref()?;
        value.text.clone().or_else(|| value.now.map(format_number))
    }
}

pub(crate) fn format_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        let text = format!("{value:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

/// The semantic tree of the active screen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccessibilityTree {
    /// The focused component.
    pub focus: Option<Key>,
    /// The node that has focus: the focused component's node, or its active
    /// descendant such as the current tree item.
    pub active: Option<String>,
    /// Nodes in depth-first order, the screen root first.
    pub nodes: Vec<AccessibleNode>,
}

impl AccessibilityTree {
    /// The node with `id`.
    pub fn node(&self, id: &str) -> Option<&AccessibleNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// The node of the component `key` itself.
    pub fn component(&self, key: Key) -> Option<&AccessibleNode> {
        self.nodes
            .iter()
            .find(|node| node.key == Some(key) && node.item.is_none())
    }

    /// The direct children of the node `id`, in order.
    pub fn children<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a AccessibleNode> + 'a {
        self.nodes
            .iter()
            .filter(move |node| node.parent.as_deref() == Some(id))
    }

    /// Keep only the subtree rooted at the component `key`.
    pub(crate) fn subtree(mut self, key: Key) -> Option<Self> {
        let start = self
            .nodes
            .iter()
            .position(|node| node.key == Some(key) && node.item.is_none())?;
        let depth = self.nodes[start].depth;
        let end = self.nodes[start + 1..]
            .iter()
            .position(|node| node.depth <= depth)
            .map_or(self.nodes.len(), |offset| start + 1 + offset);
        self.nodes.truncate(end);
        self.nodes.drain(..start);
        Some(self)
    }
}

/// The plain text of attributed text.
pub(crate) fn plain_text(text: &crate::AttributedRichText) -> String {
    text.as_text()
        .spans
        .iter()
        .map(|span| span.text.as_str())
        .collect()
}

/// One arranged tree row, as the tree widget reports it.
pub(crate) struct TreeRow {
    pub(crate) key: Key,
    pub(crate) label: String,
    pub(crate) level: u32,
    pub(crate) position: [u64; 2],
    pub(crate) expanded: Option<bool>,
}

/// The arranged part of a table, as the table widget reports it.
pub(crate) struct TableView {
    pub(crate) header: bool,
    /// Visible columns with their header text.
    pub(crate) columns: Vec<(Key, String)>,
    pub(crate) rows: Vec<TableViewRow>,
    /// All body rows, displayed or not.
    pub(crate) total: usize,
}

pub(crate) struct TableViewRow {
    pub(crate) index: usize,
    pub(crate) key: Key,
    pub(crate) label: Option<String>,
    pub(crate) selected: bool,
    /// Column key, text and whether the cursor highlights the cell.
    pub(crate) cells: Vec<(Key, String, bool)>,
}

/// The accessibility state of a session. The tree itself is kept only while
/// a consumer polls events.
#[derive(Debug, Default)]
pub(crate) struct SessionAccessibility {
    pub(crate) history: History,
    pub(crate) consumer: Option<Box<Consumer>>,
    /// Fields whose last validation event failed.
    pub(crate) invalid: std::collections::HashSet<Key>,
    /// How many trees the session derived, for the no-consumer guarantee.
    pub(crate) derivations: std::cell::Cell<u64>,
    /// The display preferences the host last reported.
    pub(crate) host: HostPreferences,
}

/// The user's display preferences as a host reports them: the browser
/// painter's `prefers-reduced-motion`, `prefers-contrast` and
/// `forced-colors` media queries.
///
/// The session records them; it does not act on them. An application
/// reads [`Session::host_preferences`](crate::Session::host_preferences)
/// and decides, for example, to call
/// [`Session::set_reduced_motion`](crate::Session::set_reduced_motion).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct HostPreferences {
    /// The user asked for less motion.
    pub reduced_motion: bool,
    /// The contrast the user asked for.
    pub contrast: ContrastPreference,
    /// The host forces a limited colour palette, such as Windows contrast
    /// themes.
    pub forced_colors: bool,
}

impl HostPreferences {
    /// Preferences with every field set.
    pub const fn new(
        reduced_motion: bool,
        contrast: ContrastPreference,
        forced_colors: bool,
    ) -> Self {
        Self {
            reduced_motion,
            contrast,
            forced_colors,
        }
    }
}

/// The `prefers-contrast` media query.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastPreference {
    /// The user stated no preference.
    #[default]
    NoPreference,
    /// The user asked for more contrast.
    More,
    /// The user asked for less contrast.
    Less,
}

/// An application override of a node's semantics, attached with
/// [`Node::with_accessible`](crate::Node::with_accessible).
///
/// Fields left unset keep the built-in mapping. Relationships name other
/// mounted components by key; a key that is not mounted is rejected as an
/// invalid view.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Accessible {
    /// Replace the built-in role.
    pub role: Option<Role>,
    /// Replace the accessible name.
    pub name: Option<String>,
    /// Replace the accessible description.
    pub description: Option<String>,
    /// Replace the value text.
    pub value_text: Option<String>,
    /// Replace whether the node announces its own changes.
    pub live: Option<Live>,
    /// Replace the spoken role name.
    pub role_description: Option<String>,
    /// The mounted component whose text names this node.
    pub labelled_by: Option<Key>,
    /// The mounted component whose text describes this node.
    pub described_by: Option<Key>,
    /// The mounted component this node controls.
    pub controls: Option<Key>,
    /// Remove a decorative node and its subtree from the tree.
    pub hidden: bool,
}

/// The same semantics a custom widget's [`widget_api::Accessibility`]
/// gives its node, as an override for
/// [`Node::with_accessible`](crate::Node::with_accessible), which works on
/// every node.
///
/// ```
/// use termite::accessibility::{Accessible, Role};
/// use termite::widget_api::{self, Accessibility};
///
/// let accessible = Accessible::from(Accessibility::new(widget_api::Role::ProgressBar).label("Upload"));
/// assert_eq!(accessible.role, Some(Role::ProgressBar));
/// assert_eq!(accessible.name.as_deref(), Some("Upload"));
/// ```
///
/// [`widget_api::Accessibility`]: crate::widget_api::Accessibility
impl From<crate::widget_api::Accessibility> for Accessible {
    fn from(accessibility: crate::widget_api::Accessibility) -> Self {
        let role_description = match accessibility.role {
            crate::widget_api::Role::Chart => Some("chart".to_owned()),
            _ => None,
        };
        Self {
            role: Some(derive::custom_role(accessibility.role)),
            name: accessibility.label,
            value_text: accessibility.value,
            role_description,
            ..Self::default()
        }
    }
}

impl Accessible {
    /// An override that keeps every built-in value.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the built-in role.
    pub fn role(mut self, role: Role) -> Self {
        self.role = Some(role);
        self
    }

    /// Set the accessible name.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the accessible description.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the value text, such as `"3 of 10"`.
    pub fn value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    /// Set whether the node announces its own changes.
    pub fn live(mut self, live: Live) -> Self {
        self.live = Some(live);
        self
    }

    /// Set a spoken role name that replaces the built-in one.
    pub fn role_description(mut self, description: impl Into<String>) -> Self {
        self.role_description = Some(description.into());
        self
    }

    /// Name this node by the text of the mounted component `key`.
    pub fn labelled_by(mut self, key: Key) -> Self {
        self.labelled_by = Some(key);
        self
    }

    /// Describe this node by the text of the mounted component `key`.
    pub fn described_by(mut self, key: Key) -> Self {
        self.described_by = Some(key);
        self
    }

    /// Mark this node as controlling the mounted component `key`.
    pub fn controls(mut self, key: Key) -> Self {
        self.controls = Some(key);
        self
    }

    /// Remove a decorative node and its subtree from the tree.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// The components this override relates to.
    pub(crate) fn related(&self) -> impl Iterator<Item = Key> + '_ {
        [self.labelled_by, self.described_by, self.controls]
            .into_iter()
            .flatten()
    }
}
