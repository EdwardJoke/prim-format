---
name: prim-format
description: Prim format reference — AI-native serialization. Tiny grammar, symbol-heavy, line-based. Convert between JSON/YAML and Prim, generate Prim output, or reason about Prim structure.
---

# Prim Format

Prim (Primitive Relational Intermediate Map) is an AI-native serialization format optimized for minimum tokens, structural predictability, and low entropy. Grammar fits in ~200 LOC.

## When to Use

- Converting JSON/YAML/XML to a token-efficient format
- Generating structured output for LLM consumption
- Designing AI-to-AI communication formats
- Building streaming-friendly serialization
- Any task where token count and structural predictability matter

## Encoding

UTF-8. Lines terminated by `\n`. No commas. No quotes around keys. No natural-language keywords.

## Operators

| Symbol | Name       | Usage                        |
|--------|------------|------------------------------|
| `'`    | string     | `name'edward`                |
| `#`    | number     | `age#20`                     |
| `?`    | boolean    | `admin?true`                 |
| `_`    | null       | `middle_`                    |
| `:`    | bind       | `host:localhost`             |
| `>`    | child      | `user>` (ultra-compact form) |
| `(` `)`| block      | `user( ... )`                |
| `+`    | append     | `tags+rust`                  |
| `.`    | path       | `app.db.host:localhost`      |
| `%`    | binary     | `avatar%iVBORw0...`          |
| `^`    | enum       | `status^active`              |
| `<<N`  | raw span   | `msg<<42` ... `>>`           |
| `@`    | reference  | (reserved)                   |
| `!`    | assertion  | (reserved)                   |
| `*`    | repeated   | (reserved)                   |
| `\|`    | union      | (reserved)                   |

## Conversion Rules

### JSON → Prim

| JSON type     | Prim output                          |
|---------------|--------------------------------------|
| `"string"`    | `key'value`                          |
| `123`, `3.14` | `key#123`, `key#3.14`                |
| `true/false`  | `key?true`, `key?false`              |
| `null`        | `key_`                               |
| `{}`          | `key(` on open, `)` on close         |
| `[]` (primitives) | `key+value` per element          |
| `[]` (objects)| `key(` block per element             |
| `[]` (empty)  | `key(` then `)` (empty block)        |

### Generaing Prim

When asked to output Prim, follow these rules exactly:

**Scalars:**
```
name'prim          string — always prefix with '
age#20             number — prefix with #
admin?true         boolean — prefix with ?
middle_            null — standalone underscore
color^red          enum — prefix with ^
```

**Objects → Blocks:**
Use `(` to open, `)` to close. Indent children by exactly 1 space per level. No trailing commas.

```
user(
 name'edward
 age#20
)
```

**Nested objects:**
```
app(
 db(
  host'localhost
  port#5432
 )
)
```

**Arrays of primitives → Append:**
Repeat the key with `+` for each element. Order is line order.

```
tags+rust
tags+cli
tags+ai
```

**Arrays of objects → Repeated blocks:**
```
users(
 name'alice
)
users(
 name'bob
)
```

**Mixed blocks and appends:**
```
user(
 name'edward
 roles+admin
 roles+developer
)
```

**Dot-path flattening:**
Prefer this for deeply nested scalars:
```
app.db.host:localhost
app.db.port:5432
```

**Raw spans for strings with special chars:**
When a string contains `'`, newlines, or operator symbols:
```
msg<<42
this is raw text
with symbols {}
>>
```

The number after `<<` is the exact byte length of the raw content. `>>` terminates on its own line.

**Ultra-compact form (no closing tokens):**
Use `>` for child, rigid 1-space-per-level indentation:
```
app>
 name'prim
 db>
  host'localhost
```

### Prim → JSON

When parsing Prim, apply these rules:

1. Split into lines. Skip blank lines.
2. `key'value` → `"key": "value"` (string)
3. `key#value` → `"key": <number>` (parse number)
4. `key?value` → `"key": true/false` (boolean)
5. `key_` → `"key": null`
6. `key:value` → `"key": "value"` (untyped, infer as string)
7. `key(` → open object. Collect all lines until matching `)` as children. Nest recursively.
8. `key+value` → append value to array `key`. If `key` already has an array, push. If `key` is a block, add to mixed content.
9. `a.b.c:value` → `{"a": {"b": {"c": "value"}}}`
10. `key<<N` → read next N bytes as raw string value, expect `>>` terminator.

## Indentation Rules

- Inside `(`/`)` blocks: exactly 1 space per nesting level.
- Ultra-compact `>` form: exactly 1 space per nesting level.
- No tabs. No significant whitespace outside blocks.
- Blank lines inside blocks are ignored.

## Edge Cases

- **Empty object**: `key(` followed by `)` on next line.
- **Empty array**: same as empty object — `key(` then `)`.
- **Root-level array**: emit `+value` lines without a key.
- **Root-level scalar**: emit type-marked value without a key.
- **String contains `'`**: use `<<N` raw span instead of `'` prefix.
- **Malformed line**: skip it; continue parsing next line.
- **Unclosed block at EOF**: treat all remaining lines as children.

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
app(
 name'prim
 version#1
 config(
  debug?false
  port#8080
 )
)
features+streaming
features+compact
features+ai-native
```

## Anti-Patterns

Never emit these:
- `"key": "value"` — quotes are token waste
- `{ ... }` — use `( ... )` blocks
- `key: true` — use `key?true`
- `key: null` — use `key_`
- Commas between fields
- Closing tags like `</name>`
- Natural-language keywords like `object`, `array`, `begin`, `end`
- Backslash escaping like `\"` or `\\` — use raw spans instead
