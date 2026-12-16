//! Ransack-shaped search, filtering and sorting for Rust.
//!
//! A Rust port of the query side of the [ransack](https://github.com/activerecord-hackery/ransack)
//! gem: parse `q[...]` query-string parameters into conditions and sorts, then
//! apply them to JSON records in memory. There is no SQL builder and no
//! database: records are `serde_json::Value` objects and filtering is pure.
//!
//! # Quick start
//!
//! ```
//! use ransack::Ransack;
//! use serde_json::json;
//!
//! let records = vec![
//!     json!({"id": 1, "title": "Hello World", "age": 30}),
//!     json!({"id": 2, "title": "Rust Guide", "age": 20}),
//! ];
//! let query = Ransack::parse("q[title_cont]=Hello&q[s]=age+desc").unwrap();
//! let found = query.apply(&records);
//! assert_eq!(found.len(), 1);
//! assert_eq!(found[0]["id"], json!(1));
//! ```
//!
//! # Parsing
//!
//! Parameters come from [`form_urlencoded`] (so bracketed keys arrive decoded
//! and `+` becomes a space). Any parameter that does not start with `q[` is
//! ignored. A leading `?` on the query string is accepted and skipped.
//!
//! - `q[s]=name asc,age desc` adds sorts in order. The direction is optional
//!   (default `asc`) and case-insensitive. An empty entry, a missing field or
//!   an unknown direction is [`RansackError::InvalidQuery`]. Repeated `q[s]`
//!   parameters append sorts.
//! - `q[<field>_<predicate>]=value` adds a condition. The predicate is the
//!   longest known snake_case suffix (`eq`, `not_eq`, `cont`, `not_cont`,
//!   `i_cont`, `not_i_cont`, `start`, `not_start`, `end`, `not_end`, `gt`,
//!   `gteq`, `lt`, `lteq`, `in`, `not_in`, `null`, `not_null`, `present`,
//!   `blank`, `true`, `false`). The field part before it may contain
//!   underscores and dots. An unknown suffix is
//!   [`RansackError::UnknownPredicate`]; an empty field, missing predicate or
//!   malformed key is [`RansackError::InvalidQuery`].
//! - `q[a_or_b_cont]=x` is one condition with `fields = ["a", "b"]`: the fields
//!   are OR-ed with the same predicate and value. Every `_or_` segment must be
//!   non-empty.
//! - `q[id_in][]=1&q[id_in][]=2` (array form) and repeated `q[...]` values for
//!   the same expression are joined with commas, in encounter order. The value
//!   of `null`, `not_null`, `present`, `blank`, `true` and `false` is ignored
//!   (it is kept in [`Condition::value`] but evaluation does not read it).
//!
//! # Predicate semantics
//!
//! A missing field behaves like JSON `null`. Field paths traverse nested
//! objects on dots (`author.name`); if an intermediate value is not an object,
//! the field is treated as missing. A condition with several fields matches
//! when **any** field matches. Conditions are combined with **and**.
//!
//! | Predicate | Matches when |
//! |---|---|
//! | `eq` | present, non-null field equals the target: strings exactly; numbers numerically (`"42"` equals `42`); booleans against `"true"`/`"false"` (case-insensitive). Null or missing never matches. |
//! | `not_eq` | present, non-null field does not equal the target (same equality rules). Null or missing never matches. |
//! | `cont` / `not_cont` | string field contains / does not contain the target (case-sensitive). Non-string, null and missing never match, including for `not_cont`. |
//! | `i_cont` / `not_i_cont` | ASCII case-insensitive `cont` / `not_cont`. |
//! | `start` / `not_start` | string field starts with / does not start with the target (case-sensitive). Non-string, null and missing never match. |
//! | `end` / `not_end` | string field ends with / does not end with the target (case-sensitive). Non-string, null and missing never match. |
//! | `gt` / `gteq` / `lt` / `lteq` | present, non-null field compares to the target: both numbers numerically; else both strings lexicographically; else both booleans (`false < true`); otherwise false. |
//! | `in` / `not_in` | target is split on commas and trimmed (empty tokens dropped); `in` matches when the field equals any target (same rules as `eq`); `not_in` requires a present, non-null field that equals none. |
//! | `null` / `not_null` | field is missing or JSON null / is present and non-null. |
//! | `present` | field is not null/missing and is not an empty or whitespace-only string. |
//! | `blank` | field is null, missing, or a whitespace-only string. |
//! | `true` / `false` | JSON boolean `true` / `false`, or a string equal to `"true"` / `"false"` (case-insensitive). |
//!
//! # Sorting
//!
//! Filtering runs first, then the matched records are sorted stably by each
//! sort key in order. Values compare by type rank `null/missing < bool <
//! number < string < other` (arrays compare element by element; objects
//! compare by their JSON text), with natural ordering inside a type. `Desc`
//! reverses the comparison, so missing values sort first ascending and last
//! descending. With no sorts the original order is kept.
//!
//! # Divergences and limits
//!
//! - In-memory filtering over `serde_json::Value` only; there is no SQL or
//!   ActiveRecord scope generation.
//! - Unknown predicates are errors instead of silently ignored predicates.
//! - Ransack's grouping (`g`/`m` combinators) and `matches`/`does_not_match`
//!   predicates are not implemented; `_or_` field groups cover the common case.
//! - Comparisons are ASCII-aware for `i_cont`; Unicode case folding is not
//!   performed.
//! - Numeric comparison of JSON numbers against numeric strings uses integer
//!   comparison where possible and falls back to `f64` for decimals/exponents.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::cmp::Ordering;

use serde_json::{Number, Value};
use thiserror::Error;

/// One ransack predicate, named after the suffix used in `q[field_predicate]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Predicate {
    /// Equals.
    Eq,
    /// Not equal.
    NotEq,
    /// Contains (case-sensitive).
    Cont,
    /// Does not contain (case-sensitive).
    NotCont,
    /// Contains, ASCII case-insensitive.
    ICont,
    /// Does not contain, ASCII case-insensitive.
    NotICont,
    /// Starts with.
    Start,
    /// Does not start with.
    NotStart,
    /// Ends with.
    End,
    /// Does not end with.
    NotEnd,
    /// Greater than.
    Gt,
    /// Greater than or equal.
    Gteq,
    /// Less than.
    Lt,
    /// Less than or equal.
    Lteq,
    /// Equals any of a comma-separated list.
    In,
    /// Equals none of a comma-separated list.
    NotIn,
    /// Missing or JSON null.
    Null,
    /// Present and not JSON null.
    NotNull,
    /// Not null/missing and not an empty or whitespace-only string.
    Present,
    /// Null, missing, or a whitespace-only string.
    Blank,
    /// JSON true or the string `"true"`.
    True,
    /// JSON false or the string `"false"`.
    False,
}

/// Known predicate suffixes, longest first so `not_i_cont` wins over `i_cont`
/// and `not_eq` wins over `eq`.
const PREDICATES: &[(&str, Predicate)] = &[
    ("not_i_cont", Predicate::NotICont),
    ("not_start", Predicate::NotStart),
    ("not_cont", Predicate::NotCont),
    ("not_null", Predicate::NotNull),
    ("present", Predicate::Present),
    ("not_end", Predicate::NotEnd),
    ("i_cont", Predicate::ICont),
    ("not_eq", Predicate::NotEq),
    ("not_in", Predicate::NotIn),
    ("false", Predicate::False),
    ("blank", Predicate::Blank),
    ("start", Predicate::Start),
    ("gteq", Predicate::Gteq),
    ("lteq", Predicate::Lteq),
    ("null", Predicate::Null),
    ("true", Predicate::True),
    ("cont", Predicate::Cont),
    ("end", Predicate::End),
    ("eq", Predicate::Eq),
    ("gt", Predicate::Gt),
    ("lt", Predicate::Lt),
    ("in", Predicate::In),
];

/// Sort direction for a [`Sort`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    /// Ascending order.
    Asc,
    /// Descending order (the comparison is reversed).
    Desc,
}

/// One sort key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    /// Field name or dotted path to sort by.
    pub field: String,
    /// Sort direction.
    pub direction: SortDirection,
}

/// One filter condition. Multiple `fields` are OR-ed together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    /// Field names or dotted paths. More than one means "any of these".
    pub fields: Vec<String>,
    /// The predicate applied to every field.
    pub predicate: Predicate,
    /// The raw target value (comma-joined for repeated parameters).
    pub value: String,
}

/// Errors returned while parsing a ransack query string.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RansackError {
    /// The condition suffix is not a known predicate name.
    #[error("unknown predicate `{0}`")]
    UnknownPredicate(String),
    /// The query parameter is malformed or incomplete.
    #[error("invalid query: {0}")]
    InvalidQuery(String),
}

/// A parsed ransack query: conditions (AND-ed) plus sorts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ransack {
    conditions: Vec<Condition>,
    sorts: Vec<Sort>,
}

impl Ransack {
    /// Create an empty query that matches every record in its original order.
    pub fn new() -> Ransack {
        Ransack::default()
    }

    /// Parse a `q[...]` query string into conditions and sorts.
    ///
    /// See the crate-level docs for the grammar and the predicate table.
    /// Non-`q[...]` parameters are ignored; a leading `?` is skipped.
    pub fn parse(query: &str) -> Result<Ransack, RansackError> {
        struct Pending {
            key: String,
            fields: Vec<String>,
            predicate: Predicate,
            values: Vec<String>,
        }

        let query = query.strip_prefix('?').unwrap_or(query);
        let mut ransack = Ransack::new();
        let mut pending: Vec<Pending> = Vec::new();

        for (raw_key, raw_value) in form_urlencoded::parse(query.as_bytes()) {
            let key = raw_key.as_ref();
            let value = raw_value.as_ref();

            if !key.starts_with("q[") {
                continue;
            }
            if !key.ends_with(']') {
                return Err(RansackError::InvalidQuery(format!(
                    "malformed q parameter `{key}`: missing closing `]`"
                )));
            }

            let inner = if key.ends_with("][]") && key.len() > 3 {
                // Array form: q[expr][]=value.
                &key[2..key.len() - 3]
            } else {
                let inner = &key[2..key.len() - 1];
                if inner.contains('[') || inner.contains(']') {
                    return Err(RansackError::InvalidQuery(format!(
                        "malformed q parameter `{key}`"
                    )));
                }
                inner
            };

            if inner.is_empty() {
                return Err(RansackError::InvalidQuery(format!(
                    "empty q parameter `{key}`"
                )));
            }

            if inner == "s" {
                ransack.sorts.extend(parse_sort_value(value)?);
                continue;
            }

            let (fields, predicate) = parse_condition_key(inner)?;
            let normalized_key = inner.to_string();
            if let Some(existing) = pending.iter_mut().find(|p| p.key == normalized_key) {
                existing.values.push(value.to_string());
            } else {
                pending.push(Pending {
                    key: normalized_key,
                    fields,
                    predicate,
                    values: vec![value.to_string()],
                });
            }
        }

        for p in pending {
            ransack.conditions.push(Condition {
                fields: p.fields,
                predicate: p.predicate,
                value: p.values.join(","),
            });
        }

        Ok(ransack)
    }

    /// Add a single-field condition.
    pub fn condition(mut self, field: &str, predicate: Predicate, value: &str) -> Ransack {
        self.conditions.push(Condition {
            fields: vec![field.to_string()],
            predicate,
            value: value.to_string(),
        });
        self
    }

    /// Add a condition that matches when **any** of `fields` matches.
    pub fn or_condition(mut self, fields: &[&str], predicate: Predicate, value: &str) -> Ransack {
        self.conditions.push(Condition {
            fields: fields.iter().map(|field| (*field).to_string()).collect(),
            predicate,
            value: value.to_string(),
        });
        self
    }

    /// Add a sort key.
    pub fn sort(mut self, field: &str, direction: SortDirection) -> Ransack {
        self.sorts.push(Sort {
            field: field.to_string(),
            direction,
        });
        self
    }

    /// The parsed conditions, in first-seen order.
    pub fn conditions(&self) -> &[Condition] {
        &self.conditions
    }

    /// The parsed sorts, in order.
    pub fn sorts(&self) -> &[Sort] {
        &self.sorts
    }

    /// Filter `records` and return references to the matches in sorted order.
    pub fn apply<'a>(&self, records: &'a [Value]) -> Vec<&'a Value> {
        let mut matched: Vec<&'a Value> = records
            .iter()
            .filter(|record| self.matches_record(record))
            .collect();
        if !self.sorts.is_empty() {
            matched.sort_by(|left, right| self.compare_records(left, right));
        }
        matched
    }

    /// Like [`Ransack::apply`], but returns owned clones of the matches.
    pub fn apply_owned(&self, records: &[Value]) -> Vec<Value> {
        let mut matched: Vec<Value> = records
            .iter()
            .filter(|record| self.matches_record(record))
            .cloned()
            .collect();
        if !self.sorts.is_empty() {
            matched.sort_by(|left, right| self.compare_records(left, right));
        }
        matched
    }

    fn matches_record(&self, record: &Value) -> bool {
        self.conditions.iter().all(|condition| {
            condition.fields.iter().any(|field| {
                eval_field(
                    field_value(record, field),
                    condition.predicate,
                    &condition.value,
                )
            })
        })
    }

    fn compare_records(&self, left: &Value, right: &Value) -> Ordering {
        for sort in &self.sorts {
            let a = lookup(left, &sort.field);
            let b = lookup(right, &sort.field);
            let ordering = compare_sort_values(a, b);
            if ordering != Ordering::Equal {
                return match sort.direction {
                    SortDirection::Asc => ordering,
                    SortDirection::Desc => ordering.reverse(),
                };
            }
        }
        Ordering::Equal
    }
}

fn parse_sort_value(value: &str) -> Result<Vec<Sort>, RansackError> {
    let mut sorts = Vec::new();
    for entry in value.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            return Err(RansackError::InvalidQuery("empty sort entry".to_string()));
        }
        let mut tokens = entry.split_whitespace();
        let (field, direction) = match (tokens.next(), tokens.next(), tokens.next()) {
            (Some(field), None, None) => (field, SortDirection::Asc),
            (Some(field), Some(dir), None) => {
                let direction = if dir.eq_ignore_ascii_case("asc") {
                    SortDirection::Asc
                } else if dir.eq_ignore_ascii_case("desc") {
                    SortDirection::Desc
                } else {
                    return Err(RansackError::InvalidQuery(format!(
                        "invalid sort direction `{dir}` in `{entry}`"
                    )));
                };
                (field, direction)
            }
            _ => {
                return Err(RansackError::InvalidQuery(format!(
                    "invalid sort entry `{entry}`"
                )));
            }
        };
        if field.is_empty() {
            return Err(RansackError::InvalidQuery(format!(
                "empty sort field in `{entry}`"
            )));
        }
        sorts.push(Sort {
            field: field.to_string(),
            direction,
        });
    }
    Ok(sorts)
}

fn parse_condition_key(expr: &str) -> Result<(Vec<String>, Predicate), RansackError> {
    let mut found: Option<(Predicate, &str)> = None;
    for (name, predicate) in PREDICATES {
        if expr.len() > name.len() + 1 && expr.ends_with(name) {
            let boundary = expr.len() - name.len() - 1;
            if expr.as_bytes()[boundary] == b'_' {
                found = Some((*predicate, &expr[..boundary]));
                break;
            }
        }
    }

    let Some((predicate, field_part)) = found else {
        if let Some(pos) = expr.rfind('_') {
            if pos == 0 {
                return Err(RansackError::InvalidQuery(format!(
                    "empty field name in q[{expr}]"
                )));
            }
            let suffix = &expr[pos + 1..];
            return Err(RansackError::UnknownPredicate(suffix.to_string()));
        }
        return Err(RansackError::InvalidQuery(format!(
            "missing predicate in q[{expr}]"
        )));
    };

    let mut fields = Vec::new();
    for segment in field_part.split("_or_") {
        if segment.is_empty() {
            return Err(RansackError::InvalidQuery(format!(
                "empty field name in q[{expr}]"
            )));
        }
        fields.push(segment.to_string());
    }
    Ok((fields, predicate))
}

#[derive(Debug, Clone, Copy)]
enum FieldValue<'a> {
    Missing,
    Present(&'a Value),
}

impl FieldValue<'_> {
    fn is_nullish(self) -> bool {
        matches!(self, FieldValue::Missing | FieldValue::Present(Value::Null))
    }
}

fn lookup<'a>(record: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = record;
    for segment in path.split('.') {
        let Value::Object(map) = current else {
            return None;
        };
        current = map.get(segment)?;
    }
    Some(current)
}

fn field_value<'a>(record: &'a Value, path: &str) -> FieldValue<'a> {
    match lookup(record, path) {
        Some(value) => FieldValue::Present(value),
        None => FieldValue::Missing,
    }
}

fn eval_field(field: FieldValue<'_>, predicate: Predicate, target: &str) -> bool {
    match predicate {
        Predicate::Eq => match field {
            FieldValue::Present(value) if !value.is_null() => equals_target(value, target),
            _ => false,
        },
        Predicate::NotEq => match field {
            FieldValue::Present(value) if !value.is_null() => !equals_target(value, target),
            _ => false,
        },
        Predicate::Cont => matches!(
            field,
            FieldValue::Present(Value::String(s)) if s.contains(target)
        ),
        Predicate::NotCont => matches!(
            field,
            FieldValue::Present(Value::String(s)) if !s.contains(target)
        ),
        Predicate::ICont => matches!(
            field,
            FieldValue::Present(Value::String(s)) if contains_ascii_case_insensitive(s, target)
        ),
        Predicate::NotICont => matches!(
            field,
            FieldValue::Present(Value::String(s)) if !contains_ascii_case_insensitive(s, target)
        ),
        Predicate::Start => matches!(
            field,
            FieldValue::Present(Value::String(s)) if s.starts_with(target)
        ),
        Predicate::NotStart => matches!(
            field,
            FieldValue::Present(Value::String(s)) if !s.starts_with(target)
        ),
        Predicate::End => matches!(
            field,
            FieldValue::Present(Value::String(s)) if s.ends_with(target)
        ),
        Predicate::NotEnd => matches!(
            field,
            FieldValue::Present(Value::String(s)) if !s.ends_with(target)
        ),
        Predicate::Gt | Predicate::Gteq | Predicate::Lt | Predicate::Lteq => {
            let FieldValue::Present(value) = field else {
                return false;
            };
            let Some(ordering) = compare_field(value, target) else {
                return false;
            };
            match predicate {
                Predicate::Gt => ordering == Ordering::Greater,
                Predicate::Gteq => ordering != Ordering::Less,
                Predicate::Lt => ordering == Ordering::Less,
                Predicate::Lteq => ordering != Ordering::Greater,
                _ => false,
            }
        }
        Predicate::In | Predicate::NotIn => {
            let FieldValue::Present(value) = field else {
                return false;
            };
            if value.is_null() {
                return false;
            }
            let any = target
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .any(|item| equals_target(value, item));
            if predicate == Predicate::In {
                any
            } else {
                !any
            }
        }
        Predicate::Null => field.is_nullish(),
        Predicate::NotNull => !field.is_nullish(),
        Predicate::Present => match field {
            FieldValue::Missing | FieldValue::Present(Value::Null) => false,
            FieldValue::Present(Value::String(s)) => !s.trim().is_empty(),
            FieldValue::Present(_) => true,
        },
        Predicate::Blank => match field {
            FieldValue::Missing | FieldValue::Present(Value::Null) => true,
            FieldValue::Present(Value::String(s)) => s.trim().is_empty(),
            FieldValue::Present(_) => false,
        },
        Predicate::True => match field {
            FieldValue::Present(Value::Bool(true)) => true,
            FieldValue::Present(Value::String(s)) => s.eq_ignore_ascii_case("true"),
            _ => false,
        },
        Predicate::False => match field {
            FieldValue::Present(Value::Bool(false)) => true,
            FieldValue::Present(Value::String(s)) => s.eq_ignore_ascii_case("false"),
            _ => false,
        },
    }
}

fn contains_ascii_case_insensitive(haystack: &str, needle: &str) -> bool {
    let needle = needle.as_bytes();
    if needle.is_empty() {
        return true;
    }
    let haystack = haystack.as_bytes();
    if needle.len() > haystack.len() {
        return false;
    }
    let first = needle[0];
    let last = haystack.len() - needle.len();
    let mut start = 0usize;
    while start <= last {
        if haystack[start].eq_ignore_ascii_case(&first)
            && haystack[start + 1..start + needle.len()].eq_ignore_ascii_case(&needle[1..])
        {
            return true;
        }
        start += 1;
    }
    false
}

fn equals_target(value: &Value, target: &str) -> bool {
    match value {
        Value::String(s) => s == target,
        Value::Bool(b) => parse_bool_str(target).is_some_and(|t| *b == t),
        Value::Number(n) => number_equals_target(n, target),
        _ => false,
    }
}

fn number_equals_target(number: &Number, target: &str) -> bool {
    if let Ok(int) = target.parse::<i64>() {
        if let Some(n) = number.as_i64() {
            return n == int;
        }
        if let Some(n) = number.as_u64() {
            return int >= 0 && n == int as u64;
        }
    }
    if let Ok(uint) = target.parse::<u64>() {
        if let Some(n) = number.as_u64() {
            return n == uint;
        }
        if let Some(n) = number.as_i64() {
            return n >= 0 && n as u64 == uint;
        }
    }
    match target.parse::<f64>() {
        Ok(float) => match number.as_f64() {
            Some(n) => n == float,
            None => false,
        },
        Err(_) => false,
    }
}

fn compare_field(value: &Value, target: &str) -> Option<Ordering> {
    match value {
        Value::Number(n) => compare_number_target(n, target),
        Value::String(s) => Some(s.as_str().cmp(target)),
        Value::Bool(b) => parse_bool_str(target).map(|t| b.cmp(&t)),
        _ => None,
    }
}

fn compare_number_target(number: &Number, target: &str) -> Option<Ordering> {
    if let Ok(int) = target.parse::<i64>() {
        if let Some(n) = number.as_i64() {
            return Some(n.cmp(&int));
        }
        if let Some(n) = number.as_u64() {
            return Some(if int < 0 {
                Ordering::Greater
            } else {
                n.cmp(&(int as u64))
            });
        }
    }
    if let Ok(uint) = target.parse::<u64>() {
        if let Some(n) = number.as_u64() {
            return Some(n.cmp(&uint));
        }
        if let Some(n) = number.as_i64() {
            return Some(if n < 0 {
                Ordering::Less
            } else {
                (n as u64).cmp(&uint)
            });
        }
    }
    match target.parse::<f64>() {
        Ok(float) => number.as_f64().and_then(|n| n.partial_cmp(&float)),
        Err(_) => None,
    }
}

fn parse_bool_str(input: &str) -> Option<bool> {
    if input.eq_ignore_ascii_case("true") {
        Some(true)
    } else if input.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

fn sort_rank(value: Option<&Value>) -> u8 {
    match value {
        None | Some(Value::Null) => 0,
        Some(Value::Bool(_)) => 1,
        Some(Value::Number(_)) => 2,
        Some(Value::String(_)) => 3,
        Some(Value::Array(_) | Value::Object(_)) => 4,
    }
}

fn compare_sort_values(left: Option<&Value>, right: Option<&Value>) -> Ordering {
    let left_rank = sort_rank(left);
    let right_rank = sort_rank(right);
    if left_rank != right_rank {
        return left_rank.cmp(&right_rank);
    }
    match (left, right) {
        (None, None)
        | (None, Some(Value::Null))
        | (Some(Value::Null), None)
        | (Some(Value::Null), Some(Value::Null)) => Ordering::Equal,
        (Some(Value::Bool(a)), Some(Value::Bool(b))) => a.cmp(b),
        (Some(Value::Number(a)), Some(Value::Number(b))) => compare_numbers(a, b),
        (Some(Value::String(a)), Some(Value::String(b))) => a.cmp(b),
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            for (x, y) in a.iter().zip(b.iter()) {
                let ordering = compare_sort_values(Some(x), Some(y));
                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
            a.len().cmp(&b.len())
        }
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let left = serde_json::to_string(a).unwrap_or_default();
            let right = serde_json::to_string(b).unwrap_or_default();
            left.cmp(&right)
        }
        _ => Ordering::Equal,
    }
}

fn compare_numbers(left: &Number, right: &Number) -> Ordering {
    if let (Some(a), Some(b)) = (left.as_i64(), right.as_i64()) {
        return a.cmp(&b);
    }
    if let (Some(a), Some(b)) = (left.as_u64(), right.as_u64()) {
        return a.cmp(&b);
    }
    if let (Some(a), Some(b)) = (left.as_i64(), right.as_u64()) {
        return if a < 0 {
            Ordering::Less
        } else {
            (a as u64).cmp(&b)
        };
    }
    if let (Some(a), Some(b)) = (left.as_u64(), right.as_i64()) {
        return if b < 0 {
            Ordering::Greater
        } else {
            a.cmp(&(b as u64))
        };
    }
    match (left.as_f64(), right.as_f64()) {
        (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
        _ => Ordering::Equal,
    }
}
