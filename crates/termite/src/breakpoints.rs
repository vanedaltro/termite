//! Responsive breakpoint classes for the active screen.

use serde::{Deserialize, Serialize};

use crate::{Error, Key, Session, Size, navigation::Navigation};

/// One `(threshold, class)` pair of a breakpoint axis.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(from = "(u16, String)", into = "(u16, String)")]
pub struct Breakpoint {
    /// The smallest width or height, in cells, that selects the class.
    pub threshold: u16,
    /// The class added to the active screen's root node.
    pub class: String,
}

impl From<(u16, String)> for Breakpoint {
    fn from((threshold, class): (u16, String)) -> Self {
        Self { threshold, class }
    }
}

impl From<Breakpoint> for (u16, String) {
    fn from(breakpoint: Breakpoint) -> Self {
        (breakpoint.threshold, breakpoint.class)
    }
}

/// Ordered horizontal and vertical breakpoints.
///
/// For the session declaration, a missing axis has no breakpoints. For a
/// screen declaration, a missing axis inherits the session axis, while an
/// empty axis declares that the screen has no breakpoints on it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Breakpoints {
    /// Breakpoints on the viewport width, in ascending thresholds.
    pub horizontal: Option<Vec<Breakpoint>>,
    /// Breakpoints on the viewport height, in ascending thresholds.
    pub vertical: Option<Vec<Breakpoint>>,
}

impl Breakpoints {
    /// Declare the width thresholds and their classes, in ascending order.
    #[must_use]
    pub fn with_horizontal<C: Into<String>>(
        mut self,
        breakpoints: impl IntoIterator<Item = (u16, C)>,
    ) -> Self {
        self.horizontal = Some(collect(breakpoints));
        self
    }

    /// Declare the height thresholds and their classes, in ascending order.
    #[must_use]
    pub fn with_vertical<C: Into<String>>(
        mut self,
        breakpoints: impl IntoIterator<Item = (u16, C)>,
    ) -> Self {
        self.vertical = Some(collect(breakpoints));
        self
    }

    fn validate(&self) -> Result<(), Error> {
        let mut classes = Vec::new();
        for axis in [&self.horizontal, &self.vertical].into_iter().flatten() {
            let ascending = axis
                .windows(2)
                .all(|pair| pair[0].threshold < pair[1].threshold);
            if !ascending {
                return Err(Error::InvalidBreakpoints);
            }
            for breakpoint in axis {
                if !crate::stylesheet::is_identifier(&breakpoint.class)
                    || classes.contains(&breakpoint.class.as_str())
                {
                    return Err(Error::InvalidBreakpoints);
                }
                classes.push(&breakpoint.class);
            }
        }
        Ok(())
    }
}

fn collect<C: Into<String>>(breakpoints: impl IntoIterator<Item = (u16, C)>) -> Vec<Breakpoint> {
    breakpoints
        .into_iter()
        .map(|(threshold, class)| Breakpoint {
            threshold,
            class: class.into(),
        })
        .collect()
}

/// The class of the largest threshold not above `dimension`.
fn axis_class(axis: &[Breakpoint], dimension: u16) -> Option<&str> {
    axis.iter()
        .rev()
        .find(|breakpoint| dimension >= breakpoint.threshold)
        .map(|breakpoint| breakpoint.class.as_str())
}

/// Breakpoint classes resolved for one screen root.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ScreenClasses<'a> {
    pub(crate) root: Option<Key>,
    pub(crate) classes: [Option<&'a str>; 2],
}

impl ScreenClasses<'_> {
    pub(crate) fn matches(&self, key: Key, class: &str) -> bool {
        self.root == Some(key) && self.classes.contains(&Some(class))
    }
}

/// Resolve the classes of a screen declaration against the session declaration.
pub(crate) fn resolve<'a>(
    session: &'a Breakpoints,
    screen: &'a Breakpoints,
    root: Option<Key>,
    size: Size,
) -> ScreenClasses<'a> {
    let horizontal = screen.horizontal.as_ref().or(session.horizontal.as_ref());
    let vertical = screen.vertical.as_ref().or(session.vertical.as_ref());
    ScreenClasses {
        root,
        classes: [
            horizontal.and_then(|axis| axis_class(axis, size.columns)),
            vertical.and_then(|axis| axis_class(axis, size.rows)),
        ],
    }
}

impl Navigation {
    pub(crate) fn screen_classes<'a>(
        &'a self,
        session: &'a Breakpoints,
        root: Option<Key>,
        size: Size,
    ) -> ScreenClasses<'a> {
        resolve(session, &self.breakpoints, root, size)
    }
}

impl Session {
    /// Replace the session breakpoints that every screen inherits unless it
    /// declares its own axis. A rejected declaration keeps the previous one.
    pub fn set_breakpoints(&mut self, breakpoints: Breakpoints) -> Result<(), Error> {
        self.ensure_open()?;
        breakpoints.validate()?;
        if self.breakpoints != breakpoints {
            self.breakpoints = breakpoints;
            self.invalidate(crate::Invalidation::Layout);
        }
        Ok(())
    }

    /// The session breakpoints.
    pub fn breakpoints(&self) -> Result<&Breakpoints, Error> {
        self.ensure_open()?;
        Ok(&self.breakpoints)
    }

    /// Replace the active screen's breakpoints. Each declared axis replaces
    /// the session axis while the screen is active, and the screen keeps its
    /// declaration while suspended.
    pub fn set_screen_breakpoints(&mut self, breakpoints: Breakpoints) -> Result<(), Error> {
        self.ensure_open()?;
        breakpoints.validate()?;
        if self.navigation.breakpoints != breakpoints {
            self.navigation.breakpoints = breakpoints;
            self.invalidate(crate::Invalidation::Layout);
        }
        Ok(())
    }

    /// The active screen's breakpoints.
    pub fn screen_breakpoints(&self) -> Result<&Breakpoints, Error> {
        self.ensure_open()?;
        Ok(&self.navigation.breakpoints)
    }

    /// The breakpoint classes the active screen carries at the current size,
    /// horizontal first.
    pub fn breakpoint_classes(&self) -> Result<Vec<&str>, Error> {
        self.ensure_open()?;
        Ok(self
            .active_screen_classes()
            .classes
            .into_iter()
            .flatten()
            .collect())
    }

    pub(crate) fn active_screen_classes(&self) -> ScreenClasses<'_> {
        self.navigation.screen_classes(
            &self.breakpoints,
            self.root.as_ref().map(|root| root.key),
            self.size,
        )
    }
}
