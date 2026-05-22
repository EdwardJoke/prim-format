# Prim Specification

Update Date: 26/5/22
Version:     2.0.0

Prim is an AI-native serialization format. It uses familiar, minimal syntax that both LLMs and humans already understand — key-value pairs and indentation-based nesting. No cryptic symbols, no type markers, no mixed delimiters.

## Encoding

UTF-8. Lines terminated by `\n`.

## Structural Rules

### S1 — Line-Based

Every line is independently parseable. Line breaks are structural, not cosmetic.

### S2 — Key-Value Binding

A line of the form `key: value` binds a value to a key.

```
name: edward
age: 20
admin: true
```

### S3 — Blocks via Indentation

A key followed by `:` with no value on the same line opens a block. The block's children are the following lines indented deeper (2 spaces per level). The block ends when indentation returns to the parent's level or less.

```
app:
  name: prim
  version: 1
  config:
    debug: false
    port: 8080
```

### S4 — Lists

List items use `- value`. Lists only appear inside blocks.

```
tags:
  - rust
  - cli
  - ai
```

Inline lists use `[value, value, ...]`:

```
tags: [rust, cli, ai]
```

### S5 — No Commas Between Fields

Relations are separated by line breaks. Commas between key-value pairs do not exist. Commas only appear inside inline lists `[...]`.

### S6 — Repeated Keys

A key appearing multiple times at the same level forms an implicit list.

```
tags: rust
tags: cli
tags: ai
```

Is equivalent to:

```
tags:
  - rust
  - cli
  - ai
```

## Types

Type is determined by value syntax. No type marker symbols.

| Type    | Syntax              | Examples              |
|---------|---------------------|-----------------------|
| string  | bare word or `"…"`  | `edward`, `"New York"`|
| number  | bare digits         | `20`, `3.14`, `-5`    |
| boolean | `true` / `false`    | `true`                |
| null    | `null`              | `null`                |
| binary  | `%base64`           | `%iVBORw0KGgo`        |

### String

Bare words are strings. Values containing spaces or special characters (`:`, `[`, `]`, `,`, `#`, `%`) must be double-quoted.

```
name: edward
city: "New York"
greeting: "hello, world"
```

### Number

Integer or floating-point. Parsed from bare digits, optional decimal point, optional exponent, optional leading `-`.

```
age: 20
pi: 3.14159
neg: -5
```

### Boolean

The keywords `true` and `false`.

### Null

The keyword `null`.

### Binary

Base64-encoded data prefixed with `%`.

```
avatar: %iVBORw0KGgo...
```

## Raw Strings

Multi-line strings use a heredoc-style delimiter.

```
description: <<EOF
free text with "quotes"
and symbols across lines
EOF
```

## Whitespace

- 2 spaces per indentation level. Must be exact — no tabs, no 3-space or 4-space indents.
- Blank lines are ignored.
- Trailing whitespace is trimmed from values.

## Parser Requirements

1. **Deterministic** — same input always produces same AST
2. **Line-oriented** — parse one line at a time
3. **~100 LOC** — small enough to be easily verifiable
4. **Streaming-capable** — emit nodes before reading full input

## Error Recovery

1. A malformed line is skipped; the next line is parsed independently.
2. An unclosed block at EOF treats all remaining indented lines as children.
3. An unclosed raw string emits the partial content.

## Canonical Example

```
app:
  name: prim
  version: 1
  description: "AI-native serialization format"
  config:
    debug: false
    max_connections: 100
  database:
    host: localhost
    port: 5432
    name: primdb
  features:
    - streaming
    - compact
    - partial-recovery
  authors:
    - edward
  license: Apache-2.0
```
