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

fn parse_prim(input: &str) -> Result<Value, Error> {
    let lines: Vec<&str> = input.lines().collect();
    let mut root = Map::new();
    let mut stack: Vec<(usize, String, Value)> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if line.trim().is_empty() {
            i += 1;
            continue;
        }

        let indent = count_indent(line);
        let trimmed = &line[indent..];

        // Skip block-string closers (consumed by parse_line)
        if trimmed == ">>" {
            i += 1;
            continue;
        }

        // Close marker: finalize the container at this indent
        if trimmed == ")" {
            while stack.len() > 1 && stack.last().unwrap().0 >= indent {
                let (_, key, val) = stack.pop().unwrap();
                insert_into(container_of_stack_top(&mut stack), &key, val);
            }
            if let Some((_, key, val)) = stack.pop() {
                insert_into_parent_or_root(&mut stack, &mut root, &key, val);
            }
            i += 1;
            continue;
        }

        // Pop deeper containers before processing new line
        while stack.len() > 1 && stack.last().unwrap().0 >= indent {
            let (_, key, val) = stack.pop().unwrap();
            insert_into(container_of_stack_top(&mut stack), &key, val);
        }

        let (key, value, extra) = parse_line(trimmed, &lines, i)?;
        i += extra;

        if is_container(&value) {
            stack.push((indent, key, value));
        } else {
            insert_into_parent_or_root(&mut stack, &mut root, &key, value);
        }

        i += 1;
    }

    // Pop all remaining from stack into root
    while let Some((_, key, val)) = stack.pop() {
        insert_into_parent_or_root(&mut stack, &mut root, &key, val);
    }

    Ok(Value::Object(root))
}

fn count_indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ').count()
}

fn container_of_stack_top<'a>(
    stack: &'a mut Vec<(usize, String, Value)>,
) -> &'a mut Value {
    &mut stack.last_mut().unwrap().2
}

fn insert_into_parent_or_root(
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

fn is_container(value: &Value) -> bool {
    matches!(value, Value::Object(_) | Value::Array(_))
}

/// Parse a line (without indentation) into a (key, value, extra_lines_consumed) tuple.
fn parse_line<'a>(
    line: &'a str,
    lines: &[&'a str],
    line_num: usize,
) -> Result<(String, Value, usize), Error> {
    // Find the first marker character
    let marker_pos = find_marker(line)?;
    let key = &line[..marker_pos];
    let tail = &line[marker_pos..];

    match tail.as_bytes()[0] {
        b'\'' => {
            let value = tail[1..].to_string();
            Ok((key.to_string(), Value::String(value), 0))
        }
        b'<' => {
            // Block string: <<N
            let len_str = &tail[2..];
            let len: usize = len_str
                .parse()
                .map_err(|_| Error::Parse(format!("invalid block string length: {len_str}")))?;
            let (content, extra) = read_block_content(lines, line_num, len);
            Ok((key.to_string(), Value::String(content), extra))
        }
        b'?' => {
            let b: bool = tail[1..]
                .parse()
                .map_err(|_| Error::Parse(format!("invalid boolean: {}", &tail[1..])))?;
            Ok((key.to_string(), Value::Bool(b), 0))
        }
        b'#' => {
            let n = parse_number(&tail[1..])?;
            Ok((key.to_string(), Value::Number(n), 0))
        }
        b'_' => Ok((key.to_string(), Value::Null, 0)),
        b'(' => {
            let obj = Value::Object(Map::new());
            Ok((key.to_string(), obj, 0))
        }
        b'+' => {
            let value = parse_scalar(&tail[1..])?;
            Ok((key.to_string(), value, 0))
        }
        _ => Err(Error::Parse(format!(
            "unknown marker in line: {line}"
        ))),
    }
}

fn find_marker(line: &str) -> Result<usize, Error> {
    let bytes = line.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'\'' | b'?' | b'#' | b'_' | b'(' | b'+' => return Ok(i),
            b'<' if i + 1 < bytes.len() && bytes[i + 1] == b'<' => return Ok(i),
            _ => {}
        }
    }
    Err(Error::Parse(format!("no marker found in line: {line}")))
}

fn read_block_content(lines: &[&str], line_num: usize, len: usize) -> (String, usize) {
    let mut content = String::new();
    let mut bytes_read = 0;
    let mut extra = 0;

    while bytes_read < len && line_num + 1 + extra < lines.len() {
        if bytes_read > 0 {
            content.push('\n');
            bytes_read += 1;
        }

        let next = lines[line_num + 1 + extra];
        let remaining = len - bytes_read;
        if next.len() <= remaining {
            content.push_str(next);
            bytes_read += next.len();
            extra += 1;
        } else {
            content.push_str(&next[..remaining]);
            bytes_read = len;
            extra += 1;
        }
    }

    // Skip the >> terminator line if present
    if line_num + 1 + extra < lines.len() && lines[line_num + 1 + extra].trim() == ">>" {
        extra += 1;
    }

    (content, extra)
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

fn parse_scalar(s: &str) -> Result<Value, Error> {
    match s {
        "_" => Ok(Value::Null),
        "?true" => Ok(Value::Bool(true)),
        "?false" => Ok(Value::Bool(false)),
        _ => {
            if s.starts_with('?') {
                let b: bool = s[1..]
                    .parse()
                    .map_err(|_| Error::Parse(format!("invalid boolean in scalar: {s}")))?;
                return Ok(Value::Bool(b));
            }
            if s.starts_with('#') {
                let n = parse_number(&s[1..])?;
                return Ok(Value::Number(n));
            }
            // Default: treat as string
            Ok(Value::String(s.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_object() {
        let prim = "name'prim\nversion#1\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["name"], "prim");
        assert_eq!(v["version"], 1);
    }

    #[test]
    fn nested_object() {
        let prim = "app(\n name'prim\n)\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["app"]["name"], "prim");
    }

    #[test]
    fn array_of_primitives() {
        let prim = "tags+rust\ntags+cli\ntags+ai\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["tags"].as_array().unwrap().len(), 3);
        assert_eq!(v["tags"][0], "rust");
        assert_eq!(v["tags"][1], "cli");
        assert_eq!(v["tags"][2], "ai");
    }

    #[test]
    fn boolean_and_null() {
        let prim = "admin?true\nmiddle_\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["admin"], true);
        assert_eq!(v["middle"], Value::Null);
    }

    #[test]
    fn empty_object() {
        let prim = "empty(\n)\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert!(v["empty"].as_object().unwrap().is_empty());
    }

    #[test]
    fn empty_container() {
        // Empty arrays and empty objects are indistinguishable in Prim format.
        // Both render as `key(\n)`. Parser defaults to empty object.
        let prim = "items(\n)\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        let obj = v["items"].as_object().unwrap();
        assert!(obj.is_empty());
    }

    #[test]
    fn mixed_block_and_append() {
        let prim = "user(\n name'edward\n roles+admin\n roles+dev\n)\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["user"]["name"], "edward");
        assert_eq!(v["user"]["roles"][0], "admin");
        assert_eq!(v["user"]["roles"][1], "dev");
    }

    #[test]
    fn array_of_objects() {
        let prim = "users(\n name'alice\n)\nusers(\n name'bob\n)\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        let arr = v["users"].as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["name"], "alice");
        assert_eq!(arr[1]["name"], "bob");
    }

    #[test]
    fn number_types() {
        let prim = "int#42\nfloat#3.14\nneg#-5\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["int"], 42);
        assert_eq!(v["float"], 3.14);
        assert_eq!(v["neg"], -5);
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
        let json_input = r#"{"app":{"name":"prim","config":{"debug":true,"port":8080}}}"#;
        let prim = json_to_prim(json_input).unwrap();
        let json_output = prim_to_json(&prim).unwrap();
        let v1: Value = serde_json::from_str(json_input).unwrap();
        let v2: Value = serde_json::from_str(&json_output).unwrap();
        assert_eq!(v1, v2);
    }

    #[test]
    fn roundtrip_array_of_objects() {
        let json_input = r#"{"users":[{"name":"alice","age":30},{"name":"bob","age":25}]}"#;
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

    #[test]
    fn block_string_basic() {
        let prim = "text<<11\nhello world\n>>\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["text"], "hello world");
    }

    #[test]
    fn block_string_with_newline() {
        let prim = "text<<11\nhello\nworld\n>>\n";
        let json = prim_to_json(prim).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["text"], "hello\nworld");
    }
}
