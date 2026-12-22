use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

/// The JSON object in a reply: fences dropped, else the outermost brace pair.
pub fn strip_fences(text: &str) -> &str {
    let mut out = text.trim();
    if let Some(rest) = out.strip_prefix("```") {
        if let Some(inner) = rest.strip_suffix("```") {
            let inner = inner.trim_start_matches(|c: char| c.is_ascii_alphabetic());
            out = inner.trim();
        }
    }
    if out.starts_with('{') {
        return out;
    }
    match (out.find('{'), out.rfind('}')) {
        (Some(start), Some(end)) if end > start => out[start..=end].trim(),
        _ => out,
    }
}

/// A reply's JSON as `T`, or `None` when it is not that shape.
pub fn parse_reply<T: DeserializeOwned>(raw: &str) -> Option<T> {
    serde_json::from_str(strip_fences(raw)).ok()
}

/// `T`'s JSON schema as strict structured outputs want it: every property
/// required, no additional ones. An optional key stays expressible as nullable.
pub fn strict_schema<T: JsonSchema>() -> Value {
    let mut schema = inline_schema::<T>();
    seal(&mut schema);
    schema
}

/// `T`'s schema with every subschema inlined: several cheap models choke on `$ref`.
/// Nullable enums are rewritten into `anyOf` branches because strict validators
/// (notably Anthropic's) reject `enum` paired with a `type` array like `["string", "null"]`.
pub fn inline_schema<T: JsonSchema>() -> Value {
    let mut schema = schemars::generate::SchemaSettings::draft2020_12()
        .with(|s| s.inline_subschemas = true)
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value();
    if let Some(root) = schema.as_object_mut() {
        root.remove("$schema");
        root.remove("title");
    }
    split_nullable_enums(&mut schema);
    schema
}

/// Rewrites `{"type": [T, "null"], "enum": [..., null]}` into
/// `{"anyOf": [{"type": T, "enum": [...]}, {"type": "null"}]}`, keeping any
/// annotations (such as `description`) on the outer node.
fn split_nullable_enums(node: &mut Value) {
    match node {
        Value::Array(items) => items.iter_mut().for_each(split_nullable_enums),
        Value::Object(map) => {
            let split = match (map.get("type"), map.get("enum")) {
                (Some(Value::Array(types)), Some(Value::Array(values)))
                    if !map.contains_key("anyOf") =>
                {
                    let has_null_type = types.iter().any(|t| t == "null");
                    let has_null_value = values.iter().any(Value::is_null);
                    let non_null_types: Vec<&Value> =
                        types.iter().filter(|t| *t != "null").collect();
                    let non_null_values: Vec<Value> =
                        values.iter().filter(|v| !v.is_null()).cloned().collect();
                    if has_null_type
                        && has_null_value
                        && non_null_types.len() == 1
                        && !non_null_values.is_empty()
                    {
                        Some((non_null_types[0].clone(), non_null_values))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some((ty, values)) = split {
                map.remove("type");
                map.remove("enum");
                map.insert(
                    "anyOf".into(),
                    json!([
                        { "type": ty, "enum": values },
                        { "type": "null" },
                    ]),
                );
            }
            map.values_mut().for_each(split_nullable_enums);
        }
        _ => {}
    }
}

/// Every key required and no others, all the way down; `format` dropped, since
/// strict endpoints reject the ones schemars writes for integers.
pub fn seal(node: &mut Value) {
    match node {
        Value::Array(items) => items.iter_mut().for_each(seal),
        Value::Object(map) => {
            map.remove("format");
            if let Some(Value::Object(properties)) = map.get("properties") {
                let keys: Vec<Value> = properties.keys().cloned().map(Value::String).collect();
                map.insert("required".into(), Value::Array(keys));
                map.insert("additionalProperties".into(), Value::Bool(false));
            }
            map.values_mut().for_each(seal);
        }
        _ => {}
    }
}

/// Fills `{name}` placeholders in every string of a fixture.
pub fn fill(value: &mut Value, vars: &[(&str, &str)]) {
    match value {
        Value::String(text) => {
            for (name, with) in vars {
                *text = text.replace(&format!("{{{name}}}"), with);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| fill(item, vars)),
        Value::Object(map) => map.values_mut().for_each(|item| fill(item, vars)),
        _ => {}
    }
}

/// As a real reply often arrives: fenced, so the mock exercises [`strip_fences`] too.
pub fn fenced(value: &Value) -> String {
    format!("```json\n{value}\n```")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[test]
    fn strips_fences_and_surrounding_prose() {
        assert_eq!(strip_fences("```json\n{\"a\":1}\n```"), "{\"a\":1}");
        assert_eq!(strip_fences("```\n{\"a\":1}```"), "{\"a\":1}");
        assert_eq!(
            strip_fences("Sure! {\"a\":{}} Hope that helps"),
            "{\"a\":{}}"
        );
        assert_eq!(strip_fences("  {\"a\":1} "), "{\"a\":1}");
        assert_eq!(strip_fences("nothing"), "nothing");
    }

    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct Inner {
        a: String,
        b: Option<String>,
    }

    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct Outer {
        items: Vec<Inner>,
        note: Option<String>,
    }

    #[test]
    fn a_strict_schema_requires_every_key_all_the_way_down() {
        let schema = strict_schema::<Outer>();
        assert!(schema.get("$schema").is_none());
        assert_eq!(schema["required"], json!(["items", "note"]));
        assert_eq!(schema["additionalProperties"], false);
        assert!(!schema.to_string().contains("$ref"));
        let inner = &schema["properties"]["items"]["items"];
        assert_eq!(inner["required"], json!(["a", "b"]));
        assert_eq!(inner["additionalProperties"], false);
        assert_eq!(inner["properties"]["b"]["type"], json!(["string", "null"]));
    }

    #[derive(Deserialize, JsonSchema)]
    #[serde(rename_all = "lowercase")]
    #[allow(dead_code)]
    enum Choice {
        Yes,
        No,
    }

    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct WithEnums {
        required_choice: Choice,
        /// Optional choice.
        optional_choice: Option<Choice>,
    }

    #[test]
    fn nullable_enums_split_into_any_of_without_type_array() {
        let schema = strict_schema::<WithEnums>();
        assert_eq!(
            schema["properties"]["required_choice"],
            json!({ "type": "string", "enum": ["yes", "no"] })
        );
        assert_eq!(
            schema["properties"]["optional_choice"],
            json!({
                "description": "Optional choice.",
                "anyOf": [
                    { "type": "string", "enum": ["yes", "no"] },
                    { "type": "null" }
                ]
            })
        );
    }

    #[test]
    fn fill_substitutes_in_every_string() {
        let mut value = json!({ "a": "x {t} y", "b": ["{t}"], "c": null });
        fill(&mut value, &[("t", "\"q\"")]);
        assert_eq!(
            value,
            json!({ "a": "x \"q\" y", "b": ["\"q\""], "c": null })
        );
    }
}
