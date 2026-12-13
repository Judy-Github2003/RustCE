#![forbid(unsafe_code)]
//! Data-only tools shared by the CLI, MCP server and desktop application.
mod bytes;
mod events;
mod labels;
mod scan;

use serde_json::{Value, json};

pub const MAX_REQUEST: usize = 16 * 1024 * 1024;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ACTIONS: &[(&str, &str)] = &[
    ("status", "Get the local engine version and input policy."),
    (
        "inspect",
        "Interpret a selected byte and its neighbours as integers, floats, bits and a boolean. Reports per-type errors.",
    ),
    (
        "scan",
        "Filter successive numeric rows by one comparison rule per transition. Return complete surviving column indices and paged histories.",
    ),
    (
        "diff",
        "Compare two supplied hex strings by byte position. Include size changes, SHA-256 digests and a bounded list of changed ranges.",
    ),
    (
        "view",
        "Render a page of up to 4096 bytes from supplied hex as hex and ASCII.",
    ),
    (
        "decode",
        "Read a named field layout from supplied hex. Offsets and lengths count bytes.",
    ),
    (
        "changes",
        "Compare arrays of records by one unique string or integer key. Report added and removed keys and field-level changes.",
    ),
    (
        "timeline",
        "Group supplied events by run and operation, sort by explicit step and flag missing sources. Does not infer causality.",
    ),
    (
        "labels_import",
        "Extract ordered, untrusted labels from a flat group-only CT v45 XML string.",
    ),
    (
        "labels_export",
        "Create a group-only CT v45 XML string from labels. No files are written.",
    ),
];

pub fn run(action: &str, input: Value) -> Result<Value, String> {
    if !input.is_object() {
        return Err("expected a JSON object".to_string());
    }
    match action {
        "status" if input == json!({}) => Ok(
            json!({"version":VERSION,"input":"supplied data only","tools":ACTIONS.iter().map(|entry|entry.0).collect::<Vec<_>>()}),
        ),
        "status" => Err("status takes no arguments".into()),
        "scan" => scan::run(input),
        "diff" => bytes::diff(input),
        "view" => bytes::view(input),
        "inspect" => bytes::inspect(input),
        "decode" => bytes::decode(input),
        "changes" => events::changes(input),
        "timeline" => events::timeline(input),
        "labels_export" => labels::export(input),
        "labels_import" => labels::import(input),
        _ => Err("unknown action".into()),
    }
}

/// Describe exactly the data crossing the tool boundary. Detailed type checks live in each tool.
pub fn schema(name: &str) -> Value {
    let text = json!({"type":"string"});
    let size = json!({"type":"integer","minimum":0});
    let hex =
        json!({"type":"string","description":"Hex byte pairs, optional spaces between bytes."});
    let obj = json!({"type":"object"});
    let number = json!({"type":"number"});
    let records = json!({"type":"array","maxItems":10000,"items":obj});
    let (props, keys) = match name {
        "inspect" => (
            json!({"hex":hex,"offset":size,"endian":{"type":"string","enum":["big","little"]}}),
            json!(["hex", "offset", "endian"]),
        ),
        "scan" => (
            json!({
              "frames":{"type":"array","items":{"type":"array","items":number,"minItems":1,"maxItems":65536},"minItems":1,"maxItems":64},
              "rules":{"type":"array","maxItems":63,"items":{"type":"object","additionalProperties":false,"required":["op"],"properties":{
                "op":{"type":"string","enum":["all","changed","unchanged","increased","decreased","same_as_first","different_from_first","exact","not_equal","less","greater","between","increased_by","decreased_by"]},
                "value":number,"high":number,"reference":size}}},
              "baseline":{"type":"object","required":["op"],"additionalProperties":false,"properties":{
                "op":{"type":"string","enum":["all","exact","not_equal","less","greater","between"]},"value":number,"high":number}},
              "labels":{"type":"array","items":text},"offset":size,"limit":{"type":"integer","minimum":1,"maximum":256},"tolerance":{"type":"number","minimum":0}
            }),
            json!(["frames", "rules"]),
        ),
        "diff" => (
            json!({"before":hex,"after":hex}),
            json!(["before", "after"]),
        ),
        "view" => (
            json!({"hex":hex,"offset":size,"length":{"type":"integer","minimum":0,"maximum":4096}}),
            json!(["hex"]),
        ),
        "decode" => (
            json!({"hex":hex,"endian":{"type":"string","enum":["big","little"]},"fields":{
        "type":"array","minItems":1,"maxItems":256,"items":{"type":"object","properties":{
        "offset":size,"length":size,"name":text,"priority":{"type":"integer","minimum":0,"maximum":255},
        "fields":{"type":"array","description":"Child fields of a struct, offsets relative to this struct","items":obj},
        "type":{"type":"string","enum":["u8","u16","u32","u64","i8","i16","i32","i64","f32","f64","utf8","bytes","bool","binary","struct"]}},"required":["name","type","offset"],"additionalProperties":false}}}),
            json!(["hex", "endian", "fields"]),
        ),
        "changes" => (
            json!({"key":text,"before":records,"after":records}),
            json!(["key", "before", "after"]),
        ),
        "timeline" => (
            json!({"requiredSources":{"type":"array","minItems":1,"maxItems":32,"items":text,"uniqueItems":true},"events":{"type":"array","minItems":1,"maxItems":4096,"items":{"type":"object","properties":{
        "run":text,"op":text,"step":size,"source":text,"kind":text,"data":{}},"required":["run","op","step","source","kind"],"additionalProperties":false}}}),
            json!(["requiredSources", "events"]),
        ),
        "labels_export" => (
            json!({"labels":{"type":"array","minItems":1,"maxItems":256,"items":text}}),
            json!(["labels"]),
        ),
        "labels_import" => (json!({"xml":text}), json!(["xml"])),
        _ => (json!({}), json!([])),
    };
    json!({"type":"object","properties":props,"required":keys,"additionalProperties":false})
}
