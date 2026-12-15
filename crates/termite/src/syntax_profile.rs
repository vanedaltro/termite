//! Grammar-backed TextArea syntax profiles.
//!
//! A session owns a registry of grammars, named themes and profiles. A profile
//! combines one installed grammar, a compiled highlight query and a theme.
//! Parsing and query evaluation need the optional `syntax` feature. Without it
//! the catalog reports the feature as unavailable and every mutation fails with
//! [`crate::Error::UnsupportedOperation`].

use std::{collections::BTreeMap, ops::Range, sync::Arc};

use crate::{Color, TextAttributeOverrides, TextStyle, Underline};

/// One composed syntax run in UTF-8 byte offsets.
pub(crate) type SyntaxRun = (Range<usize>, TextStyle, TextAttributeOverrides);

/// Composed syntax paint for one editor text revision.
pub(crate) type SyntaxPaint = Arc<[SyntaxRun]>;

/// Style fields assigned to one highlight capture. Unset fields inherit from
/// broader captures and then from the editor surface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SyntaxStyle {
    /// The text color.
    pub foreground: Option<Color>,
    /// The background color.
    pub background: Option<Color>,
    /// Bold.
    pub bold: Option<bool>,
    /// Dim.
    pub dim: Option<bool>,
    /// Italic.
    pub italic: Option<bool>,
    /// The underline.
    pub underline: Option<Underline>,
    /// Strikethrough.
    pub strike: Option<bool>,
    /// Swapped foreground and background.
    pub reverse: Option<bool>,
}

impl SyntaxStyle {
    /// A style that sets nothing, so every field inherits.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the text color.
    pub fn foreground(mut self, color: Color) -> Self {
        self.foreground = Some(color);
        self
    }

    /// Set the background color.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Set bold.
    pub fn bold(mut self, bold: bool) -> Self {
        self.bold = Some(bold);
        self
    }

    /// Set dim.
    pub fn dim(mut self, dim: bool) -> Self {
        self.dim = Some(dim);
        self
    }

    /// Set italic.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = Some(italic);
        self
    }

    /// Set the underline.
    pub fn underline(mut self, underline: Underline) -> Self {
        self.underline = Some(underline);
        self
    }

    /// Set strikethrough.
    pub fn strike(mut self, strike: bool) -> Self {
        self.strike = Some(strike);
        self
    }

    /// Set swapped foreground and background.
    pub fn reverse(mut self, reverse: bool) -> Self {
        self.reverse = Some(reverse);
        self
    }

    /// Overlay the fields this style sets onto `self`.
    #[cfg_attr(not(feature = "syntax"), allow(dead_code))]
    fn compose(&mut self, over: &Self) {
        macro_rules! take {
            ($($field:ident),*) => {$(
                if over.$field.is_some() {
                    self.$field = over.$field;
                }
            )*};
        }
        take!(
            foreground, background, bold, dim, italic, underline, strike, reverse
        );
    }

    #[cfg_attr(not(feature = "syntax"), allow(dead_code))]
    fn split(self) -> (TextStyle, TextAttributeOverrides) {
        (
            {
                let mut value = TextStyle::new();
                value.foreground = self.foreground;
                value.background = self.background;
                value.bold = self.bold;
                value
            },
            {
                let mut value = TextAttributeOverrides::NONE;
                value.dim = self.dim;
                value.italic = self.italic;
                value.underline = self.underline;
                value.strike = self.strike;
                value.reverse = self.reverse;
                value
            },
        )
    }
}

/// A named mapping from query capture names to style fields. Capture names
/// match exactly, as in the pinned Textual theme lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyntaxTheme {
    styles: BTreeMap<String, SyntaxStyle>,
}

impl SyntaxTheme {
    /// A theme with no capture styles.
    pub fn new() -> Self {
        Self::default()
    }

    /// Assign the style for one capture name such as `string` or `keyword.function`.
    pub fn style(mut self, capture: impl Into<String>, style: SyntaxStyle) -> Self {
        self.styles.insert(capture.into(), style);
        self
    }

    /// The capture styles, by capture name.
    pub fn styles(&self) -> &BTreeMap<String, SyntaxStyle> {
        &self.styles
    }

    /// The packaged `termite` theme, using indexed terminal colors.
    pub fn termite() -> Self {
        let color = |index| SyntaxStyle::new().foreground(Color::Indexed(index));
        let mut theme = Self::new();
        for (captures, style) in [
            (
                &["comment"][..],
                SyntaxStyle::new()
                    .foreground(Color::Indexed(8))
                    .italic(true),
            ),
            (
                &["string", "string.special", "string.documentation"][..],
                color(2),
            ),
            (&["regex", "string.regex", "escape"][..], color(6)),
            (
                &["number", "float", "boolean", "constant", "constant.builtin"][..],
                color(3),
            ),
            (
                &[
                    "keyword",
                    "keyword.function",
                    "keyword.return",
                    "keyword.operator",
                    "conditional",
                    "repeat",
                    "include",
                    "exception",
                    "storageclass",
                ][..],
                color(5).bold(true),
            ),
            (
                &[
                    "function",
                    "function.call",
                    "function.builtin",
                    "method",
                    "method.call",
                    "constructor",
                ][..],
                color(4),
            ),
            (
                &["type", "type.builtin", "type.class", "class"][..],
                color(6),
            ),
            (
                &[
                    "property",
                    "css.property",
                    "json.label",
                    "toml.type",
                    "yaml.field",
                    "field",
                ][..],
                color(6),
            ),
            (&["tag", "html.end_tag_error"][..], color(1)),
            (
                &["attribute", "tag.attribute", "parameter", "toml.datetime"][..],
                color(3),
            ),
            (&["list.marker", "inline_code"][..], color(3)),
            (
                &["heading", "heading.marker", "bold"][..],
                SyntaxStyle::new().bold(true),
            ),
            (&["italic"][..], SyntaxStyle::new().italic(true)),
            (&["strikethrough"][..], SyntaxStyle::new().strike(true)),
            (
                &["link.uri", "link.label"][..],
                color(4).underline(Underline::Single),
            ),
            (&["json.null", "yaml.null", "none"][..], color(5)),
            (
                &["json.error", "error"][..],
                color(1).underline(Underline::Single),
            ),
        ] {
            for capture in captures {
                theme.styles.insert((*capture).into(), style);
            }
        }
        theme
    }
}

/// A named grammar, highlight query and theme selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxProfile {
    /// The grammar's name.
    pub grammar: String,
    /// The registered syntax theme's name.
    pub theme: String,
    /// Highlight query source. `None` uses the grammar's packaged query.
    pub query: Option<String>,
}

impl SyntaxProfile {
    /// A profile of `grammar` and `theme` with the grammar's packaged query.
    pub fn new(grammar: impl Into<String>, theme: impl Into<String>) -> Self {
        Self {
            grammar: grammar.into(),
            theme: theme.into(),
            query: None,
        }
    }

    /// Use this highlight query source instead of the packaged one.
    pub fn query(mut self, source: impl Into<String>) -> Self {
        self.query = Some(source.into());
        self
    }
}

/// One installed grammar in the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxGrammarInfo {
    /// The grammar's name.
    pub name: String,
    /// The parser ABI the grammar was generated with.
    pub abi: u32,
    /// Whether the grammar ships with Termite's optional catalog.
    pub packaged: bool,
    /// Whether the grammar has a packaged highlight query.
    pub packaged_query: bool,
}

/// The installed syntax catalog for a session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyntaxCatalog {
    /// Whether this library supports grammar-backed highlighting.
    pub available: bool,
    /// The installed grammars.
    pub grammars: Vec<SyntaxGrammarInfo>,
    /// The registered theme names.
    pub themes: Vec<String>,
    /// The registered profile names.
    pub profiles: Vec<String>,
}

/// Whether this build supports grammar-backed TextArea highlighting.
pub const fn syntax_highlighting_available() -> bool {
    cfg!(feature = "syntax")
}

#[cfg_attr(not(feature = "syntax"), allow(dead_code))]
fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

#[cfg(not(feature = "syntax"))]
mod registry {
    use super::*;

    const UNAVAILABLE: crate::Error =
        crate::Error::unsupported("syntax profiles require the syntax feature");

    #[derive(Default)]
    pub(crate) struct SyntaxRegistry;

    impl SyntaxRegistry {
        pub(crate) fn catalog(&self) -> SyntaxCatalog {
            SyntaxCatalog::default()
        }

        pub(crate) fn has_profile(&self, _: &str) -> bool {
            false
        }

        pub(crate) fn define_theme(&mut self, _: &str, _: SyntaxTheme) -> Result<(), crate::Error> {
            Err(UNAVAILABLE)
        }

        pub(crate) fn define_profile(
            &mut self,
            _: &str,
            _: SyntaxProfile,
        ) -> Result<(), crate::Error> {
            Err(UNAVAILABLE)
        }

        pub(crate) fn remove_theme(&mut self, _: &str) -> Result<(), crate::Error> {
            Err(UNAVAILABLE)
        }

        pub(crate) fn remove_profile(&mut self, _: &str) -> Result<(), crate::Error> {
            Err(UNAVAILABLE)
        }

        pub(crate) fn remove_grammar(&mut self, _: &str) -> Result<(), crate::Error> {
            Err(UNAVAILABLE)
        }

        pub(crate) fn paint(&self, _: crate::Key, _: &str, _: &str) -> Option<SyntaxPaint> {
            None
        }

        pub(crate) fn unavailable() -> crate::Error {
            UNAVAILABLE
        }

        pub(crate) fn forget(&self, _: crate::Key) {}
    }
}

#[cfg(feature = "syntax")]
mod registry {
    use std::{cell::RefCell, collections::HashMap};

    use streaming_iterator::StreamingIterator;
    use tree_sitter::{Language, Parser, Query, QueryCursor};

    use super::*;

    struct Grammar {
        language: Language,
        packaged_query: Option<&'static str>,
        packaged: bool,
    }

    struct Profile {
        grammar: String,
        theme: String,
        query: Arc<Query>,
        source: Option<String>,
        /// Changes when the grammar or query changes, invalidating captures.
        query_generation: u64,
    }

    struct Theme {
        styles: SyntaxTheme,
        generation: u64,
    }

    /// Raw query captures: byte range, pattern index and capture index.
    type Captures = Arc<Vec<(Range<usize>, usize, u32)>>;

    struct CacheEntry {
        profile: String,
        query_generation: u64,
        theme_generation: u64,
        text: String,
        captures: Captures,
        paint: SyntaxPaint,
    }

    pub(crate) struct SyntaxRegistry {
        grammars: BTreeMap<String, Grammar>,
        themes: BTreeMap<String, Theme>,
        profiles: BTreeMap<String, Profile>,
        generation: u64,
        cache: RefCell<HashMap<crate::Key, CacheEntry>>,
    }

    impl Default for SyntaxRegistry {
        fn default() -> Self {
            let mut registry = Self {
                grammars: BTreeMap::new(),
                themes: BTreeMap::new(),
                profiles: BTreeMap::new(),
                generation: 0,
                cache: RefCell::default(),
            };
            for (name, language, query) in super::packaged::catalog() {
                registry.grammars.insert(
                    name.into(),
                    Grammar {
                        language,
                        packaged_query: Some(query),
                        packaged: true,
                    },
                );
            }
            registry.themes.insert(
                "termite".into(),
                Theme {
                    styles: SyntaxTheme::termite(),
                    generation: 0,
                },
            );
            registry
        }
    }

    fn invalid(message: impl Into<String>) -> crate::Error {
        crate::Error::invalid_syntax(message)
    }

    /// Compile a highlight query, rejecting unknown field names first.
    ///
    /// Tree-sitter's query parser (`ts_query__parse_pattern` in `query.c`,
    /// through at least 0.27.3) leaks the capture list of a field-prefixed
    /// pattern such as `value: (string) @s` when the field name does not
    /// exist in the grammar: that `return TSQueryErrorField` skips the
    /// `capture_quantifiers_delete` its other error paths call. The leak is
    /// small but repeats for every rejected query, so caller-provided queries
    /// never reach that path: an unknown field fails here with the error
    /// tree-sitter itself reports.
    fn compile_query(language: &Language, source: &str) -> Result<Query, tree_sitter::QueryError> {
        if let Some((offset, name)) = unknown_field(language, source) {
            let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
            // Like tree-sitter, the message names the field up to the first
            // character that cannot start a name.
            let shown = name
                .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .map_or(name, |end| &name[..end]);
            return Err(tree_sitter::QueryError {
                row: source[..offset].matches('\n').count(),
                column: offset - line_start,
                offset,
                message: format!("\"{shown}\""),
                kind: tree_sitter::QueryErrorKind::Field,
            });
        }
        Query::new(language, source)
    }

    /// The offset and name of the first field prefix (`name:`) in a query
    /// that the language does not define.
    ///
    /// This follows the token rules of tree-sitter's query parser: comments
    /// run from `;` to the end of the line, strings are double-quoted with
    /// backslash escapes, a name starts with an alphanumeric, `_` or `-` and
    /// continues with those or `.`, and whitespace and comments may separate
    /// a field name from its colon. Names after `@` (captures), `#`
    /// (predicates) and `!` (negated fields, which tree-sitter checks
    /// without leaking) are skipped. A pattern that starts with `_` is a
    /// wildcard, so leading underscores are not part of a field name. Outside
    /// strings and comments, a name followed by a colon is always a field
    /// prefix in a valid query, so this never rejects a query tree-sitter
    /// would accept.
    fn unknown_field<'a>(language: &Language, source: &'a str) -> Option<(usize, &'a str)> {
        let starts_name = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
        let continues_name = |c: char| starts_name(c) || c == '.';
        let bytes = source.as_bytes();
        let mut index = 0;
        while let Some(c) = source[index..].chars().next() {
            match c {
                ';' => {
                    index = source[index..]
                        .find('\n')
                        .map_or(source.len(), |end| index + end);
                }
                '"' => {
                    index += 1;
                    while index < bytes.len() && bytes[index] != b'"' {
                        index += if bytes[index] == b'\\' { 2 } else { 1 };
                    }
                    index = (index + 1).min(source.len());
                    while !source.is_char_boundary(index) {
                        index += 1;
                    }
                }
                '@' | '#' | '!' => {
                    index += 1;
                    let rest = &source[index..];
                    index += rest
                        .find(|c: char| !continues_name(c))
                        .unwrap_or(rest.len());
                }
                c if starts_name(c) => {
                    let start = index;
                    let rest = &source[index..];
                    index += rest
                        .find(|c: char| !continues_name(c))
                        .unwrap_or(rest.len());
                    if followed_by_colon(&source[index..]) {
                        let name = &source[start..index];
                        let field = name.trim_start_matches('_');
                        if !field.is_empty() && language.field_id_for_name(field).is_none() {
                            return Some((index - field.len(), field));
                        }
                    }
                }
                c => index += c.len_utf8(),
            }
        }
        None
    }

    /// Whether only whitespace and comments come before a colon.
    fn followed_by_colon(mut rest: &str) -> bool {
        loop {
            rest = rest.trim_start();
            match rest.strip_prefix(';') {
                Some(comment) => rest = comment.find('\n').map_or("", |end| &comment[end..]),
                None => return rest.starts_with(':'),
            }
        }
    }

    impl SyntaxRegistry {
        fn next_generation(&mut self) -> u64 {
            self.generation += 1;
            self.generation
        }

        pub(crate) fn unavailable() -> crate::Error {
            crate::Error::unsupported("syntax profiles require the syntax feature")
        }

        pub(crate) fn catalog(&self) -> SyntaxCatalog {
            SyntaxCatalog {
                available: true,
                grammars: self
                    .grammars
                    .iter()
                    .map(|(name, grammar)| SyntaxGrammarInfo {
                        name: name.clone(),
                        abi: u32::try_from(grammar.language.abi_version()).unwrap_or(u32::MAX),
                        packaged: grammar.packaged,
                        packaged_query: grammar.packaged_query.is_some(),
                    })
                    .collect(),
                themes: self.themes.keys().cloned().collect(),
                profiles: self.profiles.keys().cloned().collect(),
            }
        }

        pub(crate) fn has_profile(&self, name: &str) -> bool {
            self.profiles.contains_key(name)
        }

        /// Validate a caller-provided language and install or replace it.
        pub(crate) fn register_grammar(
            &mut self,
            name: &str,
            language: Language,
        ) -> Result<(), crate::Error> {
            if !identifier(name) {
                return Err(invalid(format!("invalid grammar name {name:?}")));
            }
            if self
                .grammars
                .get(name)
                .is_some_and(|grammar| grammar.packaged)
            {
                return Err(invalid(format!("grammar {name:?} is packaged")));
            }
            // Setting the language checks its parser ABI range.
            Parser::new()
                .set_language(&language)
                .map_err(|error| invalid(format!("grammar {name:?}: {error}")))?;
            // Replacing a referenced grammar recompiles each dependent query first.
            let mut recompiled = Vec::new();
            for (profile_name, profile) in &self.profiles {
                if profile.grammar != name {
                    continue;
                }
                let source = profile.source.as_deref().ok_or_else(|| {
                    invalid(format!(
                        "profile {profile_name:?} uses the packaged query of {name:?}"
                    ))
                })?;
                let query = compile_query(&language, source)
                    .map_err(|error| invalid(format!("profile {profile_name:?}: {error}")))?;
                recompiled.push((profile_name.clone(), query));
            }
            self.grammars.insert(
                name.into(),
                Grammar {
                    language,
                    packaged_query: None,
                    packaged: false,
                },
            );
            for (profile_name, query) in recompiled {
                let generation = self.next_generation();
                let profile = self.profiles.get_mut(&profile_name).expect("profile");
                profile.query = Arc::new(query);
                profile.query_generation = generation;
            }
            Ok(())
        }

        pub(crate) fn remove_grammar(&mut self, name: &str) -> Result<(), crate::Error> {
            let grammar = self
                .grammars
                .get(name)
                .ok_or_else(|| invalid(format!("unknown grammar {name:?}")))?;
            if grammar.packaged {
                return Err(invalid(format!("grammar {name:?} is packaged")));
            }
            if let Some(profile) = self.profiles.iter().find(|(_, p)| p.grammar == name) {
                return Err(invalid(format!(
                    "grammar {name:?} is used by profile {:?}",
                    profile.0
                )));
            }
            self.grammars.remove(name);
            Ok(())
        }

        pub(crate) fn define_theme(
            &mut self,
            name: &str,
            styles: SyntaxTheme,
        ) -> Result<(), crate::Error> {
            if !identifier(name) {
                return Err(invalid(format!("invalid theme name {name:?}")));
            }
            if styles.styles.keys().any(|capture| !identifier(capture)) {
                return Err(invalid(format!(
                    "theme {name:?} has an invalid capture name"
                )));
            }
            let generation = self.next_generation();
            self.themes
                .insert(name.into(), Theme { styles, generation });
            Ok(())
        }

        pub(crate) fn remove_theme(&mut self, name: &str) -> Result<(), crate::Error> {
            if !self.themes.contains_key(name) {
                return Err(invalid(format!("unknown theme {name:?}")));
            }
            if let Some(profile) = self.profiles.iter().find(|(_, p)| p.theme == name) {
                return Err(invalid(format!(
                    "theme {name:?} is used by profile {:?}",
                    profile.0
                )));
            }
            self.themes.remove(name);
            Ok(())
        }

        /// Compile a candidate profile and publish it only when it is valid.
        pub(crate) fn define_profile(
            &mut self,
            name: &str,
            profile: SyntaxProfile,
        ) -> Result<(), crate::Error> {
            if !identifier(name) {
                return Err(invalid(format!("invalid profile name {name:?}")));
            }
            let grammar = self
                .grammars
                .get(&profile.grammar)
                .ok_or_else(|| invalid(format!("unknown grammar {:?}", profile.grammar)))?;
            if !self.themes.contains_key(&profile.theme) {
                return Err(invalid(format!("unknown theme {:?}", profile.theme)));
            }
            let source = match (&profile.query, grammar.packaged_query) {
                (Some(source), _) => source.as_str(),
                (None, Some(source)) => source,
                (None, None) => {
                    return Err(invalid(format!(
                        "grammar {:?} has no packaged query",
                        profile.grammar
                    )));
                }
            };
            let query = compile_query(&grammar.language, source)
                .map_err(|error| invalid(format!("profile {name:?}: {error}")))?;
            let unchanged_query = self.profiles.get(name).filter(|previous| {
                previous.grammar == profile.grammar && previous.source == profile.query
            });
            let query_generation = match unchanged_query {
                Some(previous) => previous.query_generation,
                None => self.next_generation(),
            };
            self.profiles.insert(
                name.into(),
                Profile {
                    grammar: profile.grammar,
                    theme: profile.theme,
                    query: Arc::new(query),
                    source: profile.query,
                    query_generation,
                },
            );
            Ok(())
        }

        pub(crate) fn remove_profile(&mut self, name: &str) -> Result<(), crate::Error> {
            self.profiles
                .remove(name)
                .map(|_| {
                    self.cache
                        .get_mut()
                        .retain(|_, entry| entry.profile != name)
                })
                .ok_or_else(|| invalid(format!("unknown profile {name:?}")))
        }

        pub(crate) fn forget(&self, key: crate::Key) {
            self.cache.borrow_mut().remove(&key);
        }

        /// Composed syntax runs for an editor's current text.
        pub(crate) fn paint(
            &self,
            key: crate::Key,
            profile: &str,
            text: &str,
        ) -> Option<SyntaxPaint> {
            let selected = self.profiles.get(profile)?;
            let theme = self.themes.get(&selected.theme)?;
            let mut cache = self.cache.borrow_mut();
            if let Some(entry) = cache.get(&key)
                && entry.profile == profile
                && entry.query_generation == selected.query_generation
                && entry.text == text
            {
                if entry.theme_generation == theme.generation {
                    return Some(entry.paint.clone());
                }
                let captures = entry.captures.clone();
                let paint = compose(&captures, &selected.query, &theme.styles);
                let entry = cache.get_mut(&key).expect("cache entry");
                entry.theme_generation = theme.generation;
                entry.paint = paint.clone();
                return Some(paint);
            }
            let grammar = self.grammars.get(&selected.grammar)?;
            let captures = Arc::new(capture(&grammar.language, &selected.query, text));
            let paint = compose(&captures, &selected.query, &theme.styles);
            cache.insert(
                key,
                CacheEntry {
                    profile: profile.into(),
                    query_generation: selected.query_generation,
                    theme_generation: theme.generation,
                    text: text.into(),
                    captures,
                    paint: paint.clone(),
                },
            );
            Some(paint)
        }
    }

    fn capture(language: &Language, query: &Query, text: &str) -> Vec<(Range<usize>, usize, u32)> {
        let mut parser = Parser::new();
        if parser.set_language(language).is_err() {
            return Vec::new();
        }
        // Like pinned Textual, which ends every line with the document newline
        // when it feeds the parser, parse a terminated last line. Grammars such
        // as Markdown need it to close a final block. Captures stay in the text.
        let source = format!("{text}\n");
        let Some(tree) = parser.parse(&source, None) else {
            return Vec::new();
        };
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(query, tree.root_node(), source.as_bytes());
        let mut captures = Vec::new();
        while let Some(found) = matches.next() {
            for capture in found.captures {
                let range = capture.node.byte_range();
                let range = range.start..range.end.min(text.len());
                if range.start < range.end {
                    captures.push((range, found.pattern_index, capture.index));
                }
            }
        }
        captures
    }

    /// Normalize overlapping captures into disjoint runs. Broader ranges apply
    /// first; for equal ranges later query patterns apply last.
    fn compose(
        captures: &[(Range<usize>, usize, u32)],
        query: &Query,
        theme: &SyntaxTheme,
    ) -> SyntaxPaint {
        let names = query.capture_names();
        let styled: Vec<_> = captures
            .iter()
            .enumerate()
            .filter_map(|(order, (range, pattern, capture))| {
                let style = theme.styles.get(*names.get(*capture as usize)?)?;
                Some((range.clone(), *pattern, order, *style))
            })
            .collect();
        let mut edges: Vec<usize> = styled
            .iter()
            .flat_map(|(range, ..)| [range.start, range.end])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        let mut runs: Vec<SyntaxRun> = Vec::new();
        for window in edges.windows(2) {
            let (start, end) = (window[0], window[1]);
            let mut covering: Vec<_> = styled
                .iter()
                .filter(|(range, ..)| range.start <= start && end <= range.end)
                .collect();
            if covering.is_empty() {
                continue;
            }
            covering.sort_by_key(|(range, pattern, order, _)| {
                (std::cmp::Reverse(range.len()), *pattern, *order)
            });
            let mut style = SyntaxStyle::default();
            for (.., over) in covering {
                style.compose(over);
            }
            if style == SyntaxStyle::default() {
                continue;
            }
            let (text, attributes) = style.split();
            match runs.last_mut() {
                Some((range, previous, previous_attributes))
                    if range.end == start
                        && *previous == text
                        && *previous_attributes == attributes =>
                {
                    range.end = end;
                }
                _ => runs.push((start..end, text, attributes)),
            }
        }
        runs.into()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn json() -> Language {
            tree_sitter_json::LANGUAGE.into()
        }

        #[test]
        fn unknown_field_names_are_found_outside_strings_comments_and_captures() {
            let language = json();
            for (source, expected) in [
                ("(pair valum: (string) @string)", Some((6, "valum"))),
                ("(pair value: (string) @string)", None),
                ("(pair key : (string))", None),
                (
                    "(pair\n  nope\n  ; comment\n  : (string) @s)",
                    Some((8, "nope")),
                ),
                ("(pair a.b: (string) @s)", Some((6, "a.b"))),
                ("(pair __valum: (string) @s)", Some((8, "valum"))),
                ("(pair _ (string))", None),
                ("; nope: (x)\n(pair) @pair", None),
                ("((string) @s (#eq? @s \"nope: \\\" nope:\"))", None),
                ("(pair !nope) @p", None),
                ("(pair) @nope:", None),
                ("(pair kéy: (string) @s)", Some((6, "kéy"))),
                ("\"é", None),
                ("\"\\", None),
            ] {
                assert_eq!(unknown_field(&language, source), expected, "{source:?}");
            }
        }

        #[test]
        fn an_unknown_field_fails_like_tree_sitter_reports_it() {
            let language = json();
            let source = "(pair) @pair\n(pair valum: (string) @string)";
            let error = compile_query(&language, source).unwrap_err();
            // The query without the capture never reaches the leaking path,
            // so tree-sitter reports the same error for it.
            let reference = Query::new(&language, "(pair) @pair\n(pair valum: (string))")
                .err()
                .unwrap();
            assert_eq!(error, reference);
            assert_eq!(
                error.to_string(),
                "Query error at 2:7. Invalid field name \"valum\""
            );
            assert!(compile_query(&language, "(pair value: (string) @s)").is_ok());
        }
    }
}

#[cfg(feature = "syntax")]
mod packaged {
    use tree_sitter::Language;

    /// The packaged grammars and their highlight queries from pinned Textual 8.2.8.
    pub(super) fn catalog() -> [(&'static str, Language, &'static str); 15] {
        macro_rules! query {
            ($name:literal) => {
                include_str!(concat!("syntax_queries/", $name, ".scm"))
            };
        }
        [
            ("bash", tree_sitter_bash::LANGUAGE.into(), query!("bash")),
            ("css", tree_sitter_css::LANGUAGE.into(), query!("css")),
            ("go", tree_sitter_go::LANGUAGE.into(), query!("go")),
            ("html", tree_sitter_html::LANGUAGE.into(), query!("html")),
            ("java", tree_sitter_java::LANGUAGE.into(), query!("java")),
            (
                "javascript",
                tree_sitter_javascript::LANGUAGE.into(),
                query!("javascript"),
            ),
            ("json", tree_sitter_json::LANGUAGE.into(), query!("json")),
            (
                "markdown",
                tree_sitter_md::LANGUAGE.into(),
                query!("markdown"),
            ),
            (
                "python",
                tree_sitter_python::LANGUAGE.into(),
                query!("python"),
            ),
            ("regex", tree_sitter_regex::LANGUAGE.into(), query!("regex")),
            ("rust", tree_sitter_rust::LANGUAGE.into(), query!("rust")),
            ("sql", tree_sitter_sequel::LANGUAGE.into(), query!("sql")),
            ("toml", tree_sitter_toml_ng::LANGUAGE.into(), query!("toml")),
            ("xml", tree_sitter_xml::LANGUAGE_XML.into(), query!("xml")),
            ("yaml", tree_sitter_yaml::LANGUAGE.into(), query!("yaml")),
        ]
    }
}

pub(crate) use registry::SyntaxRegistry;

/// A typed Tree-sitter language for caller-provided grammar registration.
///
/// Deprecated: every Tree-sitter minor release changes this type, so it
/// cannot be part of the 1.0 API. Register the grammar's
/// [`SyntaxLanguageFn`] (the `LANGUAGE` constant of a grammar crate) with
/// [`Session::register_syntax_grammar`](crate::Session::register_syntax_grammar).
/// Removal is planned for 0.7.
#[cfg(feature = "syntax")]
#[cfg_attr(docsrs, doc(cfg(feature = "syntax")))]
#[deprecated(
    since = "0.6.0",
    note = "register the grammar's `SyntaxLanguageFn` (its `LANGUAGE` constant) instead"
)]
pub type SyntaxLanguage = tree_sitter::Language;
/// A generated parser entry point, for registering a native grammar module:
/// the `LANGUAGE` constant of a grammar crate, or
/// [`SyntaxLanguageFn::from_raw`] over a symbol loaded at run time.
///
/// It is the stable `tree-sitter-language` 0.1 shim, so grammar crates built
/// for any Tree-sitter release that uses it keep working across termite
/// releases.
#[cfg(feature = "syntax")]
#[cfg_attr(docsrs, doc(cfg(feature = "syntax")))]
pub use tree_sitter_language::LanguageFn as SyntaxLanguageFn;

fn visit_profiles<'a>(node: &'a crate::Node, visit: &mut impl FnMut(&'a str)) {
    if let crate::view::Kind::Widget(crate::Widget::Editor(widget)) = &node.kind
        && let Some(profile) = &widget.editor.syntax_profile
    {
        visit(profile);
    }
    node.visit_children(|child| visit_profiles(child, visit));
}

impl crate::Session {
    /// Report grammar-backed highlighting support and the installed names.
    pub fn syntax_catalog(&self) -> Result<SyntaxCatalog, crate::Error> {
        self.ensure_open()?;
        Ok(self.syntax.catalog())
    }

    /// Register a trusted caller-provided grammar by name, or replace an
    /// earlier caller-provided grammar after recompiling its profiles' queries.
    /// The language and any native module behind it must stay valid until the
    /// registration is removed or the session is dropped.
    ///
    /// `language` is the grammar crate's `LANGUAGE` constant, or
    /// [`SyntaxLanguageFn::from_raw`] over a parser entry point loaded at run
    /// time.
    #[cfg(feature = "syntax")]
    #[cfg_attr(docsrs, doc(cfg(feature = "syntax")))]
    pub fn register_syntax_grammar(
        &mut self,
        name: &str,
        language: SyntaxLanguageFn,
    ) -> Result<(), crate::Error> {
        self.register_tree_sitter_language(name, tree_sitter::Language::new(language))
    }

    /// Register a grammar from a typed Tree-sitter language.
    #[cfg(feature = "syntax")]
    #[cfg_attr(docsrs, doc(cfg(feature = "syntax")))]
    #[deprecated(
        since = "0.6.0",
        note = "use `register_syntax_grammar` with the grammar's `SyntaxLanguageFn`"
    )]
    #[allow(deprecated)]
    pub fn register_syntax_language(
        &mut self,
        name: &str,
        language: SyntaxLanguage,
    ) -> Result<(), crate::Error> {
        self.register_tree_sitter_language(name, language)
    }

    #[cfg(feature = "syntax")]
    fn register_tree_sitter_language(
        &mut self,
        name: &str,
        language: tree_sitter::Language,
    ) -> Result<(), crate::Error> {
        self.ensure_open()?;
        self.syntax.register_grammar(name, language)?;
        self.invalidate(crate::Invalidation::Paint);
        Ok(())
    }

    /// Remove a caller-provided grammar that no profile references.
    pub fn remove_syntax_grammar(&mut self, name: &str) -> Result<(), crate::Error> {
        self.ensure_open()?;
        self.syntax.remove_grammar(name)
    }

    /// Install or replace a named theme. Mounted editors repaint with it.
    pub fn define_syntax_theme(
        &mut self,
        name: &str,
        theme: SyntaxTheme,
    ) -> Result<(), crate::Error> {
        self.ensure_open()?;
        self.syntax.define_theme(name, theme)?;
        self.invalidate(crate::Invalidation::Paint);
        Ok(())
    }

    /// Remove a theme that no profile references.
    pub fn remove_syntax_theme(&mut self, name: &str) -> Result<(), crate::Error> {
        self.ensure_open()?;
        self.syntax.remove_theme(name)
    }

    /// Compile and install or replace a named profile. An invalid query,
    /// unknown grammar or unknown theme leaves the previous profile in use.
    pub fn define_syntax_profile(
        &mut self,
        name: &str,
        profile: SyntaxProfile,
    ) -> Result<(), crate::Error> {
        self.ensure_open()?;
        self.syntax.define_profile(name, profile)?;
        self.invalidate(crate::Invalidation::Paint);
        Ok(())
    }

    /// Remove a profile that no editor in any screen selects.
    pub fn remove_syntax_profile(&mut self, name: &str) -> Result<(), crate::Error> {
        self.ensure_open()?;
        if !syntax_highlighting_available() {
            return Err(SyntaxRegistry::unavailable());
        }
        let mut referenced = false;
        for root in self.root.iter().chain(self.navigation.suspended_roots()) {
            visit_profiles(root, &mut |profile| referenced |= profile == name);
        }
        if referenced {
            return Err(crate::Error::invalid_syntax(format!(
                "profile {name:?} is selected by a mounted editor"
            )));
        }
        self.syntax.remove_profile(name)
    }

    /// Reject a view whose editors select unknown profiles.
    pub(crate) fn check_syntax_profiles(&self, root: &crate::Node) -> Result<(), crate::Error> {
        let mut result = Ok(());
        visit_profiles(root, &mut |profile| {
            if result.is_ok() && !self.syntax.has_profile(profile) {
                result = Err(if syntax_highlighting_available() {
                    crate::Error::invalid_syntax(format!("unknown profile {profile:?}"))
                } else {
                    SyntaxRegistry::unavailable()
                });
            }
        });
        result
    }
}
