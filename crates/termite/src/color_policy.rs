//! Session palette handling and no-color preference.

use crate::{Color, ColorDepth, Error, Session};

/// How explicit indexed and named terminal colors reach the final frame.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PaletteHandling {
    /// Keep indexed and named colors for the terminal palette. Matches `:ansi`.
    #[default]
    Native,
    /// Resolve indexed and named colors to RGB through the export palette.
    Rgb,
}

/// Where the no-color preference comes from.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum NoColorPreference {
    /// No no-color preference.
    #[default]
    Disabled,
    /// The no-color preference is on.
    Enabled,
    /// Sample `NO_COLOR` from the host environment when the policy is applied.
    /// A present variable enables the preference, even with an empty value.
    Environment,
}

/// A session color policy. The default keeps native palette handling and no
/// no-color preference, which matches sessions that never set a policy.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ColorPolicy {
    /// How palette colors are written.
    pub palette: PaletteHandling,
    /// Whether the no-color preference applies.
    pub no_color: NoColorPreference,
    /// RGB replacements for indexed slots 0 through 15 in RGB palette handling.
    /// Named white and cyan use slots 15 and 14.
    pub ansi_palette: Option<[[u8; 3]; 16]>,
}

impl ColorPolicy {
    /// The default policy.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set how palette colors are written.
    pub fn with_palette(mut self, palette: PaletteHandling) -> Self {
        self.palette = palette;
        self
    }

    /// Set the no-color preference.
    pub fn with_no_color(mut self, no_color: NoColorPreference) -> Self {
        self.no_color = no_color;
        self
    }

    /// Replace the RGB values of indexed slots 0 through 15.
    pub fn with_ansi_palette(mut self, palette: [[u8; 3]; 16]) -> Self {
        self.ansi_palette = Some(palette);
        self
    }

    /// Resolve a color through the export palette and the optional override.
    /// Terminal default colors stay implicit and return `None`.
    pub(crate) fn export_rgb(&self, color: Color) -> Option<[u8; 3]> {
        let slot = match color {
            Color::Indexed(index @ 0..=15) => Some(index),
            Color::White => Some(15),
            Color::Cyan => Some(14),
            _ => None,
        };
        slot.and_then(|slot| self.ansi_palette.map(|palette| palette[usize::from(slot)]))
            .or_else(|| color.rgb())
    }
}

/// The applied policy together with the selector states it produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPolicyState {
    /// The applied policy.
    pub policy: ColorPolicy,
    /// The explicit preference, or the value sampled by the last policy update.
    pub no_color_preference: bool,
    /// Whether `:ansi` matches.
    pub ansi: bool,
    /// Whether `:nocolor` matches. Monochrome depth also activates it.
    pub no_color: bool,
}

impl Session {
    /// Replace the color policy. `NoColorPreference::Environment` samples
    /// `NO_COLOR` once for this update and leaves the environment untouched.
    pub fn set_color_policy(&mut self, policy: ColorPolicy) -> Result<ColorPolicyState, Error> {
        self.ensure_open()?;
        let preference = match policy.no_color {
            NoColorPreference::Disabled => false,
            NoColorPreference::Enabled => true,
            NoColorPreference::Environment => std::env::var_os("NO_COLOR").is_some(),
        };
        let states = self.color_states();
        self.styles.color_policy = policy;
        self.styles.no_color_preference = preference;
        self.reconcile_color_states(states);
        self.color_policy()
    }

    /// The applied color policy and the selector states it produces.
    pub fn color_policy(&self) -> Result<ColorPolicyState, Error> {
        self.ensure_open()?;
        Ok(ColorPolicyState {
            policy: self.styles.color_policy,
            no_color_preference: self.styles.no_color_preference,
            ansi: self.styles.ansi_state(),
            no_color: self.styles.no_color_state(),
        })
    }

    /// Set the color depth the session paints with.
    pub fn set_color_depth(&mut self, depth: ColorDepth) -> Result<(), Error> {
        self.ensure_open()?;
        let states = self.color_states();
        self.styles.depth = depth;
        self.reconcile_color_states(states);
        Ok(())
    }

    fn color_states(&self) -> (bool, bool) {
        (self.styles.ansi_state(), self.styles.no_color_state())
    }

    /// Restyle for changed selector states before the next frame, then
    /// repaint so the completed frame uses the new conversion.
    fn reconcile_color_states(&mut self, before: (bool, bool)) {
        if self.color_states() != before {
            self.stream_cache.get_mut().clear();
            self.invalidate(self.styles.state_invalidation());
            if self.styles.filters_presentation() {
                self.reconcile_visibility();
            } else if self.styles.uses_overflow {
                self.reconcile_focus();
            }
        }
        self.invalidate(crate::Invalidation::Paint);
    }
}
