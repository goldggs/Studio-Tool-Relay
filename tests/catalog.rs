use serde_json::{Value, json};
use studio_tool_relay::{
    catalog::{Catalog, Error, Tool},
    model::{Call, Id, Permission, State},
    policy::Policy,
    relay::{self, Relay},
};

fn id(value: &str) -> Id {
    match value.to_owned().try_into() {
        Ok(value) => value,
        Err(e) => panic!("fixture: {e}"),
    }
}
fn tool(schema: Value) -> Tool {
    Tool {
        name: id("fixture_edit"),
        description: "Synthetic tool".into(),
        input_schema: schema,
    }
}
fn schema() -> Value {
    json!({"type":"object", "properties":{"count":{"type":"integer", "minimum":1}, "studio_id":{"type":"string"}}, "required":["count","studio_id"], "additionalProperties":false})
}
fn call(arguments: Value) -> Call {
    let Value::Object(arguments) = arguments else {
        panic!("fixture must be an object");
    };
    Call {
        tool: id("fixture_edit"),
        studio_id: "studio-1".into(),
        arguments,
    }
}
#[test]
fn injects_and_validates_the_reviewed_target() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(schema())])?;
    let ready = c.prepare(call(json!({"count":1})))?;
    assert_eq!(ready.arguments.get("studio_id"), Some(&json!("studio-1")));
    assert_eq!(
        c.prepare(call(json!({"count":1,"studio_id":"other"}))),
        Err(Error::TargetConflict)
    );
    Ok(())
}
#[test]
fn rejects_unknown_tools_without_guessing() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(schema())])?;
    let mut request = call(json!({"count":1}));
    request.tool = id("fixture_edti");
    assert_eq!(c.prepare(request), Err(Error::UnknownTool));
    Ok(())
}
#[test]
fn schema_errors_are_bounded_and_do_not_echo_values() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(schema())])?;
    for args in [
        json!({}),
        json!({"count":"secret-value"}),
        json!({"count":0}),
        json!({"count":1,"extra":true}),
    ] {
        let Err(Error::InvalidArguments(errors)) = c.prepare(call(args)) else {
            panic!("must reject");
        };
        assert!(!errors.is_empty());
        assert!(errors.len() <= 8);
        assert!(!format!("{errors:?}").contains("secret-value"));
    }
    Ok(())
}
#[test]
fn honors_extensible_objects_instead_of_dropping_keys() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(json!({"type":"object"}))])?;
    let request = call(json!({"custom":42}));
    assert_eq!(c.prepare(request.clone())?, request);
    Ok(())
}
#[test]
fn unsupported_or_invalid_schema_never_becomes_permissive() {
    for schema in [
        json!(null),
        json!({"type":"invented"}),
        json!({"$schema":"https://invalid.test/draft"}),
        json!({"$ref":"file:///private"}),
        json!({"$ref":"https://invalid.test/schema"}),
        json!({"$ref":"#"}),
    ] {
        assert!(Catalog::new(vec![tool(schema)]).is_err());
    }
    assert!(matches!(
        Catalog::new(vec![tool(schema()), tool(schema())]),
        Err(Error::DuplicateTool)
    ));
}
#[test]
fn supports_local_constraints_and_default_202012() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(
        json!({"type":"object", "properties":{"mode":{"enum":["read","write"]}, "pair":{"type":"array","prefixItems":[{"type":"integer"}],"maxItems":1}}, "required":["mode"]}),
    )])?;
    assert!(c.prepare(call(json!({"mode":"read","pair":[1]}))).is_ok());
    assert!(c.prepare(call(json!({"mode":"invented"}))).is_err());
    assert!(
        c.prepare(call(json!({"mode":"read","pair":["wrong"]})))
            .is_err()
    );
    Ok(())
}
#[test]
fn argument_limits_fail_before_validation() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(json!({"type":"object"}))])?;
    assert_eq!(
        c.prepare(call(json!({"code":"x".repeat(32769)}))),
        Err(Error::ArgumentLimit)
    );
    let mut nested = json!(0);
    for _ in 0..34 {
        nested = json!([nested]);
    }
    assert_eq!(
        c.prepare(call(json!({"nested":nested}))),
        Err(Error::ArgumentLimit)
    );
    Ok(())
}
#[test]
fn invalid_calls_never_enter_approval_queue() -> Result<(), Error> {
    let catalog = Catalog::new(vec![tool(schema())])?;
    let mut relay = Relay::new(catalog, Policy::default(), 1);
    assert!(matches!(
        relay.submit(id("invalid"), call(json!({"count":"wrong"}))),
        Err(relay::Error::Catalog(_))
    ));
    assert!(relay.get(&id("invalid")).is_none());
    assert!(
        matches!(relay.submit(id("valid"), call(json!({"count":1}))), Ok(record) if record.state() == &State::PendingApproval)
    );
    relay.set_permission(id("fixture_edit"), Permission::Deny);
    assert!(relay.approve(&id("valid")).is_ok());
    assert!(matches!(relay.begin(&id("valid")), Ok(None)));
    Ok(())
}
