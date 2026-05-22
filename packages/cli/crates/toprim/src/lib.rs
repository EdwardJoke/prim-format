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

fn write_value(
    value: &Value,
    key: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    match value {
        Value::Null => {
            let pad = " ".repeat(indent);
            writeln!(output, "{pad}{key}_")?;
        }
        Value::Bool(b) => {
            let pad = " ".repeat(indent);
            writeln!(output, "{pad}{key}?{b}")?;
        }
        Value::Number(n) => {
            let pad = " ".repeat(indent);
            writeln!(output, "{pad}{key}#{n}")?;
        }
        Value::String(s) => {
            write_string(key, s, indent, output)?;
        }
        Value::Array(arr) => {
            write_array(arr, key, indent, output)?;
        }
        Value::Object(map) => {
            write_object(map, key, indent, output)?;
        }
    }
    Ok(())
}

fn write_string(
    key: &str,
    value: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    let pad = " ".repeat(indent);
    if value.contains('\'') || value.contains('\n') || value.contains('\r') {
        writeln!(output, "{pad}{key}<<{}", value.len())?;
        writeln!(output, "{value}")?;
        writeln!(output, "{pad}>>")?;
    } else {
        writeln!(output, "{pad}{key}'{value}")?;
    }
    Ok(())
}

fn write_object(
    map: &serde_json::Map<String, Value>,
    key: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    let pad = " ".repeat(indent);

    if key.is_empty() {
        for (k, v) in map {
            write_value(v, k, indent, output)?;
        }
    } else if map.is_empty() {
        writeln!(output, "{pad}{key}(")?;
        writeln!(output, "{pad})")?;
    } else {
        writeln!(output, "{pad}{key}(")?;
        for (k, v) in map {
            write_value(v, k, indent + 1, output)?;
        }
        writeln!(output, "{pad})")?;
    }
    Ok(())
}

fn write_array(
    arr: &[Value],
    key: &str,
    indent: usize,
    output: &mut String,
) -> Result<(), Error> {
    let pad = " ".repeat(indent);

    if arr.is_empty() {
        if !key.is_empty() {
            writeln!(output, "{pad}{key}(")?;
            writeln!(output, "{pad})")?;
        }
        return Ok(());
    }

    let has_objects = arr.iter().any(|v| v.is_object());

    if has_objects {
        for item in arr {
            match item {
                Value::Object(map) => {
                    write_object(map, key, indent, output)?;
                }
                other => {
                    let val = scalar_to_prim_str(other);
                    writeln!(output, "{pad}{key}+{val}")?;
                }
            }
        }
    } else {
        for item in arr {
            let val = scalar_to_prim_str(item);
            writeln!(output, "{pad}{key}+{val}")?;
        }
    }
    Ok(())
}

fn scalar_to_prim_str(value: &Value) -> String {
    match value {
        Value::Null => "_".to_string(),
        Value::Bool(b) => format!("?{b}"),
        Value::Number(n) => format!("#{n}"),
        Value::String(s) => s.clone(),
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
        assert!(prim.contains("name'prim"));
        assert!(prim.contains("version#1"));
    }

    #[test]
    fn nested_object() {
        let json = r#"{"app": {"name": "prim"}}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("app("));
        assert!(prim.contains(" name'prim"));
        assert!(prim.contains(")"));
    }

    #[test]
    fn array_of_primitives() {
        let json = r#"{"tags": ["rust", "cli", "ai"]}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("tags+rust"));
        assert!(prim.contains("tags+cli"));
        assert!(prim.contains("tags+ai"));
    }

    #[test]
    fn boolean_and_null() {
        let json = r#"{"admin": true, "middle": null}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("admin?true"));
        assert!(prim.contains("middle_"));
    }

    #[test]
    fn empty_object() {
        let json = r#"{"empty": {}}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("empty("));
        assert!(prim.contains(")"));
    }

    #[test]
    fn empty_array() {
        let json = r#"{"items": []}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("items("));
        assert!(prim.contains(")"));
    }

    #[test]
    fn mixed_block_and_append() {
        let json = r#"{"user": {"name": "edward", "roles": ["admin", "dev"]}}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("user("));
        assert!(prim.contains(" name'edward"));
        assert!(prim.contains(" roles+admin"));
        assert!(prim.contains(" roles+dev"));
        assert!(prim.contains(")"));
    }

    #[test]
    fn array_of_objects() {
        let json = r#"{"users": [{"name": "alice"}, {"name": "bob"}]}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("users("));
        assert!(prim.contains(" name'alice"));
        assert!(prim.contains(" name'bob"));
    }

    #[test]
    fn number_types() {
        let json = r#"{"int": 42, "float": 3.14, "neg": -5}"#;
        let prim = json_to_prim(json).unwrap();
        assert!(prim.contains("int#42"));
        assert!(prim.contains("float#3.14"));
        assert!(prim.contains("neg#-5"));
    }
}
