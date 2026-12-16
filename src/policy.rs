use crate::model::{Id, Permission};
use std::collections::BTreeMap;

/// Unknown tools never auto-run. Catalog existence is checked separately.
#[derive(Default)]
pub struct Policy {
    rules: BTreeMap<Id, Permission>,
}
impl Policy {
    /// Exact-name preset reviewed against the documented tool inventory.
    /// New tools and every unlisted capability stay Ask, never prefix-matched.
    pub fn balanced() -> Self {
        let mut policy = Self::default();
        for name in [
            "list_roblox_studios",
            "get_studio_state",
            "search_game_tree",
            "inspect_instance",
            "script_read",
            "script_search",
            "script_grep",
            "get_console_output",
            "http_get",
            "skill",
            "search_asset",
            "list_place",
            "wait_job_finished",
        ] {
            if let Ok(tool) = Id::try_from(name.to_owned()) {
                policy.set(tool, Permission::Allow);
            }
        }
        policy
    }
    pub fn set(&mut self, tool: Id, permission: Permission) {
        self.rules.insert(tool, permission);
    }
    pub fn permission(&self, tool: &Id) -> Permission {
        self.rules.get(tool).copied().unwrap_or(Permission::Ask)
    }
}
