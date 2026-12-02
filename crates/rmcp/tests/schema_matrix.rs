//! Schema conformance matrix (probe only, not for upstream).
//!
//! Each sample is first checked against the official MCP JSON schema (setup;
//! a failing setup is a defect in the probe, not in rmcp). It is then
//! deserialized into the rmcp model type, re-serialized, and the output is
//! checked against the same schema definition.

use rmcp::model::{
    Annotations, CallToolResult, ContentBlock, GetPromptResult, Implementation, ListPromptsResult,
    ListResourceTemplatesResult, ListResourcesResult, ListToolsResult, Prompt, PromptArgument,
    PromptMessage, ReadResourceResult, Resource, ResourceContents, ResourceTemplate, Root, Tool,
    ToolAnnotations,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

const SCHEMA_2025: &str = include_str!("mcp_schema/schema-2025-11-25.json");
const SCHEMA_2026: &str = include_str!("mcp_schema/schema-2026-07-28.json");

fn validator(schema_src: &str, def: &str) -> jsonschema::Validator {
    let parsed: Value = serde_json::from_str(schema_src).expect("schema file parses");
    let defs = parsed.get("$defs").cloned().expect("schema has $defs");
    let wrapper = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$ref": format!("#/$defs/{def}"),
        "$defs": defs,
    });
    jsonschema::validator_for(&wrapper).expect("wrapper schema compiles")
}

fn errors(v: &jsonschema::Validator, instance: &Value) -> Vec<String> {
    v.iter_errors(instance).map(|e| e.to_string()).collect()
}

fn probe<T: DeserializeOwned + Serialize>(
    report: &mut Vec<String>,
    label: &str,
    schema_name: &str,
    schema_src: &str,
    def: &str,
    sample: Value,
) {
    let tag = format!("{label} [{schema_name} {def}]");
    let v = validator(schema_src, def);
    let setup = errors(&v, &sample);
    if !setup.is_empty() {
        report.push(format!("SETUP-INVALID {tag}: {setup:?}"));
        return;
    }
    let typed: T = match serde_json::from_value(sample.clone()) {
        Ok(t) => t,
        Err(e) => {
            report.push(format!("REJECTED {tag}: rmcp refuses schema-valid input: {e}"));
            return;
        }
    };
    let out = serde_json::to_value(&typed).expect("serializes");
    let dropped: Vec<String> = sample
        .as_object()
        .map(|m| m.keys().filter(|k| out.get(k.as_str()).is_none()).cloned().collect())
        .unwrap_or_default();
    if !dropped.is_empty() {
        report.push(format!("INFO dropped-top-level-keys {tag}: {dropped:?}"));
    }
    let out_errors = errors(&v, &out);
    if out_errors.is_empty() {
        report.push(format!("OK {tag}"));
    } else {
        report.push(format!("OUTPUT-INVALID {tag}: {out_errors:?} :: {out}"));
    }
}

fn icon() -> Value {
    json!({"src": "https://example.com/i.png", "mimeType": "image/png", "sizes": ["48x48", "any"], "theme": "dark"})
}

fn tool_min() -> Value {
    json!({"name": "echo", "inputSchema": {"type": "object"}})
}

fn tool_full() -> Value {
    json!({
        "name": "echo",
        "title": "Echo",
        "description": "Echoes its input",
        "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]},
        "outputSchema": {"type": "object", "properties": {"x": {"type": "integer"}}},
        "annotations": {"title": "E", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        "icons": [icon()],
        "_meta": {"vendor.example/k": 1}
    })
}

fn resource_full() -> Value {
    json!({
        "uri": "file:///a.txt", "name": "a", "title": "A", "description": "d",
        "mimeType": "text/plain", "size": 12, "icons": [icon()], "_meta": {"k": "v"},
        "annotations": {"audience": ["user", "assistant"], "priority": 0.5, "lastModified": "2025-01-12T15:00:58Z"}
    })
}

fn content_samples() -> Vec<(&'static str, Value)> {
    vec![
        ("content-text", json!({"type": "text", "text": "hi"})),
        ("content-text-annotated", json!({"type": "text", "text": "hi", "annotations": {"priority": 1, "audience": ["user"]}, "_meta": {"k": 1}})),
        ("content-image", json!({"type": "image", "data": "aGk=", "mimeType": "image/png"})),
        ("content-audio", json!({"type": "audio", "data": "aGk=", "mimeType": "audio/wav"})),
        ("content-resource-link", json!({"type": "resource_link", "name": "r", "uri": "file:///r"})),
        ("content-resource-link-full", json!({"type": "resource_link", "name": "r", "uri": "file:///r", "title": "R", "description": "d", "mimeType": "text/plain", "size": 3, "icons": [icon()], "annotations": {"priority": 0}})),
        ("content-embedded-text", json!({"type": "resource", "resource": {"uri": "file:///r", "text": "t"}})),
        ("content-embedded-blob", json!({"type": "resource", "resource": {"uri": "file:///r", "blob": "aGk=", "mimeType": "application/octet-stream"}})),
    ]
}

fn run_probes(report: &mut Vec<String>) {
    // Tool definitions.
    probe::<Tool>(report, "tool-min", "2026", SCHEMA_2026, "Tool", tool_min());
    probe::<Tool>(report, "tool-full", "2026", SCHEMA_2026, "Tool", tool_full());
    probe::<Tool>(report, "tool-min", "2025", SCHEMA_2025, "Tool", tool_min());
    probe::<Tool>(report, "tool-full", "2025", SCHEMA_2025, "Tool", tool_full());
    probe::<Tool>(
        report,
        "tool-execution-2025",
        "2025",
        SCHEMA_2025,
        "Tool",
        json!({"name": "t", "inputSchema": {"type": "object"}, "execution": {"taskSupport": "optional"}}),
    );
    probe::<ToolAnnotations>(report, "tool-annotations-empty", "2026", SCHEMA_2026, "ToolAnnotations", json!({}));
    probe::<Tool>(
        report,
        "tool-input-2020-keywords",
        "2026",
        SCHEMA_2026,
        "Tool",
        json!({"name": "t", "inputSchema": {"$schema": "https://json-schema.org/draft/2020-12/schema", "type": "object", "$defs": {"n": {"type": "integer"}}, "properties": {"a": {"$ref": "#/$defs/n"}}, "additionalProperties": false}}),
    );

    // Icons, annotations, metadata.
    probe::<Annotations>(report, "annotations-empty", "2026", SCHEMA_2026, "Annotations", json!({}));
    probe::<Annotations>(report, "annotations-full", "2026", SCHEMA_2026, "Annotations", json!({"audience": ["user", "assistant"], "priority": 1, "lastModified": "2025-01-12T15:00:58Z"}));
    probe::<Annotations>(report, "annotations-priority-zero", "2025", SCHEMA_2025, "Annotations", json!({"priority": 0}));
    probe::<Implementation>(report, "implementation-full", "2026", SCHEMA_2026, "Implementation", json!({"name": "n", "version": "1", "title": "T", "description": "d", "websiteUrl": "https://example.com", "icons": [icon()]}));
    probe::<Root>(report, "root-name", "2026", SCHEMA_2026, "Root", json!({"uri": "file:///w", "name": "w", "_meta": {}}));

    // Content blocks, both as tool content and as prompt message content.
    for (label, block) in content_samples() {
        probe::<ContentBlock>(report, label, "2026", SCHEMA_2026, "ContentBlock", block.clone());
        probe::<ContentBlock>(report, label, "2025", SCHEMA_2025, "ContentBlock", block);
    }

    // Resources and templates.
    probe::<Resource>(report, "resource-min", "2026", SCHEMA_2026, "Resource", json!({"uri": "file:///a.txt", "name": "a"}));
    probe::<Resource>(report, "resource-full", "2026", SCHEMA_2026, "Resource", resource_full());
    probe::<Resource>(report, "resource-full", "2025", SCHEMA_2025, "Resource", resource_full());
    probe::<ResourceTemplate>(report, "template-min", "2026", SCHEMA_2026, "ResourceTemplate", json!({"uriTemplate": "file:///{p}", "name": "f"}));
    probe::<ResourceTemplate>(report, "template-full", "2026", SCHEMA_2026, "ResourceTemplate", json!({"uriTemplate": "file:///{p}", "name": "f", "title": "F", "description": "d", "mimeType": "text/plain", "icons": [icon()], "annotations": {"priority": 0.2}, "_meta": {}}));
    probe::<ResourceTemplate>(report, "template-full", "2025", SCHEMA_2025, "ResourceTemplate", json!({"uriTemplate": "file:///{p}", "name": "f", "title": "F", "description": "d", "mimeType": "text/plain", "icons": [icon()], "annotations": {"priority": 0.2}, "_meta": {}}));
    probe::<ResourceContents>(report, "resource-contents-text", "2026", SCHEMA_2026, "TextResourceContents", json!({"uri": "file:///a", "text": "hi"}));
    probe::<ResourceContents>(report, "resource-contents-text-full", "2026", SCHEMA_2026, "TextResourceContents", json!({"uri": "file:///a", "mimeType": "text/plain", "text": "hi", "_meta": {"k": 1}}));
    probe::<ResourceContents>(report, "resource-contents-blob", "2026", SCHEMA_2026, "BlobResourceContents", json!({"uri": "file:///a", "blob": "aGk=", "mimeType": "application/octet-stream"}));
    probe::<ResourceContents>(report, "resource-contents-blob", "2025", SCHEMA_2025, "BlobResourceContents", json!({"uri": "file:///a", "blob": "aGk="}));

    // Prompts.
    probe::<Prompt>(report, "prompt-min", "2026", SCHEMA_2026, "Prompt", json!({"name": "p"}));
    probe::<Prompt>(report, "prompt-full", "2026", SCHEMA_2026, "Prompt", json!({"name": "p", "title": "P", "description": "d", "arguments": [{"name": "a", "description": "x", "required": true, "title": "A"}], "icons": [icon()], "_meta": {}}));
    probe::<Prompt>(report, "prompt-full", "2025", SCHEMA_2025, "Prompt", json!({"name": "p", "title": "P", "description": "d", "arguments": [{"name": "a", "description": "x", "required": true}]}));
    probe::<PromptArgument>(report, "prompt-argument-min", "2026", SCHEMA_2026, "PromptArgument", json!({"name": "a"}));
    probe::<PromptArgument>(report, "prompt-argument-not-required", "2026", SCHEMA_2026, "PromptArgument", json!({"name": "a", "required": false}));
    for (label, block) in content_samples() {
        probe::<PromptMessage>(report, &format!("prompt-message-{label}"), "2026", SCHEMA_2026, "PromptMessage", json!({"role": "user", "content": block.clone()}));
        probe::<PromptMessage>(report, &format!("prompt-message-{label}"), "2025", SCHEMA_2025, "PromptMessage", json!({"role": "assistant", "content": block}));
    }

    // List and read results, 2026-07-28 shape (resultType, ttlMs, cacheScope present).
    probe::<ListToolsResult>(report, "list-tools-2026", "2026", SCHEMA_2026, "ListToolsResult", json!({"resultType": "complete", "tools": [tool_full()], "nextCursor": "c1", "ttlMs": 0, "cacheScope": "public"}));
    probe::<ListResourcesResult>(report, "list-resources-2026", "2026", SCHEMA_2026, "ListResourcesResult", json!({"resultType": "complete", "resources": [resource_full()], "ttlMs": 1500, "cacheScope": "private"}));
    probe::<ListResourceTemplatesResult>(report, "list-templates-2026", "2026", SCHEMA_2026, "ListResourceTemplatesResult", json!({"resultType": "complete", "resourceTemplates": [{"uriTemplate": "file:///{p}", "name": "f"}], "ttlMs": 10, "cacheScope": "public"}));
    probe::<ListPromptsResult>(report, "list-prompts-2026", "2026", SCHEMA_2026, "ListPromptsResult", json!({"resultType": "complete", "prompts": [{"name": "p"}], "nextCursor": "c", "ttlMs": 10, "cacheScope": "public"}));
    probe::<ReadResourceResult>(report, "read-resource-2026", "2026", SCHEMA_2026, "ReadResourceResult", json!({"resultType": "complete", "contents": [{"uri": "file:///a", "text": "hi"}, {"uri": "file:///b", "blob": "aGk="}], "ttlMs": 0, "cacheScope": "private"}));
    probe::<GetPromptResult>(report, "get-prompt-2026", "2026", SCHEMA_2026, "GetPromptResult", json!({"resultType": "complete", "description": "d", "messages": [{"role": "user", "content": {"type": "text", "text": "hi"}}]}));
    probe::<CallToolResult>(report, "call-tool-2026", "2026", SCHEMA_2026, "CallToolResult", json!({"resultType": "complete", "content": [{"type": "text", "text": "ok"}], "isError": false, "structuredContent": {"x": 1}, "_meta": {"k": 1}}));

    // Legacy shapes for 2025-11-25 (no resultType, ttlMs or cacheScope).
    probe::<ListToolsResult>(report, "list-tools-2025", "2025", SCHEMA_2025, "ListToolsResult", json!({"tools": [tool_full()], "nextCursor": "c1"}));
    probe::<ListResourcesResult>(report, "list-resources-2025", "2025", SCHEMA_2025, "ListResourcesResult", json!({"resources": [resource_full()]}));
    probe::<ListResourceTemplatesResult>(report, "list-templates-2025", "2025", SCHEMA_2025, "ListResourceTemplatesResult", json!({"resourceTemplates": [{"uriTemplate": "file:///{p}", "name": "f"}]}));
    probe::<ListPromptsResult>(report, "list-prompts-2025", "2025", SCHEMA_2025, "ListPromptsResult", json!({"prompts": [{"name": "p"}], "nextCursor": "c"}));
    probe::<ReadResourceResult>(report, "read-resource-2025", "2025", SCHEMA_2025, "ReadResourceResult", json!({"contents": [{"uri": "file:///a", "text": "hi"}]}));
    probe::<GetPromptResult>(report, "get-prompt-2025", "2025", SCHEMA_2025, "GetPromptResult", json!({"description": "d", "messages": [{"role": "user", "content": {"type": "text", "text": "hi"}}]}));
    probe::<CallToolResult>(report, "call-tool-2025", "2025", SCHEMA_2025, "CallToolResult", json!({"content": [{"type": "text", "text": "ok"}], "isError": true}));
}

#[test]
fn schema_conformance_matrix() {
    let mut report = Vec::new();
    run_probes(&mut report);
    for line in &report {
        println!("{line}");
    }
    let failed: Vec<&String> = report
        .iter()
        .filter(|l| !(l.starts_with("OK ") || l.starts_with("INFO ")))
        .collect();
    assert!(
        failed.is_empty(),
        "{} probe(s) failed:\n{}",
        failed.len(),
        failed.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n")
    );
}
