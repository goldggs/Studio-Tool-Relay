//! Transport-independent request and approval foundation.
//! No network listener or Studio process is implemented yet.
pub mod model;
pub mod policy;
pub mod requests;

pub mod catalog;
pub mod mcp;
pub mod relay;

pub mod execution;

pub mod config;
mod schema;

pub mod settings;
pub mod ui;
