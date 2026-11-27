use crate::{
    Key, Style, ViewError,
    view::{Kind, Node},
};

/// What a committed reactive update invalidates.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Invalidation {
    #[default]
    None,
    Paint,
    Layout,
}

/// Changes to a mounted component. These edits never replace its identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Property {
    Text(String),
    Style(Option<Style>),
    Scroll { x: u16, y: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub key: Key,
    pub property: Property,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Changes {
    pub keys: Vec<Key>,
    pub invalidation: Invalidation,
}

impl Node {
    pub(crate) fn apply_update(&mut self, change: &Update) -> Result<Invalidation, ViewError> {
        let Some(node) = self.find_mut(change.key) else {
            return Err(ViewError::UnknownComponent(change.key));
        };
        match (&change.property, &mut node.kind) {
            (Property::Style(style), _) => replace(&mut node.style, style, Invalidation::Paint),
            (Property::Text(value), Kind::Label(text) | Kind::Button { text, .. }) => {
                replace(text, value, Invalidation::Paint)
            }
            (
                Property::Scroll { x, y },
                Kind::Scroll {
                    x: old_x, y: old_y, ..
                },
            ) => {
                if (*old_x, *old_y) == (*x, *y) {
                    return Ok(Invalidation::None);
                }
                (*old_x, *old_y) = (*x, *y);
                Ok(Invalidation::Layout)
            }
            _ => Err(ViewError::UnsupportedProperty(change.key)),
        }
    }
}

fn replace<T: PartialEq + Clone>(
    target: &mut T,
    value: &T,
    invalidation: Invalidation,
) -> Result<Invalidation, ViewError> {
    if target == value {
        return Ok(Invalidation::None);
    }
    target.clone_from(value);
    Ok(invalidation)
}
