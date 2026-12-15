use crate::model::{Id, Permission};
use std::collections::BTreeMap;

/// Unknown tools never auto-run. Catalog existence is checked separately.
#[derive(Default)]
pub struct Policy {
    rules: BTreeMap<Id, Permission>,
}
impl Policy {
    pub fn set(&mut self, tool: Id, permission: Permission) {
        self.rules.insert(tool, permission);
    }
    pub fn permission(&self, tool: &Id) -> Permission {
        self.rules.get(tool).copied().unwrap_or(Permission::Ask)
    }
}
