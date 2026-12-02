//! Opt-in attributed labels shared by controls and collection items.

use crate::{
    AttributedRichText, AttributedTextSpan, ComponentId, Error, InteractionInput, Key, Node,
    PointerButton, PointerKind, Rect, Session, TextSpan, TextStyle, TextTarget, Widget,
    WidgetOutcome, view::Kind,
};

/// Whether an attributed label can be measured, painted and targeted.
pub(crate) fn valid(label: &AttributedRichText) -> bool {
    label.as_text().spans.iter().all(|span| {
        !span
            .text
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\t' | '\r' | '\n'))
            && match &span.target {
                Some(TextTarget::Link(url)) => {
                    !url.is_empty() && !url.chars().any(char::is_control)
                }
                _ => true,
            }
    })
}

/// The label's authored lines as attributed runs.
pub(crate) fn lines(label: &AttributedRichText) -> Vec<Vec<AttributedTextSpan>> {
    let mut lines = vec![Vec::new()];
    for span in label.clone().into_spans() {
        let mut rest = span.span.text.as_str();
        loop {
            let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
            if end > 0 {
                lines
                    .last_mut()
                    .expect("one line")
                    .push(with_text(&span, &rest[..end]));
            }
            if end == rest.len() {
                break;
            }
            let skip = if rest[end..].starts_with("\r\n") {
                2
            } else {
                1
            };
            rest = &rest[end + skip..];
            lines.push(Vec::new());
        }
    }
    lines
}

/// The first authored line, optionally without trailing whitespace.
pub(crate) fn first_line(label: &AttributedRichText, trim_end: bool) -> Vec<AttributedTextSpan> {
    let mut line = lines(label).swap_remove(0);
    if trim_end {
        while let Some(last) = line.last_mut() {
            let trimmed = last.span.text.trim_end().len();
            last.span.text.truncate(trimmed);
            if !last.span.text.is_empty() {
                break;
            }
            line.pop();
        }
    }
    line
}

/// Rendered width of the widest authored line.
pub(crate) fn columns(spans: &[AttributedTextSpan]) -> u16 {
    let text: String = spans.iter().map(|span| span.span.text.as_str()).collect();
    crate::render::text_columns(&text)
}

/// Apply the colors and weight a control reserves for an active state over the label's runs.
pub(crate) fn with_state(
    spans: Vec<AttributedTextSpan>,
    state: TextStyle,
) -> Vec<AttributedTextSpan> {
    spans
        .into_iter()
        .map(|mut span| {
            let own = span.span.style;
            span.span.style = TextStyle {
                foreground: state.foreground.or(own.foreground),
                background: state.background.or(own.background),
                bold: state.bold.or(own.bold),
            };
            span
        })
        .collect()
}

/// An unattributed run in the control's state style.
pub(crate) fn plain(text: impl Into<String>, style: TextStyle) -> AttributedTextSpan {
    TextSpan::plain(text).styled(style).into()
}

/// A primary press over an explicit inline target in a styled control label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LabelPress {
    owner: ComponentId,
    item: Option<Key>,
    target: TextTarget,
    deferred: bool,
}

impl Session {
    /// Report the inline target of a styled control label after a completed
    /// primary click whose press and release name the same mounted owner,
    /// item and visible target. A press over such a target in a choice, tree
    /// or pane caption defers the control's own press outcome to the matching
    /// release, after the text activation, while focus still moves on press;
    /// a button keeps its release action.
    /// Returns whether the input was consumed here.
    pub(crate) fn route_label_target(
        &mut self,
        hit: Option<Key>,
        input: &InteractionInput,
    ) -> Result<bool, Error> {
        let InteractionInput::Pointer {
            column,
            row,
            pointer,
            modifiers,
        } = *input
        else {
            return Ok(false);
        };
        match pointer {
            PointerKind::Down(PointerButton::Left) => {
                let press = self.label_press_at(hit, column, row)?;
                let deferred = press.as_ref().is_some_and(|press| press.deferred);
                if let Some(press) = press.as_ref().filter(|press| press.deferred)
                    && self.focusable(press.owner.key)
                {
                    // A plain press focuses the control on press; keep that timing.
                    self.set_focus(Some(press.owner.key));
                }
                self.routing.label_press = press;
                Ok(deferred)
            }
            PointerKind::Up(PointerButton::Left) => {
                let Some(pressed) = self.routing.label_press.take() else {
                    return Ok(false);
                };
                if self.label_press_at(hit, column, row)?.as_ref() != Some(&pressed) {
                    return Ok(false);
                }
                let key = pressed.owner.key;
                self.queue_widget(
                    key,
                    WidgetOutcome::TextActivated {
                        target: pressed.target,
                    },
                );
                if pressed.deferred {
                    let press = InteractionInput::Pointer {
                        column,
                        row,
                        pointer: PointerKind::Down(PointerButton::Left),
                        modifiers,
                    };
                    if !self.route_widget(key, &press)? {
                        self.route_pane(key, &press)?;
                    }
                }
                Ok(pressed.deferred)
            }
            PointerKind::Down(_) | PointerKind::Up(_) => {
                self.routing.label_press = None;
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    fn label_press_at(
        &mut self,
        hit: Option<Key>,
        column: u16,
        row: u16,
    ) -> Result<Option<LabelPress>, Error> {
        let Some(key) = hit else {
            return Ok(None);
        };
        let Some(owner) = self.component(key).map(|component| component.id) else {
            return Ok(None);
        };
        if self
            .routing
            .capture_owner()
            .or(self.routing.scroll_pointer.capture())
            .is_some()
            || !self
                .root
                .as_ref()
                .and_then(|root| root.find(key))
                .is_some_and(has_label_targets)
        {
            return Ok(None);
        }
        let frame = self.refresh_frame()?;
        let Some(target) = frame
            .text_target(column, row)
            .filter(|(owner, _)| *owner == key)
            .map(|(_, target)| target.clone())
        else {
            return Ok(None);
        };
        let menu = frame.select_menu().filter(|menu| {
            menu.key == key && menu.clip.contains(i32::from(column), i32::from(row))
        });
        let geometry = frame.widget_geometry(key);
        let node = self
            .root
            .as_ref()
            .and_then(|root| root.find(key))
            .expect("label owner is mounted");
        let relative = |bounds: Rect| {
            let x = u16::try_from(i32::from(column) - bounds.x).ok();
            let y = u16::try_from(i32::from(row) - bounds.y).ok();
            x.zip(y).map(|(x, y)| (x, y, bounds.height))
        };
        let item = match &node.kind {
            Kind::Widget(Widget::Choice(choice)) => match menu {
                Some(menu) => {
                    relative(menu.items).and_then(|(_, y, rows)| choice.item_at_row(y, rows, true))
                }
                None => geometry
                    .and_then(|geometry| relative(geometry.bounds))
                    .and_then(|(_, y, rows)| choice.item_at_row(y, rows, false)),
            },
            Kind::Widget(Widget::Tree(tree)) => geometry
                .and_then(|geometry| relative(geometry.bounds))
                .and_then(|(_, y, rows)| tree.entry_at_row(y, rows)),
            Kind::Panes(panes) => geometry
                .and_then(|geometry| relative(geometry.bounds))
                .and_then(|(x, _, _)| match panes.mode {
                    crate::PaneMode::Tabs => panes.click(x).flatten(),
                    _ => panes.items.first().map(|pane| pane.node.key),
                }),
            _ => None,
        };
        Ok(Some(LabelPress {
            owner,
            item,
            target,
            deferred: !matches!(node.kind, Kind::Button { .. }),
        }))
    }
}

/// Whether a node is an enabled control that paints styled labels.
fn has_label_targets(node: &Node) -> bool {
    match &node.kind {
        Kind::Button {
            styled: Some(_),
            enabled: true,
            ..
        } => true,
        Kind::Widget(Widget::Choice(choice)) => choice.has_styled_labels() && choice.enabled(),
        Kind::Widget(Widget::Tree(tree)) => tree.has_styled_labels(),
        Kind::Panes(panes) => !panes.styled_labels.is_empty(),
        _ => false,
    }
}

fn with_text(span: &AttributedTextSpan, text: &str) -> AttributedTextSpan {
    AttributedTextSpan {
        span: TextSpan {
            text: text.to_owned(),
            style: span.span.style,
            target: span.span.target.clone(),
        },
        attributes: span.attributes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: &str) -> AttributedRichText {
        AttributedRichText::from_markup(value).unwrap()
    }

    #[test]
    fn splits_lines_across_runs() {
        let label = text("A[italic]界\r\nB[/] C\nD");
        let lines = lines(&label);
        assert_eq!(lines.len(), 3);
        assert_eq!(columns(&lines[0]), 3);
        assert_eq!(lines[1].len(), 2);
        assert_eq!(first_line(&text("ab  [bold] [/]\nc"), true).len(), 1);
        assert!(!valid(&text("a\u{7}b")));
        assert!(valid(&text("a\tb\nc")));
    }
}
