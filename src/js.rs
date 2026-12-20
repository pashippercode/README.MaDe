#![allow(non_snake_case)]

use std::time::Duration;

use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::Value;

pub fn Array_isArray(value: &Value) -> bool {
    value.is_array()
}

pub fn Array_map<T, U>(items: &[T], callback: impl Fn(&T) -> U) -> Vec<U> {
    items.iter().map(callback).collect()
}

pub fn Array_filter<T: Clone>(items: &[T], callback: impl Fn(&T) -> bool) -> Vec<T> {
    items
        .iter()
        .filter(|item| callback(*item))
        .cloned()
        .collect()
}

pub fn Object_keys(value: &Value) -> Vec<String> {
    value
        .as_object()
        .map(|object| object.keys().cloned().collect())
        .unwrap_or_default()
}

pub fn JSON_parse(text: &str) -> Option<Value> {
    serde_json::from_str(text).ok()
}

pub fn JSON_stringify(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_string())
}

pub fn parseInt(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

pub fn parseFloat(text: &str) -> Option<f64> {
    text.trim().parse().ok()
}

pub fn isNaN(value: f64) -> bool {
    value.is_nan()
}

pub fn NaN() -> f64 {
    f64::NAN
}

pub fn Infinity() -> f64 {
    f64::INFINITY
}

pub fn Boolean(value: &str) -> bool {
    !matches!(value.trim(), "" | "0" | "false" | "null" | "undefined")
}

pub fn String(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        _ => value.to_string(),
    }
}

pub fn null() -> Value {
    Value::Null
}

pub fn undefined() -> Option<()> {
    None
}

pub fn typeof_(value: &Value) -> &'static str {
    match value {
        Value::Null => "object",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "object",
        Value::Object(_) => "object",
    }
}

pub fn encodeURIComponent(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}

pub fn decodeURIComponent(text: &str) -> Option<String> {
    percent_decode_str(text)
        .decode_utf8()
        .ok()
        .map(|decoded| decoded.into_owned())
}

pub fn setTimeout<F: FnOnce()>(callback: F, milliseconds: u64) {
    std::thread::sleep(Duration::from_millis(milliseconds));
    callback();
}
