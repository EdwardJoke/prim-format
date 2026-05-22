use serde_json::Value;
use std::fmt::Write;

#[derive(Debug)]
pub enum Error {
    Json(serde_json::Error),
    Fmt(std::fmt::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Json(e) => write!(f, "JSON error: {e}"),
            Error::Fmt(e) => write!(f, "Format error: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e)
    }
}

impl From<std::fmt::Error> for Error {
    fn from(e: std::fmt::Error) -> Self {
        Error::Fmt(e)
    }
}

/// Convert a JSON string to Prim format.
pub fn json_to_prim(json: &str) -> Result<String, Error> {
    let value: Value = serde_json::from_str(json)?;
    let mut output = String::new();
    write_value(&value, "", 0, &mut output)?;
    Ok(output)
}

fn pad(indent: usize) -> String {
    " ".repeat(indent)
}

fn needs_quoting(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    s.contains(' ')
        || s.contains(':')
        || s.contains('[')
        || s.contains(']')
        || s.contains(',')
        || s.contains('#')
        || s.contains('%')
        || s.contains('"')
        || s.contains('\n')
        || s.contains('\r')
}

fn write_value(
    value: &Value,
    key: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    match value {
        Value::Null => writeln!(output, "{}{}: null", pad(indent), key)?,
        Value::Bool(b) => writeln!(output, "{}{}: {}", pad(indent), key, b)?,
        Value::Number(n) => writeln!(output, "{}{}: {}", pad(indent), key, n)?,
        Value::String(s) => write_string(key, s, indent, output)?,
        Value::Array(arr) => write_array(arr, key, indent, output)?,
        Value::Object(map) => write_object(map, key, indent, output)?,
    }
    Ok(())
}

fn write_string(
    key: &str,
    value: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    let p = pad(indent);

    if value.contains('\n') || value.contains('\r') || value.contains('"') {
        let delim = unique_delim(value);
        writeln!(output, "{}{}: <<{}", p, key, delim)?;
        writeln!(output, "{}", value)?;
        writeln!(output, "{}", delim)?;
    } else if needs_quoting(value) {
        writeln!(output, "{}{}: \"{}\"", p, key, value)?;
    } else {
        writeln!(output, "{}{}: {}", p, key, value)?;
    }
    Ok(())
}

fn unique_delim(content: &str) -> String {
    let mut d = "EOF".to_string();
    while content.contains(&d) {
        d.push('F');
    }
    d
}

fn write_object(
    map: &serde_json::Map<String, Value>,
    key: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    let p = pad(indent);

    if key.is_empty() {
        for (k, v) in map {
            write_value(v, k, indent, output)?;
        }
    } else if map.is_empty() {
        writeln!(output, "{}{}:", p, key)?;
    } else {
        writeln!(output, "{}{}:", p, key)?;
        for (k, v) in map {
            write_value(v, k, indent + 2, output)?;
        }
    }
    Ok(())
}

fn write_array(
    arr: &[Value],
    key: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    let p = pad(indent);

    if arr.is_empty() {
        writeln!(output, "{}{}:", p, key)?;
        return Ok(());
    }

    let all_scalars = arr
        .iter()
        .all(|v| v.is_string() || v.is_number() || v.is_boolean() || v.is_null());

    if all_scalars {
        let items: Vec<String> = arr.iter().map(scalar_to_prim_str).collect();
        writeln!(output, "{}{}: [{}]", p, key, items.join(", "))?;
    } else if arr.iter().any(|v| v.is_object()) {
        for item in arr {
            match item {
                Value::Object(map) => write_object(map, key, indent, output)?,
                other => {
                    let val = scalar_to_prim_str(other);
                    writeln!(output, "{}{}: {}", p, key, val)?;
                }
            }
        }
    } else {
        writeln!(output, "{}{}:", p, key)?;
        for item in arr {
            match item {
                Value::Array(inner) => {
                    let items: Vec<String> = inner.iter().map(scalar_to_prim_str).collect();
                    writeln!(output, "{}  - [{}]", p, items.join(", "))?;
                }
                other => {
                    let val = scalar_to_prim_str(other);
                    writeln!(output, "{}  - {}", p, val)?;
                }
            }
        }
    }
    Ok(())
}

fn scalar_to_prim_str(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            if needs_quoting(s) {
                format!("\"{}\"", s)
            } else {
                s.clone()
            }
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_object() {
        let json = r#"{"name": "prim", "version": 1}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("name: prim"));
        assert!(prim.contains("version: 1"));
    }

    #[test]
    fn nested_object() {
        let json = r#"{"app": {"name": "prim"}}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("app:"));
        assert!(prim.contains("  name: prim"));
    }

    #[test]
    fn array_of_primitives() {
        let json = r#"{"tags": ["rust", "cli", "ai"]}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("tags: [rust, cli, ai]"));
    }

    #[test]
    fn boolean_and_null() {
        let json = r#"{"admin": true, "middle": null}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("admin: true"));
        assert!(prim.contains("middle: null"));
    }

    #[test]
    fn empty_object() {
        let json = r#"{"empty": {}}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("empty:"));
    }

    #[test]
    fn empty_array() {
        let json = r#"{"items": []}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("items:"));
    }

    #[test]
    fn mixed_block_and_array() {
        let json = r#"{"user": {"name": "edward", "roles": ["admin", "dev"]}}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("user:"));
        assert!(prim.contains("  name: edward"));
        assert!(prim.contains("  roles: [admin, dev]"));
    }

    #[test]
    fn array_of_objects() {
        let json = r#"{"users": [{"name": "alice"}, {"name": "bob"}]}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("users:"));
        assert!(prim.contains("  name: alice"));
        assert!(prim.contains("  name: bob"));
    }

    #[test]
    fn number_types() {
        let json = r#"{"int": 42, "float": 3.14, "neg": -5}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("int: 42"));
        assert!(prim.contains("float: 3.14"));
        assert!(prim.contains("neg: -5"));
    }

    #[test]
    fn quoted_string_with_spaces() {
        let json = r#"{"city": "New York"}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("city: \"New York\""));
    }

    #[test]
    fn empty_string() {
        let json = r#"{"name": ""}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("name: \"\""));
    }

    #[test]
    fn multiline_string() {
        let json = r#"{"text": "line1\nline2"}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("<<EOF"));
        assert!(prim.contains("line1"));
        assert!(prim.contains("line2"));
    }
}
