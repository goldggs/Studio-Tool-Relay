//! Session-scoped discovery and offline argument validation.
use crate::model::{Call, Id};
use jsonschema::{Draft, PatternOptions, Validator};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const MAX_TOOLS: usize = 256;
const MAX_SCHEMA_BYTES: usize = 32 * 1024;
const MAX_ARGUMENT_BYTES: usize = 32 * 1024;
const MAX_DEPTH: usize = 32;
const MAX_ERRORS: usize = 8;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub name: Id,
    #[serde(default)]
    pub description: String,
    pub input_schema: Value,
}

/// Stable paths/keywords, not validator prose containing potentially secret values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FieldError {
    pub path: String,
    pub schema_path: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    CatalogLimit,
    DuplicateTool,
    InvalidSchema,
    UnsupportedSchema,
    UnknownTool,
    ArgumentLimit,
    InvalidArguments(Vec<FieldError>),
    InvalidTarget,
    TargetConflict,
}
struct Entry {
    tool: Tool,
    validator: Validator,
}
pub struct Catalog {
    entries: BTreeMap<Id, Entry>,
}
impl Catalog {
    /// Compile all tools atomically. Never keep a silently incomplete catalog.
    pub fn new(tools: Vec<Tool>) -> Result<Self, Error> {
        if tools.len() > MAX_TOOLS {
            return Err(Error::CatalogLimit);
        }
        let mut entries = BTreeMap::new();
        for tool in tools {
            if entries.contains_key(&tool.name) {
                return Err(Error::DuplicateTool);
            }
            if !tool.input_schema.is_object()
                || serde_json::to_vec(&tool.input_schema)
                    .map_err(|_| Error::InvalidSchema)?
                    .len()
                    > MAX_SCHEMA_BYTES
                || !within_depth(&tool.input_schema, 0)
            {
                return Err(Error::InvalidSchema);
            }
            // No network/file retrieval, custom base URIs or recursive references.
            // References are deliberately unsupported in this initial profile.
            if contains_reference(&tool.input_schema) {
                return Err(Error::UnsupportedSchema);
            }
            let draft = match tool.input_schema.get("$schema").and_then(Value::as_str) {
                None | Some("https://json-schema.org/draft/2020-12/schema") => Draft::Draft202012,
                Some("http://json-schema.org/draft-07/schema#") => Draft::Draft7,
                _ => return Err(Error::UnsupportedSchema),
            };
            let validator = jsonschema::options()
                .with_draft(draft)
                .with_pattern_options(PatternOptions::fancy_regex().backtrack_limit(10_000))
                .build(&tool.input_schema)
                .map_err(|_| Error::InvalidSchema)?;
            entries.insert(tool.name.clone(), Entry { tool, validator });
        }
        Ok(Self { entries })
    }
    pub fn tools(&self) -> impl Iterator<Item = &Tool> {
        self.entries.values().map(|entry| &entry.tool)
    }
    pub fn tool(&self, name: &Id) -> Option<&Tool> {
        self.entries.get(name).map(|entry| &entry.tool)
    }
    /// Build the exact payload that is reviewed, retained and forwarded.
    /// studio_id is injected only if the discovered schema declares it. A
    /// conflicting provided target is rejected, never silently overwritten.
    pub fn prepare(&self, mut call: Call) -> Result<Call, Error> {
        let entry = self.entries.get(&call.tool).ok_or(Error::UnknownTool)?;
        if call.studio_id.is_empty()
            || call.studio_id.len() > 512
            || call.studio_id.chars().any(char::is_control)
        {
            return Err(Error::InvalidTarget);
        }
        let schema_has_target = entry
            .tool
            .input_schema
            .pointer("/properties/studio_id")
            .is_some();
        if let Some(value) = call.arguments.get("studio_id") {
            if value.as_str() != Some(call.studio_id.as_str()) {
                return Err(Error::TargetConflict);
            }
        } else if schema_has_target {
            call.arguments
                .insert("studio_id".into(), Value::String(call.studio_id.clone()));
        }
        let arguments = Value::Object(call.arguments.clone());
        if serde_json::to_vec(&arguments)
            .map_err(|_| Error::ArgumentLimit)?
            .len()
            > MAX_ARGUMENT_BYTES
            || !within_depth(&arguments, 0)
        {
            return Err(Error::ArgumentLimit);
        }
        let errors: Vec<_> = entry
            .validator
            .iter_errors(&arguments)
            .take(MAX_ERRORS)
            .map(|error| FieldError {
                path: error.instance_path().to_string(),
                schema_path: error.schema_path().to_string(),
            })
            .collect();
        if !errors.is_empty() {
            return Err(Error::InvalidArguments(errors));
        }
        Ok(call)
    }
}
fn within_depth(value: &Value, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    match value {
        Value::Array(items) => items.iter().all(|v| within_depth(v, depth + 1)),
        Value::Object(items) => items.values().all(|v| within_depth(v, depth + 1)),
        _ => true,
    }
}
fn contains_reference(value: &Value) -> bool {
    match value {
        Value::Object(items) => items.iter().any(|(key, v)| {
            matches!(
                key.as_str(),
                "$ref" | "$dynamicRef" | "$recursiveRef" | "$id" | "$vocabulary"
            ) || contains_reference(v)
        }),
        Value::Array(items) => items.iter().any(contains_reference),
        _ => false,
    }
}
