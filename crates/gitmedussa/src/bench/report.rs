//! The JSON result file of a bench run. Written by hand: the schema is flat and tiny, and the
//! binary takes no JSON dependency for it.

/// One value in a result.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Uint(u64),
    Float(f64),
    /// `true` or `false`.
    Bool(bool),
    /// A list of numbers, for example the time of every frame. Written on one line.
    Floats(Vec<f64>),
    /// A list of whole numbers (byte counts), `null` for one that could not be taken.
    Uints(Vec<Option<u64>>),
    Null,
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value::Str(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Value {
        Value::Str(text)
    }
}

impl From<u64> for Value {
    fn from(n: u64) -> Value {
        Value::Uint(n)
    }
}

impl From<bool> for Value {
    fn from(flag: bool) -> Value {
        Value::Bool(flag)
    }
}

impl From<f64> for Value {
    fn from(x: f64) -> Value {
        Value::Float(x)
    }
}

impl From<Vec<f64>> for Value {
    fn from(xs: Vec<f64>) -> Value {
        Value::Floats(xs)
    }
}

impl From<Vec<Option<u64>>> for Value {
    fn from(ns: Vec<Option<u64>>) -> Value {
        Value::Uints(ns)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Value {
        value.map_or(Value::Null, Into::into)
    }
}

/// A flat JSON object: fields in the order they were added.
#[derive(Debug, Default)]
pub struct Report {
    fields: Vec<(&'static str, Value)>,
}

impl Report {
    pub fn new() -> Report {
        Report::default()
    }

    /// Adds a field.
    pub fn with(mut self, key: &'static str, value: impl Into<Value>) -> Report {
        self.fields.push((key, value.into()));
        self
    }

    /// Replaces the value of a field that is already there, keeping its place, or adds the field
    /// at the end.
    pub fn set(mut self, key: &'static str, value: impl Into<Value>) -> Report {
        let value = value.into();
        match self.fields.iter_mut().find(|(k, _)| *k == key) {
            Some(field) => field.1 = value,
            None => self.fields.push((key, value)),
        }
        self
    }

    /// The object as JSON text: one field per line, ending with a newline.
    pub fn to_json(&self) -> String {
        if self.fields.is_empty() {
            return "{}\n".to_owned();
        }
        let lines: Vec<String> = self
            .fields
            .iter()
            .map(|(key, value)| format!("  {}: {}", quote(key), value.to_json()))
            .collect();
        format!("{{\n{}\n}}\n", lines.join(",\n"))
    }
}

impl Value {
    fn to_json(&self) -> String {
        match self {
            Value::Str(text) => quote(text),
            Value::Uint(n) => n.to_string(),
            Value::Bool(flag) => flag.to_string(),
            Value::Float(x) if x.is_finite() => format!("{x:.3}"),
            Value::Float(_) | Value::Null => "null".to_owned(),
            Value::Floats(xs) => {
                let items: Vec<String> = xs.iter().map(|x| Value::Float(*x).to_json()).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Uints(ns) => {
                let items: Vec<String> = ns
                    .iter()
                    .map(|n| n.map_or("null".to_owned(), |n| n.to_string()))
                    .collect();
                format!("[{}]", items.join(", "))
            }
        }
    }
}

/// A JSON string literal.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_report_is_an_empty_object() {
        assert_eq!(Report::new().to_json(), "{}\n");
    }

    #[test]
    fn fields_come_one_per_line_in_the_order_added() {
        let json = Report::new()
            .with("schema_version", 1u64)
            .with("scenario", "startup")
            .with("first_frame_ms", 123.4567)
            .to_json();
        assert_eq!(
            json,
            "{\n  \"schema_version\": 1,\n  \"scenario\": \"startup\",\n  \"first_frame_ms\": 123.457\n}\n"
        );
    }

    #[test]
    fn a_missing_value_is_null() {
        let none: Option<f64> = None;
        let json = Report::new()
            .with("a", none)
            .with("b", Some(2.0))
            .with("c", Value::Null)
            .with("d", None::<u64>)
            .to_json();
        assert_eq!(
            json,
            "{\n  \"a\": null,\n  \"b\": 2.000,\n  \"c\": null,\n  \"d\": null\n}\n"
        );
    }

    #[test]
    fn a_number_that_is_not_finite_is_null() {
        let json = Report::new()
            .with("nan", f64::NAN)
            .with("inf", f64::INFINITY)
            .to_json();
        assert_eq!(json, "{\n  \"nan\": null,\n  \"inf\": null\n}\n");
    }

    #[test]
    fn text_is_escaped() {
        let json = Report::new().with("s", "a \"b\" \\ c\nd\te\u{1}").to_json();
        assert_eq!(
            json,
            "{\n  \"s\": \"a \\\"b\\\" \\\\ c\\nd\\te\\u0001\"\n}\n"
        );
    }

    #[test]
    fn a_list_of_numbers_is_a_json_array_on_one_line() {
        let json = Report::new()
            .with("frame_ms", vec![8.0, 8.3333, 16.5])
            .to_json();
        assert_eq!(json, "{\n  \"frame_ms\": [8.000, 8.333, 16.500]\n}\n");
    }

    #[test]
    fn an_empty_list_is_an_empty_array_and_a_number_that_is_not_finite_in_it_is_null() {
        let json = Report::new()
            .with("none", Vec::<f64>::new())
            .with("odd", vec![1.0, f64::NAN, f64::INFINITY])
            .to_json();
        assert_eq!(
            json,
            "{\n  \"none\": [],\n  \"odd\": [1.000, null, null]\n}\n"
        );
    }

    #[test]
    fn a_list_of_whole_numbers_has_nulls_for_the_ones_not_taken() {
        let json = Report::new()
            .with("bytes", vec![Some(1_234_567_890_123u64), None, Some(0)])
            .with("none", Vec::<Option<u64>>::new())
            .to_json();
        assert_eq!(
            json,
            "{\n  \"bytes\": [1234567890123, null, 0],\n  \"none\": []\n}\n"
        );
    }

    #[test]
    fn a_flag_is_true_or_false() {
        let json = Report::new().with("a", true).with("b", false).to_json();
        assert_eq!(json, "{\n  \"a\": true,\n  \"b\": false\n}\n");
    }

    #[test]
    fn set_replaces_a_field_in_place_and_adds_a_missing_one_at_the_end() {
        let json = Report::new()
            .with("a", 1u64)
            .with("commits", Value::Null)
            .with("b", 2u64)
            .set("commits", 100_000u64)
            .set("c", 3u64)
            .to_json();
        assert_eq!(
            json,
            "{\n  \"a\": 1,\n  \"commits\": 100000,\n  \"b\": 2,\n  \"c\": 3\n}\n"
        );
    }
}
