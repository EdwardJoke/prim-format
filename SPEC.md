# Prim Specification

Update Date: 26/5/21
Version:     1.0.0

Prim (Primitive Relational Intermediate Map) is an AI-native serialization format. It optimizes for minimum tokens, maximum structural predictability, low entropy, streaming, partial recovery, and latent compression inside transformer attention.

## Grammar

The grammar is deterministic and fits in ~200 LOC. There is exactly one way to express any structure — no optional syntax, no contextual parsing.

## Encoding

UTF-8. Lines terminated by `\n`.

## Structural Rules

### S1 — Line-Based Atomic Units

Every line is independently parseable. A line contains at most one complete relation (key-value binding, block open, block close, or append). Line breaks are structural, not cosmetic.

```
name'prim
age#20
```

### S2 — No Closing Structures (Standard Form)

Blocks are opened with `(` and closed with `)`. These are the only paired delimiters in the format. There are no closing tags, no `</foo>`, no `}`.

```
user(
 name'edward
 age#20
)
```

### S3 — Ultra-Compact Form

As an alternative to `(`/`)` blocks, scope may be defined by rigid indentation with `>` as the child operator. No closing tokens. Indentation must use exactly 1 space per level. Unlike YAML, indentation semantics are rigid and unambiguous.

```
app>
 name'prim
 version#1
 db>
  host'localhost
  port#5432
```

### S4 — No Commas

Relations are separated by line breaks. Commas do not exist in the grammar.

### S5 — No Quotes Around Keys or Unambiguous Values

Quotes are never required around keys. String values that contain no operator symbols (`:`, `>`, `(`, `)`, `+`, `#`, `?`, `_`, `'`, `.`, `%`, `^`, `@`, `*`, `!`) may omit quotes. Values containing operator symbols must use the string type marker `'`.

```
name'edward           (quoted string value)
key:value             (bind with simple value)
city'New York         (quoted — contains space, boundary would be ambiguous)
```

### S6 — No Natural-Language Keywords

All structural meaning is carried by symbols. Words like `true`, `false`, `null`, `object`, `begin`, `end` do not exist as keywords. Use type markers instead.

## Operators

### O1 — Bind `:`

Assigns a value to a key. The key is everything before `:`. The value is everything after `:` until end of line.

```
host:localhost
port:5432
```

### O2 — Child `>`

Declares that the following indented block is a child of the current key. Used in ultra-compact form.

```
user>
 name'edward
```

### O3 — Block Open `(` and Block Close `)`

Delimit a nested scope in standard form. Everything between `(` and the matching `)` at the same indentation level belongs to the key preceding `(`.

```
user(
 name'edward
)
```

### O4 — Append `+`

Appends a value to the list identified by the key. Multiple `+` lines with the same key form an ordered array.

```
tags+rust
tags+cli
tags+ai
```

Equivalent array in JSON: `["rust", "cli", "ai"]`

### O5 — Path `.`

Joins path segments to express nested structure in a single line. Compresses tree depth into linear form.

```
app.db.host:localhost
app.db.port:5432
```

This is equivalent to:

```
app(
 db(
  host:localhost
  port:5432
 )
)
```

### O6 — Reference `@`

References another node by path or identifier. (Reserved; semantics defined by application.)

### O7 — Optional `?`

Marks a key or value as optional. (Reserved; semantics defined by schema layer.)

### O8 — Assertion `!`

Asserts a constraint or invariant. (Reserved; semantics defined by schema layer.)

### O9 — Repeated `*`

Indicates zero or more repetition. (Reserved; semantics defined by schema layer.)

### O10 — Union `|`

Separates alternatives. (Reserved; semantics defined by schema layer.)

## Type Markers

Type is inferred by a suffix symbol on the value. No separate `"type"` field needed.

| Marker | Type    | Example       |
|--------|---------|---------------|
| `'`    | string  | `name'edward` |
| `#`    | number  | `age#20`      |
| `?`    | boolean | `admin?true`  |
| `_`    | null    | `middle_`     |
| `%`    | binary  | `data%...`    |
| `^`    | enum    | `color^red`   |

### T1 — String `'`

Prefix for string values. Required when the value contains characters that could be interpreted as operators, or when the value would otherwise be ambiguous. Optional for simple alphanumeric values.

```
name'edward
greeting'hello world
city:London            (simple value, no marker needed)
```

### T2 — Number `#`

Prefix for numeric values. The parser must interpret the value as a number.

```
age#20
pi#3.14159
neg#-5
```

### T3 — Boolean `?`

Prefix for boolean-like values. Valid values are context-dependent but typically `true`/`false` or `1`/`0`.

```
admin?true
deleted?false
```

### T4 — Null `_`

A standalone `_` as a value represents null/nil/absent.

```
middle_
```

### T5 — Binary `%`

Prefix for base64-encoded binary data.

```
avatar%iVBORw0KGgo...
```

### T6 — Enum `^`

Prefix for enumeration values, distinct from free-form strings.

```
status^active
role^admin
```

## Escaping and Raw Spans

### E1 — No Backslash Escaping

Backslash escaping is not used. It is expensive for LLM tokenization and error-prone.

### E2 — Length-Prefixed Raw Span `<<N`

A raw span of exactly N characters follows `<<N`. The parser reads N characters verbatim (including newlines, operators, and other special symbols), then expects `>>` as a terminator on its own line.

```
msg<<42
this is raw text
with symbols {}
>>
```

### E3 — Raw Span Until Delimiter

A raw span delimited by a configurable sentinel string.

```
desc<<EOF
free text here
with "quotes" and {braces}
EOF
```

## Array Rules

### A1 — Append-Only Arrays

Arrays are built by repeating `key+value` lines. Order is defined by line order. There is no separate array syntax.

```
tags+rust
tags+cli
tags+ai
```

### A2 — Mixed-Type Arrays

Each append line carries its own type marker. Arrays may contain heterogeneous types.

```
mixed#1
mixed'hello
mixed?true
```

### A3 — Nested Arrays

Append lines may reference nested paths.

```
matrix.row.0.col.0#1
matrix.row.0.col.1#2
matrix.row.1.col.0#3
matrix.row.1.col.1#4
```

## Block Rules

### B1 — Named Blocks

A key followed by `(` opens a named block. Everything until the matching `)` belongs to that key.

```
server(
 host'localhost
 port#8080
)
```

### B2 — Nested Blocks

Blocks may be nested arbitrarily.

```
app(
 db(
  host'localhost
  port#5432
 )
 cache(
  host'localhost
  port#6379
 )
)
```

### B3 — Mixed Blocks and Appends

Blocks and appends may coexist under the same parent.

```
user(
 name'edward
 roles+admin
 roles+developer
)
```

## Whitespace Rules

### W1 — Indentation Inside Blocks

Within a `(`/`)` block, child lines are indented by exactly 1 space. This is rigid and non-negotiable.

```
app(
 name'prim       (1 space indent)
 version#1       (1 space indent)
)
```

### W2 — Indentation in Ultra-Compact Form

In `>` form, each nesting level adds exactly 1 space. No tabs.

```
app>
 name'prim        (1 space)
 db>
  host'localhost  (2 spaces)
  port#5432       (2 spaces)
```

### W3 — No Significant Whitespace Outside Blocks

Outside of `(`/`)` blocks and `>` indentation, whitespace carries no meaning. Leading/trailing whitespace on lines is ignored.

### W4 — Blank Lines

Blank lines within a block are ignored. They may be used for visual grouping.

## Schema Layer (Reserved)

The following concepts are reserved for a schema/validation layer and not enforced by the base parser:

- Required vs. optional fields
- Type constraints beyond the marker
- Repeated field cardinality
- Enum value sets
- Reference integrity (`@`)
- Assertion evaluation (`!`)

## Parser Requirements

1. **Deterministic** — same input always produces same AST
2. **Line-oriented** — tokenize one line at a time
3. **No lookahead beyond current line** — except for `(` which requires finding matching `)`
4. **~200 LOC** — small enough to be easily verifiable
5. **Streaming-capable** — emit one line's AST node before reading the next (except block entry)

## Error Recovery

1. A malformed line is skipped; the next line is parsed independently.
2. An unclosed `(` block at EOF treats all remaining lines as children.
3. An unexpected `)` without a matching `(` is ignored.
4. An `<<N` raw span that exhausts input before N bytes emits the partial content.

## Canonical Example

```
app(
 name'prim
 version#1
 description'AI-native serialization format

 config(
  debug?false
  max_connections#100
 )

 database(
  host'localhost
  port#5432
  name'primdb
 )

 features+streaming
 features+compact
 features+partial-recovery

 authors+edward
 license'Apache-2.0
)
```
