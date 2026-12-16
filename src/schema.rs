//! Finite offline schema profile. Internal acyclic JSON Pointer references only.
use serde_json::Value;

pub fn supported(schema: &Value) -> bool {
    let mut budget = 512;
    visit(schema, schema, &mut Vec::new(), &mut budget, 0)
}
fn visit(
    schema: &Value,
    root: &Value,
    refs: &mut Vec<String>,
    budget: &mut usize,
    depth: usize,
) -> bool {
    if *budget == 0 || depth > 32 {
        return false;
    }
    *budget -= 1;
    if schema.is_boolean() {
        return true;
    }
    let Some(object) = schema.as_object() else {
        return false;
    };
    if [
        "$id",
        "$anchor",
        "$dynamicAnchor",
        "$dynamicRef",
        "$recursiveRef",
        "$vocabulary",
    ]
    .iter()
    .any(|key| object.contains_key(*key))
    {
        return false;
    }
    if let Some(reference) = object.get("$ref") {
        let Some(reference) = reference.as_str() else {
            return false;
        };
        if !reference.starts_with("#/") || refs.len() >= 16 || refs.iter().any(|r| r == reference) {
            return false;
        }
        let Some(target) = root.pointer(&reference[1..]) else {
            return false;
        };
        refs.push(reference.to_owned());
        let valid = visit(target, root, refs, budget, depth + 1);
        refs.pop();
        if !valid {
            return false;
        }
    }
    for (key, value) in object {
        let valid = match key.as_str() {
            "properties" | "patternProperties" | "$defs" | "definitions" | "dependentSchemas" => {
                value.as_object().is_some_and(|map| {
                    map.values()
                        .all(|v| visit(v, root, refs, budget, depth + 1))
                })
            }
            "allOf" | "anyOf" | "oneOf" | "prefixItems" => value.as_array().is_some_and(|items| {
                items
                    .iter()
                    .all(|v| visit(v, root, refs, budget, depth + 1))
            }),
            "items" if value.is_array() => value.as_array().is_some_and(|items| {
                items
                    .iter()
                    .all(|v| visit(v, root, refs, budget, depth + 1))
            }),
            "items"
            | "contains"
            | "additionalProperties"
            | "additionalItems"
            | "unevaluatedItems"
            | "unevaluatedProperties"
            | "propertyNames"
            | "not"
            | "if"
            | "then"
            | "else"
            | "contentSchema" => visit(value, root, refs, budget, depth + 1),
            "dependencies" => value.as_object().is_some_and(|map| {
                map.values()
                    .all(|v| v.is_array() || visit(v, root, refs, budget, depth + 1))
            }),
            _ => true,
        };
        if !valid {
            return false;
        }
    }
    true
}

/// Bound argument/JSON traversal independently of encoded byte count.
pub fn bounded_json(value: &Value, depth: usize, nodes: &mut usize) -> bool {
    if depth > 32 || *nodes == 0 {
        return false;
    }
    *nodes -= 1;
    match value {
        Value::Array(values) => {
            values.len() <= 256 && values.iter().all(|v| bounded_json(v, depth + 1, nodes))
        }
        Value::Object(values) => {
            values.len() <= 256 && values.values().all(|v| bounded_json(v, depth + 1, nodes))
        }
        _ => true,
    }
}
