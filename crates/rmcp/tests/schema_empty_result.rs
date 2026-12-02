//! Probe (not for upstream): a 2025-11-25 result that carries only `_meta`.

use rmcp::model::{EmptyResult, JsonRpcResponse, ServerJsonRpcMessage, ServerResult};
use serde_json::{Value, json};

const SCHEMA_2025: &str = include_str!("mcp_schema/schema-2025-11-25.json");

fn schema_errors(schema_src: &str, def: &str, instance: &Value) -> Vec<String> {
    let parsed: Value = serde_json::from_str(schema_src).expect("schema file parses");
    let defs = parsed.get("$defs").cloned().expect("schema has $defs");
    let wrapper = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": format!("#/$defs/{def}"),
        "$defs": defs,
    });
    let validator = jsonschema::validator_for(&wrapper).expect("wrapper schema compiles");
    validator
        .iter_errors(instance)
        .map(|e| e.to_string())
        .collect()
}

fn response(result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": result})
}

#[test]
fn meta_only_empty_result_is_accepted_by_rmcp() {
    let instance = json!({"_meta": {"trace": "present"}});
    // Setup: the 2025-11-25 schema accepts this as an EmptyResult (Result with _meta).
    let setup = schema_errors(SCHEMA_2025, "EmptyResult", &instance);
    assert!(setup.is_empty(), "setup: schema rejects the sample: {setup:?}");

    let parsed = serde_json::from_value::<EmptyResult>(instance.clone());
    assert!(
        parsed.is_ok(),
        "rmcp rejects a schema-valid EmptyResult {instance}: {:?}",
        parsed.err()
    );
}

#[test]
fn meta_only_response_decodes_as_empty_result() {
    let raw = response(json!({"_meta": {"trace": "present"}}));
    // Setup: the wire message is a valid JSON-RPC response with a valid result.
    let setup = schema_errors(SCHEMA_2025, "EmptyResult", &raw["result"]);
    assert!(setup.is_empty(), "setup: schema rejects the sample: {setup:?}");

    let msg: ServerJsonRpcMessage = serde_json::from_value(raw).expect("message parses");
    match msg {
        ServerJsonRpcMessage::Response(JsonRpcResponse {
            result: ServerResult::EmptyResult(_),
            ..
        }) => {}
        other => panic!("expected EmptyResult, got {other:?}"),
    }
}

#[test]
fn empty_object_control_decodes_as_empty_result() {
    let raw = response(json!({}));
    let msg: ServerJsonRpcMessage = serde_json::from_value(raw).expect("message parses");
    assert!(
        matches!(
            msg,
            ServerJsonRpcMessage::Response(JsonRpcResponse {
                result: ServerResult::EmptyResult(_),
                ..
            })
        ),
        "control: {{}} must stay EmptyResult"
    );
}

#[test]
fn unknown_key_control_stays_custom_result() {
    let raw = response(json!({"_meta": {"trace": "present"}, "extension": 1}));
    let msg: ServerJsonRpcMessage = serde_json::from_value(raw).expect("message parses");
    assert!(
        matches!(
            msg,
            ServerJsonRpcMessage::Response(JsonRpcResponse {
                result: ServerResult::CustomResult(_),
                ..
            })
        ),
        "control: a result with an extension key must stay CustomResult"
    );
}
