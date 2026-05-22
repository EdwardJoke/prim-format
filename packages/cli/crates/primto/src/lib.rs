use serde_json::{Map, Value};
use std::fmt;
use std::path::Path;

#[derive(Debug)]
pub enum Error {
    Json(serde_json::Error),
    Parse(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Json(e) => write!(f, "JSON error: {e}"),
            Error::Parse(e) => write!(f, "Parse error: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Json(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Prim,
}

impl Format {
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension().and_then(|e| e.to_str()) {
            Some("json") => Some(Format::Json),
            Some("prim") => Some(Format::Prim),
            _ => None,
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Format::Json => "json",
            Format::Prim => "prim",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.extension())
    }
}

/// Convert JSON string to Prim format.
pub fn json_to_prim(json: &str) -> Result<String, Error> {
    toprim::json_to_prim(json).map_err(|e| Error::Parse(e.to_string()))
}

/// Convert Prim format string to JSON.
pub fn prim_to_json(prim: &str) -> Result<String, Error> {
    let value = parse_prim(prim)?;
    Ok(serde_json::to_string_pretty(&value)?)
}

/// Auto-detect format and convert in the appropriate direction.
pub fn convert(input: &str, from: Format, to: Format) -> Result<String, Error> {
    match (from, to) {
        (Format::Json, Format::Prim) => json_to_prim(input),
        (Format::Prim, Format::Json) => prim_to_json(input),
        _ => Ok(input.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

fn parse_prim(input: &str) -> Result<Value, Error> {
    let lines: Vec<&str> = input.lines().collect();
    let mut root = Map::new();
    let mut stack: Vec<(usize, String, Value)> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];

        // Skip blank lines
        if line.trim().is_empty() {
            i += 1;
            continue;
        }

        let indent = count_indent(line);
        let trimmed = &line[indent..];

        // Heredoc end marker — already consumed, skip
        if is_heredoc_end(trimmed) {
            i += 1;
            continue;
        }

        // Pop completed containers
        while stack.len() > 1 && stack.last().unwrap().0 >= indent {
            let (_, key, val) = stack.pop().unwrap();
            insert_into_stack_top(&mut stack, &key, val);
        }
        // Pop last container if it matches indent
        if stack.len() == 1 && stack.last().unwrap().0 >= indent {
            let (_, key, val) = stack.pop().unwrap();
            insert_into_root(&mut root, &key, val);
        }

        // Dispatch line type
        if let Some(rest) = trimmed.strip_prefix("- ") {
            // List item
            let value = parse_value(rest, &lines, &mut i)?;
            push_to_current_array(&mut stack, value)?;
        } else if let Some(colon) = trimmed.find(':') {
            let key = trimmed[..colon].trim().to_string();
            let rest = trimmed[colon + 1..].trim();

            if rest.is_empty() {
                // Block open
                stack.push((indent, key, Value::Object(Map::new())));
            } else if rest.starts_with("<<") {
                // Heredoc
                let delim = &rest[2..];
                let (content, consumed) = read_heredoc(&lines, i, delim)?;
                let value = Value::String(content);
                insert_into_parent(&mut stack, &mut root, &key, value);
                i += consumed;
            } else {
                // Key-value
                let value = parse_value(rest, &lines, &mut i)?;
                insert_into_parent(&mut stack, &mut root, &key, value);
            }
        } else {
            return Err(Error::Parse(format!("unrecognized line: {trimmed}")));
        }

        i += 1;
    }

    // Pop remaining stack, nesting into parents
    while let Some((_, key, val)) = stack.pop() {
        insert_into_parent(&mut stack, &mut root, &key, val);
    }

    Ok(Value::Object(root))
}

fn count_indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

fn is_heredoc_end(trimmed: &str) -> bool {
    !trimmed.is_empty()
        && !trimmed.starts_with("- ")
        && !trimmed.starts_with('"')
        && !trimmed.contains(':')
        && trimmed.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

fn read_heredoc(
    lines: &[&str],
    line_num: usize,
    delim: &str,
) -> Result<(String, usize), Error> {
    let mut content = String::new();
    let mut consumed = 0;

    for j in line_num + 1..lines.len() {
        consumed += 1;
        let candidate = lines[j].trim();
        if candidate == delim {
            return Ok((content, consumed));
        }
        if !content.is_empty() {
            content.push('\n');
        }
        content.push_str(lines[j]);
    }

    Err(Error::Parse(format!(
        "unclosed heredoc, expected delimiter: {delim}"
    )))
}

fn parse_value<'a>(
    raw: &'a str,
    _lines: &[&'a str],
    _line_num: &mut usize,
) -> Result<Value, Error> {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return Ok(Value::Null);
    }

    // Quoted string
    if trimmed.starts_with('"') {
        return parse_quoted_string(trimmed);
    }

    // Inline array
    if trimmed.starts_with('[') {
        return parse_inline_array(trimmed);
    }

    // Keywords
    match trimmed {
        "null" => return Ok(Value::Null),
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        _ => {}
    }

    // Binary
    if trimmed.starts_with('%') {
        return Ok(Value::String(trimmed.to_string()));
    }

    // Number
    if let Ok(n) = parse_number(trimmed) {
        return Ok(Value::Number(n));
    }

    // Bare string
    Ok(Value::String(trimmed.to_string()))
}

fn parse_quoted_string(s: &str) -> Result<Value, Error> {
    if s.len() < 2 || !s.ends_with('"') {
        return Err(Error::Parse(format!("unclosed quoted string: {s}")));
    }
    Ok(Value::String(s[1..s.len() - 1].to_string()))
}

fn parse_inline_array(s: &str) -> Result<Value, Error> {
    if s.len() < 2 || !s.ends_with(']') {
        return Err(Error::Parse(format!("unclosed inline array: {s}")));
    }
    let inner = &s[1..s.len() - 1];
    if inner.trim().is_empty() {
        return Ok(Value::Array(Vec::new()));
    }
    let items = split_array_items(inner);
    let mut arr = Vec::with_capacity(items.len());
    for item in &items {
        let val = parse_value(item, &[], &mut 0)?;
        arr.push(val);
    }
    Ok(Value::Array(arr))
}

fn split_array_items(s: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut start = 0;
    let mut in_quote = false;

    for (i, c) in s.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            ',' if !in_quote => {
                items.push(s[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = s[start..].trim().to_string();
    if !last.is_empty() {
        items.push(last);
    }
    items
}

fn parse_number(s: &str) -> Result<serde_json::Number, Error> {
    if let Ok(i) = s.parse::<i64>() {
        return Ok(i.into());
    }
    if let Ok(f) = s.parse::<f64>() {
        if let Some(n) = serde_json::Number::from_f64(f) {
            return Ok(n);
        }
    }
    Err(Error::Parse(format!("invalid number: {s}")))
}

// ---------------------------------------------------------------------------
// Stack / tree helpers
// ---------------------------------------------------------------------------

fn insert_into_parent(
    stack: &mut Vec<(usize, String, Value)>,
    root: &mut Map<String, Value>,
    key: &str,
    value: Value,
) {
    if let Some(parent) = stack.last_mut() {
        insert_into(&mut parent.2, key, value);
    } else {
        insert_into_root(root, key, value);
    }
}

fn insert_into_root(root: &mut Map<String, Value>, key: &str, value: Value) {
    match root.get_mut(key) {
        Some(existing) => promote_and_push(existing, value),
        None => {
            root.insert(key.to_string(), value);
        }
    }
}

fn insert_into_stack_top(
    stack: &mut Vec<(usize, String, Value)>,
    key: &str,
    value: Value,
) {
    if let Some(parent) = stack.last_mut() {
        insert_into(&mut parent.2, key, value);
    }
}

fn insert_into(container: &mut Value, key: &str, value: Value) {
    match container {
        Value::Object(map) => {
            match map.get_mut(key) {
                Some(existing) => promote_and_push(existing, value),
                None => {
                    map.insert(key.to_string(), value);
                }
            }
        }
        Value::Array(arr) => {
            arr.push(value);
        }
        _ => {}
    }
}

fn promote_and_push(existing: &mut Value, new: Value) {
    match existing {
        Value::Array(arr) => {
            arr.push(new);
        }
        _ => {
            let old = std::mem::replace(existing, Value::Array(Vec::new()));
            if let Value::Array(arr) = existing {
                arr.push(old);
                arr.push(new);
            }
        }
    }
}

fn push_to_current_array(
    stack: &mut Vec<(usize, String, Value)>,
    value: Value,
) -> Result<(), Error> {
    match stack.last_mut() {
        Some((_, _, container)) => match container {
            Value::Object(map) if map.is_empty() => {
                *container = Value::Array(vec![value]);
            }
            Value::Array(arr) => {
                arr.push(value);
            }
            _ => {
                return Err(Error::Parse(
                    "list item in non-empty object block".to_string(),
                ));
            }
        },
        None => {
            return Err(Error::Parse(
                "list item without parent block".to_string(),
            ));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_object() {
        let prim = "name: prim\nversion: 1\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["name"], "prim");
        assert_eq!(v["version"], 1);
    }

    #[test]
    fn nested_object() {
        let prim = "app:\n  name: prim\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["app"]["name"], "prim");
    }

    #[test]
    fn inline_array() {
        let prim = "tags: [rust, cli, ai]\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        let arr = v["tags"].as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0], "rust");
        assert_eq!(arr[1], "cli");
        assert_eq!(arr[2], "ai");
    }

    #[test]
    fn list_items() {
        let prim = "tags:\n  - rust\n  - cli\n  - ai\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        let arr = v["tags"].as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0], "rust");
        assert_eq!(arr[1], "cli");
        assert_eq!(arr[2], "ai");
    }

    #[test]
    fn boolean_and_null() {
        let prim = "admin: true\nmiddle: null\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["admin"], true);
        assert_eq!(v["middle"], Value::Null);
    }

    #[test]
    fn empty_object() {
        let prim = "empty:\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert!(v["empty"].as_object().unwrap().is_empty());
    }

    #[test]
    fn empty_array() {
        let prim = "items:\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        let obj = v["items"].as_object().unwrap();
        assert!(obj.is_empty());
    }

    #[test]
    fn mixed_block_and_array() {
        let prim = "user:\n  name: edward\n  roles: [admin, dev]\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["user"]["name"], "edward");
        assert_eq!(v["user"]["roles"][0], "admin");
        assert_eq!(v["user"]["roles"][1], "dev");
    }

    #[test]
    fn array_of_objects() {
        let prim = "users:\n  name: alice\n  age: 30\nusers:\n  name: bob\n  age: 25\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        let arr = v["users"].as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["name"], "alice");
        assert_eq!(arr[0]["age"], 30);
        assert_eq!(arr[1]["name"], "bob");
        assert_eq!(arr[1]["age"], 25);
    }

    #[test]
    fn number_types() {
        let prim = "int: 42\nfloat: 3.14\nneg: -5\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["int"], 42);
        assert_eq!(v["float"], 3.14);
        assert_eq!(v["neg"], -5);
    }

    #[test]
    fn quoted_string() {
        let prim = "city: \"New York\"\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["city"], "New York");
    }

    #[test]
    fn heredoc_string() {
        let prim = "text: <<EOF\nhello\nworld\nEOF\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["text"], "hello\nworld");
    }

    #[test]
    fn roundtrip_json_prim_json() {
        let json_input = r#"{"name":"prim","version":1,"tags":["rust","cli"]}"#;
        let prim = json_to_prim(json_input).unwrap();
        let json_output = prim_to_json(&prim).unwrap();
        let v1: Value = serde_json::from_str(json_input).unwrap();
        let v2: Value = serde_json::from_str(&json_output).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn roundtrip_nested() {
        let json_input =
            r#"{"app":{"name":"prim","config":{"debug":true,"port":8080}}}"#;
        let prim = json_to_prim(json_input).unwrap();
        let json_output = prim_to_json(&prim).unwrap();
        let v1: Value = serde_json::from_str(json_input).unwrap();
        let v2: Value = serde_json::from_str(&json_output).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn roundtrip_array_of_objects() {
        let json_input =
            r#"{"users":[{"name":"alice","age":30},{"name":"bob","age":25}]}"#;
        let prim = json_to_prim(json_input).unwrap();
        let json_output = prim_to_json(&prim).unwrap();
        let v1: Value = serde_json::from_str(json_input).unwrap();
        let v2: Value = serde_json::from_str(&json_output).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn roundtrip_multiline_string() {
        let json_input = r#"{"text":"hello\nworld"}"#;
        let prim = json_to_prim(json_input).unwrap();
        let json_output = prim_to_json(&prim).unwrap();
        let v1: Value = serde_json::from_str(json_input).unwrap();
        let v2: Value = serde_json::from_str(&json_output).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn format_from_path_json() {
        let fmt = Format::from_path(Path::new("data.json")).unwrap();
        assert_eq!(fmt, Format::Json);
    }

    #[test]
    fn format_from_path_prim() {
        let fmt = Format::from_path(Path::new("data.prim")).unwrap();
        assert_eq!(fmt, Format::Prim);
    }

    #[test]
    fn format_from_path_unknown() {
        let fmt = Format::from_path(Path::new("data.txt"));
        assert!(fmt.is_none());
    }
}
