use std::{collections::BTreeMap, error::Error, fmt};

use crate::{Color, Key, Node, Style, view::Kind};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepth {
    #[default]
    TrueColor,
    Indexed,
    Monochrome,
}

impl ColorDepth {
    pub(crate) fn resolve(self, color: Color) -> Color {
        match (self, color) {
            (Self::Monochrome, _) => Color::Default,
            (Self::Indexed, Color::Rgb(red, green, blue)) => {
                let bucket = |component: u8| ((u16::from(component) * 5 + 127) / 255) as u8;
                Color::Indexed(16 + 36 * bucket(red) + 6 * bucket(green) + bucket(blue))
            }
            _ => color,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleError {
    pub offset: usize,
    pub message: &'static str,
}

impl fmt::Display for StyleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stylesheet byte {}: {}", self.offset, self.message)
    }
}

impl Error for StyleError {}

#[derive(Default)]
pub(crate) struct Styles {
    rules: Vec<Rule>,
    pub(crate) tokens: BTreeMap<String, Color>,
    pub(crate) depth: ColorDepth,
}

struct Rule {
    selector: Selector,
    declarations: Vec<Declaration>,
}

struct Selector {
    first: Compound,
    rest: Vec<(Relation, Compound)>,
    specificity: (usize, usize, usize),
}

#[derive(Clone, Copy)]
enum Relation {
    Child,
    Descendant,
}

#[derive(Default)]
struct Compound {
    kind: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    states: Vec<State>,
}

enum State {
    Focus,
    Disabled,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Property {
    Foreground,
    Background,
    Bold,
}

enum Value {
    Color(Color),
    Token(String),
    Bold(bool),
    Initial,
}

struct Declaration {
    property: Property,
    value: Value,
    important: bool,
}

impl Styles {
    pub(crate) fn replace(&mut self, text: &str) -> Result<(), StyleError> {
        let mut rules = Vec::new();
        let mut position = 0;
        while position < text.len() {
            let remaining = &text[position..];
            if remaining.trim().is_empty() {
                break;
            }
            let Some(open) = remaining.find('{') else {
                return Err(StyleError {
                    offset: position,
                    message: "expected a rule block",
                });
            };
            let selector = parse_selector(remaining[..open].trim()).ok_or(StyleError {
                offset: position,
                message: "invalid selector",
            })?;
            let body = position + open + 1;
            let Some(close) = text[body..].find('}') else {
                return Err(StyleError {
                    offset: body,
                    message: "unclosed rule block",
                });
            };
            let mut offset = body;
            let mut declarations = Vec::new();
            for part in text[body..body + close].split(';') {
                if !part.trim().is_empty() {
                    declarations.push(parse_declaration(part).ok_or(StyleError {
                        offset,
                        message: "invalid style declaration",
                    })?);
                }
                offset += part.len() + 1;
            }
            rules.push(Rule {
                selector,
                declarations,
            });
            position = body + close + 1;
        }
        self.rules = rules;
        Ok(())
    }

    pub(crate) fn resolve(&self, path: &[&Node], focus: Option<Key>, default: Style) -> Style {
        type Priority = (bool, bool, (usize, usize, usize), usize, usize);
        let mut winners: [Option<(Priority, &Value)>; 3] = [None; 3];
        let inline = path.last().and_then(|node| node.style);
        for (rule_order, rule) in self.rules.iter().enumerate() {
            if !rule.selector.matches(path, focus) {
                continue;
            }
            for (order, declaration) in rule.declarations.iter().enumerate() {
                if matches!(&declaration.value, Value::Token(token) if !self.tokens.contains_key(token))
                {
                    continue;
                }
                let candidate = (
                    declaration.important,
                    false,
                    rule.selector.specificity,
                    rule_order,
                    order,
                );
                let target = &mut winners[declaration.property as usize];
                if target
                    .as_ref()
                    .is_none_or(|(priority, _)| *priority <= candidate)
                {
                    *target = Some((candidate, &declaration.value));
                }
            }
        }
        let mut style = inline.unwrap_or(default);
        for (property, winner) in [
            (Property::Foreground, winners[0]),
            (Property::Background, winners[1]),
            (Property::Bold, winners[2]),
        ] {
            let Some((priority, value)) = winner else {
                continue;
            };
            if inline.is_some() && !priority.0 {
                continue;
            }
            match property {
                Property::Foreground => style.foreground = self.color(value, default.foreground),
                Property::Background => style.background = self.color(value, default.background),
                Property::Bold => {
                    style.bold = match value {
                        Value::Bold(value) => *value,
                        _ => default.bold,
                    }
                }
            }
        }
        self.quantize(style)
    }

    pub(crate) fn quantize(&self, style: Style) -> Style {
        Style {
            foreground: self.depth.resolve(style.foreground),
            background: self.depth.resolve(style.background),
            ..style
        }
    }

    fn color(&self, value: &Value, default: Color) -> Color {
        match value {
            Value::Color(color) => *color,
            Value::Token(token) => self.tokens.get(token).copied().unwrap_or(default),
            _ => default,
        }
    }
}

impl Compound {
    fn matches(&self, node: &Node, focus: Option<Key>) -> bool {
        self.kind
            .as_deref()
            .is_none_or(|kind| kind == node.component_kind().as_str())
            && self
                .id
                .as_deref()
                .is_none_or(|id| node.selector_id.as_deref() == Some(id))
            && self
                .classes
                .iter()
                .all(|class| node.classes.iter().any(|value| value == class))
            && self.states.iter().all(|state| match state {
                State::Focus => Some(node.key) == focus,
                State::Disabled => matches!(node.kind, Kind::Button { enabled: false, .. }),
            })
    }
}

impl Selector {
    fn matches(&self, path: &[&Node], focus: Option<Key>) -> bool {
        if self.rest.is_empty() {
            return path
                .last()
                .is_some_and(|node| self.first.matches(node, focus));
        }
        let mut prefixes: Vec<_> = path
            .iter()
            .map(|node| self.first.matches(node, focus))
            .collect();
        for (relation, compound) in &self.rest {
            let mut previous = false;
            let mut ancestor = false;
            for (index, possible) in prefixes.iter_mut().enumerate() {
                let matched = *possible;
                *possible = (match relation {
                    Relation::Child => previous,
                    Relation::Descendant => ancestor,
                }) && compound.matches(path[index], focus);
                previous = matched;
                ancestor |= matched;
            }
        }
        prefixes.last().copied().unwrap_or(false)
    }
}

pub(crate) fn query(
    root: &Node,
    expression: &str,
    focus: Option<Key>,
) -> Result<Vec<Key>, StyleError> {
    let selector = parse_selector(expression.trim()).ok_or(StyleError {
        offset: 0,
        message: "invalid selector",
    })?;
    let mut keys = Vec::new();
    fn visit<'node>(
        node: &'node Node,
        selector: &Selector,
        focus: Option<Key>,
        path: &mut Vec<&'node Node>,
        keys: &mut Vec<Key>,
    ) {
        path.push(node);
        if selector.matches(path, focus) {
            keys.push(node.key);
        }
        node.visit_children(|child| visit(child, selector, focus, path, keys));
        path.pop();
    }
    visit(root, &selector, focus, &mut Vec::new(), &mut keys);
    Ok(keys)
}

fn parse_selector(text: &str) -> Option<Selector> {
    let mut cursor = text;
    let mut specificity = (0, 0, 0);
    let first = parse_compound(&mut cursor, &mut specificity)?;
    let mut rest = Vec::new();
    while !cursor.is_empty() {
        let trimmed = cursor.trim_start();
        let relation = if let Some(after) = trimmed.strip_prefix('>') {
            cursor = after.trim_start();
            Relation::Child
        } else {
            if trimmed.len() == cursor.len() {
                return None;
            }
            cursor = trimmed;
            Relation::Descendant
        };
        rest.push((relation, parse_compound(&mut cursor, &mut specificity)?));
    }
    Some(Selector {
        first,
        rest,
        specificity,
    })
}

fn parse_compound(cursor: &mut &str, specificity: &mut (usize, usize, usize)) -> Option<Compound> {
    let mut compound = Compound::default();
    let start = cursor.len();
    if let Some(rest) = cursor.strip_prefix('*') {
        *cursor = rest;
    } else if let Some(kind) = take_identifier(cursor) {
        compound.kind = Some(kind.to_ascii_lowercase());
        specificity.2 += 1;
    }

    while let Some(prefix @ ('.' | '#' | ':')) = cursor.chars().next() {
        *cursor = &cursor[1..];
        let name = take_identifier(cursor)?;
        match prefix {
            '.' => {
                compound.classes.push(name.to_owned());
                specificity.1 += 1;
            }
            '#' => {
                if compound.id.replace(name.to_owned()).is_some() {
                    return None;
                }
                specificity.0 += 1;
            }
            _ => {
                compound.states.push(match name {
                    "focus" => State::Focus,
                    "disabled" => State::Disabled,
                    _ => return None,
                });
                specificity.1 += 1;
            }
        }
    }
    (cursor.len() < start).then_some(compound)
}

fn take_identifier<'a>(cursor: &mut &'a str) -> Option<&'a str> {
    let length = cursor
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        .count();
    if length == 0 {
        return None;
    }
    let (identifier, rest) = cursor.split_at(length);
    *cursor = rest;
    Some(identifier)
}

fn parse_declaration(text: &str) -> Option<Declaration> {
    let (property, value) = text.split_once(':')?;
    let property = match property.trim() {
        "color" => Property::Foreground,
        "background" => Property::Background,
        "bold" => Property::Bold,
        _ => return None,
    };
    let value = value.trim();
    let important = value.ends_with("!important");
    let value = value.strip_suffix("!important").unwrap_or(value).trim();
    let value = if value == "initial" {
        Value::Initial
    } else if property == Property::Bold {
        Value::Bold(match value {
            "true" => true,
            "false" => false,
            _ => return None,
        })
    } else if let Some(token) = value
        .strip_prefix("var(--")
        .and_then(|value| value.strip_suffix(')'))
    {
        let mut identifier = token;
        take_identifier(&mut identifier)?;
        if !identifier.is_empty() {
            return None;
        }
        Value::Token(token.to_owned())
    } else {
        Value::Color(match value {
            "default" => Color::Default,
            "white" => Color::White,
            "cyan" => Color::Cyan,
            _ => {
                let hex = value.strip_prefix('#')?;
                if hex.len() != 6 {
                    return None;
                }
                let value = u32::from_str_radix(hex, 16).ok()?;
                Color::Rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
            }
        })
    };
    Some(Declaration {
        property,
        value,
        important,
    })
}
