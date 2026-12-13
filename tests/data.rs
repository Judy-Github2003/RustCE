use rustce::run;
use serde_json::json;
#[test]
fn nested_fields_are_relative_and_preview_is_ranked() {
    let input = serde_json::from_str(include_str!("fixtures/nested.json")).unwrap();
    let v = run("decode", input).unwrap();
    assert_eq!(v["values"]["order"]["flags"], "10000001");
    assert_eq!(v["values"]["order"]["id"], 7001);
    assert_eq!(v["preview"][0]["path"], json!(["order", "qty"]));
    assert_eq!(v["preview"][0]["offset"], 6);
    for invalid in [
        json!({"name":"x","type":"struct","offset":0,"fields":[]}),
        json!({"name":"x","type":"binary","offset":0}),
        json!({"name":"x","type":"struct","offset":1,"fields":[{"name":"y","type":"u8","offset":0}]}),
    ] {
        assert!(
            run(
                "decode",
                json!({"hex":"00","endian":"little","fields":[invalid]})
            )
            .is_err()
        );
    }
}

#[test]
fn no_positional_payloads() {
    for (tool, arg) in [
        ("changes", json!(["id", [], []])),
        ("labels_export", json!([["a"]])),
        (
            "timeline",
            json!({"requiredSources":["view"],"events":[["r","op","view",1,"ok",null]]}),
        ),
    ] {
        assert!(run(tool, arg).is_err());
    }
}

#[test]
fn inspect_preserves_integers_and_handles_short_tails() {
    let values = run(
        "inspect",
        json!({"hex":"ff ff ff ff ff ff ff ff","endian":"little","offset":0}),
    )
    .unwrap();
    assert_eq!(values["values"]["u64"], u64::MAX);
    assert_eq!(values["values"]["i64"], -1);
    assert_eq!(values["unavailable"]["f64"], "Nonfinite float");
    let last = run("inspect", json!({"hex":"00 01","endian":"big","offset":1})).unwrap();
    assert_eq!(last["values"]["bool"], true);
    assert_eq!(last["unavailable"]["u16"], "too few bytes");
    assert!(run("inspect", json!({"hex":"00 01","endian":"big","offset":2})).is_err());
}

#[test]
fn coverage_never_merges_operations() {
    let result = run(
        "timeline",
        json!({"requiredSources":["input","reader"],"events":[
            {"run":"r1","op":"a","source":"reader","step":3,"kind":"selected"},
            {"run":"r1","op":"b","source":"reader","step":1,"kind":"selected"},
            {"run":"r1","op":"a","source":"input","step":2,"kind":"requested"}
        ]}),
    )
    .unwrap();
    assert_eq!(result["incomplete"], 1);
    assert_eq!(result["operations"][0]["coverage"], "complete");
    assert_eq!(result["operations"][0]["events"][0]["source"], "input");
    assert_eq!(result["operations"][1]["missingSources"], json!(["input"]));
}
