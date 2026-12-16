use studio_tool_relay::{
    config::{Config, Error},
    model::{Id, Permission},
};
fn id(name: &str) -> Id {
    match name.to_owned().try_into() {
        Ok(v) => v,
        Err(e) => panic!("fixture: {e}"),
    }
}
#[test]
fn example_and_roundtrip_are_valid() -> Result<(), Error> {
    let config = Config::parse(include_str!("../config.example.yaml"))?;
    assert_eq!(config.limits().records, 128);
    assert_eq!(
        config.policy().permission(&id("script_read")),
        Permission::Allow
    );
    assert_eq!(
        config.policy().permission(&id("execute_luau")),
        Permission::Ask
    );
    assert!(Config::parse(&config.to_yaml()?).is_ok());
    Ok(())
}
#[test]
fn unknown_fields_duplicates_aliases_and_extra_documents_fail() {
    for input in [
        "unknown: true",
        "schema_version: 1\nschema_version: 1",
        "tools: { execute_luau: invalid }",
        "tools: &a {}",
        "tools: *missing",
        "limits: { records: 1, bad: 2 }",
        "schema_version: 1\n---\nschema_version: 1",
        "tools: { bad\u{1b}: ask }",
    ] {
        assert!(Config::parse(input).is_err(), "{input}");
    }
}
#[test]
fn ranges_and_cross_field_constraints_fail_closed() {
    for input in [
        "schema_version: 2",
        "limits: { records: 0 }",
        "limits: { records: 4097 }",
        "limits: { call_bytes: 32769 }",
        "limits: { result_bytes: 65537 }",
        "limits: { result_bytes: 65536, total_result_bytes: 1024 }",
        "limits: { queue_seconds: 0 }",
        "mcp_timeout_seconds: 601",
        "mcp_timeout_seconds: -1",
        "mcp_timeout_seconds: 0.5",
    ] {
        assert!(Config::parse(input).is_err(), "{input}");
    }
    assert!(matches!(
        Config::parse(&"x".repeat(65537)),
        Err(Error::TooLarge)
    ));
}
#[test]
fn failed_reload_preserves_previous_restrictive_policy() -> Result<(), Error> {
    let mut config = Config::parse("tools: {execute_luau: deny}")?;
    assert!(
        config
            .replace("tools: { execute_luau: allow }\nlimits: { records: 0 }")
            .is_err()
    );
    assert_eq!(
        config.policy().permission(&id("execute_luau")),
        Permission::Deny
    );
    config.replace("tools: {execute_luau: ask}")?;
    assert_eq!(
        config.policy().permission(&id("execute_luau")),
        Permission::Ask
    );
    Ok(())
}
#[test]
fn balanced_is_exact_name_not_prefix_or_annotation_based() {
    let policy = Config::default().policy();
    for name in [
        "subagent",
        "screen_capture",
        "store_image",
        "submit_feedback",
        "script_read_new",
        "generate_unknown",
        "unknown_tool",
    ] {
        assert_eq!(policy.permission(&id(name)), Permission::Ask, "{name}");
    }
    for name in [
        "script_read",
        "list_roblox_studios",
        "skill",
        "search_asset",
    ] {
        assert_eq!(policy.permission(&id(name)), Permission::Allow, "{name}");
    }
}
