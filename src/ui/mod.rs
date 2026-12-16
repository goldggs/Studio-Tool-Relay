//! Local-only mock UI. Rendering cannot mutate requests or dispatch work.
pub mod app;
pub mod mock;
pub mod render;
pub mod runtime;
pub use app::App;
