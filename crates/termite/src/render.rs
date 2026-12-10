use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    ops::Range,
    sync::Arc,
    time::Duration,
};

use crate::{
    Cell, Color, Edge, Error, Geometry, Key, Node, Rect, Size, Style, TextAttributes, TextGlyph,
    TextStyle, TextTarget, Theme,
    border_merge::BorderMerge,
    decoration::{EdgeColorRole, EdgeGlyph, EdgeInsets, KeylineGrid, extent},
    editor::EditorLayout,
    layout::{
        FlowLength, GridCursor, GridLength, GridSlot, GridSpanMeasurement, Tracks,
        resolve_flow_lengths, take_dock,
    },
    markdown::MarkdownViewport,
    motion::Timeline,
    selection::SelectionGlyph,
    stylesheet::{
        AxisAlignment, BoxAxis, CaptionStyle, FlowEdge, GridStyle, GridTrack, Hatch, Keyline,
        LayoutKind, LineEdge, PaintColor, PaintStyle, PlacementConstraint, ResolvedTextFlow,
        ScrollbarPaint, SelectorContext, Shadow, Styles, SurfaceStyle,
    },
    view::Kind,
    widget::WrappedEditor,
};

/// Background behind the focused cursor item of a structured list.
const LIST_HIGHLIGHT: Color = Color::Indexed(4);
/// Foreground applied over a disabled structured list item.
const LIST_DISABLED: Color = Color::Indexed(8);

type TextTargets = HashMap<usize, (Key, TextTarget)>;

/// The painted cells of one drawn view, with the geometry and targets of its nodes.
///
/// [`Session::draw`](crate::Session::draw) returns one.
///
/// ```
/// use termite::{Node, Session, Size, Theme};
///
/// # fn main() -> Result<(), termite::Error> {
/// let mut session = Session::headless(Size::new(8, 1), Theme::default())?;
/// session.submit(Node::label(1, "Hi"))?;
/// let frame = session.draw()?;
/// assert_eq!(frame.size(), Size::new(8, 1));
/// assert_eq!(frame.cell(1, 0).unwrap().symbol, "i");
/// assert_eq!(frame.hit_test(0, 0), Some(1));
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedFrame {
    size: Size,
    cells: Arc<Vec<Cell>>,
    attributes: Arc<BTreeMap<usize, TextAttributes>>,
    geometry: Arc<Vec<Geometry>>,
    bounds_by_key: Arc<HashMap<Key, Rect>>,
    content_bounds: Arc<HashMap<Key, Rect>>,
    scroll_regions: Arc<Vec<(Key, crate::scroll::ScrollLayout)>>,
    stream_owners: Arc<HashSet<Key>>,
    raised_viewports: Arc<HashMap<Key, Rect>>,
    fixed_flow_children: Arc<HashSet<Key>>,
    layer_viewports: Arc<HashMap<Key, Rect>>,
    text_targets: Arc<TextTargets>,
    input_text_targets: Option<Arc<TextTargets>>,
    pub(crate) markdown_viewports: Arc<HashMap<Key, MarkdownViewport>>,
    pub(crate) wrapped_editors: Arc<HashMap<Key, WrappedEditor>>,
    pub(crate) unwrapped_editor_scrolls: Arc<HashMap<Key, (u16, u16)>>,
    /// The bidi context each field and editor painted in, for its input.
    pub(crate) editor_bidi: Arc<HashMap<Key, crate::bidi::Bidi>>,
    selection_glyphs: Arc<HashMap<Key, Vec<SelectionGlyph>>>,
    widget_viewports: Arc<HashMap<Key, Rect>>,
    list_layouts: Arc<HashMap<Key, crate::list::ListLayout>>,
    pub(crate) chrome_measurements: ChromeMeasurements,
    paint_backdrop: Option<PaintBackdrop>,
    paint_effects: PaintEffects,
    select_menu: Option<SelectMenu>,
    /// Stylesheet parts of the focused field's suggestion menu, resolved
    /// while the field painted so composition can style its rows.
    pub(crate) field_menu_parts: Option<FieldMenuParts>,
    notifications: Arc<Vec<NotificationRegion>>,
    covers: Arc<Vec<CoverRegion>>,
    /// Image nodes painted into the frame, in paint order.
    images: Arc<Vec<crate::image::ImagePlacement>>,
    /// The screen cell of the focused field or editor caret, inside its clip.
    pub(crate) caret: Option<FrameCaret>,
}

/// The screen cell under the caret of the focused field or editor
/// (ABI 1.144): where a transport places its input-method surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameCaret {
    /// The caret's screen column.
    pub column: u16,
    /// The caret's screen row.
    pub row: u16,
    /// The cells of the cluster under the caret (1 at the end of the text).
    pub width: u16,
}

/// A painted loading cover. It consumes pointer input over the geometry
/// recorded before it, which belongs to its owner and the owner's subtree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CoverRegion {
    clip: Rect,
    geometry_end: usize,
}

/// The painted, input-consuming region of a managed notification and the
/// inline targets inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct NotificationRegion {
    id: u64,
    clip: Rect,
    targets: Vec<(usize, TextTarget)>,
}

/// One managed notification composed over a frame.
pub(crate) struct NotificationPaint<'a> {
    pub(crate) id: u64,
    pub(crate) surface: Rect,
    pub(crate) clip: Rect,
    pub(crate) base: Style,
    pub(crate) accent: Style,
    pub(crate) title: Option<&'a str>,
    pub(crate) body: Vec<(TextGlyph<'a>, crate::TextAttributeOverrides)>,
    /// The body area inside the accent bar and padding.
    pub(crate) content: Rect,
}

/// The composed surface of an open floating select. Painting, hit testing
/// and menu input all use these rectangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SelectMenu {
    pub(crate) key: Key,
    /// The whole surface after vertical clamping, before horizontal clipping.
    pub(crate) surface: Rect,
    /// The visible part of the surface.
    pub(crate) clip: Rect,
    /// Option rows inside the border.
    pub(crate) items: Rect,
}

/// The `suggestion-menu` and `suggestion-menu-highlight` parts of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FieldMenuParts {
    pub(crate) key: Key,
    pub(crate) rows: Option<crate::parts::PartStyle>,
    pub(crate) highlight: Option<crate::parts::PartStyle>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ChromeMeasurements {
    pub(crate) header: bool,
    pub(crate) hints: bool,
    /// A header painted a visible clock from the session's wall time.
    pub(crate) clock: bool,
    /// A progress bar painted an ETA that counts down as the session clock advances.
    pub(crate) progress_eta: bool,
    /// A loading indicator or default loading cover was painted.
    pub(crate) loading: bool,
    /// A painted loading indicator animates on the session clock.
    pub(crate) loading_animated: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct PaintEffects {
    hidden: bool,
    epoch: u32,
    last_paint: Vec<u32>,
}

impl PaintEffects {
    fn mark(&mut self, cells: std::ops::Range<usize>) {
        if !self.last_paint.is_empty() {
            self.last_paint[cells].fill(self.epoch);
        }
    }
}

enum OpacityScope {
    Unchanged,
    Hidden,
    Blend {
        opacity: u8,
        epoch: u32,
        background: OpacityBackdrop,
    },
}

enum OpacityBackdrop {
    Solid(Color),
    Varied(Vec<Color>),
}

impl OpacityBackdrop {
    fn capture(mut colors: impl Iterator<Item = Color>) -> Self {
        let first = colors
            .next()
            .expect("an opacity backdrop has at least one cell");
        let Some((unchanged, different)) = colors
            .by_ref()
            .enumerate()
            .find(|&(_, color)| color != first)
        else {
            return Self::Solid(first);
        };
        let mut background = vec![first; unchanged + 1];
        background.push(different);
        background.extend(colors);
        Self::Varied(background)
    }

    fn at(&self, index: usize) -> Color {
        match self {
            Self::Solid(color) => *color,
            Self::Varied(colors) => colors[index],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PaintBackdrop {
    cells: Arc<Vec<Cell>>,
    attributes: Arc<BTreeMap<usize, TextAttributes>>,
    coverage: Vec<BackdropCoverage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackdropCoverage {
    Untouched,
    Revealed,
    Painted,
}

fn clear_attributes(attributes: &mut Arc<BTreeMap<usize, TextAttributes>>, range: Range<usize>) {
    if !attributes.is_empty() {
        let attributes = Arc::make_mut(attributes);
        for index in range {
            attributes.remove(&index);
        }
    }
}

fn copy_attributes(
    destination: &mut Arc<BTreeMap<usize, TextAttributes>>,
    source: &BTreeMap<usize, TextAttributes>,
    range: Range<usize>,
) {
    clear_attributes(destination, range.clone());
    let mut copied = source.range(range).peekable();
    if copied.peek().is_some() {
        Arc::make_mut(destination).extend(copied.map(|(&index, &attributes)| (index, attributes)));
    }
}

/// The old name of [`RenderedFrame`].
///
/// Renamed in 0.6 so it no longer shares a name with
/// [`immediate::Frame`](crate::immediate::Frame), the drawing surface
/// [`ImmediateTerminal::draw`](crate::immediate::ImmediateTerminal::draw)
/// passes to its closure. Removal is planned for 0.7.
#[deprecated(since = "0.6.0", note = "renamed to `RenderedFrame`")]
pub type Frame = RenderedFrame;

impl RenderedFrame {
    fn paint_shadow(&mut self, bounds: Rect, clip: Rect, shadow: Shadow<'_>, opacity: u8) {
        let color = shadow.color.with_opacity(opacity);
        if color.transparent() || self.paint_effects.hidden {
            return;
        }
        let projected = Rect {
            x: bounds.x.saturating_add(i32::from(shadow.x)),
            y: bounds.y.saturating_add(i32::from(shadow.y)),
            ..bounds
        }
        .intersection(clip);
        let overlap = projected.intersection(bounds);
        if overlap.empty() {
            self.paint_shadow_band(projected, color, shadow.glyph);
            return;
        }
        let top = Rect {
            height: extent(overlap.y - projected.y),
            ..projected
        };
        let middle = Rect {
            y: overlap.y,
            height: overlap.height,
            ..projected
        };
        let left = Rect {
            width: extent(overlap.x - middle.x),
            ..middle
        };
        let right = Rect {
            x: overlap.right(),
            width: extent(middle.right() - overlap.right()),
            ..middle
        };
        let bottom = Rect {
            y: overlap.bottom(),
            height: extent(projected.bottom() - overlap.bottom()),
            ..projected
        };
        for band in [top, left, right, bottom] {
            self.paint_shadow_band(band, color, shadow.glyph);
        }
    }

    fn paint_shadow_band(&mut self, band: Rect, color: PaintColor, glyph: Option<&str>) {
        if band.empty() {
            return;
        }
        if let Some(glyph) = glyph {
            let line = glyph.repeat(usize::from(band.width));
            for row in band.y..band.bottom() {
                self.write_text(band.x, row, band, &line, color.foreground());
            }
        } else {
            self.copy_shadow_backdrop(band);
            self.transform_surface(band, false, |style| color.tint(style));
        }
    }

    fn copy_shadow_backdrop(&mut self, band: Rect) {
        let Some(backdrop) = &self.paint_backdrop else {
            return;
        };
        let cells = Arc::make_mut(&mut self.cells);
        let columns = usize::from(self.size.columns);
        for row in band.y..band.bottom() {
            let mut index = row as usize * columns + band.x as usize;
            let end = index + usize::from(band.width);
            while index < end {
                let width = usize::from(backdrop.cells[index].width);
                if width != 0
                    && index + width <= end
                    && backdrop.coverage[index..index + width]
                        .iter()
                        .all(|&cell| cell != BackdropCoverage::Painted)
                {
                    cells[index..index + width]
                        .clone_from_slice(&backdrop.cells[index..index + width]);
                    copy_attributes(
                        &mut self.attributes,
                        &backdrop.attributes,
                        index..index + width,
                    );
                }
                index += width.max(1);
            }
        }
    }
    /// The frame's size.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The screen cell of the focused field or editor caret, when one is
    /// focused and its caret is visible inside its clip (ABI 1.144). With
    /// an open input-method composition it is the caret inside the preedit.
    /// Browser frames report it as `caret` so the page can place its input
    /// method there; it is not part of the binary snapshot.
    pub fn caret(&self) -> Option<FrameCaret> {
        self.caret
    }

    /// Encode the frame in the little-endian Termite ABI 1 snapshot format.
    pub fn snapshot_bytes(&self) -> Vec<u8> {
        self.encode_snapshot(false)
    }

    /// Encode the frame in the versioned attributed snapshot format.
    pub fn snapshot_attributed_bytes(&self) -> Vec<u8> {
        self.encode_snapshot(true)
    }

    fn encode_snapshot(&self, attributed: bool) -> Vec<u8> {
        let mut output =
            Vec::with_capacity(10 + self.cells.len() * if attributed { 22 } else { 16 });
        if attributed {
            output.extend(b"TMAS\x01\x00");
        }
        output.extend(self.size.columns.to_le_bytes());
        output.extend(self.size.rows.to_le_bytes());
        let mut attributes = self.attributes.iter().peekable();
        for (index, cell) in self.cells.iter().enumerate() {
            output.extend(cell.width.to_le_bytes());
            output.extend(encode_color(cell.style.foreground).to_le_bytes());
            output.extend(encode_color(cell.style.background).to_le_bytes());
            output.push(u8::from(cell.style.bold));
            if attributed {
                let attr = attributes
                    .next_if(|&(&at, _)| at == index)
                    .map(|(_, &attr)| attr)
                    .unwrap_or_default();
                let flags = [
                    attr.dim,
                    attr.italic,
                    attr.overline,
                    attr.reverse,
                    attr.hidden,
                    attr.strike,
                    attr.underline == crate::Underline::Single,
                    attr.underline == crate::Underline::Double,
                    attr.blink == crate::Blink::Slow,
                    attr.blink == crate::Blink::Rapid,
                ];
                let flags = flags
                    .into_iter()
                    .enumerate()
                    .fold(0_u16, |mask, (bit, enabled)| {
                        mask | (u16::from(enabled) << bit)
                    });
                output.extend(flags.to_le_bytes());
                output.extend(encode_color(attr.underline_color).to_le_bytes());
            }
            output.extend((cell.symbol.len() as u32).to_le_bytes());
            output.extend(cell.symbol.as_bytes());
        }
        output
    }

    /// Every cell, row by row.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// The cell at `column` and `row`, or `None` outside the frame.
    pub fn cell(&self, column: u16, row: u16) -> Option<&Cell> {
        if column >= self.size.columns || row >= self.size.rows {
            return None;
        }
        self.cells.get(self.index(column, row))
    }

    /// Read the logical attributes for a column, including wide continuations.
    pub fn text_attributes(&self, column: u16, row: u16) -> Option<TextAttributes> {
        self.cell(column, row)?;
        Some(
            self.attributes
                .get(&self.index(column, row))
                .copied()
                .unwrap_or_default(),
        )
    }

    fn index(&self, column: u16, row: u16) -> usize {
        usize::from(row) * usize::from(self.size.columns) + usize::from(column)
    }

    /// Visible layout entries in paint order.
    pub fn geometry(&self) -> &[Geometry] {
        &self.geometry
    }

    pub(crate) fn quantize(&mut self, styles: &Styles) {
        if styles.projects_colors() {
            for cell in Arc::make_mut(&mut self.cells) {
                cell.style = styles.quantize(cell.style);
            }
            Arc::make_mut(&mut self.attributes).retain(|_, attributes| {
                attributes.underline_color = styles.project(attributes.underline_color);
                *attributes != TextAttributes::default()
            });
        }
    }

    /// A copy without SGR slow or rapid blink, which reduced motion keeps out
    /// of terminal output, or `None` when no cell blinks.
    pub(crate) fn without_blink(&self) -> Option<RenderedFrame> {
        if !self
            .attributes
            .values()
            .any(|attributes| attributes.blink != crate::Blink::None)
        {
            return None;
        }
        let mut frame = self.clone();
        Arc::make_mut(&mut frame.attributes).retain(|_, attributes| {
            attributes.blink = crate::Blink::None;
            *attributes != TextAttributes::default()
        });
        Some(frame)
    }

    /// Visible content bounds after reserving the widget's border edges.
    pub fn content_geometry(&self, key: Key) -> Option<Geometry> {
        let outer = *self.geometry.iter().find(|geometry| geometry.key == key)?;
        Some(self.content_geometry_for(outer))
    }

    pub(crate) fn content_geometry_for(&self, outer: Geometry) -> Geometry {
        self.content_bounds
            .get(&outer.key)
            .map_or(outer, |&bounds| Geometry {
                bounds,
                clip: bounds.intersection(outer.clip),
                ..outer
            })
    }

    /// Image nodes painted into the frame, in paint order.
    pub(crate) fn image_placements(&self) -> &[crate::image::ImagePlacement] {
        &self.images
    }

    /// The last painted placement of an image node.
    pub(crate) fn image_placement(&self, key: Key) -> Option<&crate::image::ImagePlacement> {
        self.images
            .iter()
            .rev()
            .find(|placement| placement.key == key)
    }

    /// A hash of the cells, styles and attributes inside a rectangle.
    pub(crate) fn region_hash(&self, rect: Rect) -> u64 {
        crate::image::hash_cells(self, rect)
    }

    pub(crate) fn list_layout(&self, key: Key) -> Option<&crate::list::ListLayout> {
        self.list_layouts.get(&key)
    }

    pub(crate) fn list_layouts(&self) -> &HashMap<Key, crate::list::ListLayout> {
        &self.list_layouts
    }

    pub(crate) fn widget_geometry(&self, key: Key) -> Option<Geometry> {
        let mut geometry = self.content_geometry(key)?;
        if let Some(&bounds) = self.widget_viewports.get(&key) {
            geometry.bounds = bounds;
            geometry.clip = geometry.clip.intersection(bounds);
        }
        Some(geometry)
    }

    pub(crate) fn pointer_hits_inset(&self, key: Key, column: u16, row: u16) -> bool {
        self.content_bounds.get(&key).is_some_and(|bounds| {
            let (x, y) = (i32::from(column), i32::from(row));
            !bounds.contains(x, y)
                && self
                    .geometry
                    .iter()
                    .any(|outer| outer.key == key && outer.clip.contains(x, y))
        })
    }

    pub(crate) fn arranged_bounds(&self, key: Key) -> Option<Rect> {
        self.bounds_by_key.get(&key).copied()
    }

    /// Arranged bounds inside border and padding, including clipped components.
    pub(crate) fn arranged_content_bounds(&self, key: Key) -> Option<Rect> {
        let bounds = self.arranged_bounds(key)?;
        Some(self.content_bounds.get(&key).copied().unwrap_or(bounds))
    }

    pub(crate) fn scroll_regions(&self) -> &[(Key, crate::scroll::ScrollLayout)] {
        &self.scroll_regions
    }

    pub(crate) fn scroll_state(&self, key: Key) -> Option<crate::ScrollState> {
        self.scroll_layout(key).map(|layout| layout.state)
    }

    pub(crate) fn scroll_layout(&self, key: Key) -> Option<crate::scroll::ScrollLayout> {
        self.scroll_regions
            .iter()
            .find_map(|(owner, state)| (*owner == key).then_some(*state))
    }

    pub(crate) fn is_fixed_flow_child(&self, key: Key) -> bool {
        self.fixed_flow_children.contains(&key)
    }

    pub(crate) fn layer_viewport(&self, key: Key) -> Option<Rect> {
        self.layer_viewports.get(&key).copied()
    }

    pub(crate) fn raised_viewport(&self, key: Key) -> Option<Rect> {
        self.raised_viewports.get(&key).copied()
    }

    /// Find the topmost component whose visible area contains the cell.
    pub fn hit_test(&self, column: u16, row: u16) -> Option<Key> {
        if self.notification_at(column, row).is_some() {
            return None;
        }
        if let Some(menu) = self.select_menu
            && menu.clip.contains(i32::from(column), i32::from(row))
        {
            return Some(menu.key);
        }
        let (column, row) = (i32::from(column), i32::from(row));
        let (index, entry) = self
            .geometry
            .iter()
            .enumerate()
            .rev()
            .find(|(_, entry)| entry.clip.contains(column, row))?;
        if self
            .covers
            .iter()
            .any(|cover| index < cover.geometry_end && cover.clip.contains(column, row))
        {
            return None;
        }
        Some(entry.key)
    }

    /// Painted graphemes of a selectable text node, in layout order.
    pub(crate) fn selection_glyphs(&self, key: Key) -> &[SelectionGlyph] {
        self.selection_glyphs.get(&key).map_or(&[], Vec::as_slice)
    }

    /// The semantic link or inline action hit by input at a terminal cell.
    pub fn text_target(&self, column: u16, row: u16) -> Option<(Key, &TextTarget)> {
        self.cell(column, row)?;
        self.input_text_targets()
            .get(&self.index(column, row))
            .map(|(key, target)| (*key, target))
    }

    fn input_text_targets(&self) -> &TextTargets {
        self.input_text_targets
            .as_deref()
            .unwrap_or(&self.text_targets)
    }

    // Only the terminal writers use this, and WebAssembly has none.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn hyperlink_cells(&self) -> impl Iterator<Item = (u16, u16, &str)> {
        let columns = usize::from(self.size.columns);
        self.text_targets
            .iter()
            .filter_map(move |(&index, (_, target))| {
                let TextTarget::Link(url) = target else {
                    return None;
                };
                let cell = &self.cells[index];
                if cell.width == 0 || url.is_empty() || url.chars().any(char::is_control) {
                    return None;
                }
                Some((
                    (index % columns) as u16,
                    (index / columns) as u16,
                    url.as_str(),
                ))
            })
    }

    pub(crate) fn first_text_target(&self, owner: Key) -> Option<&TextTarget> {
        self.input_text_targets()
            .iter()
            .filter(|(_, (key, _))| *key == owner)
            .min_by_key(|(index, _)| *index)
            .map(|(_, (_, target))| target)
    }

    pub(crate) fn visible_text_targets(&self, owner: Key) -> Vec<TextTarget> {
        let mut first_cells = HashMap::new();
        for (&index, (key, target)) in self.input_text_targets() {
            if *key == owner {
                first_cells
                    .entry(target)
                    .and_modify(|first: &mut usize| *first = (*first).min(index))
                    .or_insert(index);
            }
        }
        let mut targets: Vec<_> = first_cells.into_iter().collect();
        targets.sort_unstable_by_key(|&(_, index)| index);
        targets
            .into_iter()
            .map(|(target, _)| target.clone())
            .collect()
    }

    fn write_styled_glyph(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        glyph: TextGlyph<'_>,
        style: PaintStyle,
    ) {
        let x = bounds.x + i32::from(glyph.column);
        let y = bounds.y + i32::from(glyph.row);
        if !clip.contains(x, y) || x + i32::from(glyph.width) > clip.right() {
            return;
        }
        let start = self.index(x as u16, y as u16);
        let left = self.index(clip.x as u16, y as u16);
        let right = left + usize::from(clip.width);
        if self.replace_cells(start, &glyph.text, glyph.width, style, left..right)
            && let Some(target) = glyph.target
        {
            for cell in start..start + usize::from(glyph.width) {
                Arc::make_mut(&mut self.text_targets).insert(cell, (key, target.clone()));
            }
        }
    }

    /// Replace the cells in `clip` with a separately painted frame whose
    /// origin is the clip's corner. Glyphs cut by the clip edges become blanks.
    fn blit(&mut self, source: &RenderedFrame, clip: Rect) {
        let clip = clip.intersection(Rect::new(0, 0, self.size.columns, self.size.rows));
        for row in clip.y..clip.bottom() {
            let left = self.index(clip.x as u16, row as u16);
            let range = left..left + usize::from(clip.width);
            let source_row = (row - clip.y) as u16;
            let mut column = clip.x;
            while column < clip.right() {
                let source_index = source.index((column - clip.x) as u16, source_row);
                let cell = &source.cells[source_index];
                let width = cell.width;
                let start = self.index(column as u16, row as u16);
                let fits = width > 0 && column + i32::from(width) <= clip.right();
                let mut style = PaintStyle::from(cell.style);
                if fits {
                    style.attributes = source
                        .attributes
                        .get(&source_index)
                        .copied()
                        .unwrap_or_default();
                    self.replace_cells(start, &cell.symbol, width, style, range.clone());
                    column += i32::from(width);
                } else {
                    self.replace_cells(start, " ", 1, style, range.clone());
                    column += 1;
                }
            }
        }
    }

    /// Compose a modal's cells over a background while retaining only active hit regions.
    pub(crate) fn cover(&mut self, backdrop: RenderedFrame, bounds: Rect) {
        let clip = bounds.intersection(Rect::new(0, 0, self.size.columns, self.size.rows));
        let coverage = self.paint_backdrop.take().map(|backdrop| backdrop.coverage);
        let is_revealed = |range: Range<usize>| {
            coverage.as_ref().is_some_and(|coverage| {
                coverage[range]
                    .iter()
                    .all(|&cell| cell == BackdropCoverage::Revealed)
            })
        };
        let mut composed = backdrop;
        for row in clip.y..clip.bottom() {
            let mut start = composed.index(clip.x as u16, row as u16);
            let mut end = start + usize::from(clip.width);
            if start == end {
                continue;
            }
            let underlying = Arc::make_mut(&mut composed.cells);
            // Keep a straddling glyph whole if the modal revealed every cell it covers.
            let mut left = start;
            while underlying[left].width == 0 {
                left -= 1;
            }
            let mut last = end - 1;
            while underlying[last].width == 0 {
                last -= 1;
            }
            let mut right = last + usize::from(underlying[last].width);
            if left < start {
                let first_end = left + usize::from(underlying[left].width);
                if is_revealed(start..first_end.min(end)) {
                    start = first_end.min(end);
                    left = start;
                }
            }
            if start == end {
                continue;
            }
            if right > end && is_revealed(last.max(start)..end) {
                end = last.max(start);
                right = end;
            }
            underlying[left..start].fill(Cell::default());
            underlying[end..right].fill(Cell::default());
            underlying[start..end].clone_from_slice(&self.cells[start..end]);
            clear_attributes(&mut composed.attributes, left..start);
            clear_attributes(&mut composed.attributes, end..right);
            copy_attributes(&mut composed.attributes, &self.attributes, start..end);
        }
        self.cells = composed.cells;
        self.attributes = composed.attributes;
    }

    pub(crate) fn select_menu(&self) -> Option<SelectMenu> {
        self.select_menu
    }

    /// The managed notification painted at a cell. Its cells consume pointer
    /// input, so no component is hit there.
    pub fn notification_at(&self, column: u16, row: u16) -> Option<u64> {
        self.notification_region(column, row)
            .map(|region| region.id)
    }

    fn notification_region(&self, column: u16, row: u16) -> Option<&NotificationRegion> {
        self.notifications
            .iter()
            .rev()
            .find(|region| region.clip.contains(i32::from(column), i32::from(row)))
    }

    /// The notification and the inline target painted at a cell.
    pub(crate) fn notification_hit(
        &self,
        column: u16,
        row: u16,
    ) -> Option<(u64, Option<TextTarget>)> {
        let region = self.notification_region(column, row)?;
        let index = self.index(column, row);
        let target = region
            .targets
            .iter()
            .find(|(cell, _)| *cell == index)
            .map(|(_, target)| target.clone());
        Some((region.id, target))
    }

    /// Paint a toast with its accent bar, title and wrapped body.
    pub(crate) fn paint_notification(&mut self, toast: NotificationPaint<'_>) {
        let NotificationPaint {
            id,
            surface,
            clip,
            base,
            accent,
            title,
            body,
            content,
        } = toast;
        if clip.empty() {
            return;
        }
        let blank = " ".repeat(usize::from(surface.width));
        for row in 0..surface.height {
            let y = surface.y + i32::from(row);
            self.write_text(surface.x, y, clip, &blank, base);
            self.write_text(surface.x, y, clip, "▌", accent);
        }
        let inner = Rect::new(
            surface.x + 2,
            surface.y + 1,
            surface.width.saturating_sub(3),
            surface.height.saturating_sub(2),
        )
        .intersection(clip);
        if let Some(title) = title {
            self.write_text(
                inner.x,
                inner.y,
                inner,
                title,
                Style {
                    bold: true,
                    ..accent
                },
            );
        }
        let body_clip = content.intersection(inner);
        let mut targets = Vec::new();
        for (glyph, attributes) in body {
            let x = content.x + i32::from(glyph.column);
            let y = content.y + i32::from(glyph.row);
            if !body_clip.contains(x, y) || x + i32::from(glyph.width) > body_clip.right() {
                continue;
            }
            let style = PaintStyle::from(glyph.style.apply(base)).apply_attributes(attributes);
            let start = self.index(x as u16, y as u16);
            let left = self.index(body_clip.x as u16, y as u16);
            let right = left + usize::from(body_clip.width);
            if self.replace_cells(start, &glyph.text, glyph.width, style, left..right)
                && let Some(target) = glyph.target
            {
                targets.extend(
                    (start..start + usize::from(glyph.width)).map(|cell| (cell, target.clone())),
                );
            }
        }
        Arc::make_mut(&mut self.notifications).push(NotificationRegion { id, clip, targets });
    }

    /// Paint an open floating select over the composed screen and record its input rectangle.
    pub(crate) fn paint_select_menu(
        &mut self,
        menu: SelectMenu,
        lines: Vec<Vec<crate::AttributedTextSpan>>,
        base: Style,
        bordered: bool,
    ) {
        let SelectMenu {
            key,
            surface,
            clip,
            items,
        } = menu;
        if self.text_targets.keys().any(|&index| {
            let columns = usize::from(self.size.columns);
            clip.contains((index % columns) as i32, (index / columns) as i32)
        }) {
            let columns = usize::from(self.size.columns);
            Arc::make_mut(&mut self.text_targets).retain(|&index, _| {
                !clip.contains((index % columns) as i32, (index / columns) as i32)
            });
        }
        let blank = " ".repeat(usize::from(surface.width));
        let rule = "─".repeat(usize::from(surface.width.saturating_sub(2)));
        for row in 0..surface.height {
            let y = surface.y + i32::from(row);
            self.write_text(surface.x, y, clip, &blank, base);
            if bordered {
                let last = row + 1 == surface.height;
                if row == 0 || last {
                    let (left, right) = if row == 0 {
                        ("┌", "┐")
                    } else {
                        ("└", "┘")
                    };
                    self.write_text(surface.x, y, clip, &format!("{left}{rule}{right}"), base);
                    continue;
                }
                self.write_text(surface.x, y, clip, "│", base);
                self.write_text(surface.right() - 1, y, clip, "│", base);
            }
        }
        for (offset, line) in lines
            .into_iter()
            .enumerate()
            .take(usize::from(items.height))
        {
            let text = crate::AttributedRichText::new(crate::choice::fit_spans(
                line,
                usize::from(items.width),
            ))
            .with_flow(crate::TextAlign::Start, crate::TextOverflow::Clip)
            .with_viewport(0, 0, Some(1));
            let row = Rect {
                y: items.y + offset as i32,
                height: 1,
                ..items
            };
            for (glyph, attributes) in text.layout(items.width, 1, None) {
                let style = PaintStyle::from(base)
                    .apply(glyph.style)
                    .apply_attributes(attributes);
                self.write_styled_glyph(key, row, clip.intersection(items), glyph, style);
            }
        }
        self.select_menu = Some(menu);
    }

    pub(crate) fn paint_overlay(
        &mut self,
        bounds: Rect,
        parent_clip: Option<Rect>,
        text: &str,
        style: Style,
        input_transparent: bool,
    ) {
        let viewport = Rect::new(0, 0, self.size.columns, self.size.rows);
        let clip = bounds
            .intersection(parent_clip.unwrap_or(viewport))
            .intersection(viewport);
        if clip.empty() {
            return;
        }
        // Preserve input targets while the painted cells and their OSC 8 links are replaced.
        let preserved_targets =
            (input_transparent && !self.input_text_targets().is_empty()).then(|| {
                self.input_text_targets
                    .take()
                    .unwrap_or_else(|| Arc::clone(&self.text_targets))
            });
        for (offset, line) in text.lines().take(usize::from(bounds.height)).enumerate() {
            self.write_text(
                bounds.x,
                bounds.y.saturating_add(offset as i32),
                clip,
                line,
                style,
            );
        }
        if let Some(targets) = preserved_targets {
            self.input_text_targets = Some(targets);
        }
    }

    /// Tint the background of the cells on the edge of `bounds`, the
    /// inspector's outline. Glyphs and input targets keep their values.
    pub(crate) fn paint_devtools_outline(&mut self, bounds: Rect, color: Color) {
        let viewport = Rect::new(0, 0, self.size.columns, self.size.rows);
        let clip = bounds.intersection(viewport);
        if clip.empty() {
            return;
        }
        let columns = usize::from(self.size.columns);
        let cells = Arc::make_mut(&mut self.cells);
        for y in clip.y..clip.bottom() {
            for x in clip.x..clip.right() {
                let edge = y == bounds.y
                    || y == bounds.bottom() - 1
                    || x == bounds.x
                    || x == bounds.right() - 1;
                if edge {
                    cells[y as usize * columns + x as usize].style.background = color;
                }
            }
        }
    }

    /// Write the inspector's one-line label at a cell, clipped to the frame.
    pub(crate) fn paint_devtools_label(&mut self, x: i32, y: i32, text: &str, style: Style) {
        let viewport = Rect::new(0, 0, self.size.columns, self.size.rows);
        self.write_text(x, y, viewport, text, style);
    }

    /// Paint the automatic tooltip surface with one padding column on each side.
    /// Like explicit tooltips, it keeps the input targets of the cells it covers.
    pub(crate) fn paint_tooltip(
        &mut self,
        bounds: Rect,
        clip: Rect,
        glyphs: &[(TextGlyph<'_>, crate::TextAttributeOverrides)],
        style: PaintStyle,
    ) {
        let viewport = Rect::new(0, 0, self.size.columns, self.size.rows);
        let clip = bounds.intersection(clip).intersection(viewport);
        if clip.empty() {
            return;
        }
        let preserved_targets = (!self.input_text_targets().is_empty()).then(|| {
            self.input_text_targets
                .take()
                .unwrap_or_else(|| Arc::clone(&self.text_targets))
        });
        let blank = " ".repeat(usize::from(bounds.width));
        for row in 0..bounds.height {
            self.write_text(bounds.x, bounds.y + i32::from(row), clip, &blank, style);
        }
        for (glyph, attributes) in glyphs {
            self.write_text(
                bounds.x + 1 + i32::from(glyph.column),
                bounds.y + i32::from(glyph.row),
                clip,
                &glyph.text,
                style.apply(glyph.style).apply_attributes(*attributes),
            );
        }
        if let Some(targets) = preserved_targets {
            self.input_text_targets = Some(targets);
        }
    }

    fn write_text(&mut self, x: i32, y: i32, clip: Rect, text: &str, style: impl Into<PaintStyle>) {
        let style = style.into();
        if self.paint_effects.hidden || y < clip.y || y >= clip.bottom() || clip.empty() {
            return;
        }
        let mut column = x;
        for (offset, symbol, width) in crate::text_width::rendered(text) {
            if text[offset..].starts_with(['\r', '\n']) || (symbol == "\n" && width == 0) {
                break;
            }
            let Ok(width) = u16::try_from(width) else {
                break;
            };
            if width == 0 {
                continue;
            }

            let end = column + i32::from(width);
            if end > clip.right() {
                break;
            }
            if column >= clip.x {
                let start = self.index(column as u16, y as u16);
                let left = self.index(clip.x as u16, y as u16);
                let right = left + usize::from(clip.width);
                self.replace_cells(start, symbol, width, style, left..right);
            }
            column = end;
        }
    }

    fn replace_cells(
        &mut self,
        start: usize,
        symbol: &str,
        width: u16,
        style: PaintStyle,
        clip: std::ops::Range<usize>,
    ) -> bool {
        if self.paint_effects.hidden {
            return false;
        }
        let first_background = self.background_at(start);
        let end = start + usize::from(width);
        let last_background = self.background_at(end - 1);
        let hidden = style.hides_glyphs();
        let attributes = style.attributes;
        let style = style.composite(first_background);
        let Some(replaced) = termite_render::replace_cells(
            Arc::make_mut(&mut self.cells).as_mut_slice(),
            start,
            symbol,
            width,
            style,
            clip,
        ) else {
            return false;
        };
        clear_attributes(&mut self.attributes, replaced.clone());
        if !hidden && attributes != TextAttributes::default() {
            Arc::make_mut(&mut self.attributes)
                .extend((start..end).map(|index| (index, attributes)));
        }
        if replaced.start < start || end < replaced.end {
            let cells = Arc::make_mut(&mut self.cells);
            for cell in &mut cells[replaced.start..start] {
                cell.style.background = first_background;
            }
            for cell in &mut cells[end..replaced.end] {
                cell.style.background = last_background;
            }
        }
        if hidden {
            for cell in &mut Arc::make_mut(&mut self.cells)[start..end] {
                cell.symbol.clear();
                cell.symbol.push(' ');
                cell.width = 1;
            }
        }
        self.paint_effects.mark(replaced.clone());
        if let Some(backdrop) = &mut self.paint_backdrop {
            backdrop.coverage[replaced.clone()].fill(BackdropCoverage::Painted);
        }
        for targets in
            std::iter::once(&mut self.text_targets).chain(self.input_text_targets.iter_mut())
        {
            if !targets.is_empty() {
                let targets = Arc::make_mut(targets);
                for cell in replaced.clone() {
                    targets.remove(&cell);
                }
            }
        }
        !hidden
    }

    fn background_at(&self, index: usize) -> Color {
        self.paint_backdrop
            .as_ref()
            .filter(|backdrop| backdrop.coverage[index] != BackdropCoverage::Painted)
            .map_or(&self.cells[index], |backdrop| &backdrop.cells[index])
            .style
            .background
    }

    fn begin_opacity(&mut self, clip: Rect, opacity: u8) -> OpacityScope {
        if self.paint_effects.hidden || clip.empty() || opacity == 255 {
            return OpacityScope::Unchanged;
        }
        if opacity == 0 {
            self.reveal_unpainted_backdrop(clip);
            self.paint_effects.hidden = true;
            return OpacityScope::Hidden;
        }
        let background = OpacityBackdrop::capture((clip.y..clip.bottom()).flat_map(|row| {
            let start = self.index(clip.x as u16, row as u16);
            (start..start + usize::from(clip.width)).map(|index| self.background_at(index))
        }));
        let paint = &mut self.paint_effects;
        if paint.last_paint.is_empty() {
            paint.last_paint.resize(self.cells.len(), 0);
        }
        paint.epoch += 1;
        OpacityScope::Blend {
            opacity,
            epoch: paint.epoch,
            background,
        }
    }

    fn reveal_unpainted_backdrop(&mut self, clip: Rect) {
        let Some(backdrop) = &mut self.paint_backdrop else {
            return;
        };
        let columns = usize::from(self.size.columns);
        let cells = Arc::make_mut(&mut self.cells);
        for row in clip.y..clip.bottom() {
            let first = row as usize * columns + clip.x as usize;
            let right = first + usize::from(clip.width);
            for cell in &mut backdrop.coverage[first..right] {
                if *cell == BackdropCoverage::Untouched {
                    *cell = BackdropCoverage::Revealed;
                }
            }
            let mut index = first;
            while index < right {
                let width = usize::from(backdrop.cells[index].width).max(1);
                let end = index + width;
                if end > right {
                    break;
                }
                if backdrop.cells[index].width != 0
                    && !backdrop.coverage[index..end].contains(&BackdropCoverage::Painted)
                {
                    cells[index..end].clone_from_slice(&backdrop.cells[index..end]);
                    copy_attributes(&mut self.attributes, &backdrop.attributes, index..end);
                }
                index = end;
            }
        }
    }

    fn finish_opacity(&mut self, clip: Rect, scope: OpacityScope) {
        let (opacity, epoch, background) = match scope {
            OpacityScope::Unchanged => return,
            OpacityScope::Hidden => {
                self.paint_effects.hidden = false;
                return;
            }
            OpacityScope::Blend {
                opacity,
                epoch,
                background,
            } => (opacity, epoch, background),
        };
        let columns = usize::from(self.size.columns);
        let width = usize::from(clip.width);
        let cells = Arc::make_mut(&mut self.cells);
        for (line, row) in (clip.y..clip.bottom()).enumerate() {
            let first = row as usize * columns + clip.x as usize;
            let right = first + width;
            let mut index = first;
            while index < right {
                let cell = &cells[index];
                let length = usize::from(cell.width);
                if length == 0 {
                    index += 1;
                    continue;
                }
                let end = index + length;
                if end > right {
                    break;
                }
                if self.paint_effects.last_paint[index] >= epoch {
                    let under = background.at(line * width + index - first);
                    let source = if cell.style.foreground == Color::Default && cell.symbol != " " {
                        Color::White
                    } else {
                        cell.style.foreground
                    };
                    let style = Style {
                        foreground: PaintColor::mix(source, under, opacity),
                        background: PaintColor::mix(cell.style.background, under, opacity),
                        bold: cell.style.bold,
                    };
                    for cell in &mut cells[index..end] {
                        cell.style = style;
                    }
                }
                index = end;
            }
        }
    }

    fn paint_hatch(&mut self, clip: Rect, hatch: Hatch<'_>) {
        if clip.empty() || self.paint_effects.hidden {
            return;
        }
        let style = hatch.color.foreground();
        for row in clip.y..clip.bottom() {
            let first = self.index(clip.x as u16, row as u16);
            for index in first..first + usize::from(clip.width) {
                if self.cells[index].width == 1 && self.cells[index].symbol == " " {
                    let style = style.composite(self.background_at(index));
                    let cell = &mut Arc::make_mut(&mut self.cells)[index];
                    cell.style = style;
                    cell.symbol.clear();
                    cell.symbol.push_str(hatch.glyph);
                    clear_attributes(&mut self.attributes, index..index + 1);
                    self.paint_effects.mark(index..index + 1);
                    if let Some(backdrop) = &mut self.paint_backdrop {
                        backdrop.coverage[index] = BackdropCoverage::Painted;
                    }
                }
            }
        }
    }

    fn edge_cells(bounds: Rect, clip: Rect) -> impl Iterator<Item = (i32, i32)> {
        let horizontal = [bounds.y, bounds.bottom() - 1]
            .into_iter()
            .filter(move |&row| row >= clip.y && row < clip.bottom())
            .flat_map(move |row| (clip.x..clip.right()).map(move |column| (column, row)));
        let vertical = [bounds.x, bounds.right() - 1]
            .into_iter()
            .filter(move |&column| column >= clip.x && column < clip.right())
            .flat_map(move |column| (clip.y..clip.bottom()).map(move |row| (column, row)));
        horizontal.chain(vertical)
    }

    fn edge_backdrop(&self, bounds: Rect, clip: Rect) -> HashMap<(i32, i32), Color> {
        Self::edge_cells(bounds, clip)
            .map(|(x, y)| ((x, y), self.background_at(self.index(x as u16, y as u16))))
            .collect()
    }

    fn edge_symbols(&self, bounds: Rect, clip: Rect) -> HashMap<(i32, i32), char> {
        Self::edge_cells(bounds, clip)
            .filter_map(|(x, y)| {
                let index = self.index(x as u16, y as u16);
                let cell = self
                    .paint_backdrop
                    .as_ref()
                    .filter(|backdrop| backdrop.coverage[index] != BackdropCoverage::Painted)
                    .map_or(&self.cells[index], |backdrop| &backdrop.cells[index]);
                let mut chars = cell.symbol.chars();
                let symbol = chars.next()?;
                (chars.next().is_none() && ('\u{2500}'..='\u{257f}').contains(&symbol))
                    .then_some(((x, y), symbol))
            })
            .collect()
    }

    fn paint_edge(
        &mut self,
        (x, y): (i32, i32),
        clip: Rect,
        edge: LineEdge,
        glyph: EdgeGlyph,
        paint: &SurfacePaint<'_>,
        merge: Option<BorderMerge>,
    ) {
        let style = paint.edge_style(edge, glyph.color, x, y, false);
        if let Some(mode) = merge
            && let Some(previous) = paint.edge_symbols.get(&(x, y)).copied()
            && let Some(next) = glyph.symbol.chars().next()
        {
            let mut utf8 = [0; 4];
            self.write_text(
                x,
                y,
                clip,
                mode.merge(previous, next).encode_utf8(&mut utf8),
                style,
            );
        } else {
            self.write_text(x, y, clip, glyph.symbol, style);
        }
    }

    fn paint_edges(
        &mut self,
        bounds: Rect,
        clip: Rect,
        edges: [Option<LineEdge>; 4],
        paint: &SurfacePaint<'_>,
        merge: Option<BorderMerge>,
    ) {
        let [top, right, bottom, left] = edges;
        if clip.empty() || (top.is_none() && right.is_none() && bottom.is_none() && left.is_none())
        {
            return;
        }
        let last_column = bounds.right() - 1;
        let last_row = bounds.bottom() - 1;
        for y in clip.y..clip.bottom() {
            let horizontal = if y == bounds.y && top.is_some() {
                top.map(|edge| (edge, true))
            } else if y == last_row {
                bottom.map(|edge| (edge, false))
            } else {
                None
            };
            if let Some((edge, is_top)) = horizontal {
                let glyphs = edge.kind.glyphs();
                let (leading, middle, trailing) = if is_top {
                    (glyphs.top_left, glyphs.top, glyphs.top_right)
                } else {
                    (glyphs.bottom_left, glyphs.bottom, glyphs.bottom_right)
                };
                for x in clip.x..clip.right() {
                    let glyph = if x == bounds.x && left.is_some() {
                        leading
                    } else if x == last_column && right.is_some() {
                        trailing
                    } else {
                        middle
                    };
                    self.paint_edge((x, y), clip, edge, glyph, paint, merge);
                }
            } else {
                if let Some(edge) = left {
                    let glyph = edge.kind.glyphs().left;
                    self.paint_edge((bounds.x, y), clip, edge, glyph, paint, merge);
                }
                if (last_column != bounds.x || left.is_none())
                    && let Some(edge) = right
                {
                    let glyph = edge.kind.glyphs().right;
                    self.paint_edge((last_column, y), clip, edge, glyph, paint, merge);
                }
            }
        }
    }

    fn paint_border_caption(
        &mut self,
        text: &crate::AttributedRichText,
        band: Rect,
        clip: Rect,
        corners: [bool; 2],
        (edge, caption, top): (LineEdge, CaptionStyle, bool),
        paint: &SurfacePaint<'_>,
    ) {
        let clip = band.intersection(clip);
        let [left, right] = corners;
        let width = band
            .width
            .saturating_sub(2 * (u16::from(left) + u16::from(right)));
        if clip.empty() || width == 0 {
            return;
        }
        let origin = band.x + 2 * i32::from(left);
        let text = text
            .clone()
            .with_flow(caption.align, crate::TextOverflow::Ellipsis)
            .with_viewport(0, 0, None);
        let glyphs = text.layout(width, 1, None);
        let Some((first, _)) = glyphs.first() else {
            return;
        };
        let glyphs_on_edge = edge.kind.glyphs();
        let role = if top {
            glyphs_on_edge.top.color
        } else {
            glyphs_on_edge.bottom.color
        };
        let base = |x| {
            caption.paint(
                edge,
                paint.edge_style(edge, role, x, band.y, edge.kind.flips_caption(top)),
            )
        };
        if left {
            self.write_text(
                origin + i32::from(first.column) - 1,
                band.y,
                clip,
                " ",
                base(origin + i32::from(first.column) - 1),
            );
        }
        if right && let Some((last, _)) = glyphs.last() {
            let after = origin + i32::from(last.column) + i32::from(last.width);
            self.write_text(after, band.y, clip, " ", base(after));
        }
        for (glyph, attributes) in glyphs {
            self.write_text(
                origin + i32::from(glyph.column),
                band.y,
                clip,
                &glyph.text,
                base(origin + i32::from(glyph.column))
                    .apply(glyph.style)
                    .apply_attributes(attributes),
            );
        }
    }

    fn transform_surface(&mut self, clip: Rect, clear: bool, transform: impl Fn(Style) -> Style) {
        if clip.empty() || self.paint_effects.hidden {
            return;
        }
        let columns = usize::from(self.size.columns);
        let cells = Arc::make_mut(&mut self.cells);
        let backdrop = &mut self.paint_backdrop;
        let targets = clear.then(|| Arc::make_mut(&mut self.text_targets));
        let mut targets = targets;
        for row in clip.y..clip.bottom() {
            let first = row as usize * columns + clip.x as usize;
            let right = first + usize::from(clip.width);
            let mut index = first;
            while index < right {
                let width = usize::from(cells[index].width);
                if width == 0 {
                    index += 1;
                    continue;
                }
                let end = index + width;
                if end > right {
                    break;
                }
                let mut under = cells[index].style;
                if let Some(backdrop) = backdrop {
                    if backdrop.coverage[index] != BackdropCoverage::Painted {
                        under.background = backdrop.cells[index].style.background;
                    }
                    backdrop.coverage[index..end].fill(BackdropCoverage::Painted);
                }
                let style = transform(under);
                self.paint_effects.mark(index..end);
                if let Some(targets) = targets.as_deref_mut() {
                    clear_attributes(&mut self.attributes, index..end);
                    for (offset, cell) in cells.iter_mut().enumerate().take(end).skip(index) {
                        *cell = Cell {
                            style: Style {
                                background: style.background,
                                ..Style::default()
                            },
                            ..Cell::default()
                        };
                        targets.remove(&offset);
                    }
                } else {
                    for cell in &mut cells[index..end] {
                        cell.style = style;
                    }
                }
                index = end;
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Details<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub hints: &'a [crate::chrome::KeyHint],
    pub binding_table: &'a [crate::BindingTableSection],
    pub contextual_help: Option<&'a str>,
    pub selectors: SelectorContext<'a>,
    pub hover_cell: Option<(u16, u16)>,
    pub table_hover: bool,
    pub scroll_pointer: crate::scroll::ScrollPointer,
    pub timeline: &'a Timeline,
    pub now: Duration,
    pub stream_cache: Option<&'a RefCell<StreamCache>>,
    /// Syntax profiles that editors may select.
    pub syntax: Option<&'a crate::syntax_profile::SyntaxRegistry>,
    /// A component that replaces the screen's normal arrangement.
    pub maximized: Option<Key>,
    /// The wall time that header clocks display.
    pub wall_time: &'a crate::WallTime,
    /// Loading covers of the screen being painted.
    pub loading: Option<&'a crate::loading::LoadingCovers>,
}

fn background_cell(theme: Theme, styles: &Styles) -> Cell {
    let mut cell = Cell::default();
    if styles.appearance.is_some() {
        cell.style.background = theme.text.background;
    }
    cell
}

pub(crate) fn draw(
    size: Size,
    theme: Theme,
    styles: &Styles,
    root: Option<&Node>,
    details: Details<'_>,
) -> Result<RenderedFrame, Error> {
    draw_at(
        size,
        theme,
        styles,
        root,
        Rect::new(0, 0, size.columns, size.rows),
        details,
        None,
    )
}

pub(crate) fn draw_at(
    size: Size,
    theme: Theme,
    styles: &Styles,
    root: Option<&Node>,
    bounds: Rect,
    details: Details<'_>,
    backdrop: Option<&RenderedFrame>,
) -> Result<RenderedFrame, Error> {
    let count = crate::cell_count(size)?;
    let mut frame = frame_with_cells(size, vec![background_cell(theme, styles); count]);
    frame.paint_backdrop = backdrop.map(|backdrop| PaintBackdrop {
        cells: Arc::clone(&backdrop.cells),
        attributes: Arc::clone(&backdrop.attributes),
        coverage: vec![BackdropCoverage::Untouched; count],
    });
    if let Some(root) = root {
        let area = Rect::new(0, 0, size.columns, size.rows);
        with_painter(&mut frame, theme, styles, root, details, |painter, root| {
            painter.viewport = bounds.intersection(area);
            if !painter.paint_maximized(root, bounds, area) {
                painter.paint(root, bounds, area);
            }
            painter.paint_screen_overlays();
        });
    }
    frame.paint_effects = PaintEffects::default();
    Ok(frame)
}

/// The key that system help panel glyphs report. No mounted component uses it.
const HELP_PANEL_KEY: Key = Key::MAX;

/// Paint the system help panel docked to the right edge above the frame. It
/// takes a third of the width between 30 and 60 columns and the full height.
/// Like tooltips, it keeps the input targets of the cells it covers.
pub(crate) fn paint_help_panel(
    frame: &mut RenderedFrame,
    theme: Theme,
    styles: &Styles,
    root: &Node,
    details: Details<'_>,
) {
    let size = frame.size;
    let third = u16::try_from(u32::from(size.columns) * 33 / 100).unwrap_or(u16::MAX);
    let width = third.clamp(30, 60).min(size.columns);
    if width == 0 || size.rows == 0 {
        return;
    }
    let bounds = Rect::new(i32::from(size.columns - width), 0, width, size.rows);
    let preserved_targets = (!frame.input_text_targets().is_empty()).then(|| {
        frame
            .input_text_targets
            .take()
            .unwrap_or_else(|| Arc::clone(&frame.text_targets))
    });
    with_painter(frame, theme, styles, root, details, |painter, _| {
        painter.paint_system_help(bounds);
    });
    if let Some(targets) = preserved_targets {
        frame.input_text_targets = Some(targets);
    }
}

fn frame_with_cells(size: Size, cells: Vec<Cell>) -> RenderedFrame {
    RenderedFrame {
        size,
        cells: Arc::new(cells),
        attributes: Arc::default(),
        geometry: Arc::default(),
        bounds_by_key: Arc::default(),
        content_bounds: Arc::default(),
        scroll_regions: Arc::default(),
        stream_owners: Arc::default(),
        raised_viewports: Arc::default(),
        fixed_flow_children: Arc::default(),
        layer_viewports: Arc::default(),
        text_targets: Arc::default(),
        input_text_targets: None,
        markdown_viewports: Arc::default(),
        wrapped_editors: Arc::default(),
        unwrapped_editor_scrolls: Arc::default(),
        editor_bidi: Arc::default(),
        selection_glyphs: Arc::default(),
        widget_viewports: Arc::default(),
        list_layouts: Arc::default(),
        chrome_measurements: ChromeMeasurements::default(),
        paint_backdrop: None,
        paint_effects: PaintEffects::default(),
        select_menu: None,
        field_menu_parts: None,
        notifications: Arc::default(),
        covers: Arc::default(),
        images: Arc::default(),
        caret: None,
    }
}

fn with_painter<T>(
    frame: &mut RenderedFrame,
    theme: Theme,
    styles: &Styles,
    root: &Node,
    details: Details<'_>,
    run: impl for<'view> FnOnce(&mut Painter<'_, 'view>, &'view Node) -> T,
) -> T {
    let siblings = styles.sibling_positions(root, details.selectors);
    let details = Details {
        selectors: SelectorContext {
            siblings: siblings.as_ref(),
            ..details.selectors
        },
        ..details
    };
    run(
        &mut Painter {
            viewport: Rect::new(0, 0, frame.size.columns, frame.size.rows),
            theme,
            styles,
            path: Vec::new(),
            frame,
            details,
            animated_style: TextStyle::default(),
            background: ContentPaint::default(),
            visible: true,
            layer_order: None,
            screen_overlays: BTreeMap::new(),
            selection_paint: None,
            covered: 0,
        },
        root,
    )
}

pub(crate) fn measure_node_columns(
    size: Size,
    theme: Theme,
    styles: &Styles,
    root: &Node,
    details: Details<'_>,
) -> u16 {
    with_painter(
        &mut frame_with_cells(size, Vec::new()),
        theme,
        styles,
        root,
        details,
        |painter, root| painter.intrinsic_columns(root),
    )
}

pub(crate) fn repaint(
    previous: &RenderedFrame,
    theme: Theme,
    styles: &Styles,
    root: Option<&Node>,
    details: Details<'_>,
) -> RenderedFrame {
    let mut frame = RenderedFrame {
        size: previous.size,
        cells: Arc::new(vec![background_cell(theme, styles); previous.cells.len()]),
        attributes: Arc::default(),
        geometry: Arc::clone(&previous.geometry),
        bounds_by_key: Arc::clone(&previous.bounds_by_key),
        content_bounds: Arc::clone(&previous.content_bounds),
        scroll_regions: Arc::clone(&previous.scroll_regions),
        stream_owners: Arc::clone(&previous.stream_owners),
        raised_viewports: Arc::clone(&previous.raised_viewports),
        fixed_flow_children: Arc::clone(&previous.fixed_flow_children),
        layer_viewports: Arc::clone(&previous.layer_viewports),
        text_targets: Arc::default(),
        input_text_targets: None,
        markdown_viewports: Arc::default(),
        wrapped_editors: Arc::default(),
        unwrapped_editor_scrolls: Arc::default(),
        editor_bidi: Arc::default(),
        selection_glyphs: Arc::default(),
        widget_viewports: Arc::default(),
        list_layouts: Arc::default(),
        chrome_measurements: ChromeMeasurements {
            clock: false,
            progress_eta: false,
            loading: false,
            loading_animated: false,
            ..previous.chrome_measurements
        },
        paint_backdrop: None,
        paint_effects: PaintEffects::default(),
        select_menu: None,
        field_menu_parts: previous.field_menu_parts,
        notifications: Arc::default(),
        // Incremental repaints run only without covers.
        covers: Arc::default(),
        images: Arc::default(),
        caret: None,
    };
    if let Some(root) = root {
        let positions: HashMap<_, _> = previous.geometry.iter().map(|g| (g.key, *g)).collect();
        let siblings = styles.sibling_positions(root, details.selectors);
        let details = Details {
            selectors: SelectorContext {
                siblings: siblings.as_ref(),
                ..details.selectors
            },
            ..details
        };
        Painter {
            viewport: Rect::new(0, 0, previous.size.columns, previous.size.rows),
            theme,
            styles,
            path: Vec::new(),
            frame: &mut frame,
            details,
            animated_style: TextStyle::default(),
            background: ContentPaint::default(),
            visible: true,
            layer_order: None,
            screen_overlays: BTreeMap::new(),
            selection_paint: None,
            covered: 0,
        }
        .repaint_node(root, &positions);
    }
    frame.paint_effects = PaintEffects::default();
    frame
}

struct Painter<'frame, 'view> {
    viewport: Rect,
    theme: Theme,
    frame: &'frame mut RenderedFrame,
    styles: &'view Styles,
    path: Vec<&'view Node>,
    details: Details<'view>,
    animated_style: TextStyle,
    background: ContentPaint,
    visible: bool,
    layer_order: Option<&'view [String]>,
    screen_overlays: BTreeMap<usize, ScreenOverlay<'view>>,
    /// The selectable node being painted and its selected source bytes.
    selection_paint: Option<(Key, Option<Range<usize>>)>,
    /// How many loading covers enclose the node being painted.
    covered: u32,
}

struct ScreenOverlay<'a> {
    node: &'a Node,
    ancestors: Vec<&'a Node>,
    bounds: Rect,
    stream_row: bool,
    visible: bool,
    background: ContentPaint,
    animated_style: TextStyle,
    layer_order: Option<&'a [String]>,
}

type LayeredChild<'a> = (usize, &'a Node, Rect);

struct SizedFlow<'a> {
    children: Vec<&'a Node>,
    slots: Vec<(&'a Node, Rect)>,
    extent: Size,
}

#[derive(Default)]
pub(crate) struct StreamCache {
    viewport: Option<Size>,
    layers: HashMap<(crate::ComponentId, usize), Vec<StreamPlacements>>,
    #[cfg(test)]
    reused: usize,
}

impl StreamCache {
    pub(crate) fn clear(&mut self) {
        self.layers.clear();
    }

    pub(crate) fn unmount(&mut self, component: crate::ComponentId) {
        self.layers.retain(|(owner, _), _| *owner != component);
    }

    fn take(
        &mut self,
        layer: (crate::ComponentId, usize),
        viewport: Size,
        width: u16,
    ) -> Vec<StreamRow> {
        if self.viewport != Some(viewport) {
            self.clear();
            self.viewport = Some(viewport);
        }
        let Some(placements) = self.layers.get_mut(&layer) else {
            return Vec::new();
        };
        placements
            .iter()
            .position(|entry| entry.width == width)
            .map_or_else(Vec::new, |index| placements.remove(index).rows)
    }

    fn save(&mut self, layer: (crate::ComponentId, usize), width: u16, rows: Vec<StreamRow>) {
        let placements = self.layers.entry(layer).or_default();
        // Keep the widths used by intrinsic measurement and scrollbar negotiation.
        if placements.len() == 4 {
            placements.remove(0);
        }
        placements.push(StreamPlacements { width, rows });
    }
}

pub(crate) fn appended_stream_focus(
    previous: &Node,
    current: &Node,
    focus: Key,
    frame: &RenderedFrame,
) -> bool {
    if previous.find(focus).is_some() {
        return false;
    }
    frame.stream_owners.iter().copied().any(|owner| {
        frame.scroll_state(owner).is_some()
            && current.find(owner).is_some_and(|stream| {
                let Some((old, _)) = previous.find(owner).and_then(flow_children) else {
                    return false;
                };
                let Some((new, _)) = flow_children(stream) else {
                    return false;
                };
                let Some((prefix, suffix)) = new.split_at_checked(old.len()) else {
                    return false;
                };
                old.iter().zip(prefix).all(|(old, new)| old.key == new.key)
                    && suffix.iter().any(|node| node.find(focus).is_some())
            })
    })
}

struct StreamPlacements {
    width: u16,
    rows: Vec<StreamRow>,
}

struct StreamRow {
    node: Node,
    layout: Vec<(usize, usize)>,
    slot: Rect,
    margin_bottom: i32,
}

fn flow_children(node: &Node) -> Option<(&[Node], bool)> {
    match &node.kind {
        Kind::Row(children) => Some((children, true)),
        Kind::Column(children) => Some((children, false)),
        _ => None,
    }
}

fn leading_margin(margin: EdgeInsets, horizontal: bool) -> i32 {
    if horizontal { margin.left } else { margin.top }
}

fn trailing_margin(margin: EdgeInsets, horizontal: bool) -> i32 {
    if horizontal {
        margin.right
    } else {
        margin.bottom
    }
}

struct StylesheetGrid<'a> {
    style: GridStyle<'a>,
    children: Vec<&'a Node>,
    slots: Vec<(&'a Node, GridSlot)>,
    overlay_slots: HashMap<Key, GridSlot>,
    rows: u16,
}

enum ArrangedFlow<'a> {
    Linear(SizedFlow<'a>),
    Grid {
        grid: StylesheetGrid<'a>,
        columns: Tracks,
        rows: Tracks,
    },
}

impl ArrangedFlow<'_> {
    fn extent(&self) -> Size {
        match self {
            Self::Linear(flow) => flow.extent,
            Self::Grid { columns, rows, .. } => Size::new(columns.extent(), rows.extent()),
        }
    }

    fn children(&self) -> &[&Node] {
        match self {
            Self::Linear(flow) => &flow.children,
            Self::Grid { grid, .. } => &grid.children,
        }
    }
}

struct ArrangedLayer<'a> {
    viewport: Rect,
    edges: Vec<(&'a Node, Rect)>,
    flow: ArrangedFlow<'a>,
}

impl StylesheetGrid<'_> {
    fn column_track(&self, column: u16) -> GridTrack {
        repeating_track(self.style.column_tracks, column, GridTrack::Fraction(1.0))
    }

    fn row_track(&self, row: u16, auto_height: bool) -> GridTrack {
        let default = if auto_height || self.style.item.is_some() {
            GridTrack::Auto
        } else {
            GridTrack::Fraction(1.0)
        };
        repeating_track(self.style.row_tracks, row, default)
    }
}

fn repeating_track(tracks: &[GridTrack], index: u16, default: GridTrack) -> GridTrack {
    if tracks.is_empty() {
        default
    } else {
        tracks[usize::from(index) % tracks.len()]
    }
}

fn grid_length(track: GridTrack, axis: u16, parent: Rect, viewport: Size) -> GridLength {
    match track {
        GridTrack::Auto => GridLength::Auto(0),
        GridTrack::Fraction(weight) => GridLength::Fraction { weight, minimum: 0 },
        GridTrack::Length(_) => GridLength::Fixed(track.resolve(axis, parent, viewport)),
    }
}

fn measure_grid_child(
    lengths: &mut [GridLength],
    spans: &mut Vec<GridSpanMeasurement>,
    start: u16,
    count: u16,
    available: Option<u16>,
    measure: impl FnOnce() -> u16,
) {
    let start = usize::from(start);
    let count = usize::from(count);
    let tracks = &mut lengths[start..start + count];
    if !GridLength::needs_measurement(tracks, available) {
        return;
    }
    let cells = measure();
    if count == 1 {
        tracks[0].raise_minimum(cells);
    } else {
        spans.push(GridSpanMeasurement {
            start,
            count,
            cells,
        });
    }
}

#[derive(Clone, Copy)]
struct ContentPaint {
    inherited: bool,
    own: bool,
    text_opacity: u8,
}

impl Default for ContentPaint {
    fn default() -> Self {
        Self {
            inherited: false,
            own: false,
            text_opacity: 255,
        }
    }
}

struct SurfacePaint<'a> {
    style: SurfaceStyle<'a>,
    opacity: OpacityScope,
    parent: ContentPaint,
    edge_backdrop: Option<HashMap<(i32, i32), Color>>,
    edge_symbols: HashMap<(i32, i32), char>,
}

impl SurfacePaint<'_> {
    fn edge_style(
        &self,
        edge: LineEdge,
        role: EdgeColorRole,
        x: i32,
        y: i32,
        flip: bool,
    ) -> PaintStyle {
        if matches!(role, EdgeColorRole::Current) {
            return edge.color.foreground();
        }
        let outer = self
            .edge_backdrop
            .as_ref()
            .and_then(|colors| colors.get(&(x, y)))
            .copied()
            .unwrap_or_default();
        let inner = self
            .style
            .background(Style {
                background: outer,
                ..Style::default()
            })
            .background;
        edge.paint(role, inner, outer, flip)
    }
}

impl<'view> Painter<'_, 'view> {
    fn paint(&mut self, node: &'view Node, bounds: Rect, parent_clip: Rect) {
        let bounds = self.node_margin(node).content_bounds(bounds);
        self.paint_box(node, bounds, parent_clip);
    }

    fn paint_box(&mut self, node: &'view Node, bounds: Rect, parent_clip: Rect) {
        self.paint_positioned_box(node, bounds, parent_clip, false);
    }

    fn paint_positioned_box(
        &mut self,
        node: &'view Node,
        bounds: Rect,
        parent_clip: Rect,
        stream_row: bool,
    ) {
        self.paint_placed_box(node, bounds, parent_clip, stream_row, false);
    }

    fn paint_placed_box(
        &mut self,
        node: &'view Node,
        mut bounds: Rect,
        parent_clip: Rect,
        stream_row: bool,
        promoted: bool,
    ) {
        if bounds.empty() && !self.may_raise_descendants(node) {
            return;
        }
        self.path.push(node);
        if !self.styles.displayed(&self.path, self.details.selectors) {
            self.path.pop();
            return;
        }
        if self.covered > 0
            && !promoted
            && self
                .styles
                .screen_overlay(&self.path, self.details.selectors)
        {
            // A covered descendant raised to the screen stays beneath its cover.
            self.path.pop();
            return;
        }
        if !promoted
            && self
                .styles
                .screen_overlay(&self.path, self.details.selectors)
            && let Some(order) = self.details.selectors.components.authored_index(node.key)
        {
            self.path.pop();
            self.screen_overlays.insert(
                order,
                ScreenOverlay {
                    node,
                    ancestors: self.path.clone(),
                    bounds,
                    stream_row,
                    visible: self.visible,
                    background: self.background,
                    animated_style: self.animated_style,
                    layer_order: self.layer_order,
                },
            );
            return;
        }
        let previous_order = self.layer_order;
        self.set_child_layer_order();
        let placement =
            self.styles
                .placement(&self.path, self.details.selectors, bounds, self.frame.size);
        if !stream_row || !self.styles.absolute(&self.path, self.details.selectors) {
            bounds.x = bounds.x.saturating_add(placement.offset.0);
            bounds.y = bounds.y.saturating_add(placement.offset.1);
        }
        if placement.constraints != [PlacementConstraint::None; 2] {
            let margin = self.styles.margin(&self.path, self.details.selectors);
            bounds = constrain_placement(bounds, self.viewport, margin, placement.constraints);
        }
        let clip = bounds.intersection(parent_clip);
        let parent_visible = self.visible;
        self.visible = placement.visible.unwrap_or(parent_visible);
        let surface = if self.visible && !bounds.empty() {
            Arc::make_mut(&mut self.frame.bounds_by_key).insert(node.key, bounds);
            if !clip.empty() {
                Arc::make_mut(&mut self.frame.geometry).push(Geometry {
                    key: node.key,
                    bounds,
                    clip,
                });
            }
            Some(self.begin_surface(node, bounds, clip, Some(parent_clip), promoted))
        } else {
            None
        };
        let insets = surface.as_ref().map_or_else(
            || {
                self.styles
                    .content_insets(&self.path, self.details.selectors)
            },
            |surface| {
                EdgeInsets::from_edges(surface.style.border.map(|edge| edge.is_some()))
                    .combined(surface.style.padding)
            },
        );
        let content = insets.content_bounds(bounds);
        if self.visible && content != bounds {
            Arc::make_mut(&mut self.frame.content_bounds).insert(node.key, content);
        }
        let content_clip = content.intersection(clip);
        let cover = self
            .details
            .loading
            .and_then(|covers| covers.cover(node.key));
        if cover.is_some() {
            self.covered += 1;
        }
        if let Some(groups) = self.flow_layers(node) {
            self.paint_flow_layers(node, &groups, content, content_clip);
        } else {
            self.paint_content(node, content, content_clip);
        }
        if let Some(surface) = surface {
            self.end_surface(node, surface, bounds, clip, content_clip);
        }
        if let Some(cover) = cover {
            self.covered -= 1;
            // An enclosing cover suppresses this one until it is visible again.
            if self.covered == 0 && self.visible {
                self.paint_cover(cover, clip);
            }
        }
        self.visible = parent_visible;
        self.layer_order = previous_order;
        self.path.pop();
    }

    /// Arrange a maximized component in the presentation area, keeping the
    /// footer chrome of its ancestors along the bottom edge.
    fn paint_maximized(&mut self, root: &'view Node, bounds: Rect, parent_clip: Rect) -> bool {
        let Some(view) = self
            .details
            .maximized
            .and_then(|key| root.maximized_view(key))
        else {
            return false;
        };
        if !self.styles.path_visible(&view.path, self.details.selectors) {
            return false;
        }
        let mut area = bounds;
        for (ancestors, footer) in view.footers {
            self.path = ancestors;
            if !self.node_displayed(footer) {
                continue;
            }
            let rows = self.desired_rows(footer, area.width).min(area.height);
            area.height -= rows;
            let slot = Rect {
                y: area.bottom(),
                height: rows,
                ..area
            };
            self.paint(footer, slot, parent_clip);
        }
        let (target, ancestors) = view.path.split_last().expect("path ends at the target");
        self.path = ancestors.to_vec();
        self.paint(target, area, parent_clip);
        self.path.clear();
        true
    }

    fn may_raise_descendants(&self, node: &Node) -> bool {
        self.styles.uses_screen_overlays && node.has_displayed_children()
    }

    fn paint_screen_overlays(&mut self) {
        while let Some((_, overlay)) = self.screen_overlays.pop_first() {
            Arc::make_mut(&mut self.frame.raised_viewports).insert(overlay.node.key, self.viewport);
            self.path = overlay.ancestors;
            self.visible = overlay.visible;
            self.background = overlay.background;
            self.animated_style = overlay.animated_style;
            self.layer_order = overlay.layer_order;
            self.paint_placed_box(
                overlay.node,
                overlay.bounds,
                self.viewport,
                overlay.stream_row,
                true,
            );
        }
    }

    fn paint_content(&mut self, node: &'view Node, content: Rect, content_clip: Rect) {
        let mut flow = content;
        let mut edges = Vec::new();
        if self.styles.uses_flow_edges
            && let Kind::Row(children) | Kind::Column(children) = &node.kind
        {
            (flow, edges) = self.flow_edges(children, content);
        }
        let flow_clip = flow.intersection(content_clip);
        let fixed_origin = (!edges.is_empty()).then_some(content);
        if !self.paint_flow_scroller(node, flow, flow_clip, fixed_origin)
            && (!flow.empty()
                || matches!(node.kind, Kind::Scroll { .. })
                || self.may_raise_descendants(node))
        {
            self.paint_kind(node, flow, flow_clip, content);
        }
        if let Some(order) = self.layer_order.filter(|order| order.len() > 1) {
            edges.sort_by_cached_key(|(child, _)| self.child_layer(child, order));
        }
        for (child, slot) in edges {
            Arc::make_mut(&mut self.frame.fixed_flow_children).insert(child.key);
            self.paint_box(child, slot, content_clip);
        }
    }

    fn repaint_node(&mut self, node: &'view Node, positions: &HashMap<Key, Geometry>) {
        let Some(position) = positions.get(&node.key) else {
            return;
        };
        self.path.push(node);
        let previous_order = self.layer_order;
        self.set_child_layer_order();
        let surface = self.begin_surface(node, position.bounds, position.clip, None, false);
        let content = self.frame.content_geometry_for(*position);
        self.paint_leaf(node, content.bounds, content.clip);
        let previous = self.animated_style;
        if let Kind::Animated { id, property, .. } = &node.kind {
            self.animated_style =
                property.style(previous, self.details.timeline.value(*id, self.details.now));
        }
        if let Some(order) = self.layer_order.filter(|order| order.len() > 1) {
            let mut children = Vec::new();
            node.visit_children(|child| children.push((self.child_layer(child, order), child)));
            children.sort_by_key(|&(rank, _)| rank);
            for (_, child) in children {
                self.repaint_node(child, positions);
            }
        } else {
            node.visit_children(|child| self.repaint_node(child, positions));
        }
        if let Some(layout) = self.frame.scroll_layout(node.key) {
            let scrollbars = match &node.kind {
                Kind::Scroll { scrollbars, .. } => *scrollbars,
                _ => crate::Scrollbars::default(),
            };
            let (_, colors) =
                self.styles
                    .resolve_scrollbars(&self.path, self.details.selectors, scrollbars);
            self.paint_scrollbars(node.key, layout, &colors, content.clip);
        }
        self.animated_style = previous;
        self.end_surface(node, surface, position.bounds, position.clip, content.clip);
        self.layer_order = previous_order;
        self.path.pop();
    }

    fn begin_surface(
        &mut self,
        node: &Node,
        bounds: Rect,
        clip: Rect,
        shadow_clip: Option<Rect>,
        promoted: bool,
    ) -> SurfacePaint<'view> {
        let parent = self.background;
        let inherited = self.background.own || self.background.inherited;
        let default = self.widget_style(node);
        let tint_base = if inherited
            && node.style.is_none()
            && default.background == self.theme.text.background
        {
            Color::Default
        } else {
            node.style.unwrap_or(default).background
        };
        let surface = self
            .styles
            .surface(&self.path, self.details.selectors, tint_base);
        // Promotion paints after the ancestor opacity scopes finish.
        let opacity = if promoted {
            self.styles
                .raised_opacity(&self.path, self.details.selectors, surface.opacity)
        } else {
            surface.opacity
        };
        if let (Some(shadow), Some(parent_clip)) = (surface.shadow, shadow_clip) {
            self.frame
                .paint_shadow(bounds, parent_clip, shadow, opacity);
        }
        let opacity = self.frame.begin_opacity(clip, opacity);
        let edge_backdrop = (!clip.empty()
            && !self.frame.paint_effects.hidden
            && surface
                .border
                .into_iter()
                .chain(surface.outline)
                .flatten()
                .any(|edge| edge.kind.uses_outer_background()))
        .then(|| self.frame.edge_backdrop(bounds, clip));
        let edge_symbols = if surface.border_merge.is_some()
            && !clip.empty()
            && surface.border.iter().any(Option::is_some)
            && !self.frame.paint_effects.hidden
        {
            self.frame.edge_symbols(bounds, clip)
        } else {
            HashMap::new()
        };
        self.background = ContentPaint {
            inherited,
            own: surface.paints_background(),
            text_opacity: surface.text_opacity,
        };
        if self.background.own {
            self.frame
                .transform_surface(clip, surface.clears_glyphs(), |style| {
                    surface.background(style)
                });
        }
        SurfacePaint {
            style: surface,
            opacity,
            parent,
            edge_backdrop,
            edge_symbols,
        }
    }

    fn end_surface(
        &mut self,
        node: &Node,
        paint: SurfacePaint<'_>,
        bounds: Rect,
        clip: Rect,
        content_clip: Rect,
    ) {
        if !self.frame.paint_effects.hidden {
            self.paint_decorations(node, &paint, bounds, clip, content_clip);
        }
        self.frame.finish_opacity(clip, paint.opacity);
        self.background = paint.parent;
    }

    fn paint_decorations(
        &mut self,
        node: &Node,
        paint: &SurfacePaint<'_>,
        bounds: Rect,
        clip: Rect,
        content_clip: Rect,
    ) {
        let surface = paint.style;
        if let Some(keyline) = surface.keyline {
            self.paint_keyline(node, content_clip, keyline);
        }
        if let Some(hatch) = surface.hatch {
            self.frame.paint_hatch(content_clip, hatch);
        }
        self.frame
            .paint_edges(bounds, clip, surface.outline, paint, None);
        self.frame
            .paint_edges(bounds, clip, surface.border, paint, surface.border_merge);
        let [top, right, bottom, left] = surface.border;
        let corners = [left.is_some(), right.is_some()];
        if let (Some(edge), Some(title)) = (top, &node.border_title) {
            self.frame.paint_border_caption(
                title,
                Rect {
                    height: 1,
                    ..bounds
                },
                clip,
                corners,
                (edge, surface.border_title, true),
                paint,
            );
        }
        if (bounds.height > 1 || top.is_none())
            && let (Some(edge), Some(subtitle)) = (bottom, &node.border_subtitle)
        {
            self.frame.paint_border_caption(
                subtitle,
                Rect {
                    y: bounds.bottom() - 1,
                    height: 1,
                    ..bounds
                },
                clip,
                corners,
                (edge, surface.border_subtitle, false),
                paint,
            );
        }
        if surface.paints_tint() {
            self.frame
                .transform_surface(clip, false, |style| surface.tint(style));
        }
    }

    fn paint_keyline(&mut self, node: &Node, content_clip: Rect, keyline: Keyline) {
        let clip = self
            .frame
            .scroll_layout(node.key)
            .map_or(content_clip, |scroll| {
                content_clip.intersection(scroll.viewport)
            });
        if clip.empty() {
            return;
        }
        let mut lines = None;
        node.visit_displayed_children(|child| {
            if let Some(bounds) = self.frame.arranged_bounds(child.key) {
                lines
                    .get_or_insert_with(|| KeylineGrid::new(clip))
                    .add_child(bounds);
            }
        });
        if let Some(lines) = lines {
            let style = keyline.color.foreground();
            lines.paint(keyline.weight, |x, y, glyph| {
                self.frame.write_text(x, y, clip, glyph, style);
            });
        }
    }

    fn widget_style(&self, node: &Node) -> Style {
        match node.kind {
            Kind::Button { enabled: false, .. } => self.theme.disabled_button,
            Kind::Button { .. } if Some(node.key) == self.details.selectors.focus => {
                self.theme.focused_button
            }
            Kind::Button { .. } => self.theme.button,
            _ => self.theme.text,
        }
    }

    fn glyph_style(&self, default: Style) -> PaintStyle {
        let style = self
            .styles
            .resolve(&self.path, self.details.selectors, default);
        let uses_ancestor = self.background.inherited
            && default.background == self.theme.text.background
            && self.path.last().is_some_and(|node| node.style.is_none());
        if self.background.own || uses_ancestor {
            style.on_painted_background()
        } else {
            style
        }
    }

    fn node_margin(&mut self, node: &'view Node) -> EdgeInsets {
        if !self.styles.margins_enabled() {
            return EdgeInsets::default();
        }
        self.path.push(node);
        let margin = self.styles.margin(&self.path, self.details.selectors);
        self.path.pop();
        margin
    }

    fn set_child_layer_order(&mut self) {
        if self.layer_order.is_none() {
            self.layer_order = self.styles.layer_order(&self.path, self.details.selectors);
        }
    }

    fn child_layer(&mut self, node: &'view Node, order: &[String]) -> usize {
        self.path.push(node);
        let rank = self
            .styles
            .layer_index(&self.path, self.details.selectors, order);
        self.path.pop();
        rank
    }

    fn paint_child(
        &mut self,
        node: &'view Node,
        bounds: Rect,
        clip: Rect,
        ordered: &mut Vec<LayeredChild<'view>>,
    ) {
        if let Some(order) = self.layer_order.filter(|order| order.len() > 1) {
            ordered.push((self.child_layer(node, order), node, bounds));
        } else {
            self.paint_box(node, bounds, clip);
        }
    }

    fn node_displayed(&mut self, node: &'view Node) -> bool {
        if !self.styles.uses_display {
            return true;
        }
        self.path.push(node);
        let displayed = self.styles.displayed(&self.path, self.details.selectors);
        self.path.pop();
        displayed
    }

    fn node_absolute(&mut self, node: &'view Node) -> bool {
        if !self.styles.uses_position {
            return false;
        }
        self.path.push(node);
        let absolute = self.styles.absolute(&self.path, self.details.selectors);
        self.path.pop();
        absolute
    }

    fn node_screen_overlay(&mut self, node: &'view Node) -> bool {
        if !self.styles.uses_screen_overlays {
            return false;
        }
        self.path.push(node);
        let raised = self
            .styles
            .screen_overlay(&self.path, self.details.selectors);
        self.path.pop();
        raised
    }

    fn node_flow_edge(&mut self, node: &'view Node) -> Option<FlowEdge> {
        if !self.styles.uses_flow_edges || self.node_screen_overlay(node) {
            return None;
        }
        self.path.push(node);
        let edge = self.styles.flow_edge(&self.path, self.details.selectors);
        self.path.pop();
        edge
    }

    fn flow_edges(
        &mut self,
        children: impl IntoIterator<Item = &'view Node>,
        bounds: Rect,
    ) -> (Rect, Vec<(&'view Node, Rect)>) {
        let mut remaining = bounds;
        let mut splits = Vec::new();
        let mut docks = Vec::new();
        for child in children {
            if !self.node_displayed(child) {
                continue;
            }
            match self.node_flow_edge(child) {
                Some(FlowEdge::Split(edge)) => {
                    let (size, margin) = self.edge_size(child, edge, bounds);
                    let length = edge_length(edge, size);
                    let slot = take_dock(&mut remaining, edge, length);
                    splits.push((child, margin.content_bounds(slot)));
                }
                Some(FlowEdge::Dock(edge)) => docks.push((child, edge)),
                None => {}
            }
        }
        let mut reserved = EdgeInsets::default();
        for (child, edge) in docks {
            let (size, margin) = self.edge_size(child, edge, remaining);
            let mut area = remaining;
            let slot = take_dock(&mut area, edge, edge_length(edge, size));
            let slot = Rect {
                width: slot.width.min(size.columns),
                height: slot.height.min(size.rows),
                ..slot
            };
            let length = i32::from(edge_length(edge, Size::new(slot.width, slot.height)));
            let side = match edge {
                Edge::Top => &mut reserved.top,
                Edge::Right => &mut reserved.right,
                Edge::Bottom => &mut reserved.bottom,
                Edge::Left => &mut reserved.left,
            };
            *side = (*side).max(length);
            splits.push((child, margin.content_bounds(slot)));
        }
        (reserved.content_bounds(remaining), splits)
    }

    fn flow_layers(&mut self, node: &'view Node) -> Option<Vec<Vec<&'view Node>>> {
        let (children, _) = flow_children(node)?;
        let order = self
            .layer_order
            .or_else(|| self.styles.layer_order(&self.path, self.details.selectors))
            .filter(|order| order.len() > 1)?;
        let explicit = node.item_grid.is_some()
            || self
                .styles
                .layout(&self.path, self.details.selectors)
                .is_some();
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        let mut has_edges = false;
        for child in children {
            if self.node_displayed(child) {
                has_edges |= self.node_flow_edge(child).is_some();
                groups
                    .entry(self.child_layer(child, order))
                    .or_default()
                    .push(child);
            }
        }
        (groups.len() > 1 && (explicit || has_edges)).then(|| groups.into_values().collect())
    }

    fn arrange_flow_layers(
        &mut self,
        node: &'view Node,
        groups: &[Vec<&'view Node>],
        bounds: Rect,
        natural: [bool; 2],
        fill: bool,
    ) -> (Vec<ArrangedLayer<'view>>, Size) {
        let grid_style = self.styles.grid(&self.path, self.details.selectors);
        let authored_horizontal = matches!(node.kind, Kind::Row(_));
        let horizontal = self
            .styled_flow(node)
            .map_or(authored_horizontal, |(_, row)| row);
        let mut extent = Size::new(0, 0);
        let mut layers = Vec::new();
        for members in groups {
            let (viewport, edges) = self.flow_edges(members.iter().copied(), bounds);
            let grid_style = match node.item_grid {
                Some(item) => {
                    Some(self.item_grid_style(item, members.iter().copied(), viewport.width))
                }
                None => grid_style,
            };
            let flow = if let Some(style) = grid_style {
                let grid = self.grid_members(style, members.iter().copied());
                let columns = self.grid_columns(
                    &grid,
                    viewport,
                    (fill || !natural[0]).then_some(viewport.width),
                );
                let intrinsic_rows = natural[1]
                    || (grid.style.row_tracks.is_empty()
                        && (grid.style.item.is_some() || self.grid_has_intrinsic_height()));
                let rows = self.grid_rows(
                    &grid,
                    viewport,
                    &columns,
                    (!intrinsic_rows).then_some(viewport.height),
                );
                let rows = if fill
                    && intrinsic_rows
                    && !grid.style.row_tracks.is_empty()
                    && rows.extent() < viewport.height
                {
                    self.grid_rows(&grid, viewport, &columns, Some(viewport.height))
                } else {
                    rows
                };
                ArrangedFlow::Grid {
                    grid,
                    columns,
                    rows,
                }
            } else {
                ArrangedFlow::Linear(self.sized_flow(
                    members.iter().copied(),
                    viewport,
                    horizontal,
                    natural,
                    fill,
                ))
            };
            let mut size = flow.extent();
            if natural[0]
                && !fill
                && let ArrangedFlow::Grid { grid, .. } = &flow
            {
                size.columns = self.intrinsic_grid_width(grid, viewport, size.columns);
            }
            extent.columns = extent
                .columns
                .max(size.columns.saturating_add(bounds.width - viewport.width));
            extent.rows = extent
                .rows
                .max(size.rows.saturating_add(bounds.height - viewport.height));
            layers.push(ArrangedLayer {
                viewport,
                edges,
                flow,
            });
        }
        (layers, extent)
    }

    fn paint_flow_layers(
        &mut self,
        node: &'view Node,
        groups: &[Vec<&'view Node>],
        bounds: Rect,
        clip: Rect,
    ) {
        let (settings, colors) = self.styles.resolve_scrollbars(
            &self.path,
            self.details.selectors,
            crate::Scrollbars::default(),
        );
        let natural = settings.configured;
        let mut scroll = None;
        let layers = if natural == [false; 2] {
            self.arrange_flow_layers(node, groups, bounds, natural, true)
                .0
        } else {
            let (x, y) = node.flow_scroll;
            let mut size = Size::new(0, 0);
            loop {
                let layout = crate::scroll::ScrollLayout::new(bounds, size, x, y, settings);
                let (layers, needed) =
                    self.arrange_flow_layers(node, groups, layout.viewport, natural, true);
                if natural[0] {
                    size.columns = size.columns.max(needed.columns);
                }
                if natural[1] {
                    size.rows = size.rows.max(needed.rows);
                }
                let fitted = crate::scroll::ScrollLayout::new(bounds, size, x, y, settings);
                if fitted.viewport == layout.viewport {
                    Arc::make_mut(&mut self.frame.scroll_regions).push((node.key, fitted));
                    scroll = Some(fitted);
                    break layers;
                }
            }
        };
        for layer in layers {
            let mut origin = layer.viewport;
            if let Some(layout) = scroll {
                let viewports = Arc::make_mut(&mut self.frame.layer_viewports);
                for child in layer.flow.children() {
                    viewports.insert(child.key, layer.viewport);
                }
                origin.x -= i32::from(layout.state.x);
                origin.y -= i32::from(layout.state.y);
            }
            let flow_clip = clip.intersection(layer.viewport);
            if !flow_clip.empty() || self.styles.uses_screen_overlays {
                match layer.flow {
                    ArrangedFlow::Linear(flow) => {
                        self.paint_sized_flow(flow, origin, flow_clip, bounds)
                    }
                    ArrangedFlow::Grid {
                        grid,
                        columns,
                        rows,
                    } => self.paint_stylesheet_grid(
                        grid,
                        (&columns, &rows),
                        origin,
                        flow_clip,
                        bounds,
                    ),
                }
            }
            let edge_clip = scroll.map_or(clip, |layout| clip.intersection(layout.viewport));
            for (child, slot) in layer.edges {
                Arc::make_mut(&mut self.frame.fixed_flow_children).insert(child.key);
                self.paint_box(child, slot, edge_clip);
            }
        }
        if let Some(layout) = scroll {
            self.paint_scrollbars(node.key, layout, &colors, clip);
        }
    }

    fn edge_size(&mut self, node: &'view Node, edge: Edge, parent: Rect) -> (Size, EdgeInsets) {
        let margin = self.node_margin(node);
        let available = margin.content_bounds(parent);
        let [width, height] = self.box_axes(node, available);
        let horizontal = matches!(edge, Edge::Top | Edge::Bottom);
        let width = width.resolve(horizontal.then_some(available.width), || {
            self.intrinsic_box_columns(node)
        });
        let height = height.resolve((!horizontal).then_some(available.height), || {
            self.desired_box_rows(node, width)
        });
        (
            Size::new(
                extent(i32::from(width) + margin.left + margin.right),
                extent(i32::from(height) + margin.vertical()),
            ),
            margin,
        )
    }

    fn box_axes(&mut self, node: &'view Node, bounds: Rect) -> [BoxAxis; 2] {
        self.path.push(node);
        let axes =
            self.styles
                .box_dimensions(&self.path, self.details.selectors, bounds, self.frame.size);
        self.path.pop();
        axes
    }

    fn fit_grid_or_dock_slot(&mut self, node: &'view Node, slot: Rect) -> Rect {
        let mut content = self.node_margin(node).content_bounds(slot);
        if self.styles.uses_box_dimensions {
            let [width, height] = self.box_axes(node, content);
            content.width = width
                .resolve(Some(content.width), || self.intrinsic_box_columns(node))
                .min(content.width);
            content.height = height
                .resolve(Some(content.height), || {
                    self.desired_box_rows(node, content.width)
                })
                .min(content.height);
        }
        content
    }

    /// Fit an item grid child to its cell. A stretched child takes the cell's
    /// height, and an unstretched child keeps its own height, cropped to the
    /// cell, as Textual's grid layout does.
    fn fit_item_grid_slot(&mut self, node: &'view Node, slot: Rect, stretch: bool) -> Rect {
        let mut content = self.fit_grid_or_dock_slot(node, slot);
        let cell = self.node_margin(node).content_bounds(slot);
        content.height = if stretch {
            cell.height
        } else {
            let [_, height] = self.box_axes(
                node,
                Rect {
                    width: content.width,
                    ..cell
                },
            );
            height
                .resolve(None, || self.desired_box_rows(node, content.width))
                .min(cell.height)
        };
        content
    }

    fn absolute_flow_box(&mut self, node: &'view Node, parent: Rect) -> Rect {
        let mut bounds = self.node_margin(node).content_bounds(parent);
        let height = if self.styles.uses_box_dimensions {
            let [width, height] = self.box_axes(node, bounds);
            bounds.width = self.flow_width(node, width, bounds.width, false);
            height.resolve(None, || self.desired_box_rows(node, bounds.width))
        } else {
            self.desired_box_rows(node, bounds.width)
        };
        bounds.height = if self.node_screen_overlay(node) {
            height
        } else {
            height.min(bounds.height)
        };
        bounds
    }

    fn flow_uses_styles(&self) -> bool {
        self.styles.margins_enabled()
            || self.styles.uses_display
            || self.styles.uses_position
            || self.styles.uses_flow_edges
    }

    fn styled_flow(&self, node: &'view Node) -> Option<(&'view [Node], bool)> {
        let (children, authored_horizontal) = flow_children(node)?;
        match self.styles.layout(&self.path, self.details.selectors) {
            Some(LayoutKind::Horizontal) => Some((children, true)),
            Some(LayoutKind::Vertical | LayoutKind::Stream) => Some((children, false)),
            Some(LayoutKind::Grid) => None,
            None => (self.styles.uses_box_dimensions
                || self.has_screen_overlay_child(children)
                || self
                    .styles
                    .alignment(&self.path, self.details.selectors, false)
                    != [AxisAlignment::Start; 2])
                .then_some((children, authored_horizontal)),
        }
    }

    fn has_screen_overlay_child(&self, children: &'view [Node]) -> bool {
        self.styles.uses_screen_overlays && {
            let mut path = self.path.clone();
            children.iter().any(|child| {
                path.push(child);
                let overlay = self.styles.displayed(&path, self.details.selectors)
                    && self.styles.screen_overlay(&path, self.details.selectors);
                path.pop();
                overlay
            })
        }
    }

    fn sized_flow(
        &mut self,
        children: impl IntoIterator<Item = &'view Node>,
        bounds: Rect,
        horizontal: bool,
        natural: [bool; 2],
        fill_main: bool,
    ) -> SizedFlow<'view> {
        if self.is_stream() {
            return self.stream_flow(children, bounds.width);
        }
        let mut items = Vec::new();
        let mut lengths = Vec::new();
        let mut margin_space = 0i32;
        let mut trailing = None;
        let main_natural = natural[usize::from(!horizontal)];
        let intrinsic_width = natural[0] && !fill_main;
        let mut greedy_width = false;
        let children: Vec<_> = children.into_iter().collect();
        for &child in &children {
            if !self.node_displayed(child)
                || self.node_screen_overlay(child)
                || self.node_absolute(child)
                || self.node_flow_edge(child).is_some()
            {
                continue;
            }
            let margin = self.node_margin(child);
            let available = margin.content_bounds(bounds);
            let [width, height] = self.box_axes(child, available);
            greedy_width |= intrinsic_width && width.greedy_width();
            let gap = trailing.map_or(leading_margin(margin, horizontal), |previous: i32| {
                previous.max(leading_margin(margin, horizontal))
            });
            trailing = Some(trailing_margin(margin, horizontal));
            margin_space = margin_space.saturating_add(gap);
            let known_width = (!horizontal).then(|| {
                if intrinsic_width && width.optimal_width() {
                    width.measure_track(|| self.intrinsic_box_columns(child))
                } else {
                    self.flow_width(child, width, available.width, natural[0])
                }
            });
            let (main, flex_default) = if horizontal {
                (width, Some(1.0))
            } else {
                (height, None)
            };
            let mut measure = || match known_width {
                Some(width) => self.desired_box_rows(child, width),
                None => self.intrinsic_box_columns(child),
            };
            let fitted = !main_natural || fill_main;
            let length = match main.fraction(flex_default) {
                Some(weight) if fitted => {
                    let (min, max) = main.flow_limits();
                    let intrinsic_min = if main_natural && weight > 0.0 {
                        measure()
                    } else {
                        0
                    };
                    FlowLength::Flexible {
                        weight,
                        min,
                        max,
                        intrinsic_min,
                        extra: main.fraction_insets,
                    }
                }
                Some(0.0) => FlowLength::Fixed(main.flow_fixed(fitted, || main.fraction_insets)),
                _ => FlowLength::Fixed(main.flow_fixed(fitted, measure)),
            };
            lengths.push(length);
            items.push((child, available, margin, gap, height, known_width));
        }
        let capacity = if horizontal {
            bounds.width
        } else {
            bounds.height
        };
        let room = extent(
            i32::from(capacity)
                .saturating_sub(margin_space)
                .saturating_sub(trailing.unwrap_or(0)),
        );
        let sizes = resolve_flow_lengths(&lengths, room);
        let mut main_offset = 0i32;
        let mut cross_extent = 0u16;
        let slots = items
            .into_iter()
            .zip(sizes)
            .map(
                |((child, available, margin, gap, height, known_width), length)| {
                    main_offset = main_offset.saturating_add(gap);
                    let slot = if let Some(width) = known_width {
                        cross_extent =
                            cross_extent.max(extent(i32::from(width) + margin.left + margin.right));
                        Rect::new(margin.left, main_offset, width, length)
                    } else {
                        let height = height
                            .resolve((!natural[1]).then_some(available.height), || {
                                self.desired_box_rows(child, length)
                            });
                        cross_extent =
                            cross_extent.max(extent(i32::from(height) + margin.vertical()));
                        Rect::new(main_offset, margin.top, length, height)
                    };
                    main_offset = main_offset.saturating_add(i32::from(length));
                    (child, slot)
                },
            )
            .collect();
        let main_extent = extent(main_offset.saturating_add(trailing.unwrap_or(0)));
        let mut extent = if horizontal {
            Size::new(main_extent, cross_extent)
        } else {
            Size::new(cross_extent, main_extent)
        };
        if greedy_width {
            extent.columns = extent.columns.max(bounds.width);
        }
        SizedFlow {
            children,
            slots,
            extent,
        }
    }

    fn is_stream(&self) -> bool {
        self.styles.layout(&self.path, self.details.selectors) == Some(LayoutKind::Stream)
    }

    fn stream_flow(
        &mut self,
        children: impl IntoIterator<Item = &'view Node>,
        width: u16,
    ) -> SizedFlow<'view> {
        let children: Vec<_> = children
            .into_iter()
            .filter(|child| self.node_displayed(child) && self.node_flow_edge(child).is_none())
            .collect();
        let cache = self.details.stream_cache;
        let owner = self
            .path
            .last()
            .and_then(|node| self.details.selectors.components.get(node.key));
        if let Some(owner) = owner {
            Arc::make_mut(&mut self.frame.stream_owners).insert(owner.id.key);
        }
        let layer = owner.map(|owner| {
            let order = self
                .layer_order
                .or_else(|| self.styles.layer_order(&self.path, self.details.selectors));
            let rank = match (order, children.first()) {
                (Some(order), Some(child)) => self.child_layer(child, order),
                _ => 0,
            };
            (owner.id, rank)
        });
        let cache = cache.zip(layer);
        let previous = cache.map_or_else(Vec::new, |(cache, layer)| {
            cache.borrow_mut().take(layer, self.frame.size, width)
        });
        let mut previous = previous.into_iter();
        let mut prefix = Vec::new();
        let mut reuse = cache.is_some();
        let mut cache_suffix = reuse;
        let mut slots = Vec::new();
        let mut bottom = 0i32;
        let mut trailing = None;
        for &child in &children {
            if self.node_screen_overlay(child) {
                continue;
            }
            let signature = cache_suffix
                .then(|| self.stream_row_signature(child))
                .flatten();
            cache_suffix = signature.is_some();
            if reuse
                && let Some(row) = previous.next()
                && signature.as_ref() == Some(&row.layout)
                && *child == row.node
            {
                bottom = row.slot.bottom();
                trailing = Some(row.margin_bottom);
                slots.push((child, row.slot));
                prefix.push(row);
                #[cfg(test)]
                if let Some((cache, _)) = cache {
                    cache.borrow_mut().reused += 1;
                }
                continue;
            }
            reuse = false;
            let margin = self.node_margin(child);
            let child_width = margin.content_width(width);
            let gap = trailing.map_or(margin.top, |previous: i32| previous.max(margin.top));
            let top = bottom.saturating_add(gap);
            self.path.push(child);
            let (min, max) = self
                .styles
                .stream_height_limits(&self.path, self.details.selectors);
            self.path.pop();
            let height = self.desired_box_rows(child, child_width).max(min).min(max);
            let slot = Rect::new(margin.left, top, child_width, height);
            slots.push((child, slot));
            if let Some(layout) = signature {
                prefix.push(StreamRow {
                    node: child.clone(),
                    layout,
                    slot,
                    margin_bottom: margin.bottom,
                });
            }
            bottom = slot.bottom();
            trailing = Some(margin.bottom);
        }
        if let Some((cache, layer)) = cache {
            cache.borrow_mut().save(layer, width, prefix);
        }
        SizedFlow {
            children,
            slots,
            extent: Size::new(width, extent(bottom.saturating_add(trailing.unwrap_or(0)))),
        }
    }

    fn stream_row_signature(&mut self, child: &'view Node) -> Option<Vec<(usize, usize)>> {
        let mut signature = Vec::new();
        for end in 1..=self.path.len() {
            self.styles.stream_layout_signature(
                &self.path[..end],
                self.details.selectors,
                &mut signature,
            );
        }
        self.record_stream_row_signature(child, &mut signature)
            .then_some(signature)
    }

    fn record_stream_row_signature(
        &mut self,
        node: &'view Node,
        signature: &mut Vec<(usize, usize)>,
    ) -> bool {
        // These nodes can measure external content or clock state outside the view.
        if matches!(
            node.kind,
            Kind::Animated { .. } | Kind::Header(_) | Kind::Footer(_) | Kind::Chrome(_)
        ) {
            return false;
        }
        self.path.push(node);
        self.styles
            .stream_layout_signature(&self.path, self.details.selectors, signature);
        let mut stable = true;
        node.visit_children(|child| {
            stable = stable && self.record_stream_row_signature(child, signature);
        });
        self.path.pop();
        stable
    }

    fn flow_width(
        &mut self,
        child: &'view Node,
        width: BoxAxis,
        available: u16,
        natural: bool,
    ) -> u16 {
        width.resolve(
            (!natural || width.fraction(None).is_some()).then_some(available),
            || self.intrinsic_box_columns(child),
        )
    }

    fn row_slots(
        &mut self,
        children: &'view [Node],
        width: u16,
    ) -> Vec<(&'view Node, i32, u16, EdgeInsets)> {
        let mut slots = Vec::new();
        for child in children {
            if self.node_displayed(child)
                && !self.node_absolute(child)
                && self.node_flow_edge(child).is_none()
            {
                slots.push((child, self.node_margin(child)));
            }
        }
        let Some((_, first)) = slots.first() else {
            return Vec::new();
        };
        let gaps = std::iter::once(first.left).chain(
            slots
                .windows(2)
                .map(|pair| pair[0].1.right.max(pair[1].1.left)),
        );
        let space = gaps.clone().fold(
            slots.last().map_or(0, |(_, margin)| margin.right),
            i32::saturating_add,
        );
        let available = usize::from(extent(i32::from(width).saturating_sub(space)));
        let (base, remainder) = (available / slots.len(), available % slots.len());
        let mut x = 0i32;
        gaps.zip(slots.iter().copied())
            .enumerate()
            .map(|(index, (gap, (child, margin)))| {
                let width = (base + usize::from(index < remainder)) as u16;
                x = x.saturating_add(gap);
                let start = x;
                x = x.saturating_add(i32::from(width));
                (child, start, width, margin)
            })
            .collect()
    }

    fn desired_rows(&mut self, node: &'view Node, width: u16) -> u16 {
        if !self.node_displayed(node) {
            return 0;
        }
        let margin = self.node_margin(node);
        let rows = self.desired_box_rows(node, margin.content_width(width));
        extent(i32::from(rows) + margin.vertical())
    }

    fn desired_box_rows(&mut self, node: &'view Node, width: u16) -> u16 {
        self.path.push(node);
        let insets = self
            .styles
            .content_insets(&self.path, self.details.selectors);
        let rows = self.desired_content_rows(node, insets.content_width(width));
        self.path.pop();
        extent(i32::from(rows) + insets.vertical())
    }

    fn desired_content_rows(&mut self, node: &'view Node, width: u16) -> u16 {
        if let Some(groups) = self.flow_layers(node) {
            let bounds = Rect::new(0, 0, width, self.frame.size.rows);
            return self
                .arrange_flow_layers(node, &groups, bounds, [false, true], false)
                .1
                .rows;
        }
        if self.styles.uses_flow_edges
            && let Kind::Row(children) | Kind::Column(children) = &node.kind
        {
            // Measure the flow after reserving vertical edge strips and narrowing it for side strips.
            let bounds = Rect::new(0, 0, width, self.frame.size.rows);
            let (flow, _) = self.flow_edges(children, bounds);
            return self
                .desired_flow_rows(node, flow.width)
                .saturating_add(bounds.height - flow.height);
        }
        self.desired_flow_rows(node, width)
    }

    fn desired_flow_rows(&mut self, node: &'view Node, width: u16) -> u16 {
        if let Some(grid) = self.stylesheet_grid(node, width) {
            let bounds = Rect::new(0, 0, width, self.frame.size.rows);
            let columns = self.grid_columns(&grid, bounds, Some(width));
            return self.grid_rows(&grid, bounds, &columns, None).extent();
        }
        if let Some((children, horizontal)) = self.styled_flow(node) {
            let bounds = Rect::new(0, 0, width, self.frame.size.rows);
            return self
                .sized_flow(children, bounds, horizontal, [false, true], false)
                .extent
                .rows;
        }
        let styled_rows = match &node.kind {
            Kind::Row(children) if self.flow_uses_styles() => {
                let slots = self.row_slots(children, width);
                Some(
                    slots
                        .into_iter()
                        .filter(|&(_, _, width, _)| width != 0)
                        .map(|(child, _, width, margin)| {
                            extent(
                                i32::from(self.desired_box_rows(child, width)) + margin.vertical(),
                            )
                        })
                        .max()
                        .unwrap_or(0),
                )
            }
            Kind::Column(children) if self.flow_uses_styles() => {
                let mut height = 0i32;
                let mut previous = None;
                for child in children {
                    if !self.node_displayed(child)
                        || self.node_absolute(child)
                        || self.node_flow_edge(child).is_some()
                    {
                        continue;
                    }
                    let margin = self.node_margin(child);
                    height = height.saturating_add(
                        previous.map_or(margin.top, |bottom: i32| bottom.max(margin.top)),
                    );
                    height = height.saturating_add(i32::from(
                        self.desired_box_rows(child, margin.content_width(width)),
                    ));
                    previous = Some(margin.bottom);
                }
                Some(extent(height.saturating_add(previous.unwrap_or(0))))
            }
            Kind::RichText(text) => self
                .attributed_text_flow(text)
                .map(|flow| text.desired_rows(flow.width(width), Some(flow.flow))),
            Kind::Button {
                styled: Some(label),
                ..
            } => {
                let flow = self.text_flow(crate::TextAlign::Start, crate::TextOverflow::Clip);
                if flow.is_some() || self.content_alignment() != [AxisAlignment::Start; 2] {
                    let text = (**label)
                        .clone()
                        .with_flow(crate::TextAlign::Start, crate::TextOverflow::Clip);
                    Some(match flow {
                        Some(flow) => text.total_rows(flow.width(width), Some(flow.flow)),
                        None => text.total_rows(width, None),
                    })
                } else {
                    None
                }
            }
            Kind::Label(text) | Kind::Button { text, .. } => {
                let flow = self.text_flow(crate::TextAlign::Start, crate::TextOverflow::Clip);
                if flow.is_some() || self.content_alignment() != [AxisAlignment::Start; 2] {
                    let text = crate::RichText {
                        overflow: crate::TextOverflow::Clip,
                        ..crate::RichText::plain(text)
                    };
                    Some(match flow {
                        Some(flow) => text.total_rows(flow.width(width), Some(flow.flow)),
                        None => text.total_rows(width, None),
                    })
                } else {
                    None
                }
            }
            _ => None,
        };
        styled_rows.unwrap_or_else(|| {
            node.desired_rows(width, |child, width| self.desired_rows(child, width))
        })
    }

    fn intrinsic_columns(&mut self, node: &'view Node) -> u16 {
        if !self.node_displayed(node) || self.node_absolute(node) {
            return 0;
        }
        let margin = self.node_margin(node);
        extent(i32::from(self.intrinsic_box_columns(node)) + margin.left + margin.right)
    }

    fn intrinsic_box_columns(&mut self, node: &'view Node) -> u16 {
        self.path.push(node);
        let insets = self
            .styles
            .content_insets(&self.path, self.details.selectors);
        let needed = self.intrinsic_content_columns(node);
        self.path.pop();
        extent(i32::from(needed) + insets.left + insets.right)
    }

    fn intrinsic_content_columns(&mut self, node: &'view Node) -> u16 {
        if let Some(groups) = self.flow_layers(node) {
            let viewport = self.frame.size;
            let bounds = Rect::new(0, 0, viewport.columns, viewport.rows);
            return self
                .arrange_flow_layers(node, &groups, bounds, [true; 2], false)
                .1
                .columns;
        }
        if let Some(grid) = self.stylesheet_grid(node, self.frame.size.columns) {
            let size = self.frame.size;
            let bounds = Rect::new(0, 0, size.columns, size.rows);
            let columns = self.grid_columns(&grid, bounds, None).extent();
            return self.intrinsic_grid_width(&grid, bounds, columns);
        }
        if let Some((children, horizontal)) = self.styled_flow(node) {
            let size = self.frame.size;
            let bounds = Rect::new(0, 0, size.columns, size.rows);
            return self
                .sized_flow(children, bounds, horizontal, [true, true], false)
                .extent
                .columns;
        }
        match &node.kind {
            Kind::Button {
                styled: Some(label),
                ..
            } => self.text_intrinsic_width(
                span_columns(&label.as_text().spans),
                crate::TextAlign::Start,
                crate::TextOverflow::Clip,
            ),
            Kind::Label(text) | Kind::Button { text, .. } => self.text_intrinsic_width(
                text_columns(text),
                crate::TextAlign::Start,
                crate::TextOverflow::Clip,
            ),
            Kind::RichText(text) => {
                let text = text.as_text();
                self.text_intrinsic_width(span_columns(&text.spans), text.align, text.overflow)
            }
            Kind::Widget(crate::Widget::Markdown(view)) => self.text_intrinsic_width(
                view.intrinsic_columns(),
                crate::TextAlign::Start,
                crate::TextOverflow::Wrap,
            ),
            Kind::LineGauge(_) | Kind::ProgressBar(_) => 0,
            Kind::Sparkline(plot) => plot.columns,
            Kind::ChartPresentation(_) | Kind::PieChart(_) => 0,
            Kind::CellPlot(plot) => plot.intrinsic_columns(),
            Kind::BigText(text) => text.columns(),
            Kind::Widget(widget) | Kind::MarkedChart { widget, .. } => widget.intrinsic_columns(),
            Kind::Chrome(chrome) => self.intrinsic_chrome_columns(chrome),
            Kind::Header(header) => {
                self.frame.chrome_measurements.header = true;
                span_columns(
                    &header
                        .display(self.details.title, self.details.subtitle, false)
                        .as_text()
                        .spans,
                )
                .saturating_add(header.clock_columns())
            }
            Kind::Footer(footer) => {
                self.frame.chrome_measurements.hints = true;
                let (text, palette) = footer.display(self.details.hints);
                let columns = span_columns(&text.as_text().spans);
                let pinned = palette
                    .as_ref()
                    .map_or(0, |text| span_columns(&text.as_text().spans));
                let separator = if columns > 0 && pinned > 0 { 2 } else { 0 };
                columns.saturating_add(pinned).saturating_add(separator)
            }
            Kind::Row(children) => {
                let mut count = 0u16;
                let mut widest = 0;
                let mut space = 0i32;
                let mut previous = None;
                for child in children {
                    if self.node_displayed(child)
                        && !self.node_absolute(child)
                        && self.node_flow_edge(child).is_none()
                    {
                        let margin = self.node_margin(child);
                        space = space.saturating_add(
                            previous.map_or(margin.left, |right: i32| right.max(margin.left)),
                        );
                        count = count.saturating_add(1);
                        widest = widest.max(self.intrinsic_box_columns(child));
                        previous = Some(margin.right);
                    }
                }
                extent(
                    i32::from(widest.saturating_mul(count))
                        .saturating_add(space)
                        .saturating_add(previous.unwrap_or(0)),
                )
            }
            Kind::Column(children) => children
                .iter()
                .filter_map(|child| {
                    if self.node_flow_edge(child).is_none() {
                        Some(self.intrinsic_columns(child))
                    } else {
                        None
                    }
                })
                .max()
                .unwrap_or(0),
            Kind::Buffer(buffer) => buffer.size().columns,
            Kind::Immediate { size, .. } => size.columns,
            Kind::Custom(custom) => custom.intrinsic_columns(),
            Kind::Drawing(drawing) => drawing.columns,
            Kind::Image(image) => image.intrinsic_columns(),
            Kind::Canvas(commands) => commands
                .iter()
                .map(|command| {
                    extent(i32::from(command.x) + i32::from(text_columns(&command.text)))
                })
                .max()
                .unwrap_or(0),
            Kind::Animated { child, .. } => self.intrinsic_columns(child),
            Kind::List(list) => list
                .items
                .iter()
                .map(|item| self.intrinsic_columns(&item.node))
                .max()
                .unwrap_or(0),
            Kind::Split(split) => {
                let mut widths = Vec::new();
                for (pane, collapsed) in split.panes.iter().zip(&split.collapsed) {
                    if !collapsed {
                        widths.push(self.intrinsic_columns(&pane.node));
                    }
                }
                match split.orientation {
                    crate::SplitOrientation::Horizontal => widths.into_iter().fold(
                        u16::try_from(split.dividers()).unwrap_or(u16::MAX),
                        u16::saturating_add,
                    ),
                    crate::SplitOrientation::Vertical => widths.into_iter().max().unwrap_or(0),
                }
            }
            Kind::Panes(panes) => {
                let header = span_columns(&panes.header(false).as_text().spans);
                let child = panes
                    .child()
                    .map_or(0, |child| self.intrinsic_columns(child));
                header.max(child)
            }
            _ => 0,
        }
    }

    fn intrinsic_chrome_columns(&mut self, chrome: &crate::Chrome) -> u16 {
        use crate::Chrome;

        match chrome {
            Chrome::Header => {
                self.frame.chrome_measurements.header = true;
            }
            Chrome::Footer
            | Chrome::KeyPanel { .. }
            | Chrome::HelpPanel { .. }
            | Chrome::BindingTable { .. } => {
                self.frame.chrome_measurements.hints = true;
            }
            _ => {}
        }
        if let Chrome::BindingTable { help, .. } = chrome {
            let width = crate::chrome::binding_table_columns(self.details.binding_table);
            return match self.details.contextual_help.filter(|_| *help) {
                Some(source) => width.max(span_columns(
                    &crate::MarkdownDocument::parse(source).text().spans,
                )),
                None => width,
            };
        }
        let width = span_columns(
            &chrome
                .display(
                    0,
                    self.details.title,
                    self.details.subtitle,
                    self.details.hints,
                )
                .spans,
        );
        if let Chrome::HelpPanel { .. } = chrome
            && let Some(source) = self.details.contextual_help
        {
            let help = crate::MarkdownDocument::parse(source);
            return width.max(span_columns(&help.text().spans));
        }
        width
    }

    fn paint_flow_scroller(
        &mut self,
        node: &'view Node,
        bounds: Rect,
        clip: Rect,
        fixed_origin: Option<Rect>,
    ) -> bool {
        if !self.styles.uses_overflow || !matches!(node.kind, Kind::Column(_) | Kind::Row(_)) {
            return false;
        }
        let (settings, colors) = self.styles.resolve_scrollbars(
            &self.path,
            self.details.selectors,
            crate::Scrollbars::default(),
        );
        let [horizontal, vertical] = settings.configured;
        if !horizontal && !vertical {
            return false;
        }
        if let Some(mut grid) = self.stylesheet_grid(node, bounds.width) {
            let (x, y) = node.flow_scroll;
            let mut size = Size::new(0, 0);
            let (layout, columns, rows) = loop {
                let layout = crate::scroll::ScrollLayout::new(bounds, size, x, y, settings);
                let viewport = layout.viewport;
                if node.item_grid.is_some() {
                    grid = self.stylesheet_grid(node, viewport.width).unwrap_or(grid);
                }
                let columns = self.grid_columns(&grid, viewport, Some(viewport.width));
                let rows = if vertical {
                    let natural = self.grid_rows(&grid, viewport, &columns, None);
                    if grid.style.row_tracks.is_empty() || natural.extent() >= viewport.height {
                        natural
                    } else {
                        self.grid_rows(&grid, viewport, &columns, Some(viewport.height))
                    }
                } else {
                    self.grid_rows(&grid, viewport, &columns, Some(viewport.height))
                };
                size = Size::new(
                    if horizontal {
                        size.columns.max(columns.extent())
                    } else {
                        0
                    },
                    if vertical {
                        size.rows.max(rows.extent())
                    } else {
                        0
                    },
                );
                let fitted = crate::scroll::ScrollLayout::new(bounds, size, x, y, settings);
                if fitted.viewport == viewport {
                    break (fitted, columns, rows);
                }
            };
            let viewport = layout.viewport;
            Arc::make_mut(&mut self.frame.scroll_regions).push((node.key, layout));
            if !viewport.empty() || self.may_raise_descendants(node) {
                let mut origin = viewport;
                origin.x -= i32::from(layout.state.x);
                origin.y -= i32::from(layout.state.y);
                self.paint_stylesheet_grid(
                    grid,
                    (&columns, &rows),
                    origin,
                    clip.intersection(viewport),
                    fixed_origin.unwrap_or(origin),
                );
            }
            self.paint_scrollbars(node.key, layout, &colors, clip);
            return true;
        }
        if let Some((children, row)) = self.styled_flow(node) {
            let (x, y) = node.flow_scroll;
            let mut size = Size::new(0, 0);
            let (layout, plan) = loop {
                let layout = crate::scroll::ScrollLayout::new(bounds, size, x, y, settings);
                let viewport = layout.viewport;
                let plan = self.sized_flow(children, viewport, row, [horizontal, vertical], true);
                size = Size::new(
                    if horizontal {
                        size.columns.max(plan.extent.columns)
                    } else {
                        0
                    },
                    if vertical {
                        size.rows.max(plan.extent.rows)
                    } else {
                        0
                    },
                );
                let fitted = crate::scroll::ScrollLayout::new(bounds, size, x, y, settings);
                if fitted.viewport == viewport {
                    break (fitted, plan);
                }
            };
            let viewport = layout.viewport;
            Arc::make_mut(&mut self.frame.scroll_regions).push((node.key, layout));
            if !viewport.empty() || self.may_raise_descendants(node) {
                let mut origin = viewport;
                origin.x -= i32::from(layout.state.x);
                origin.y -= i32::from(layout.state.y);
                self.paint_sized_flow(
                    plan,
                    origin,
                    clip.intersection(viewport),
                    fixed_origin.unwrap_or(origin),
                );
            }
            self.paint_scrollbars(node.key, layout, &colors, clip);
            return true;
        }
        let columns = if horizontal {
            self.intrinsic_content_columns(node)
        } else {
            0
        };
        let mut size = Size::new(columns, 0);
        let (x, y) = node.flow_scroll;
        let layout = loop {
            let layout = crate::scroll::ScrollLayout::new(bounds, size, x, y, settings);
            let width = columns.max(layout.viewport.width);
            if !vertical || layout.viewport.empty() {
                break layout;
            }
            let rows = self.desired_flow_rows(node, width);
            if rows <= size.rows {
                break layout;
            }
            size.rows = rows;
        };
        Arc::make_mut(&mut self.frame.scroll_regions).push((node.key, layout));
        let viewport = layout.viewport;
        if !viewport.empty() || self.may_raise_descendants(node) {
            let virtual_bounds = Rect::new(
                viewport.x - i32::from(layout.state.x),
                viewport.y - i32::from(layout.state.y),
                columns.max(viewport.width),
                size.rows.max(viewport.height),
            );
            self.paint_kind(
                node,
                virtual_bounds,
                clip.intersection(viewport),
                fixed_origin.unwrap_or(virtual_bounds),
            );
        }
        self.paint_scrollbars(node.key, layout, &colors, clip);
        true
    }

    fn paint_kind(&mut self, node: &'view Node, bounds: Rect, clip: Rect, absolute_bounds: Rect) {
        if let Some(grid) = self.stylesheet_grid(node, bounds.width) {
            let columns = self.grid_columns(&grid, bounds, Some(bounds.width));
            let intrinsic = grid.style.row_tracks.is_empty()
                && (grid.style.item.is_some() || self.grid_has_intrinsic_height());
            let height = (!intrinsic).then_some(bounds.height);
            let rows = self.grid_rows(&grid, bounds, &columns, height);
            self.paint_stylesheet_grid(grid, (&columns, &rows), bounds, clip, absolute_bounds);
            return;
        }
        if let Some((children, horizontal)) = self.styled_flow(node) {
            let plan = self.sized_flow(children, bounds, horizontal, [false; 2], true);
            self.paint_sized_flow(plan, bounds, clip, absolute_bounds);
            return;
        }
        let mut ordered = Vec::new();
        match &node.kind {
            Kind::Row(children) if self.flow_uses_styles() => {
                let mut slots = self
                    .row_slots(children, bounds.width)
                    .into_iter()
                    .peekable();
                for child in children {
                    if let Some((_, x, width, margin)) =
                        slots.next_if(|(candidate, _, _, _)| candidate.key == child.key)
                    {
                        let slot = Rect {
                            x: bounds.x.saturating_add(x),
                            width,
                            ..bounds
                        };
                        let vertical = EdgeInsets {
                            top: margin.top,
                            bottom: margin.bottom,
                            ..EdgeInsets::default()
                        };
                        self.paint_child(child, vertical.content_bounds(slot), clip, &mut ordered);
                    } else if self.node_displayed(child) && self.node_absolute(child) {
                        let slot = self.absolute_flow_box(child, absolute_bounds);
                        self.paint_child(child, slot, clip, &mut ordered);
                    }
                }
            }
            Kind::Row(children) if !children.is_empty() => {
                let count = children.len();
                let width = usize::from(bounds.width);
                let mut x = bounds.x;
                for (index, child) in children.iter().take(width).enumerate() {
                    let width = (width / count + usize::from(index < width % count)) as u16;
                    self.paint_child(child, Rect { x, width, ..bounds }, clip, &mut ordered);
                    x += i32::from(width);
                }
            }
            Kind::Column(children) => {
                let mut y = bounds.y;
                let mut previous = None;
                for child in children {
                    if !self.node_displayed(child) || self.node_flow_edge(child).is_some() {
                        continue;
                    }
                    if self.node_absolute(child) {
                        let slot = self.absolute_flow_box(child, absolute_bounds);
                        self.paint_child(child, slot, clip, &mut ordered);
                        continue;
                    }
                    let margin = self.node_margin(child);
                    y = y.saturating_add(
                        previous.map_or(margin.top, |bottom: i32| bottom.max(margin.top)),
                    );
                    if y >= bounds.bottom()
                        && !self.styles.margins_enabled()
                        && !self.styles.uses_position
                        && !self.styles.uses_screen_overlays
                    {
                        break;
                    }
                    let width = margin.content_width(bounds.width);
                    let desired = self.desired_box_rows(child, width);
                    let height = desired.min(extent(bounds.bottom().saturating_sub(y)));
                    self.paint_child(
                        child,
                        Rect {
                            x: bounds
                                .x
                                .saturating_add(margin.left.min(i32::from(bounds.width))),
                            y,
                            width,
                            height,
                        },
                        clip,
                        &mut ordered,
                    );
                    y = y.saturating_add(i32::from(desired));
                    previous = Some(margin.bottom);
                }
            }
            Kind::Grid(grid) => {
                let columns = Tracks::new(&grid.columns, bounds.width, grid.column_gap);
                let rows = Tracks::new(&grid.rows, bounds.height, grid.row_gap);
                for item in &grid.children {
                    let (x, width) = columns.span(item.column, item.column_span);
                    let (y, height) = rows.span(item.row, item.row_span);
                    let (x, y) = if self.node_absolute(&item.node) {
                        (0, 0)
                    } else {
                        (x, y)
                    };
                    let slot = Rect::new(bounds.x + x, bounds.y + y, width, height);
                    let slot = self.fit_grid_or_dock_slot(&item.node, slot);
                    self.paint_child(&item.node, slot, clip, &mut ordered);
                }
            }
            Kind::Dock { docks, content } => {
                let mut remaining = bounds;
                for dock in docks {
                    if !self.node_displayed(&dock.node) {
                        continue;
                    }
                    let dock_bounds = if self.node_absolute(&dock.node) {
                        let mut available = bounds;
                        let slot = take_dock(&mut available, dock.edge, dock.length);
                        Rect {
                            x: bounds.x,
                            y: bounds.y,
                            ..slot
                        }
                    } else if self.node_screen_overlay(&dock.node) {
                        let mut available = remaining;
                        take_dock(&mut available, dock.edge, dock.length)
                    } else {
                        take_dock(&mut remaining, dock.edge, dock.length)
                    };
                    let slot = self.fit_grid_or_dock_slot(&dock.node, dock_bounds);
                    self.paint_child(&dock.node, slot, clip, &mut ordered);
                }
                let body = if self.node_absolute(content) {
                    bounds
                } else {
                    remaining
                };
                let slot = self.fit_grid_or_dock_slot(content, body);
                self.paint_child(content, slot, clip, &mut ordered);
            }
            Kind::Layers { base, overlays } => {
                let slot = self.node_margin(base).content_bounds(bounds);
                self.paint_child(base, slot, clip, &mut ordered);
                for overlay in overlays {
                    let (x, y) = if self.node_absolute(&overlay.node) {
                        (0, 0)
                    } else {
                        (i32::from(overlay.x), i32::from(overlay.y))
                    };
                    let slot = self.node_margin(&overlay.node).content_bounds(Rect::new(
                        bounds.x + x,
                        bounds.y + y,
                        overlay.size.columns,
                        overlay.size.rows,
                    ));
                    self.paint_child(&overlay.node, slot, clip, &mut ordered);
                }
            }
            Kind::Scroll {
                content,
                size,
                x,
                y,
                scrollbars,
            } => {
                let (settings, colors) =
                    self.styles
                        .resolve_scrollbars(&self.path, self.details.selectors, *scrollbars);
                let layout = crate::scroll::ScrollLayout::new(bounds, *size, *x, *y, settings);
                Arc::make_mut(&mut self.frame.scroll_regions).push((node.key, layout));
                let viewport = layout.viewport;
                self.paint(
                    content,
                    Rect::new(
                        viewport.x - i32::from(layout.state.x),
                        viewport.y - i32::from(layout.state.y),
                        size.columns.max(viewport.width),
                        size.rows.max(viewport.height),
                    ),
                    clip.intersection(viewport),
                );
                self.paint_scrollbars(node.key, layout, &colors, clip);
            }
            Kind::Animated {
                id,
                property,
                child,
            } => {
                let value = self.details.timeline.value(*id, self.details.now);
                let previous = self.animated_style;
                self.animated_style = property.style(previous, value);
                self.paint(child, property.bounds(bounds, value), clip);
                self.animated_style = previous;
            }
            Kind::Panes(panes) => {
                self.paint_leaf(node, bounds, clip);
                if let Some(child) = panes.child() {
                    let header = if self.node_absolute(child) {
                        0
                    } else {
                        panes.header_rows(bounds.width)
                    };
                    self.paint(
                        child,
                        Rect {
                            y: bounds.y + i32::from(header),
                            height: bounds.height.saturating_sub(header),
                            ..bounds
                        },
                        clip,
                    );
                }
            }
            Kind::Split(split) => {
                self.paint_leaf(node, bounds, clip);
                let layout = split.arrange(bounds);
                for ((pane, slot), collapsed) in
                    split.panes.iter().zip(layout.panes).zip(&split.collapsed)
                {
                    if !collapsed {
                        let slot = self.node_margin(&pane.node).content_bounds(slot);
                        self.paint_child(&pane.node, slot, clip, &mut ordered);
                    }
                }
            }
            Kind::List(list) => self.paint_list(node.key, list, bounds, clip),
            _ => self.paint_leaf(node, bounds, clip),
        }
        ordered.sort_by_key(|&(rank, _, _)| rank);
        for (_, child, bounds) in ordered {
            self.paint_box(child, bounds, clip);
        }
    }

    /// Measure every item at the allocated width, then paint the visible
    /// items at their measured offsets and record the rectangles for input.
    fn paint_list(
        &mut self,
        key: Key,
        list: &'view crate::StructuredList,
        bounds: Rect,
        clip: Rect,
    ) {
        let mut items = Vec::with_capacity(list.items.len());
        let mut top = 0u16;
        for item in &list.items {
            let height = self.desired_rows(&item.node, bounds.width);
            items.push(crate::list::ListExtent {
                key: item.key(),
                top,
                height,
                disabled: item.disabled,
            });
            top = top.saturating_add(height);
        }
        let offset = list.display_offset(&items, bounds.height);
        let viewport_clip = clip.intersection(bounds);
        let focused = self.details.selectors.focus == Some(key);
        for (item, extent) in list.items.iter().zip(&items) {
            let slot = Rect {
                y: bounds.y + i32::from(extent.top) - i32::from(offset),
                height: extent.height,
                ..bounds
            };
            let visible = viewport_clip.intersection(slot);
            let previous = self.background;
            if focused && list.cursor() == Some(extent.key) && !extent.disabled {
                // Children without their own background inherit the highlight.
                self.frame.transform_surface(visible, false, |style| Style {
                    background: LIST_HIGHLIGHT,
                    ..style
                });
                self.background.own = true;
            }
            self.paint(&item.node, slot, viewport_clip);
            self.background = previous;
            if extent.disabled {
                self.frame.transform_surface(visible, false, |style| Style {
                    foreground: LIST_DISABLED,
                    ..style
                });
            }
        }
        Arc::make_mut(&mut self.frame.list_layouts).insert(
            key,
            crate::list::ListLayout {
                viewport: bounds,
                clip,
                offset,
                items,
            },
        );
    }

    fn paint_sized_flow(
        &mut self,
        flow: SizedFlow<'view>,
        bounds: Rect,
        clip: Rect,
        absolute_bounds: Rect,
    ) {
        let [horizontal, vertical] =
            self.styles
                .alignment(&self.path, self.details.selectors, false);
        let x = bounds.x + i32::from(horizontal.offset(bounds.width, flow.extent.columns));
        let y = bounds.y + i32::from(vertical.offset(bounds.height, flow.extent.rows));
        let stream = self.is_stream();
        let horizontal_flow = !stream
            && self.path.last().is_some_and(|node| {
                self.styled_flow(node)
                    .map_or(matches!(node.kind, Kind::Row(_)), |(_, row)| row)
            });
        let origin = Rect { x, y, ..bounds };
        let mut slots = flow.slots.into_iter().peekable();
        let mut ordered = Vec::new();
        let mut previous = None;
        for child in flow.children {
            let slot =
                if let Some((_, mut slot)) = slots.next_if(|(placed, _)| placed.key == child.key) {
                    previous = Some((child, slot));
                    slot.x = slot.x.saturating_add(x);
                    slot.y = slot.y.saturating_add(y);
                    slot
                } else if self.node_displayed(child) && self.node_screen_overlay(child) {
                    if !stream && self.node_absolute(child) {
                        self.absolute_flow_box(child, bounds)
                    } else {
                        self.flow_overlay_box(child, origin, previous, horizontal_flow, stream)
                    }
                } else if !stream && self.node_displayed(child) && self.node_absolute(child) {
                    self.absolute_flow_box(child, absolute_bounds)
                } else {
                    continue;
                };
            if stream {
                self.paint_positioned_box(child, slot, clip, true);
            } else {
                self.paint_child(child, slot, clip, &mut ordered);
            }
        }
        ordered.sort_by_key(|&(rank, _, _)| rank);
        for (_, child, slot) in ordered {
            self.paint_box(child, slot, clip);
        }
    }

    fn flow_overlay_box(
        &mut self,
        child: &'view Node,
        origin: Rect,
        previous: Option<(&'view Node, Rect)>,
        horizontal: bool,
        stream: bool,
    ) -> Rect {
        let margin = self.node_margin(child);
        let leading = leading_margin(margin, horizontal);
        let start = previous.map_or(leading, |(node, bounds)| {
            let end = if horizontal {
                bounds.right()
            } else {
                bounds.bottom()
            };
            end.saturating_add(trailing_margin(self.node_margin(node), horizontal).max(leading))
        });
        let mut slot = margin.content_bounds(origin);
        let [width, height] = self.box_axes(child, slot);
        if !stream {
            slot.width = width.resolve((!horizontal).then_some(slot.width), || {
                self.intrinsic_box_columns(child)
            });
        }
        let rows = self.desired_box_rows(child, slot.width);
        slot.height = if stream {
            self.path.push(child);
            let (min, max) = self
                .styles
                .stream_height_limits(&self.path, self.details.selectors);
            self.path.pop();
            rows.max(min).min(max)
        } else {
            height.resolve(horizontal.then_some(slot.height), || rows)
        };
        if horizontal {
            slot.x = origin.x.saturating_add(start);
        } else {
            slot.y = origin.y.saturating_add(start);
        }
        slot
    }

    fn grid_has_intrinsic_height(&self) -> bool {
        let Some((_, ancestors)) = self.path.split_last() else {
            return false;
        };
        let Some((_, authored_horizontal)) =
            ancestors.last().and_then(|parent| flow_children(parent))
        else {
            return false;
        };
        let intrinsic = match self.styles.layout(ancestors, self.details.selectors) {
            Some(LayoutKind::Vertical | LayoutKind::Stream) => true,
            Some(LayoutKind::Horizontal | LayoutKind::Grid) => false,
            None => !authored_horizontal,
        };
        intrinsic
            && self
                .styles
                .flow_edge(&self.path, self.details.selectors)
                .is_none()
    }

    /// The stylesheet grid of a row or column whose content is `width` cells
    /// wide. Only an item grid depends on the width.
    fn stylesheet_grid(&mut self, node: &'view Node, width: u16) -> Option<StylesheetGrid<'view>> {
        let (Kind::Row(children) | Kind::Column(children)) = &node.kind else {
            return None;
        };
        let style = match node.item_grid {
            Some(item) => self.item_grid_style(item, children, width),
            None => self.styles.grid(&self.path, self.details.selectors)?,
        };
        Some(self.grid_members(style, children))
    }

    fn item_grid_style(
        &mut self,
        item: crate::ItemGrid,
        children: impl IntoIterator<Item = &'view Node>,
        width: u16,
    ) -> GridStyle<'view> {
        let placed = children
            .into_iter()
            .filter(|&child| {
                self.node_displayed(child)
                    && !self.node_absolute(child)
                    && self.node_flow_edge(child).is_none()
                    && !self.node_screen_overlay(child)
            })
            .count();
        self.styles
            .item_grid(&self.path, self.details.selectors, item, width, placed)
    }

    fn grid_members(
        &mut self,
        style: GridStyle<'view>,
        children: impl IntoIterator<Item = &'view Node>,
    ) -> StylesheetGrid<'view> {
        let children: Vec<_> = children.into_iter().collect();
        let mut cursor = GridCursor::new(style.columns, style.rows);
        let mut slots = Vec::new();
        let mut overlay_slots = HashMap::new();
        for &child in &children {
            if !self.node_displayed(child)
                || self.node_absolute(child)
                || self.node_flow_edge(child).is_some()
            {
                continue;
            }
            self.path.push(child);
            let span = self.styles.grid_span(&self.path, self.details.selectors);
            self.path.pop();
            if self.node_screen_overlay(child) {
                if let Some(slot) = cursor.clone().place(span) {
                    overlay_slots.insert(child.key, slot);
                }
            } else if let Some(slot) = cursor.place(span) {
                slots.push((child, slot));
            }
        }
        let rows = if style.rows == 0 {
            slots.last().map_or(0, |(_, slot)| slot.row + 1)
        } else {
            style.rows
        };
        StylesheetGrid {
            style,
            children,
            slots,
            overlay_slots,
            rows,
        }
    }

    fn intrinsic_grid_width(
        &mut self,
        grid: &StylesheetGrid<'view>,
        bounds: Rect,
        columns: u16,
    ) -> u16 {
        if self.styles.uses_width_expansion
            && grid
                .slots
                .iter()
                .any(|&(child, _)| self.box_axes(child, bounds)[0].greedy_width())
        {
            bounds.width.max(columns)
        } else {
            columns
        }
    }

    fn grid_columns(
        &mut self,
        grid: &StylesheetGrid<'view>,
        bounds: Rect,
        available: Option<u16>,
    ) -> Tracks {
        let mut lengths: Vec<_> = (0..grid.style.columns)
            .map(|column| {
                grid_length(
                    grid.column_track(column),
                    bounds.width,
                    bounds,
                    self.frame.size,
                )
            })
            .collect();
        let mut spans = Vec::new();
        for &(child, slot) in &grid.slots {
            measure_grid_child(
                &mut lengths,
                &mut spans,
                slot.column,
                slot.columns,
                available,
                || {
                    let margin = self.node_margin(child);
                    let [width, _] = self.box_axes(child, margin.content_bounds(bounds));
                    let width = width.measure_track(|| self.intrinsic_box_columns(child));
                    extent(i32::from(width) + margin.left + margin.right)
                },
            );
        }
        Tracks::stylesheet(&mut lengths, &mut spans, available, grid.style.column_gap)
    }

    fn grid_rows(
        &mut self,
        grid: &StylesheetGrid<'view>,
        bounds: Rect,
        columns: &Tracks,
        available: Option<u16>,
    ) -> Tracks {
        let auto_height = available.is_none();
        let mut lengths: Vec<_> = (0..grid.rows)
            .map(|row| {
                grid_length(
                    grid.row_track(row, auto_height),
                    bounds.height,
                    bounds,
                    self.frame.size,
                )
            })
            .collect();
        let mut spans = Vec::new();
        for &(child, slot) in &grid.slots {
            let count = slot.rows.min(grid.rows - slot.row);
            measure_grid_child(&mut lengths, &mut spans, slot.row, count, available, || {
                let (_, width) = columns.span(slot.column, slot.columns);
                let margin = self.node_margin(child);
                let available = margin.content_bounds(Rect { width, ..bounds });
                let [width, height] = self.box_axes(child, available);
                let width = width
                    .resolve(Some(available.width), || self.intrinsic_box_columns(child))
                    .min(available.width);
                let height = height.measure_track(|| self.desired_box_rows(child, width));
                extent(i32::from(height) + margin.vertical())
            });
        }
        Tracks::stylesheet(&mut lengths, &mut spans, available, grid.style.row_gap)
    }

    fn paint_stylesheet_grid(
        &mut self,
        grid: StylesheetGrid<'view>,
        (columns, rows): (&Tracks, &Tracks),
        mut bounds: Rect,
        clip: Rect,
        absolute_bounds: Rect,
    ) {
        let [horizontal, vertical] =
            self.styles
                .alignment(&self.path, self.details.selectors, false);
        bounds.x += i32::from(horizontal.offset(bounds.width, columns.extent()));
        bounds.y += i32::from(vertical.offset(bounds.height, rows.extent()));
        let mut ordered = Vec::new();
        let mut slots = grid.slots.into_iter().peekable();
        for child in grid.children {
            let slot = if let Some((_, slot)) = slots.next_if(|(placed, _)| placed.key == child.key)
            {
                let (x, width) = columns.span(slot.column, slot.columns);
                let (y, height) = rows.span(slot.row, slot.rows.min(grid.rows - slot.row));
                let cell = Rect::new(bounds.x + x, bounds.y + y, width, height);
                match grid.style.item {
                    Some(item) => self.fit_item_grid_slot(child, cell, item.stretch_height),
                    None => self.fit_grid_or_dock_slot(child, cell),
                }
            } else if let Some(slot) = grid.overlay_slots.get(&child.key) {
                let (x, width) = columns.span(slot.column, slot.columns);
                let (y, height) = if slot.row < grid.rows {
                    rows.span(slot.row, slot.rows.min(grid.rows - slot.row))
                } else {
                    let gap = if grid.rows == 0 {
                        0
                    } else {
                        grid.style.row_gap
                    };
                    (i32::from(rows.extent()) + i32::from(gap), 0)
                };
                let anchor = Rect::new(bounds.x + x, bounds.y + y, width, height);
                self.grid_overlay_box(child, anchor)
            } else if self.node_displayed(child) && self.node_absolute(child) {
                let origin = if self.node_screen_overlay(child) {
                    bounds
                } else {
                    absolute_bounds
                };
                self.absolute_flow_box(child, origin)
            } else {
                continue;
            };
            self.paint_child(child, slot, clip, &mut ordered);
        }
        ordered.sort_by_key(|&(rank, _, _)| rank);
        for (_, child, bounds) in ordered {
            self.paint_box(child, bounds, clip);
        }
    }

    fn grid_overlay_box(&mut self, child: &'view Node, anchor: Rect) -> Rect {
        let mut bounds = self.node_margin(child).content_bounds(anchor);
        let [width, height] = self.box_axes(child, bounds);
        bounds.width = width.resolve((bounds.width > 0).then_some(bounds.width), || {
            self.intrinsic_box_columns(child)
        });
        bounds.height = height.resolve((bounds.height > 0).then_some(bounds.height), || {
            self.desired_box_rows(child, bounds.width)
        });
        bounds
    }

    fn color_for(&self, style: impl Into<PaintStyle>) -> PaintStyle {
        style.into().apply(self.animated_style)
    }

    /// Paint a logical cell buffer from its top-left cell at `bounds`.
    fn paint_drawing(&mut self, drawing: &crate::drawing::DrawingView, bounds: Rect, clip: Rect) {
        let area = Rect::new(
            bounds.x,
            bounds.y,
            bounds.width.min(drawing.columns),
            bounds.height.min(drawing.rows),
        );
        let clip = clip.intersection(area);
        let base = self.glyph_style(self.theme.text);
        let animated = self.animated_style;
        let opacity = self.background.text_opacity;
        let foreground = base.composite(self.theme.text.background).foreground;
        drawing.render(
            area.width,
            area.height,
            foreground,
            |x, y, text, mut style, preserve| {
                let x = bounds.x.saturating_add(x);
                let y = bounds.y.saturating_add(y);
                if preserve
                    && style.background.is_none()
                    && x >= clip.x
                    && x < clip.right()
                    && y >= clip.y
                    && y < clip.bottom()
                {
                    let index = self.frame.index(x as u16, y as u16);
                    style.background = Some(self.frame.background_at(index));
                }
                self.frame.write_text(
                    x,
                    y,
                    clip,
                    text,
                    base.apply(style).apply(animated).text_opacity(opacity),
                );
            },
        );
    }

    /// Draw a Rust custom widget into a buffer of its laid-out size.
    fn paint_custom_widget(
        &self,
        node: &Node,
        custom: &crate::widget_api::CustomNode,
        widget: &crate::widget_api::SharedWidget,
        bounds: Rect,
    ) -> crate::immediate::Buffer {
        let area = Rect::new(0, 0, bounds.width, bounds.height);
        let mut buffer = crate::immediate::Buffer::try_empty(area)
            .unwrap_or_else(|| crate::immediate::Buffer::empty(Rect::default()));
        let context = self.details.selectors;
        let resolve = |part: &str| {
            let child =
                Node::label(node.key, "").with_class(format!("{}--{part}", custom.type_name));
            let mut path: Vec<&Node> = self.path.clone();
            path.push(&child);
            self.styles.declared_patch(&path, context)
        };
        let render = crate::widget_api::RenderContext::new(self.theme)
            .with_focus(context.focus == Some(node.key))
            .with_hover(context.hovered == Some(node.key))
            .with_resolver(&resolve);
        crate::widget_api::lock(widget).render(buffer.area(), &mut buffer, &render);
        buffer
    }

    fn paint_cell_buffer(&mut self, buffer: &crate::CellBuffer, bounds: Rect, clip: Rect) {
        let size = buffer.size();
        let visible = clip.intersection(Rect::new(bounds.x, bounds.y, size.columns, size.rows));
        for y in visible.y..visible.bottom() {
            for x in visible.x..visible.right() {
                let column = (x - bounds.x) as u16;
                let row = (y - bounds.y) as u16;
                let cell = buffer.cell(column, row).expect("visible buffer cells");
                if cell.width != 0 {
                    let attributes = buffer
                        .text_attributes(column, row)
                        .expect("visible buffer cells");
                    self.frame.write_text(
                        x,
                        y,
                        visible,
                        &cell.symbol,
                        self.primitive_style(cell.style)
                            .with_attributes(attributes)
                            .text_opacity(self.background.text_opacity),
                    );
                }
            }
        }
    }

    fn primitive_style(&self, style: impl Into<PaintStyle>) -> PaintStyle {
        let style = style.into();
        let style = if self.background.own || self.background.inherited {
            style.inherit_default_background()
        } else {
            style
        };
        self.color_for(style)
    }

    fn paint_scrollbars(
        &mut self,
        key: Key,
        layout: crate::scroll::ScrollLayout,
        colors: &ScrollbarPaint,
        clip: Rect,
    ) {
        if !self.visible || clip.empty() || self.frame.paint_effects.hidden {
            return;
        }
        use crate::scroll::Axis;
        for (axis, scrollbar) in [
            (Axis::Horizontal, layout.horizontal),
            (Axis::Vertical, layout.vertical),
        ] {
            if let Some(scrollbar) = scrollbar {
                let (track, thumb) = self.details.scroll_pointer.styles(key, axis, colors);
                self.paint_scroll_fill(scrollbar.track.intersection(clip), "░", track);
                self.paint_scroll_fill(scrollbar.thumb.intersection(clip), "█", thumb);
            }
        }
        if let Some(corner) = layout.corner {
            self.paint_scroll_fill(corner.intersection(clip), " ", colors.corner);
        }
    }

    fn paint_scroll_fill(&mut self, area: Rect, glyph: &str, style: PaintStyle) {
        if area.empty() {
            return;
        }
        let line = glyph.repeat(usize::from(area.width));
        let style = self.primitive_style(style);
        for y in area.y..area.bottom() {
            self.frame.write_text(area.x, y, area, &line, style);
        }
    }

    fn text_flow(
        &self,
        align: crate::TextAlign,
        overflow: crate::TextOverflow,
    ) -> Option<ResolvedTextFlow> {
        self.styles
            .text_flow(&self.path, self.details.selectors, align, overflow, false)
    }

    fn attributed_text_flow(&self, text: &crate::AttributedRichText) -> Option<ResolvedTextFlow> {
        let plain = text.as_text();
        self.styles.text_flow(
            &self.path,
            self.details.selectors,
            plain.align,
            plain.overflow,
            text.wrap_trim(),
        )
    }

    fn text_intrinsic_width(
        &self,
        columns: u16,
        align: crate::TextAlign,
        overflow: crate::TextOverflow,
    ) -> u16 {
        self.text_flow(align, overflow)
            .map_or(columns, |flow| flow.intrinsic_width(columns))
    }

    fn content_alignment(&self) -> [AxisAlignment; 2] {
        self.styles
            .alignment(&self.path, self.details.selectors, true)
    }

    /// Center the clock in its slot on the row the title uses.
    fn paint_header_clock(
        &mut self,
        key: Key,
        slot: Rect,
        clip: Rect,
        clock: &crate::HeaderClock,
        middle: bool,
    ) {
        let Some(value) = clock.text(self.details.wall_time) else {
            return;
        };
        self.frame.chrome_measurements.clock = true;
        let text = crate::RichText {
            spans: vec![crate::TextSpan::plain(value)],
            align: crate::TextAlign::Center,
            overflow: crate::TextOverflow::Clip,
            rows: Some(1),
            ..crate::RichText::default()
        };
        let mut glyphs = text.layout(slot.width, 1);
        let row = if middle {
            1
        } else {
            self.content_alignment()[1].offset(slot.height, 1)
        };
        for glyph in &mut glyphs {
            glyph.row += row;
        }
        self.paint_glyphs(key, slot, clip.intersection(slot), self.theme.text, glyphs);
    }

    fn paint_static_text(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        text: &crate::RichText,
        flow: Option<crate::TextFlow>,
        style: Style,
    ) {
        let (glyphs, _) = self.aligned_glyphs(text, bounds, flow, bounds.height, 0);
        self.paint_glyphs(key, bounds, clip, style, glyphs);
    }

    /// Center the loading dots, or the reduced-motion label, in the clipped box.
    fn paint_loading(&mut self, key: Key, clip: Rect) {
        let reduced = self.details.timeline.reduced_motion;
        let text = crate::loading::indicator_text(self.details.now, reduced);
        let columns = span_columns(&text.spans);
        let x = clip.x + (i32::from(clip.width) - i32::from(columns)).div_euclid(2);
        let y = clip.y + (i32::from(clip.height) - 1).div_euclid(2);
        let line = Rect::new(x, y, columns, 1);
        self.paint_static_text(
            key,
            line,
            clip.intersection(line),
            &text,
            None,
            self.theme.text,
        );
        self.frame.chrome_measurements.loading = true;
        if !reduced && self.covered == 0 {
            self.frame.chrome_measurements.loading_animated = true;
        }
    }

    /// Paint a loading cover over an owner's clipped box. The cover content is
    /// laid out separately in that box, so it never joins the hit geometry,
    /// and then consumes pointer input over the owner and its subtree.
    fn paint_cover(&mut self, cover: &crate::LoadingCover, clip: Rect) {
        if clip.empty() || self.frame.paint_effects.hidden {
            return;
        }
        let indicator;
        let root = match cover {
            crate::LoadingCover::Indicator => {
                indicator = Node::loading_indicator(0);
                &indicator
            }
            crate::LoadingCover::Custom(node) => node.as_ref(),
        };
        let details = Details {
            selectors: SelectorContext {
                focus: None,
                hovered: None,
                siblings: None,
                ..self.details.selectors
            },
            hover_cell: None,
            table_hover: false,
            scroll_pointer: Default::default(),
            stream_cache: None,
            maximized: None,
            loading: None,
            ..self.details
        };
        let size = Size {
            columns: clip.width,
            rows: clip.height,
        };
        if let Ok(content) = draw(size, self.theme, self.styles, Some(root), details) {
            self.frame.blit(&content, clip);
            self.frame.chrome_measurements.loading |= content.chrome_measurements.loading;
            self.frame.chrome_measurements.loading_animated |=
                content.chrome_measurements.loading_animated;
        }
        let geometry_end = self.frame.geometry.len();
        Arc::make_mut(&mut self.frame.covers).push(CoverRegion { clip, geometry_end });
    }

    /// Paint a rule's stroke along its orientation within the allocated box.
    fn paint_rule(&mut self, key: Key, rule: crate::Rule, bounds: Rect, clip: Rect) {
        let glyph = rule.glyph().to_string();
        let (source, rows) = match rule.orientation {
            crate::RuleOrientation::Horizontal => (glyph.repeat(usize::from(bounds.width)), 1),
            crate::RuleOrientation::Vertical => (
                vec![glyph; usize::from(bounds.height)].join("\n"),
                bounds.height,
            ),
        };
        let text = crate::RichText {
            spans: vec![crate::TextSpan::plain(source)],
            overflow: crate::TextOverflow::Clip,
            rows: Some(rows),
            ..crate::RichText::default()
        };
        self.paint_static_text(key, bounds, clip, &text, None, self.theme.text);
    }

    /// Paint large digits. The legacy integer form keeps its bold light
    /// strokes; the formatted form uses heavy strokes when its resolved text
    /// style is bold. Painted glyphs map back to source graphemes so text
    /// selection covers the retained value.
    fn paint_digits(&mut self, key: Key, source: &str, legacy: bool, bounds: Rect, clip: Rect) {
        let heavy = !legacy && self.glyph_style(self.theme.text).bold();
        let layout = crate::structural::digits_layout(source, heavy);
        let mut span = crate::TextSpan::plain(layout.text.as_str());
        if legacy {
            span = span.styled(TextStyle {
                bold: Some(true),
                ..TextStyle::default()
            });
        }
        let text = crate::RichText {
            spans: vec![span],
            overflow: crate::TextOverflow::Clip,
            rows: Some(3),
            ..crate::RichText::default()
        };
        let (mut glyphs, _) = self.aligned_glyphs(&text, bounds, None, bounds.height, 0);
        for glyph in &mut glyphs {
            glyph.source = glyph.source.and_then(|offset| layout.source(offset));
        }
        self.paint_glyphs(key, bounds, clip, self.theme.text, glyphs);
    }

    fn paint_attributed_text(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        text: &crate::AttributedRichText,
        flow: Option<crate::TextFlow>,
        viewport_rows: u16,
    ) -> (u16, u16) {
        let (glyphs, attributes, offset) =
            self.aligned_attributed_glyphs(text, bounds, flow, viewport_rows, 0);
        self.paint_glyphs_with_attributes(key, bounds, clip, self.theme.text, glyphs, &attributes);
        offset
    }

    fn aligned_attributed_glyphs<'a>(
        &self,
        text: &'a crate::AttributedRichText,
        bounds: Rect,
        flow: Option<crate::TextFlow>,
        viewport_rows: u16,
        min_columns: u16,
    ) -> (
        Vec<TextGlyph<'a>>,
        Vec<crate::TextAttributeOverrides>,
        (u16, u16),
    ) {
        let plain = text.as_text();
        if text.has_attributes() || text.wrap_trim() {
            let (mut glyphs, attributes): (Vec<_>, Vec<_>) = text
                .layout(bounds.width, viewport_rows, flow)
                .into_iter()
                .unzip();
            let offset =
                self.align_text_glyphs(bounds, viewport_rows, min_columns, &mut glyphs, || {
                    text.total_rows(bounds.width, flow)
                        .saturating_sub(plain.scroll_y)
                });
            (glyphs, attributes, offset)
        } else {
            let (glyphs, offset) =
                self.aligned_glyphs(plain, bounds, flow, viewport_rows, min_columns);
            (glyphs, Vec::new(), offset)
        }
    }

    fn aligned_glyphs<'a>(
        &self,
        text: &'a crate::RichText,
        bounds: Rect,
        flow: Option<crate::TextFlow>,
        viewport_rows: u16,
        min_columns: u16,
    ) -> (Vec<crate::TextGlyph<'a>>, (u16, u16)) {
        let mut glyphs = match flow {
            Some(flow) => text.layout_with_flow(bounds.width, viewport_rows, flow),
            None => text.layout(bounds.width, viewport_rows),
        };
        let offset =
            self.align_text_glyphs(bounds, viewport_rows, min_columns, &mut glyphs, || {
                text.total_rows(bounds.width, flow)
                    .saturating_sub(text.scroll_y)
            });
        (glyphs, offset)
    }

    fn align_text_glyphs(
        &self,
        bounds: Rect,
        viewport_rows: u16,
        min_columns: u16,
        glyphs: &mut [TextGlyph<'_>],
        measure: impl FnOnce() -> u16,
    ) -> (u16, u16) {
        let alignment = self.content_alignment();
        let occupied_rows = if alignment[1] == AxisAlignment::Start {
            0
        } else {
            measure().min(viewport_rows)
        };
        Self::align_glyphs(bounds, alignment, occupied_rows, min_columns, glyphs)
    }

    fn align_glyphs(
        bounds: Rect,
        [horizontal, vertical]: [AxisAlignment; 2],
        occupied_rows: u16,
        min_columns: u16,
        glyphs: &mut [crate::TextGlyph<'_>],
    ) -> (u16, u16) {
        let column = if horizontal == AxisAlignment::Start {
            0
        } else {
            let width = glyphs
                .iter()
                .map(|glyph| glyph.column + glyph.width)
                .max()
                .unwrap_or(0)
                .max(min_columns);
            horizontal.offset(bounds.width, width)
        };
        let row = vertical.offset(bounds.height, occupied_rows);
        if (column, row) != (0, 0) {
            for glyph in glyphs {
                glyph.column += column;
                glyph.row += row;
            }
        }
        (column, row)
    }

    fn paint_widget_text(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        text: &crate::RichText,
        (rows, min_columns): (u16, u16),
    ) {
        let (glyphs, offset) = self.aligned_glyphs(text, bounds, None, rows, min_columns);
        self.record_widget_viewport(key, bounds, rows, offset);
        self.paint_glyphs(key, bounds, clip, self.theme.text, glyphs);
    }

    /// Composed paint for an editor that selects a session syntax profile.
    fn editor_syntax(
        &self,
        key: Key,
        editor: &crate::Editor,
    ) -> Option<crate::syntax_profile::SyntaxPaint> {
        let profile = editor.syntax_profile.as_deref()?;
        self.details.syntax?.paint(key, profile, editor.value())
    }

    /// The cursor-line fill of an editor: the rows of the caret's source line
    /// and the editor's own `cursor_line` style under any stylesheet part.
    fn editor_line(
        parts: Option<&crate::parts::WidgetParts>,
        editor: &crate::Editor,
        rows: impl FnOnce() -> std::ops::Range<u16>,
    ) -> Option<(std::ops::Range<u16>, crate::parts::PartStyle)> {
        let style = crate::editor::EditorPaint::resolve(editor, parts).cursor_line()?;
        Some((rows(), style))
    }

    /// Paint widget text with part attributes and extend an editor's
    /// cursor-line style from the end of each cursor-line row to the right
    /// edge of the widget.
    /// Record the focused editor's caret cell, given relative to its
    /// painted text at `offset` inside `bounds`, when it lies in the clip.
    fn record_caret(
        &mut self,
        bounds: Rect,
        clip: Rect,
        offset: (u16, u16),
        cell: Option<(u16, u16, u16)>,
    ) {
        self.frame.caret = cell.and_then(|(column, row, width)| {
            let x = bounds.x + i32::from(offset.0) + i32::from(column);
            let y = bounds.y + i32::from(offset.1) + i32::from(row);
            let visible = clip.intersection(bounds).contains(x, y);
            (visible && self.visible).then(|| FrameCaret {
                column: u16::try_from(x).unwrap_or(u16::MAX),
                row: u16::try_from(y).unwrap_or(u16::MAX),
                width,
            })
        });
    }

    /// Paint attributed widget text and return the alignment offset of its
    /// first cell inside `bounds`.
    fn paint_part_text(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        text: &crate::AttributedRichText,
        (rows, min_columns): (u16, u16),
        line: Option<(std::ops::Range<u16>, crate::parts::PartStyle)>,
    ) -> (u16, u16) {
        let (glyphs, attributes, offset) =
            self.aligned_attributed_glyphs(text, bounds, None, rows, min_columns);
        self.record_widget_viewport(key, bounds, rows, offset);
        let fills: Vec<_> = line
            .iter()
            .flat_map(|(lines, _)| lines.clone())
            .filter(|&row| row < rows)
            .map(|row| {
                let row = row + offset.1;
                let end = glyphs
                    .iter()
                    .filter(|glyph| glyph.row == row)
                    .map(|glyph| glyph.column + glyph.width)
                    .max()
                    .unwrap_or(offset.0);
                (row, end)
            })
            .collect();
        self.paint_glyphs_with_attributes(key, bounds, clip, self.theme.text, glyphs, &attributes);
        let Some((_, part)) = line else {
            return offset;
        };
        let paint = self
            .color_for(
                self.glyph_style(self.theme.text)
                    .apply(part.style)
                    .apply_attributes(part.attributes),
            )
            .text_opacity(self.background.text_opacity);
        let clip = clip.intersection(bounds);
        for (row, end) in fills {
            let width = bounds.width.saturating_sub(end);
            if width > 0 && row < bounds.height {
                self.frame.write_text(
                    bounds.x + i32::from(end),
                    bounds.y + i32::from(row),
                    clip,
                    &" ".repeat(usize::from(width)),
                    paint,
                );
            }
        }
        offset
    }

    /// The caret of a painted editor, hidden during the off phase of a blink.
    fn editor_caret(&self, key: Key, editor: &crate::Editor) -> crate::editor::EditorCaret {
        let focused = self.details.selectors.focus == Some(key);
        crate::editor::EditorCaret {
            focused,
            blink_hidden: focused
                && editor.caret_blinks(self.details.timeline.reduced_motion)
                && !crate::editor::caret_blink_visible(
                    self.details.timeline.caret_epoch,
                    self.details.now,
                ),
        }
    }

    /// Resolve an editor's bidi context and keep it for routing its input.
    fn record_editor_bidi(&mut self, key: Key) -> crate::bidi::Bidi {
        let bidi = self.node_bidi();
        if bidi != crate::bidi::Bidi::OFF {
            Arc::make_mut(&mut self.frame.editor_bidi).insert(key, bidi);
        }
        bidi
    }

    fn record_widget_viewport(&mut self, key: Key, bounds: Rect, rows: u16, offset: (u16, u16)) {
        if offset != (0, 0) || rows != bounds.height {
            Arc::make_mut(&mut self.frame.widget_viewports).insert(
                key,
                Rect::new(
                    bounds.x + i32::from(offset.0),
                    bounds.y + i32::from(offset.1),
                    bounds.width,
                    rows,
                ),
            );
        }
    }

    fn paint_table(&mut self, key: Key, bounds: Rect, clip: Rect, table: &crate::Table) {
        let focused = self.details.selectors.focus == Some(key);
        let pointer = self.details.hover_cell.filter(|&(x, y)| {
            self.details.table_hover
                && self.details.selectors.hovered == Some(key)
                && clip.contains(i32::from(x), i32::from(y))
                && bounds.contains(i32::from(x), i32::from(y))
        });
        let local_pointer = pointer.and_then(|(x, y)| {
            let (dx, dy) = if self.content_alignment() == [AxisAlignment::Start; 2] {
                (0, 0)
            } else {
                let text = table.display(focused, bounds, None, None);
                self.aligned_glyphs(text.as_text(), bounds, None, bounds.height, 0)
                    .1
            };
            let x = u16::try_from(i32::from(x) - bounds.x)
                .ok()?
                .checked_sub(dx)?;
            let y = u16::try_from(i32::from(y) - bounds.y)
                .ok()?
                .checked_sub(dy)?;
            Some((x, y))
        });
        let parts = self.styles.widget_parts(&self.path, self.details.selectors);
        let text = crate::bidi::with_bidi(self.node_bidi(), || {
            table.display_parts(
                focused,
                bounds,
                local_pointer,
                self.details.selectors.appearance,
                parts.as_ref(),
            )
        });
        let offset = self.paint_attributed_text(key, bounds, clip, &text, None, bounds.height);
        self.record_widget_viewport(key, bounds, bounds.height, offset);
    }

    fn paint_glyphs(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        widget_style: Style,
        glyphs: Vec<crate::TextGlyph<'_>>,
    ) {
        self.paint_glyphs_with_attributes(key, bounds, clip, widget_style, glyphs, &[]);
    }

    fn paint_glyphs_with_attributes(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        widget_style: Style,
        glyphs: Vec<TextGlyph<'_>>,
        attributes: &[crate::TextAttributeOverrides],
    ) {
        let base = self.glyph_style(widget_style);
        let links = self
            .styles
            .action_link_styles(&self.path, self.details.selectors);
        let hovered = self.hovered_action_span(key, bounds, clip, &glyphs);
        for (index, glyph) in glyphs.into_iter().enumerate() {
            let mut style = base.apply(glyph.style);
            if let Some(&overrides) = attributes.get(index) {
                style = style.apply_attributes(overrides);
            }
            let style = if let (Some(links), Some(TextTarget::Action(_))) = (links, glyph.target) {
                links.apply(style, hovered.contains(&index))
            } else {
                style
            };
            let style = match self.select_glyph(key, bounds, clip, &glyph) {
                true => style.apply(crate::selection::TEXT_SELECTION),
                false => style,
            };
            let style = self
                .color_for(style)
                .text_opacity(self.background.text_opacity);
            self.frame
                .write_styled_glyph(key, bounds, clip, glyph, style);
        }
    }

    /// Record a visible glyph of the selectable node being painted and report
    /// whether its source grapheme is selected.
    fn select_glyph(&mut self, key: Key, bounds: Rect, clip: Rect, glyph: &TextGlyph<'_>) -> bool {
        let Some((owner, selected)) = &self.selection_paint else {
            return false;
        };
        let Some(source) = glyph.source.filter(|_| *owner == key) else {
            return false;
        };
        let selected = selected
            .as_ref()
            .is_some_and(|range| range.contains(&source));
        let column = bounds.x + i32::from(glyph.column);
        let row = bounds.y + i32::from(glyph.row);
        self.record_selection_glyph(key, clip, column, row, glyph.width, source);
        selected
    }

    fn record_selection_glyph(
        &mut self,
        key: Key,
        clip: Rect,
        column: i32,
        row: i32,
        width: u16,
        source: usize,
    ) {
        if clip.contains(column, row) && column + i32::from(width) <= clip.right() {
            Arc::make_mut(&mut self.frame.selection_glyphs)
                .entry(key)
                .or_default()
                .push(SelectionGlyph {
                    column,
                    row,
                    width,
                    source,
                });
        }
    }

    /// Paint a single-row label like `write_text`, recording each grapheme's
    /// source offset and highlighting the selected ones.
    fn paint_selectable_label(
        &mut self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        text: &str,
        style: PaintStyle,
    ) {
        let selected = self
            .selection_paint
            .as_ref()
            .and_then(|(_, selected)| selected.clone());
        let y = bounds.y;
        if y < clip.y || y >= clip.bottom() || clip.empty() {
            return;
        }
        let mut column = bounds.x;
        for (offset, symbol, width) in crate::text_width::rendered(text) {
            if text[offset..].starts_with(['\r', '\n']) || (symbol == "\n" && width == 0) {
                break;
            }
            let Ok(width) = u16::try_from(width) else {
                break;
            };
            if width == 0 {
                continue;
            }
            let end = column + i32::from(width);
            if end > clip.right() {
                break;
            }
            if column >= clip.x {
                let style = if selected
                    .as_ref()
                    .is_some_and(|range| range.contains(&offset))
                {
                    style.apply(crate::selection::TEXT_SELECTION)
                } else {
                    style
                };
                let style = self
                    .color_for(style)
                    .text_opacity(self.background.text_opacity);
                self.frame.write_text(column, y, clip, symbol, style);
                self.record_selection_glyph(key, clip, column, y, width, offset);
            }
            column = end;
        }
    }

    fn hovered_action_span(
        &self,
        key: Key,
        bounds: Rect,
        clip: Rect,
        glyphs: &[TextGlyph<'_>],
    ) -> std::ops::Range<usize> {
        let Some((column, row)) = self.details.hover_cell.filter(|_| {
            self.styles.uses_action_link_hover && self.details.selectors.hovered == Some(key)
        }) else {
            return 0..0;
        };
        let (column, row) = (i32::from(column), i32::from(row));
        let Some(picked) = glyphs.iter().position(|glyph| {
            let x = bounds.x + i32::from(glyph.column);
            let y = bounds.y + i32::from(glyph.row);
            let end = x + i32::from(glyph.width);
            matches!(glyph.target, Some(TextTarget::Action(_)))
                && y == row
                && (x..end).contains(&column)
                && clip.contains(x, y)
                && end <= clip.right()
        }) else {
            return 0..0;
        };
        let target = glyphs[picked].target;
        let first = glyphs[..picked]
            .iter()
            .rposition(|glyph| glyph.target != target)
            .map_or(0, |index| index + 1);
        let last = glyphs[picked + 1..]
            .iter()
            .position(|glyph| glyph.target != target)
            .map_or(glyphs.len(), |index| picked + 1 + index);
        first..last
    }

    /// Paint an image's subcell fallback over its whole area and record the
    /// placement, so a live terminal can show the real image over the cells.
    fn paint_image(&mut self, key: Key, image: &crate::ImageView, bounds: Rect, clip: Rect) {
        let visible = clip.intersection(bounds);
        if visible.empty() {
            return;
        }
        let cells = image
            .image
            .cells((bounds.width, bounds.height), image.fallback, image.layout);
        let base = self.glyph_style(self.theme.text);
        let animated = self.animated_style;
        let opacity = self.background.text_opacity;
        let mut bytes = [0; 4];
        for y in visible.y..visible.bottom() {
            for x in visible.x..visible.right() {
                let local =
                    (y - bounds.y) as usize * usize::from(bounds.width) + (x - bounds.x) as usize;
                let cell = cells[local];
                if cell.transparent() {
                    continue;
                }
                let index = self.frame.index(x as u16, y as u16);
                let style = TextStyle {
                    foreground: crate::image::rgb(cell.foreground),
                    background: crate::image::rgb(cell.background)
                        .or(Some(self.frame.background_at(index))),
                    bold: None,
                };
                let glyph = image.glyph(cell.bits).encode_utf8(&mut bytes);
                self.frame.write_text(
                    x,
                    y,
                    visible,
                    glyph,
                    base.apply(style).apply(animated).text_opacity(opacity),
                );
            }
        }
        let cells_hash = self.frame.region_hash(visible);
        Arc::make_mut(&mut self.frame.images).push(crate::image::ImagePlacement {
            key,
            view: image.clone(),
            area: bounds,
            visible,
            cells_hash,
        });
    }

    fn paint_leaf(&mut self, node: &Node, bounds: Rect, clip: Rect) {
        if !self.visible || clip.empty() || self.frame.paint_effects.hidden {
            return;
        }
        if node.text_selection {
            let selected = self
                .details
                .selectors
                .routing
                .text_selection
                .selected_range(node.key);
            self.selection_paint = Some((node.key, selected));
            self.paint_leaf_content(node, bounds, clip);
            self.selection_paint = None;
        } else {
            self.paint_leaf_content(node, bounds, clip);
        }
    }

    /// The bidi context of the node being painted: the session's reordering
    /// and the node's `direction` style property.
    fn node_bidi(&self) -> crate::bidi::Bidi {
        crate::text_bidi::context(
            self.styles
                .direction(&self.path, self.details.selectors)
                .unwrap_or_default(),
        )
    }

    /// Labels, buttons and rich text lay out in their node's bidi context.
    /// Tables and editors lay out their own cells and rows in it (each
    /// cell or row is its own paragraph), and other widgets stay logical.
    fn paint_leaf_content(&mut self, node: &Node, bounds: Rect, clip: Rect) {
        let bidi = self.node_bidi();
        if bidi != crate::bidi::Bidi::OFF
            && matches!(
                node.kind,
                Kind::Label(_) | Kind::Button { .. } | Kind::RichText(_)
            )
        {
            crate::bidi::with_bidi(bidi, || self.paint_leaf_kind(node, bounds, clip));
        } else {
            self.paint_leaf_kind(node, bounds, clip);
        }
    }

    fn paint_leaf_kind(&mut self, node: &Node, bounds: Rect, clip: Rect) {
        match &node.kind {
            Kind::Header(header) => {
                let middle = header.tall
                    && bounds.height > 1
                    && self.content_alignment()[1] == AxisAlignment::Start;
                let text = header.display(self.details.title, self.details.subtitle, middle);
                // Reserve the clock slot first; the title and action use what remains.
                let slot = header.clock_columns().min(bounds.width);
                let title = Rect::new(bounds.x, bounds.y, bounds.width - slot, bounds.height);
                if slot == 0 {
                    self.paint_attributed_text(node.key, bounds, clip, &text, None, bounds.height);
                } else if title.width > 0 {
                    self.paint_attributed_text(
                        node.key,
                        title,
                        clip.intersection(title),
                        &text,
                        None,
                        bounds.height,
                    );
                }
                if let Some(clock) = &header.clock
                    && slot > 0
                {
                    let slot = Rect::new(title.right(), bounds.y, slot, bounds.height);
                    self.paint_header_clock(node.key, slot, clip, clock, middle);
                }
            }
            Kind::Chrome(crate::Chrome::HelpPanel { .. }) => {
                self.paint_help(node.key, bounds, clip)
            }
            Kind::Chrome(crate::Chrome::Rule(rule)) => {
                self.paint_rule(node.key, *rule, bounds, clip)
            }
            Kind::Chrome(crate::Chrome::LoadingIndicator) => self.paint_loading(node.key, clip),
            Kind::Chrome(crate::Chrome::Digits(value)) => {
                self.paint_digits(node.key, &value.to_string(), true, bounds, clip)
            }
            Kind::Chrome(crate::Chrome::FormattedDigits(text)) => {
                self.paint_digits(node.key, text, false, bounds, clip)
            }
            Kind::Chrome(crate::Chrome::BindingTable { help, .. }) => {
                self.paint_binding_table(node, bounds, clip, *help)
            }
            Kind::Chrome(chrome) => {
                let text = chrome.display(
                    bounds.width,
                    self.details.title,
                    self.details.subtitle,
                    self.details.hints,
                );
                self.paint_static_text(node.key, bounds, clip, &text, None, self.theme.text);
            }
            Kind::Footer(footer) => {
                let (text, palette) = footer.display(self.details.hints);
                let pinned = palette
                    .as_ref()
                    .map_or(0, |line| span_columns(&line.as_text().spans))
                    .min(bounds.width);
                let gap = if pinned > 0
                    && !text.as_text().spans.is_empty()
                    && bounds.width - pinned > 2
                {
                    2
                } else {
                    0
                };
                let viewport = Rect {
                    width: bounds.width - pinned - gap,
                    ..bounds
                };
                let columns = span_columns(&text.as_text().spans);
                let layout = crate::scroll::ScrollLayout::horizontal_only(
                    viewport,
                    columns,
                    node.flow_scroll.0,
                );
                // Styled hints keep the cells of a wide glyph cut by either edge
                // in their run, so paint and hit testing match the measured extents.
                let unscrolled = footer.hint_styles.is_some().then(|| text.as_text().clone());
                let plain = text.as_text();
                let (scroll_y, rows) = (plain.scroll_y, plain.rows);
                let text = text.with_viewport(layout.state.x, scroll_y, rows);
                if self.frame.scroll_layout(node.key) != Some(layout) {
                    let regions = Arc::make_mut(&mut self.frame.scroll_regions);
                    if let Some((_, previous)) =
                        regions.iter_mut().find(|(owner, _)| *owner == node.key)
                    {
                        *previous = layout;
                    } else {
                        regions.push((node.key, layout));
                    }
                }
                self.paint_attributed_text(
                    node.key,
                    viewport,
                    clip.intersection(viewport),
                    &text,
                    None,
                    viewport.height,
                );
                if let Some(unscrolled) = &unscrolled {
                    let blanks = clipped_wide_glyph_cells(
                        unscrolled.layout(columns, viewport.height),
                        layout.state.x,
                        viewport.width,
                    );
                    if !blanks.is_empty() {
                        self.paint_glyphs(
                            node.key,
                            viewport,
                            clip.intersection(viewport),
                            self.theme.text,
                            blanks,
                        );
                    }
                }
                if let Some(palette) = palette {
                    if gap > 0 {
                        let separator = crate::RichText::plain("│ ");
                        let area = Rect {
                            x: viewport.right(),
                            width: gap,
                            ..bounds
                        };
                        self.paint_static_text(
                            node.key,
                            area,
                            clip.intersection(area),
                            &separator,
                            None,
                            self.theme.text,
                        );
                    }
                    let area = Rect {
                        x: bounds.right() - i32::from(pinned),
                        width: pinned,
                        ..bounds
                    };
                    self.paint_attributed_text(
                        node.key,
                        area,
                        clip.intersection(area),
                        &palette,
                        None,
                        area.height,
                    );
                }
            }
            Kind::Split(split) => {
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let focused = self.details.selectors.focus == Some(node.key);
                let layout = split.arrange(bounds);
                for (index, divider) in layout.dividers.iter().enumerate() {
                    let area = clip.intersection(*divider);
                    if area.empty() {
                        continue;
                    }
                    let state = self.details.selectors.routing.divider_state(
                        node.key,
                        index,
                        focused && index == split.active,
                    );
                    let length = split.orientation.cross(*divider);
                    let text = split.divider_text(index, length, state, parts.as_ref());
                    self.paint_attributed_text(
                        node.key,
                        *divider,
                        area,
                        &text,
                        None,
                        divider.height,
                    );
                }
            }
            Kind::Panes(panes) if panes.has_header() => {
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let text = panes.header_parts(
                    self.details.selectors.focus == Some(node.key),
                    parts.as_ref(),
                    self.styles.no_color_state(),
                );
                let header = Rect {
                    height: panes.label_rows(bounds.width).min(bounds.height.max(1)),
                    ..bounds
                };
                let scroll = panes.track_scroll(bounds.width);
                let columns = span_columns(&text.as_text().spans).saturating_sub(scroll);
                // Only a tab strip under a track scrolls; a wrapped title keeps all its rows.
                let text = if scroll > 0 {
                    text.with_viewport(scroll, 0, Some(1))
                } else {
                    text
                };
                let (glyphs, attributes, (column, _)) =
                    self.aligned_attributed_glyphs(&text, header, None, header.height, columns);
                if self.content_alignment()[0] != AxisAlignment::Start {
                    Arc::make_mut(&mut self.frame.widget_viewports).insert(
                        node.key,
                        Rect::new(
                            bounds.x + i32::from(column),
                            bounds.y,
                            columns.min(bounds.width),
                            panes.header_rows(bounds.width),
                        ),
                    );
                }
                self.paint_glyphs_with_attributes(
                    node.key,
                    header,
                    clip.intersection(header),
                    self.theme.text,
                    glyphs,
                    &attributes,
                );
                if panes.tab_track.is_some() && bounds.height > 1 {
                    let indicator = panes
                        .indicator(self.details.now, self.details.timeline.reduced_motion)
                        .map(|(start, end)| {
                            let shift = i64::from(column) - i64::from(scroll);
                            (start as i64 + shift, end as i64 + shift)
                        });
                    let bar = crate::panes::track_bar(bounds.width, indicator, parts.as_ref());
                    let track = Rect {
                        y: bounds.y + 1,
                        height: 1,
                        ..bounds
                    };
                    let (glyphs, attributes, _) =
                        self.aligned_attributed_glyphs(&bar, track, None, 1, bounds.width);
                    self.paint_glyphs_with_attributes(
                        node.key,
                        track,
                        clip.intersection(track),
                        self.theme.text,
                        glyphs,
                        &attributes,
                    );
                }
            }
            Kind::Buffer(buffer) => self.paint_cell_buffer(buffer, bounds, clip),
            Kind::Immediate { canvas, .. } => {
                let painted = canvas.paint(Size::new(bounds.width, bounds.height), self.theme);
                self.paint_cell_buffer(painted.cells(), bounds, clip);
            }
            Kind::Drawing(drawing) => self.paint_drawing(drawing, bounds, clip),
            Kind::Custom(custom) => match &custom.source {
                crate::widget_api::CustomSource::Scene { drawing } => {
                    self.paint_drawing(drawing, bounds, clip)
                }
                crate::widget_api::CustomSource::Rust { widget, .. } => {
                    let painted = self.paint_custom_widget(node, custom, widget, bounds);
                    self.paint_cell_buffer(painted.cells(), bounds, clip);
                }
            },
            Kind::Image(image) => self.paint_image(node.key, image, bounds, clip),
            Kind::Canvas(commands) => {
                for command in commands {
                    self.frame.write_text(
                        bounds.x + i32::from(command.x),
                        bounds.y + i32::from(command.y),
                        clip,
                        &command.text,
                        self.primitive_style(command.style)
                            .text_opacity(self.background.text_opacity),
                    );
                }
            }
            Kind::RichText(text) => {
                let flow = self.attributed_text_flow(text);
                let bounds = flow.map_or(bounds, |flow| flow.inset(bounds));
                let layered = node.markdown_regions.as_ref().and_then(|regions| {
                    let parts = self
                        .styles
                        .widget_parts(&self.path, self.details.selectors)?;
                    crate::markdown::layer_regions(text, regions, &parts)
                });
                self.paint_attributed_text(
                    node.key,
                    bounds,
                    clip.intersection(bounds),
                    layered.as_ref().unwrap_or(text),
                    flow.map(|flow| flow.flow),
                    bounds.height,
                );
            }
            Kind::LineGauge(gauge) => {
                let text = gauge.display(bounds.width);
                self.paint_attributed_text(node.key, bounds, clip, &text, None, 1);
            }
            Kind::ChartPresentation(chart) => {
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let text = chart.display_with_parts(bounds.width, bounds.height, parts.as_ref());
                self.paint_attributed_text(node.key, bounds, clip, &text, None, bounds.height);
            }
            Kind::PieChart(chart) => {
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let no_color = self.styles.no_color_state();
                let text =
                    chart.display_with_parts(bounds.width, bounds.height, no_color, parts.as_ref());
                self.paint_attributed_text(node.key, bounds, clip, &text, None, bounds.height);
            }
            Kind::CellPlot(plot) => {
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let context = crate::PlotContext::new()
                    .with_no_color(self.styles.no_color_state())
                    .with_parts(parts.as_ref());
                let text = plot.display(bounds.width, bounds.height, context);
                self.paint_attributed_text(node.key, bounds, clip, &text, None, bounds.height);
            }
            Kind::BigText(big) => {
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let glyph = parts
                    .and_then(|parts| parts.get(crate::parts::Part::Glyph))
                    .unwrap_or_default();
                let text = big.display(bounds.width, bounds.height, glyph.style, glyph.attributes);
                let rows = if big.fits(bounds.width, bounds.height) {
                    big.rows()
                } else {
                    1
                };
                self.paint_attributed_text(node.key, bounds, clip, &text, None, rows);
            }
            Kind::ProgressBar(bar) => {
                let display = bar.display(bounds.width, self.details.now);
                if display.live_eta {
                    self.frame.chrome_measurements.progress_eta = true;
                }
                self.paint_attributed_text(node.key, bounds, clip, &display.text, None, 1);
            }
            Kind::Sparkline(plot) => {
                let area = Rect::new(
                    bounds.x,
                    bounds.y,
                    bounds.width.min(plot.columns),
                    bounds.height.min(plot.rows),
                );
                let text = plot.display(area.width, area.height);
                self.paint_attributed_text(
                    node.key,
                    area,
                    clip.intersection(area),
                    &text,
                    None,
                    area.height,
                );
            }
            Kind::Widget(crate::Widget::Markdown(view)) => {
                let flow = self.text_flow(crate::TextAlign::Start, crate::TextOverflow::Wrap);
                let bounds = flow.map_or(bounds, |flow| flow.inset(bounds));
                let flow = flow.map(|flow| flow.flow);
                let viewport = view.viewport(bounds, flow);
                Arc::make_mut(&mut self.frame.markdown_viewports).insert(node.key, viewport);
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let text = view.display_parts(
                    self.details.selectors.focus == Some(node.key),
                    viewport.scroll,
                    parts.as_ref(),
                );
                self.paint_attributed_text(
                    node.key,
                    bounds,
                    clip.intersection(bounds),
                    &text,
                    flow,
                    viewport.height,
                );
            }
            Kind::Widget(crate::Widget::Editor(widget))
                if widget.editor.mode() == crate::EditMode::Document
                    && self.styles.editor_wrap(
                        &self.path,
                        self.details.selectors,
                        widget.editor.soft_wrap,
                    ) =>
            {
                let bidi = self.record_editor_bidi(node.key);
                let composed = widget.editor.with_preedit();
                let editor = composed.as_ref().unwrap_or(&widget.editor);
                let layout = EditorLayout::new(editor, bounds.width);
                let rows = bounds.height.min(widget.rows);
                let scroll = widget.wrapped_scroll_at(&layout, editor.cursor(), rows);
                Arc::make_mut(&mut self.frame.wrapped_editors)
                    .insert(node.key, WrappedEditor { scroll, rows });
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                let caret = self.editor_caret(node.key, &widget.editor);
                let syntax = self.editor_syntax(node.key, editor);
                let text = crate::bidi::with_bidi(bidi, || {
                    editor.display_wrapped(
                        crate::widget::EDITOR_SELECTION,
                        parts.as_ref(),
                        scroll,
                        rows,
                        caret,
                        &layout,
                        syntax,
                    )
                });
                let columns = if self.content_alignment()[0] != AxisAlignment::Start {
                    layout.aligned_width(editor, scroll, rows)
                } else {
                    0
                };
                let line = Self::editor_line(parts.as_ref(), editor, || {
                    editor.cursor_line_rows(Some(&layout), scroll, rows)
                });
                let offset =
                    self.paint_part_text(node.key, bounds, clip, &text, (rows, columns), line);
                if self.details.selectors.focus == Some(node.key) {
                    let (column, row, width) =
                        crate::bidi::with_bidi(bidi, || layout.caret_cell(editor));
                    let row = row.checked_sub(scroll).filter(|row| *row < rows);
                    self.record_caret(bounds, clip, offset, row.map(|row| (column, row, width)));
                }
            }
            Kind::Widget(crate::Widget::Editor(editor)) => {
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                if editor.editor.suggestion_menu().is_some()
                    && self.details.selectors.focus == Some(node.key)
                {
                    self.frame.field_menu_parts = Some(FieldMenuParts {
                        key: node.key,
                        rows: parts.and_then(|parts| parts.get(crate::parts::Part::SuggestionMenu)),
                        highlight: parts.and_then(|parts| {
                            parts.get(crate::parts::Part::SuggestionMenuHighlight)
                        }),
                    });
                }
                let bidi = self.record_editor_bidi(node.key);
                let caret = self.editor_caret(node.key, &editor.editor);
                let syntax = self.editor_syntax(node.key, &editor.editor);
                let (text, scroll) = crate::bidi::with_bidi(bidi, || {
                    editor.display(caret, bounds, parts.as_ref(), syntax)
                });
                let composed = editor.editor.with_preedit();
                let shown = composed.as_ref().unwrap_or(&editor.editor);
                if scroll != (editor.scroll_x, editor.scroll_y) {
                    Arc::make_mut(&mut self.frame.unwrapped_editor_scrolls)
                        .insert(node.key, scroll);
                }
                let alignment = self.content_alignment();
                let rows = bounds.height.min(editor.rows);
                let metrics = if alignment == [AxisAlignment::Start; 2] {
                    (bounds.height, 0)
                } else if alignment[0] == AxisAlignment::Start {
                    (rows, 0)
                } else if scroll.0 == 0 {
                    (rows, editor.editor.aligned_width())
                } else {
                    (rows, bounds.width)
                };
                let line = Self::editor_line(parts.as_ref(), &editor.editor, || {
                    editor.editor.cursor_line_rows(None, scroll.1, rows)
                });
                let offset = self.paint_part_text(node.key, bounds, clip, &text, metrics, line);
                if caret.focused {
                    let (column, row, width) =
                        crate::bidi::with_bidi(bidi, || shown.caret_cells_in(bounds.width));
                    let cell = column
                        .checked_sub(scroll.0)
                        .zip(row.checked_sub(scroll.1).filter(|row| *row < rows))
                        .map(|(column, row)| (column, row, width));
                    self.record_caret(bounds, clip, offset, cell);
                }
            }
            Kind::Widget(widget @ (crate::Widget::Choice(_) | crate::Widget::Tree(_))) => {
                let focused = self.details.selectors.focus == Some(node.key);
                let parts = self.styles.widget_parts(&self.path, self.details.selectors);
                match (widget, parts) {
                    (crate::Widget::Choice(choice), Some(parts)) => {
                        let text =
                            choice.display_parts(focused, bounds.height, bounds.width, &parts);
                        let rows = (bounds.height, 0);
                        self.paint_part_text(node.key, bounds, clip, &text, rows, None);
                    }
                    (crate::Widget::Tree(tree), Some(parts)) => {
                        let text = tree.display_parts(focused, bounds.height, &parts);
                        let rows = (bounds.height, 0);
                        self.paint_part_text(node.key, bounds, clip, &text, rows, None);
                    }
                    (crate::Widget::Choice(choice), None) => {
                        let text = choice.display_attributed(focused, bounds.height, bounds.width);
                        let rows = (bounds.height, 0);
                        self.paint_part_text(node.key, bounds, clip, &text, rows, None);
                    }
                    (crate::Widget::Tree(tree), None) => {
                        let text = tree.display_attributed(focused, bounds.height);
                        let rows = (bounds.height, 0);
                        self.paint_part_text(node.key, bounds, clip, &text, rows, None);
                    }
                    _ => unreachable!("matched choice or tree"),
                }
            }
            Kind::Widget(crate::Widget::Table(table)) => {
                self.paint_table(node.key, bounds, clip, table);
            }
            Kind::Widget(crate::Widget::Calendar(calendar)) => {
                let text = calendar.display_with_color(
                    self.details.selectors.focus == Some(node.key),
                    self.styles.no_color_state(),
                );
                let offset =
                    self.paint_attributed_text(node.key, bounds, clip, &text, None, bounds.height);
                self.record_widget_viewport(node.key, bounds, bounds.height, offset);
            }
            Kind::Widget(crate::Widget::Log { view, rows }) => {
                let rows = bounds.height.min(*rows);
                let text = view.display_attributed(rows);
                let viewport_rows = if self.content_alignment() == [AxisAlignment::Start; 2] {
                    bounds.height
                } else {
                    rows
                };
                let offset =
                    self.paint_attributed_text(node.key, bounds, clip, &text, None, viewport_rows);
                self.record_widget_viewport(node.key, bounds, viewport_rows, offset);
            }
            Kind::Widget(crate::Widget::InteractiveChart(chart)) => {
                // The crosshair and tooltip show while focused or hovered.
                let selectors = self.details.selectors;
                let active =
                    selectors.focus == Some(node.key) || selectors.hovered == Some(node.key);
                let parts = self.styles.widget_parts(&self.path, selectors);
                let text = chart.display(bounds.width, bounds.height, active, parts.as_ref());
                self.paint_attributed_text(node.key, bounds, clip, &text, None, bounds.height);
            }
            Kind::Widget(widget) | Kind::MarkedChart { widget, .. } => {
                let (text, scroll) = match (&node.kind, widget) {
                    (Kind::MarkedChart { modes, .. }, crate::Widget::Chart(chart)) => (
                        chart.display_with_markers(bounds.width, bounds.height, modes),
                        None,
                    ),
                    _ => widget.display(
                        crate::editor::EditorCaret {
                            focused: self.details.selectors.focus == Some(node.key),
                            blink_hidden: false,
                        },
                        bounds,
                    ),
                };
                debug_assert!(scroll.is_none(), "editors paint through their own arm");
                self.paint_widget_text(node.key, bounds, clip, &text, (bounds.height, 0));
            }
            Kind::Button {
                styled: Some(label),
                ..
            } => {
                let base = self.widget_style(node);
                let flow = self.text_flow(crate::TextAlign::Start, crate::TextOverflow::Clip);
                let text = (**label)
                    .clone()
                    .with_flow(crate::TextAlign::Start, crate::TextOverflow::Clip);
                let (bounds, clip, rows) =
                    if flow.is_some() || self.content_alignment() != [AxisAlignment::Start; 2] {
                        let bounds = flow.map_or(bounds, |flow| flow.inset(bounds));
                        (bounds, clip.intersection(bounds), bounds.height)
                    } else {
                        (bounds, clip, 1)
                    };
                let (mut glyphs, attributes, _) = self.aligned_attributed_glyphs(
                    &text,
                    bounds,
                    flow.map(|flow| flow.flow),
                    rows,
                    0,
                );
                // Focus and disabled colors and weight replace the label's span colors.
                if !matches!(node.kind, Kind::Button { enabled: true, .. })
                    || Some(node.key) == self.details.selectors.focus
                {
                    for glyph in &mut glyphs {
                        glyph.style = crate::TextStyle::default();
                    }
                }
                self.paint_glyphs_with_attributes(
                    node.key,
                    bounds,
                    clip,
                    base,
                    glyphs,
                    &attributes,
                );
            }
            Kind::Label(text) | Kind::Button { text, .. } => {
                let base = self.widget_style(node);
                let flow = self.text_flow(crate::TextAlign::Start, crate::TextOverflow::Clip);
                let bidi = crate::bidi::active_bidi().affects(text);
                if flow.is_some() || self.content_alignment() != [AxisAlignment::Start; 2] || bidi {
                    // Like the plain path, a reordered label paints its first line.
                    let text = if bidi && flow.is_none() {
                        first_line(text)
                    } else {
                        text
                    };
                    let text = crate::RichText {
                        overflow: crate::TextOverflow::Clip,
                        ..crate::RichText::plain(text)
                    };
                    let bounds = flow.map_or(bounds, |flow| flow.inset(bounds));
                    self.paint_static_text(
                        node.key,
                        bounds,
                        clip.intersection(bounds),
                        &text,
                        flow.map(|flow| flow.flow),
                        base,
                    );
                } else if node.text_selection {
                    let style = self.glyph_style(base);
                    self.paint_selectable_label(node.key, bounds, clip, text, style);
                } else {
                    self.frame.write_text(
                        bounds.x,
                        bounds.y,
                        clip,
                        text,
                        self.color_for(self.glyph_style(base))
                            .text_opacity(self.background.text_opacity),
                    );
                }
            }
            _ => {}
        }
    }

    /// A left edge line and one column of padding on each side surround the
    /// contextual help and key bindings.
    fn paint_system_help(&mut self, bounds: Rect) {
        let style = self.color_for(self.glyph_style(self.theme.text));
        let blank = " ".repeat(usize::from(bounds.width));
        for row in 0..bounds.height {
            let y = bounds.y + i32::from(row);
            self.frame.write_text(bounds.x, y, bounds, &blank, style);
            self.frame
                .write_text(bounds.x, y, bounds, "\u{258f}", style);
        }
        let inner = Rect::new(
            bounds.x + 2,
            bounds.y,
            bounds.width.saturating_sub(3),
            bounds.height,
        );
        if !inner.empty() {
            self.paint_help(HELP_PANEL_KEY, inner, inner);
        }
    }

    fn paint_binding_table(&mut self, node: &Node, bounds: Rect, clip: Rect, help: bool) {
        let table = self.details.binding_table;
        let help = help
            .then_some(self.details.contextual_help)
            .flatten()
            .map(|source| crate::MarkdownDocument::parse(source).into_attributed_text());
        let (mut glyphs, mut attributes): (Vec<_>, Vec<_>) = help
            .as_ref()
            .map_or_else(Vec::new, |help| {
                let limit = if table.is_empty() {
                    bounds.height
                } else {
                    bounds.height.saturating_sub(1).div_ceil(2)
                };
                help.layout(bounds.width, limit, None)
            })
            .into_iter()
            .unzip();
        let help_rows = glyphs.last().map_or(0, |glyph| glyph.row + 1);
        let area = Rect {
            y: bounds.y + i32::from(help_rows),
            height: bounds.height - help_rows,
            ..bounds
        };
        let (settings, colors) = self.styles.resolve_scrollbars(
            &self.path,
            self.details.selectors,
            crate::Scrollbars {
                vertical: crate::ScrollbarAxis {
                    visibility: crate::ScrollbarVisibility::Auto,
                    thickness: 1,
                },
                ..crate::Scrollbars::default()
            },
        );
        let mut width = area.width;
        let (layout, table_glyphs) = loop {
            let (table_glyphs, rows) = crate::chrome::binding_table_layout(table, width);
            let layout = crate::scroll::ScrollLayout::new(
                area,
                Size::new(width, rows),
                0,
                node.flow_scroll.1,
                settings,
            );
            if layout.viewport.width >= width || area.empty() {
                break (layout, table_glyphs);
            }
            width = layout.viewport.width;
        };
        if self.frame.scroll_layout(node.key) != Some(layout) {
            let regions = Arc::make_mut(&mut self.frame.scroll_regions);
            if let Some((_, previous)) = regions.iter_mut().find(|(owner, _)| *owner == node.key) {
                *previous = layout;
            } else {
                regions.push((node.key, layout));
            }
        }
        let offset = layout.state.y;
        let visible = layout.viewport.height;
        for (mut glyph, attribute) in table_glyphs {
            if glyph.row < offset || glyph.row - offset >= visible {
                continue;
            }
            glyph.row = glyph.row - offset + help_rows;
            glyphs.push(glyph);
            attributes.push(attribute);
        }
        self.paint_glyphs_with_attributes(
            node.key,
            bounds,
            clip,
            self.theme.text,
            glyphs,
            &attributes,
        );
        self.paint_scrollbars(node.key, layout, &colors, clip);
    }

    fn paint_help(&mut self, key: Key, bounds: Rect, clip: Rect) {
        let help = self
            .details
            .contextual_help
            .map(|source| crate::MarkdownDocument::parse(source).into_attributed_text());
        let (mut glyphs, attributes): (Vec<_>, Vec<_>) = help
            .as_ref()
            .map_or_else(Vec::new, |help| {
                let help_limit = if !self
                    .details
                    .hints
                    .iter()
                    .any(crate::chrome::KeyHint::visible)
                {
                    bounds.height
                } else {
                    bounds.height.saturating_sub(1).div_ceil(2)
                };
                help.layout(bounds.width, help_limit, None)
            })
            .into_iter()
            .unzip();
        let help_rows = glyphs.last().map_or(0, |glyph| glyph.row + 1);
        let remaining = bounds.height - help_rows;
        let keys = crate::Chrome::KeyPanel { rows: remaining }.display(
            bounds.width,
            self.details.title,
            self.details.subtitle,
            self.details.hints,
        );
        glyphs.extend(
            keys.layout(bounds.width, remaining)
                .into_iter()
                .map(|mut glyph| {
                    glyph.row += help_rows;
                    glyph
                }),
        );
        let rows = glyphs.last().map_or(0, |glyph| glyph.row + 1);
        Self::align_glyphs(bounds, self.content_alignment(), rows, 0, &mut glyphs);
        self.paint_glyphs_with_attributes(key, bounds, clip, self.theme.text, glyphs, &attributes);
    }
}

fn edge_length(edge: Edge, size: Size) -> u16 {
    match edge {
        Edge::Top | Edge::Bottom => size.rows,
        Edge::Left | Edge::Right => size.columns,
    }
}

fn constrain_placement(
    bounds: Rect,
    viewport: Rect,
    margin: EdgeInsets,
    [horizontal, vertical]: [PlacementConstraint; 2],
) -> Rect {
    fn project(
        mode: PlacementConstraint,
        mut start: i32,
        length: u16,
        (leading, trailing): (i32, i32),
        (viewport_start, viewport_end): (i32, i32),
    ) -> i32 {
        if mode == PlacementConstraint::None {
            return start;
        }
        let length = i32::from(length);
        let first = viewport_start.saturating_add(leading);
        let last = viewport_end.saturating_sub(trailing).saturating_sub(length);
        if mode == PlacementConstraint::Inflect {
            let shift = length.saturating_add(leading.max(trailing));
            if start < first {
                start = start.saturating_add(shift);
            } else if start > last {
                start = start.saturating_sub(shift);
            }
        }
        start.clamp(first, last.max(first))
    }

    Rect {
        x: project(
            horizontal,
            bounds.x,
            bounds.width,
            (margin.left, margin.right),
            (viewport.x, viewport.right()),
        ),
        y: project(
            vertical,
            bounds.y,
            bounds.height,
            (margin.top, margin.bottom),
            (viewport.y, viewport.bottom()),
        ),
        ..bounds
    }
}

/// The widest line of `text` in cells under the active width profile. LF,
/// CR LF, NEL, U+2028 and U+2029 end lines.
/// The text before the first hard break, as the plain label path paints.
fn first_line(text: &str) -> &str {
    crate::text_width::rendered(text)
        .find(|&(offset, symbol, width)| {
            text[offset..].starts_with(['\r', '\n']) || (symbol == "\n" && width == 0)
        })
        .map_or(text, |(offset, _, _)| &text[..offset])
}

pub(crate) fn text_columns(text: &str) -> u16 {
    crate::text::max_line_width(text, crate::text::active_profile()).min(usize::from(u16::MAX))
        as u16
}

/// Blank cells, in viewport columns, for the visible part of each wide glyph that a
/// horizontal viewport cuts. Each blank keeps the glyph's colors and pointer target.
fn clipped_wide_glyph_cells(
    glyphs: Vec<TextGlyph<'_>>,
    scroll: u16,
    width: u16,
) -> Vec<TextGlyph<'_>> {
    let end = scroll.saturating_add(width);
    let mut blanks = Vec::new();
    for glyph in glyphs {
        let right = glyph.column.saturating_add(glyph.width);
        let visible = glyph.column.max(scroll)..right.min(end);
        if glyph.width < 2 || visible.is_empty() || (glyph.column >= scroll && right <= end) {
            continue;
        }
        for column in visible {
            blanks.push(TextGlyph {
                column: column - scroll,
                text: " ".to_owned(),
                width: 1,
                source: None,
                ..glyph.clone()
            });
        }
    }
    blanks
}

pub(crate) fn span_columns(spans: &[crate::TextSpan]) -> u16 {
    // A grapheme can cross a style boundary.
    let text: String = spans.iter().map(|span| span.text.as_str()).collect();
    text_columns(&text)
}

pub(crate) fn encode_color(color: Color) -> u32 {
    match color {
        Color::Default => 0,
        Color::White => 1,
        Color::Cyan => 2,
        Color::Indexed(index) => 0x100 | u32::from(index),
        Color::Rgb(red, green, blue) => u32::from_be_bytes([1, red, green, blue]),
    }
}

#[cfg(test)]
mod stream_tests {
    use super::*;
    use crate::Session;

    #[test]
    fn stream_append_reuses_prefix_and_remeasures_changed_rows() {
        let mut session = Session::headless(Size::new(12, 8), Theme::default()).unwrap();
        session
            .set_stylesheet(
                "#stream { layout: stream; } label { text-wrap: wrap; } \
                 .entry:last-of-type { min-height: 2; }",
            )
            .unwrap();
        let root = |text: &str, append| {
            let mut children = vec![
                Node::label(2, text),
                Node::label(3, "second").with_class("entry"),
            ];
            if append {
                children.push(Node::label(4, "third"));
            }
            Node::column(1, children).with_id("stream")
        };
        session.submit(root("first", false)).unwrap();
        let frame = session.draw().unwrap();
        assert_eq!(frame.arranged_bounds(3), Some(Rect::new(0, 1, 12, 2)));
        assert_eq!(session.stream_cache.borrow().reused, 0);

        session.submit(root("first", true)).unwrap();
        let appended = session.draw().unwrap();
        // The first row survives the append. The second lost its last-of-type rule.
        assert_eq!(session.stream_cache.borrow().reused, 1);
        assert_eq!(appended.arranged_bounds(4), Some(Rect::new(0, 2, 12, 1)));

        session.submit(root("one two three four", true)).unwrap();
        let changed = session.draw().unwrap();
        assert_eq!(session.stream_cache.borrow().reused, 1);
        assert_eq!(changed.arranged_bounds(4), Some(Rect::new(0, 3, 12, 1)));

        session.stream_cache.get_mut().clear();
        session.invalidate(crate::Invalidation::Layout);
        assert_eq!(session.draw().unwrap(), changed);
    }
}
