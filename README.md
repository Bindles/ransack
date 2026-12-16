# ransack

[![CI](https://github.com/Bindles/ransack/actions/workflows/ci.yml/badge.svg)](https://github.com/Bindles/ransack/actions/workflows/ci.yml)

Ransack-shaped search, filtering and sorting for Rust. Parses `q[...]` query
strings into conditions and sorts, then applies them to JSON records in memory.

**Ports:** the query side of the [ransack](https://github.com/activerecord-hackery/ransack)
gem (predicates, `_or_` field groups, `q[s]` sorting).

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports-rustports).

Online: [GitHub][port-repo] · [Docs][port-docs] ·
[How and why][port-blog] · [Map][port-map].

[port-repo]: https://github.com/Bindles/ransack
[port-docs]: https://bindles-rust-ports-7k5h3q.freebuff.site/docs/ransack
[port-blog]: https://bindles-rust-ports-7k5h3q.freebuff.site/blog/ransack-how-and-why
[port-map]: https://github.com/Bindles/bindles#rust-ports-rustports

## Install

Not on crates.io yet. Use a git dependency:

```toml
[dependencies]
ransack = { git = "https://github.com/Bindles/ransack" }
```

Default dependencies: `serde_json`, `form_urlencoded`, `thiserror`.

## Quick start

```rust
use ransack::{Ransack, SortDirection};
use serde_json::json;

let records = vec![
    json!({"id": 1, "title": "Hello World", "age": 30, "active": true}),
    json!({"id": 2, "title": "Rust Guide", "age": 20, "active": false}),
    json!({"id": 3, "title": "hello again", "age": 40, "active": true}),
];

let query = Ransack::parse("q[title_or_body_cont]=Hello&q[s]=age+desc").unwrap();
let found = query.apply(&records);
assert_eq!(found.len(), 1);
assert_eq!(found[0]["id"], json!(1));

let manual = Ransack::new()
    .condition("active", ransack::Predicate::True, "")
    .sort("age", SortDirection::Asc);
assert_eq!(manual.apply(&records).len(), 2);
```

## API

| Item | Purpose |
|---|---|
| `Ransack::parse(query)` | Parse a `q[...]` query string (`?` prefix and non-`q` params tolerated) |
| `Ransack::new()` / `Default` | Empty query: matches everything in original order |
| `Ransack::condition(field, predicate, value)` | Add one condition (builder) |
| `Ransack::or_condition(fields, predicate, value)` | Add one condition that ORs several fields (builder) |
| `Ransack::sort(field, direction)` | Add one sort key (builder) |
| `Ransack::conditions()` / `Ransack::sorts()` | Introspect the parsed query |
| `Ransack::apply(&records)` | Filter and sort; returns `Vec<&Value>` |
| `Ransack::apply_owned(&records)` | Same, returning cloned `Vec<Value>` |
| `Predicate`, `SortDirection`, `Sort`, `Condition`, `RansackError` | Public data types and errors |

## Query syntax

- `q[<field>_<predicate>]=value` — one condition. The predicate is the longest
  known suffix after an underscore, so `created_at_gteq` is field
  `created_at` + `gteq`.
- `q[a_or_b_cont]=x` — one condition with `fields = ["a", "b"]`; true when any
  field matches.
- `q[id_in][]=1&q[id_in][]=2` and repeated `q[...]` values — joined with commas
  in encounter order.
- `q[s]=name asc,age desc` — sorts in order; direction optional (default
  `asc`), case-insensitive; repeated `q[s]` appends.
- `q[field_null]=1`, `q[field_present]=1`, `q[field_blank]=1`,
  `q[field_true]=1`, `q[field_false]=1` — values are ignored.

## Predicates

| Predicate | Matches when |
|---|---|
| `eq` | Present non-null field equals target (strings exact, numbers numeric including `"42"` vs `42`, booleans vs `"true"`/`"false"` case-insensitive) |
| `not_eq` | Present non-null field does not equal target |
| `cont` / `not_cont` | String field contains / does not contain target (case-sensitive) |
| `i_cont` / `not_i_cont` | ASCII case-insensitive contains / does not contain |
| `start` / `not_start`, `end` / `not_end` | String prefix / suffix tests |
| `gt`, `gteq`, `lt`, `lteq` | Numbers numerically, else strings lexicographically, else booleans (`false < true`) |
| `in` / `not_in` | Comma-separated trimmed targets, equality rules of `eq` |
| `null` / `not_null` | Missing or JSON null / present and non-null |
| `present` / `blank` | Not null/missing and not whitespace-only string / null, missing, or whitespace-only string |
| `true` / `false` | JSON boolean or the string `"true"` / `"false"` (case-insensitive) |

Missing fields behave like JSON `null`. Dotted paths (`author.name`) traverse
nested objects; a non-object intermediate makes the path missing. Conditions
are AND-ed. Null/missing never match `eq`, `not_eq`, `cont` variants, range
predicates or `in`/`not_in`.

## Sorting

Filtering runs first; then matches are sorted stably by each key in order.
Value rank: `null/missing < bool < number < string < other` (arrays compare
element-wise, objects by JSON text). `desc` reverses the comparison, so missing
values sort first ascending and last descending. No sorts keeps original order.

## Builder and edge cases

`Ransack::new()` plus `condition`, `or_condition` and `sort` are unchecked
builders: they accept field names and value strings verbatim without parsing or
validation. Missing fields behave as JSON null, so a condition on an
empty-string field name matches only a record with an empty key; an
`or_condition` with an empty field list matches nothing; sorting by a missing
field keeps stable input order.

- Conditions keep the order they are first seen; repeated parameters or array
  form values for the same expression are joined with commas in encounter
  order before evaluation.
- Field paths may contain Unicode; `i_cont` folds ASCII letters only and
  compares non-ASCII bytes exactly, and an empty needle matches every string
  field for `i_cont`/`cont`.
- Numeric equality and range predicates handle signed 64-bit, unsigned 64-bit
  and decimal numbers without overflowing: integer targets use exact integer
  comparisons first and fall back to `f64` for decimals or exponents.
- Sorting is stable; arrays compare element by element with shorter arrays
  first, objects compare by compact JSON text, and missing/null values rank
  below booleans, numbers, strings and arrays/objects.
- `RansackError` implements `Error` and `Display`; parser failures return
  `UnknownPredicate(suffix)` or `InvalidQuery(message)` with the offending text.

## Error handling

```rust
use ransack::{Ransack, RansackError};

assert_eq!(
    Ransack::parse("q[title_bogus]=x"),
    Err(RansackError::UnknownPredicate("bogus".to_string()))
);
assert!(matches!(
    Ransack::parse("q[title_cont=x"),
    Err(RansackError::InvalidQuery(_))
));
let query = Ransack::parse("q[title_eq]=Hello&page=2").unwrap();
assert_eq!(query.conditions().len(), 1);
assert!(query.sorts().is_empty());
```

## Divergences and limits

- In-memory only over `serde_json::Value`; no SQL or ActiveRecord scope builder.
- Unknown predicates are `RansackError::UnknownPredicate`; malformed keys,
  empty fields, missing predicates and bad sort directions are
  `RansackError::InvalidQuery`.
- Ransack's `g`/`m` grouping and `matches`/`does_not_match` predicates are not
  implemented; `_or_` groups cover the common case.
- `i_cont` folds ASCII only (Unicode case folding is not performed).
- `in`/`not_in` drop empty tokens (so `id_in=` matches nothing and `id_not_in=`
  matches every present non-null value).
- Empty predicate suffix (`q[title_]=x`) reports `UnknownPredicate("")`.

## Tests

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

The suite covers parsing and evaluation of every predicate, string/number/
boolean equality rules, ASCII-only `i_cont` including multibyte input,
comparison and numeric boundaries (`i64::MIN`, `u64::MAX`, decimals), array
and repeated parameters, null/present/blank and OR groups, dotted paths,
sorting by rank and stability, builder behavior, Unicode fields, malformed
queries, `apply_owned` and input immutability.

## License

MIT. See [LICENSE](LICENSE).
