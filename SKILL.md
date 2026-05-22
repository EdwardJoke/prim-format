---
name: prim-format
description: Prim format reference — AI-native serialization. Familiar key-value syntax, indentation-based nesting. Convert between JSON and Prim, generate Prim output, or reason about Prim structure.
---

# Prim Format

Prim (Primitive Relational Intermediate Map) is an AI-native serialization format. It uses familiar key-value syntax and indentation-based nesting — patterns every LLM already knows. Grammar fits in ~100 LOC.

## When to Use

- Converting JSON to a token-efficient format
- Generating structured output for LLM consumption
- Designing AI-to-AI communication formats
- Building streaming-friendly serialization
- Any task where token count and structural predictability matter

## Encoding

UTF-8. Lines terminated by `\n`. No commas between fields. No closing delimiters. No type marker symbols.

## Syntax

| Element      | Syntax             | Example                    |
|--------------|--------------------|----------------------------|
| string       | bare word or `"…"` | `name: edward`             |
| number       | bare digits        | `age: 20`                  |
| boolean      | `true` / `false`   | `admin: true`              |
| null         | `null`             | `middle: null`             |
| binary       | `%base64`          | `avatar: %iVBORw0KGgo`     |
| bind         | `key: value`       | `host: localhost`          |
| block        | `key:` + indent    | `user:` + 2-space children |
| list item    | `- value`          | `- rust`                   |
| inline list  | `[v1, v2, ...]`    | `tags: [rust, cli, ai]`    |
| heredoc      | `<<EOF` … `EOF`    | `text: <<EOF`              |

## Conversion Rules

### JSON → Prim

| JSON type       | Prim output                          |
|-----------------|--------------------------------------|
| `"string"`      | `key: value` (bare) or `key: "value"`|
| `123`, `3.14`   | `key: 123`, `key: 3.14`             |
| `true`/`false`  | `key: true`, `key: false`           |
| `null`          | `key: null`                          |
| `{}`            | `key:` on its own line, children at +2 indent |
| `[]` (scalars)  | `key: [v1, v2]` (inline)            |
| `[]` (objects)  | repeated `key:` blocks               |
| `[]` (empty)    | `key:` (empty block)                 |

### Generating Prim

When asked to output Prim, follow these rules:

**Scalars:**
```
name: edward        bare string
city: "New York"    quoted string (contains space)
age: 20             number
admin: true         boolean
middle: null        null
```

**Objects → Indented blocks:**
Use `key:` on its own line, then indent children by exactly 2 spaces per level.

```
user:
  name: edward
  age: 20
```

**Nested objects:**
```
app:
  db:
    host: localhost
    port: 5432
```

**Arrays of scalars → Inline or list items:**
```
tags: [rust, cli, ai]
```

Or use list items:
```
tags:
  - rust
  - cli
  - ai
```

**Arrays of objects → Repeated blocks:**
```
users:
  name: alice
  age: 30
users:
  name: bob
  age: 25
```

**Mixed blocks and arrays:**
```
user:
  name: edward
  roles: [admin, developer]
```

**Heredoc for multi-line strings:**
```
description: <<EOF
A long text with
multiple lines and "quotes"
EOF
```

### Prim → JSON

When parsing Prim, apply these rules:

1. Split into lines. Skip blank lines.
2. Track indentation to manage block nesting.
3. `key: value` → parse value as scalar and insert.
4. `key:` with nothing after → open object block. Indented lines that follow are children.
5. `- value` → list item inside the current block.
6. `[v1, v2]` → inline array.
7. Repeated keys at same level → promote to array.
8. `key: <<EOF` → read lines until `EOF` delimiter, join with `\n`.
9. `"..."` → quoted string. Bare word → string. Bare digits → number. `true`/`false`/`null` → keywords.

## Indentation Rules

- Exactly 2 spaces per nesting level.
- No tabs.
- Blank lines inside blocks are ignored.
- A line at lower indentation closes the current block.

## Edge Cases

- **Empty object**: `key:` on its own line, no children.
- **Empty array**: `key:` on its own line (empty block).
- **String with spaces**: quote it: `city: "New York"`.
- **String with quotes**: use heredoc.
- **Multi-line string**: use heredoc `<<EOF`.
- **Malformed line**: skip it; continue parsing next line.
- **Unclosed block at EOF**: treat all remaining indented lines as children.

## Canonical Example

Input JSON:
```json
{
  "app": {
    "name": "prim",
    "version": 1,
    "config": {
      "debug": false,
      "port": 8080
    }
  },
  "features": ["streaming", "compact", "ai-native"]
}
```

Output Prim:
```
app:
  name: prim
  version: 1
  config:
    debug: false
    port: 8080
features: [streaming, compact, ai-native]
```

## Anti-Patterns

Never emit these:
- `key'value` or `key#123` — old v1 type markers, not used in v2
- `key?true` or `key_` — old v1 boolean/null markers
- `key(` / `)` — old v1 block delimiters
- `key+value` — old v1 append operator
- `"key": "value"` — quotes around keys
- `{ ... }` — JSON-style braces
- Commas between fields
- Closing tags like `</name>`
- Backslash escaping like `\"` or `\\` — use heredoc instead
