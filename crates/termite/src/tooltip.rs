//! Automatic hover tooltips for the active screen.

use std::{num::NonZeroU16, time::Duration};

use serde::Serialize;

use crate::{
    AttributedRichText, ComponentId, Error, Invalidation, Key, Rect, RenderedFrame, ScreenKind,
    Session, navigation::Navigation,
};

/// Timing and size limits for automatic tooltips.
///
/// New fields may be added in a minor release, so build it with its
/// constructor or `Default` and the setters rather than a struct literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TooltipOptions {
    /// Session-clock dwell before a pending tooltip appears.
    pub delay: Duration,
    /// Widest surface, in cells, including one padding column on each side. At least 3.
    pub max_width: u16,
}

impl Default for TooltipOptions {
    fn default() -> Self {
        Self {
            delay: Duration::from_millis(500),
            max_width: 40,
        }
    }
}

impl TooltipOptions {
    /// A 500 ms delay and a width of up to 40 cells, the same as `Default`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the dwell before a pending tooltip appears.
    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Set the widest surface in cells, padding included. At least 3.
    pub fn with_max_width(mut self, max_width: u16) -> Self {
        self.max_width = max_width;
        self
    }
}

/// The pending or visible automatic tooltip of the active screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TooltipState {
    /// The hovered component.
    pub target: Key,
    /// The nearest component, the target or an ancestor, that supplies the content.
    pub source: Key,
    /// Whether the tooltip is shown; otherwise it is waiting for its delay.
    pub visible: bool,
    /// Viewport-local surface bounds while visible.
    pub bounds: Option<Rect>,
    /// Session-clock time left before a pending tooltip appears.
    #[serde(serialize_with = "millis")]
    pub remaining: Duration,
}

fn millis<S: serde::Serializer>(value: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_u64(u64::try_from(value.as_millis()).unwrap_or(u64::MAX))
}

struct Request {
    target: ComponentId,
    source: ComponentId,
    anchor: (u16, u16),
    requested: Duration,
    visible: bool,
}

#[derive(Default)]
pub(crate) struct AutomaticTooltip {
    options: TooltipOptions,
    request: Option<Request>,
}

struct Placement {
    bounds: Rect,
    clip: Rect,
    content: AttributedRichText,
    rows: u16,
    columns: u16,
}

impl Session {
    /// Configure the dwell and maximum width of automatic tooltips.
    pub fn set_tooltip_options(&mut self, options: TooltipOptions) -> Result<(), Error> {
        self.ensure_open()?;
        if options.max_width < 3 {
            return Err(Error::InvalidSize);
        }
        if self.tooltip.options != options {
            self.tooltip.options = options;
            if self
                .tooltip
                .request
                .as_ref()
                .is_some_and(|request| request.visible)
            {
                self.invalidate(Invalidation::Paint);
            }
        }
        Ok(())
    }

    /// The tooltip timing and size limits.
    pub fn tooltip_options(&self) -> Result<TooltipOptions, Error> {
        self.ensure_open()?;
        Ok(self.tooltip.options)
    }

    /// The pending or visible automatic tooltip, after revealing any that are due.
    pub fn tooltip(&mut self) -> Result<Option<TooltipState>, Error> {
        self.ensure_open()?;
        self.refresh_stylesheet();
        self.refresh_frame()?;
        let Some(request) = &self.tooltip.request else {
            return Ok(None);
        };
        let due = request.requested.saturating_add(self.tooltip.options.delay);
        Ok(Some(TooltipState {
            target: request.target.key,
            source: request.source.key,
            visible: request.visible,
            bounds: request
                .visible
                .then(|| self.tooltip_placement())
                .flatten()
                .map(|placement| placement.bounds),
            remaining: due.saturating_sub(self.scheduler.now()),
        }))
    }

    /// Cancel a pending tooltip and remove a visible one.
    pub(crate) fn clear_tooltip(&mut self) {
        if self
            .tooltip
            .request
            .take()
            .is_some_and(|request| request.visible)
        {
            self.invalidate(Invalidation::Paint);
        }
    }

    fn tooltip_source(&self, target: ComponentId) -> Option<ComponentId> {
        let root = self.root.as_ref()?;
        let mut path = self.components.ancestors_including(Some(target.key));
        if path.next().map(|node| node.id) != Some(target) {
            return None;
        }
        std::iter::once(target)
            .chain(path.map(|node| node.id))
            .find(|id| root.find(id.key).is_some_and(|node| node.tooltip.is_some()))
    }

    /// Follow an uncaptured pointer move. A different target or source restarts the dwell.
    pub(crate) fn hover_tooltip(&mut self, hovered: Option<ComponentId>, cell: (u16, u16)) {
        let Some((target, source)) =
            hovered.and_then(|target| Some((target, self.tooltip_source(target)?)))
        else {
            self.clear_tooltip();
            return;
        };
        if let Some(request) = &mut self.tooltip.request
            && request.target == target
            && request.source == source
        {
            if !request.visible {
                request.anchor = cell;
            }
            return;
        }
        self.clear_tooltip();
        self.tooltip.request = Some(Request {
            target,
            source,
            anchor: cell,
            requested: self.scheduler.now(),
            visible: false,
        });
    }

    /// Cancel a request whose target or source was removed, remounted or lost its content.
    pub(crate) fn reconcile_tooltip(&mut self) {
        let Some(request) = &self.tooltip.request else {
            return;
        };
        let (target, source, visible) = (request.target, request.source, request.visible);
        if self.component(target.key).map(|node| node.id) != Some(target)
            || self.tooltip_source(target) != Some(source)
        {
            self.clear_tooltip();
        } else if visible {
            self.invalidate(Invalidation::Paint);
        }
    }

    /// Reveal a pending tooltip whose dwell has elapsed on the session clock.
    /// The session-clock time at which a pending tooltip appears.
    pub(crate) fn tooltip_reveal_time(&self) -> Option<Duration> {
        self.tooltip
            .request
            .as_ref()
            .filter(|request| !request.visible)
            .map(|request| request.requested.saturating_add(self.tooltip.options.delay))
    }

    pub(crate) fn reveal_due_tooltip(&mut self, now: Duration) {
        let delay = self.tooltip.options.delay;
        if let Some(request) = &mut self.tooltip.request
            && !request.visible
            && now >= request.requested.saturating_add(delay)
        {
            request.visible = true;
            self.invalidate(Invalidation::Paint);
        }
    }

    pub(crate) fn tooltip_screen_changed(&mut self) {
        self.tooltip.request = None;
    }

    fn tooltip_placement(&self) -> Option<Placement> {
        let request = self
            .tooltip
            .request
            .as_ref()
            .filter(|request| request.visible)?;
        let content = self
            .root
            .as_ref()?
            .find(request.source.key)?
            .tooltip
            .as_ref()?;
        let viewport = active_viewport(&self.navigation, self.size);
        let cap = self.tooltip.options.max_width.min(viewport.width);
        let inner = NonZeroU16::new(cap.saturating_sub(2))?;
        let content = AttributedRichText::new(content.word_wrapped_spans(inner));
        let rows = content
            .as_text()
            .total_rows(inner.get(), None)
            .min(viewport.height);
        let columns = content
            .layout(inner.get(), rows, None)
            .iter()
            .map(|(glyph, _)| glyph.column + glyph.width)
            .max()?;
        let (width, height) = (columns + 2, rows);
        let (column, row) = (i32::from(request.anchor.0), i32::from(request.anchor.1));
        let below = row + 1;
        let above = row - i32::from(height);
        let y = if below + i32::from(height) <= viewport.bottom() {
            below
        } else if above >= viewport.y {
            above
        } else {
            (viewport.bottom() - i32::from(height)).max(viewport.y)
        };
        let x = column
            .min(viewport.right() - i32::from(width))
            .max(viewport.x);
        Some(Placement {
            bounds: Rect::new(x, y, width, height),
            clip: viewport,
            content,
            rows,
            columns,
        })
    }

    pub(crate) fn paint_tooltip(&self, frame: &mut RenderedFrame) {
        let Some(placement) = self.tooltip_placement() else {
            return;
        };
        let style = self
            .styles
            .tooltip_style(self.selector_context(), self.theme);
        let glyphs = placement
            .content
            .layout(placement.columns, placement.rows, None);
        frame.paint_tooltip(placement.bounds, placement.clip, &glyphs, style);
    }
}

fn active_viewport(navigation: &Navigation, size: crate::Size) -> Rect {
    let screen = Rect::new(0, 0, size.columns, size.rows);
    match navigation.kind {
        ScreenKind::Screen => screen,
        ScreenKind::Modal { bounds } => bounds.intersection(screen),
    }
}
