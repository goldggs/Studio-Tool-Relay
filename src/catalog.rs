//! Session-scoped discovery and offline argument validation.
use crate::{
    model::{Call, Id},
    schema,
};
use jsonschema::{Draft, PatternOptions, Validator};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const MAX_TOOLS: usize = 256;
const MAX_SCHEMA_BYTES: usize = 32 * 1024;
const MAX_ARGUMENT_BYTES: usize = 32 * 1024;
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
    pub expected: Option<Value>,
    pub received_type: String,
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
        let mut total_bytes = 0usize;
        for tool in tools {
            if entries.contains_key(&tool.name) {
                return Err(Error::DuplicateTool);
            }
            let encoded = serde_json::to_vec(&tool).map_err(|_| Error::InvalidSchema)?;
            total_bytes += encoded.len();
            if total_bytes > 1024 * 1024 || tool.description.len() > 4096 {
                return Err(Error::CatalogLimit);
            }
            if !tool.input_schema.is_object()
                || serde_json::to_vec(&tool.input_schema)
                    .map_err(|_| Error::InvalidSchema)?
                    .len()
                    > MAX_SCHEMA_BYTES
                || !schema::bounded_schema_json(&tool.input_schema, 0, &mut 4096)
            {
                return Err(Error::InvalidSchema);
            }
            // Check reference graphs and resource budgets before compilation.
            if !schema::supported(&tool.input_schema) {
                return Err(Error::UnsupportedSchema);
            }
            let draft = match tool.input_schema.get("$schema").and_then(Value::as_str) {
                None | Some("https://json-schema.org/draft/2020-12/schema") => Draft::Draft202012,
                Some("http://json-schema.org/draft-07/schema#") => Draft::Draft7,
                Some("https://json-schema.org/draft/2019-09/schema") => Draft::Draft201909,
                _ => return Err(Error::UnsupportedSchema),
            };
            let validator = jsonschema::options()
                .with_draft(draft)
                .with_pattern_options(
                    PatternOptions::fancy_regex()
                        .backtrack_limit(10_000)
                        .size_limit(256 * 1024)
                        .dfa_size_limit(1024 * 1024),
                )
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
                path: error
                    .instance_path()
                    .to_string()
                    .chars()
                    .take(512)
                    .collect(),
                schema_path: error.schema_path().to_string().chars().take(512).collect(),
                expected: entry
                    .tool
                    .input_schema
                    .pointer(error.schema_path().as_str())
                    .filter(|v| serde_json::to_vec(v).is_ok_and(|v| v.len() <= 256))
                    .cloned(),
                received_type: match arguments.pointer(error.instance_path().as_str()) {
                    Some(Value::Null) => "null",
                    Some(Value::Bool(_)) => "boolean",
                    Some(Value::Number(_)) => "number",
                    Some(Value::String(_)) => "string",
                    Some(Value::Array(_)) => "array",
                    Some(Value::Object(_)) => "object",
                    None => "missing",
                }
                .into(),
            })
            .collect();
        if !errors.is_empty() {
            return Err(Error::InvalidArguments(errors));
        }
        Ok(call)
    }
}
fn within_depth(value: &Value, depth: usize) -> bool {
    schema::bounded_json(value, depth, &mut 4096)
}
