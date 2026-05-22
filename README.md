<div align=center>

![logo](/assets/prim-post.png)

# Prim

[![License](https://img.shields.io/badge/license-Apache%202.0-fef3c0?labelColor=1b1b1f)](./LICENSE)
[![Spec v1.0](https://img.shields.io/badge/spec-v1.0-fef3c0?labelColor=1b1b1f)](./SPEC.md)
[![Rust](https://img.shields.io/badge/Rust-1.85+-fef3c0?labelColor=1b1b1f)](https://www.rust-lang.org)

**Prim** — **Primitive Relational Intermediate Map** — is an AI-native serialization format. It optimizes for minimum tokens, maximum structural predictability, and low entropy. Designed for how LLMs consume and generate data.

</div>

Prim drops everything that makes existing formats expensive for models: no quotes, no commas, no closing tags, no natural-language keywords. Single-character operators carry all structural meaning. The grammar fits in ~200 LOC. Every line is independently parseable.

## Table of Contents

- [Why Prim?](#why-prim)
- [Key Features](#key-features)
- [When Not to Use Prim](#when-not-to-use-prim)
- [Installation & Quick Start](#installation--quick-start)
- [CLI](#cli)
- [Format Overview](#format-overview)
- [Using Prim with LLMs](#using-prim-with-llms)
- [Documentation](#documentation)
- [Contributing](#contributing)
- [License](#license)

## Why Prim?

Existing formats optimize for human readability (`YAML`), interoperability (`JSON`), or schema rigidity (`Protobuf`). None optimize for how LLMs tokenize, attend to, and generate structured data.

Consider a simple object in JSON:

```json
{
  "user": {
    "name": "edward",
    "age": 20,
    "roles": ["admin", "developer"],
    "active": true
  }
}
```

Every `"`, `{`, `}`, `,`, and `:` costs a token. LLMs tokenize punctuation separately. The structural overhead dominates the semantic content.

Prim represents the same data with single-character operators:

```prim
user(
 name'edward
 age#20
 roles+admin
 roles+developer
 active?true
)
```

Lines are atomic. Operators are explicit. Types are inferable from the symbol. Nothing repeats.

## Key Features

- **Symbol-Heavy Grammar** — 14 single-character operators carry all structural meaning. No natural-language keywords. No repeated punctuation.
- **Line-Based Atomicity** — Every line is independently parseable. Streaming, chunking, and partial recovery are free.
- **Type Markers** — `'` for string, `#` for number, `?` for boolean, `_` for null. No repeated `"type"` fields.
- **Deterministic Parser** — Grammar fits in ~200 LOC. One way to express any structure. No optional syntax, no contextual parsing.
- **Semantic Compression** — Dot-paths linearize tree depth (`app.db.host:localhost`). Append operator builds arrays without delimiters.
- **JSON Data Model** — Encodes the same objects, arrays, and primitives as JSON. Lossless round-trips for the JSON data model.
- **Streaming-Friendly** — Line-oriented output works naturally with autoregressive generation. Emit one relation at a time.
- **Zero-Dependency Core** — Reference parser and CLI have minimal dependencies. The format itself is dependency-free.

## File Extension & Media Type

By convention, Prim files use the `.prim` extension. Prim documents are always UTF-8 encoded with `\n` line terminators. The provisional media type is `text/prim`.

## When Not to Use Prim

- **Human-first workflows** — Prim is designed for machine consumption. If a human needs to hand-edit frequently, YAML or TOML may be more appropriate.
- **Schema-heavy domains** — Prim is schema-optional. If you need strict schema enforcement at the encoding layer, use Protobuf or Avro.
- **Existing JSON pipelines** — If your entire stack already speaks JSON and token costs aren't a bottleneck, switching formats may not be worth the integration cost.
- **Binary data at scale** — Prim is text-based. For high-throughput binary serialization, use MessagePack, CBOR, or Protobuf.

## Installation & Quick Start

### CLI (Rust / Cargo)

```bash
# Install from source
cargo install --path packages/cli

# Convert JSON to Prim
prim -i example.json -o example.prim
```

### Rust Library

```bash
cargo add toprim
```

```rust
use toprim::json_to_prim;

let json = r#"{"name": "prim", "version": 1}"#;
let prim = json_to_prim(json).unwrap();
println!("{prim}");
// name'prim
// version#1
```

## CLI

Command-line tool for JSON → Prim conversion.

```bash
# Convert JSON file to Prim
prim -i data.json -o data.prim

# Pipe from stdin, write to stdout
cat data.json | prim -i /dev/stdin

# Output to stdout (omit -o)
prim -i data.json
```

## Format Overview

Prim uses single-character operators instead of natural-language keywords. No closing structures. No commas. No quotes where boundaries are inferrable.

### Operators

| Symbol | Meaning    | Example            |
|--------|------------|--------------------|
| `'`    | string     | `name'edward`      |
| `#`    | number     | `age#20`           |
| `?`    | boolean    | `admin?true`       |
| `_`    | null       | `middle_`          |
| `:`    | bind       | `host:localhost`   |
| `>`    | child      | `app>` (compact)   |
| `(` `)`| block      | `user( ... )`      |
| `+`    | append     | `tags+rust`        |
| `.`    | path       | `db.host:localhost`|
| `%`    | binary     | `data%iVBORw0...`  |
| `^`    | enum       | `status^active`    |
| `<<N`  | raw span   | `msg<<42` ... `>>` |

### Structural Example

```prim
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
 )

 features+streaming
 features+compact
 features+partial-recovery

 authors+edward
 license'Apache-2.0
)
```

### Design Principles

1. **No closing structures where avoidable** — closing syntax is token waste
2. **Line-based atomic units** — streaming, chunking, partial recovery are free
3. **Semantic compression via paths** — `app.db.host:localhost` linearizes trees
4. **Type inference by symbol** — no repeated `"type"` fields
5. **Tiny deterministic grammar** — ~200 LOC parser, less branching = lower hallucination
6. **Symbol-heavy, word-light** — symbols are cheap; natural-language keywords are expensive

## Using Prim with LLMs

Prim is designed for AI consumption. Wrap Prim in ` ```prim` code blocks when providing structured data to models. The format is self-documenting — models parse it once they recognize the operator pattern.

When asking models to generate Prim output, reference the spec or provide a one-shot example showing the operator conventions. The repetitive symbolic structure compresses well under BPE tokenization and aligns with how transformers attend to local patterns.

See the [skill file](./SKILL.md) for a complete reference optimized for AI agents.

## Documentation

- [SPEC.md](./SPEC.md) — Normative specification with all rules and operators
- [SKILL.md](./SKILL.md) — AI agent skill reference for generating and parsing Prim
- [packages/cli/](./packages/cli/) — CLI tool and `toprim` Rust library

## Contributing

Contributions welcome. Open an issue or pull request to discuss changes before submitting.

## License

Licensed under the Apache License, Version 2.0. See [LICENSE](LICENSE) for the full text.

## Thanks

Thanks [toon-format](https://github.com/toon-format/toon) give me the idea/post-layout of this project.

Thanks [be5invis](https://github.com/be5invis), [Iosevka](https://github.com/be5invis/Iosevka) is a very good font for coding!