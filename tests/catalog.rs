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

#[test]
fn internal_acyclic_references_work_without_network_or_file_retrieval() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(
        json!({"type":"object","$defs":{"positive":{"type":"integer","minimum":1}},"properties":{"count":{"$ref":"#/$defs/positive"}},"required":["count"]}),
    )])?;
    assert!(c.prepare(call(json!({"count":1}))).is_ok());
    assert!(c.prepare(call(json!({"count":0}))).is_err());
    assert!(c.prepare(call(json!({"count":"wrong"}))).is_err());
    Ok(())
}
#[test]
fn recursive_and_large_schema_graphs_are_rejected() {
    for schema in [
        json!({"$defs":{"loop":{"$ref":"#/$defs/loop"}},"$ref":"#/$defs/loop"}),
        json!({"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/a"}},"$ref":"#/$defs/a"}),
    ] {
        assert!(Catalog::new(vec![tool(schema)]).is_err());
    }
    assert!(
        Catalog::new(vec![tool(
            json!({"allOf":vec![json!({"type":"object"});513]})
        )])
        .is_err()
    );
}
#[test]
fn reserved_words_in_property_names_are_not_mistaken_for_references() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(
        json!({"type":"object","properties":{"$ref":{"type":"string"}}}),
    )])?;
    assert!(c.prepare(call(json!({"$ref":"a literal string"}))).is_ok());
    Ok(())
}
#[test]
fn correction_errors_include_expected_shape_but_not_received_secrets() -> Result<(), Error> {
    let c = Catalog::new(vec![tool(schema())])?;
    let Err(Error::InvalidArguments(errors)) = c.prepare(call(json!({"count":"private-value"})))
    else {
        panic!("must reject");
    };
    assert!(errors.iter().any(|e| e.path == "/count"
        && e.expected == Some(json!("integer"))
        && e.received_type == "string"));
    Ok(())
}

#[test]
fn schema_enum_over_256_keeps_exact_validation() -> Result<(), Error> {
    let keys: Vec<_> = (0..292).map(|n| format!("Key{n}")).collect();
    let c = Catalog::new(vec![tool(json!({
        "type":"object", "properties":{"key_code":{"type":"string","enum":keys}},
        "required":["key_code"], "additionalProperties":false
    }))])?;
    assert!(c.prepare(call(json!({"key_code":"Key291"}))).is_ok());
    assert!(matches!(
        c.prepare(call(json!({"key_code":"Key292"}))),
        Err(Error::InvalidArguments(_))
    ));
    Ok(())
}

#[test]
fn schema_container_bound_is_independent_from_argument_bound() -> Result<(), Error> {
    let enum_schema = |count| {
        let choices: Vec<_> = (0..count).map(|n| format!("Value{n}")).collect();
        json!({"type":"object","properties":{"choice":{"enum":choices}}})
    };
    assert!(Catalog::new(vec![tool(enum_schema(1024))]).is_ok());
    assert!(matches!(
        Catalog::new(vec![tool(enum_schema(1025))]),
        Err(Error::InvalidSchema)
    ));
    let c = Catalog::new(vec![tool(
        json!({"type":"object","properties":{"values":{"type":"array"}}}),
    )])?;
    assert!(c.prepare(call(json!({"values":vec![0;256]}))).is_ok());
    assert_eq!(
        c.prepare(call(json!({"values":vec![0;257]}))),
        Err(Error::ArgumentLimit)
    );
    Ok(())
}
