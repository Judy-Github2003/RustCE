use rustce::run;
use serde_json::json;
macro_rules! fixture {
    ($name:literal) => {
        run(
            $name,
            serde_json::from_str(include_str!(concat!("fixtures/", $name, ".json"))).unwrap(),
        )
        .unwrap()
    };
}
#[test]
fn replay_test_inputs() {
    let filtered = fixture!("scan");
    assert_eq!(filtered["counts"], json!([4, 3, 2, 1]));
    assert_eq!(filtered["matches"][0]["label"], "North");
    assert_eq!(fixture!("inspect")["values"]["i32"], -350);
    assert_eq!(
        fixture!("decode")["values"],
        json!({"id":7001,"delta":-350,"quantity":3,"ratio":1.25})
    );
    let update = fixture!("changes");
    assert_eq!(update["added"], json!(["D"]));
    assert_eq!(update["removed"], json!(["B"]));
    assert_eq!(update["updated"][0]["id"], "A");
    let log = fixture!("timeline");
    assert_eq!(log["incomplete"], 1);
    assert_eq!(log["operations"][0]["events"][0]["source"], "form");
}
