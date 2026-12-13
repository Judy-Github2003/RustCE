//! Stable record identity and cross-source joins over caller-provided data.
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Records {
    key: String,
    before: Vec<Value>,
    after: Vec<Value>,
}

fn by_key(rows: &[Value], key: &str) -> Result<BTreeMap<String, usize>, String> {
    if rows.len() > 10_000 {
        return Err("at most 10000 records per side".into());
    }
    let mut index = BTreeMap::new();
    for (pos, row) in rows.iter().enumerate() {
        let id = &row[key];
        if !(id.is_i64()
            || id.is_u64()
            || id
                .as_str()
                .is_some_and(|s| !s.trim().is_empty() && s.len() <= 256))
        {
            return Err(format!("row {pos} needs a string or integer key"));
        }
        if index.insert(id.to_string(), pos).is_some() {
            return Err(format!("duplicate key at row {pos}"));
        }
    }
    Ok(index)
}

pub fn changes(input: Value) -> Result<Value, String> {
    let Records { key, before, after } =
        serde_json::from_value(input).map_err(|_| "expected key, before and after arrays")?;
    if key.trim().is_empty() || key.len() > 128 {
        return Err("invalid key".into());
    }
    let left = by_key(&before, &key)?;
    let right = by_key(&after, &key)?;
    let mut removed = vec![];
    let mut added = vec![];
    let mut updated = vec![];
    let mut moved = 0;
    let mut unchanged = 0;
    for (id, &i) in &left {
        let old = &before[i];
        let Some(&j) = right.get(id) else {
            removed.push(&old[&key]);
            continue;
        };
        let new = &after[j];
        moved += usize::from(i != j);
        if old == new {
            unchanged += 1;
            continue;
        }
        let a = old.as_object().ok_or("expected records")?;
        let b = new.as_object().ok_or("expected records")?;
        let keys = a.keys().chain(b.keys()).collect::<BTreeSet<_>>();
        let fields=keys.into_iter().filter(|k|a.get(*k)!=b.get(*k))
          .map(|k|json!({"field":k,"wasPresent":a.contains_key(k),"isPresent":b.contains_key(k),"before":a.get(k),"after":b.get(k)})).collect::<Vec<_>>();
        updated.push(json!({"id":old[&key],"beforeIndex":i,"afterIndex":j,"fields":fields}));
    }
    for (id, &j) in &right {
        if !left.contains_key(id) {
            added.push(&after[j][&key]);
        }
    }
    Ok(
        json!({"added":added,"removed":removed,"updated":updated,"unchanged":unchanged,"positionChanges":moved}),
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Batch {
    required_sources: Vec<String>,
    events: Vec<Record>,
}

#[derive(Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    run: String,
    op: String,
    source: String,
    step: u32,
    kind: String,
    #[serde(default)]
    data: Value,
}

fn valid(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 96 && !s.chars().any(char::is_control)
}

pub fn timeline(input: Value) -> Result<Value, String> {
    if !input["events"]
        .as_array()
        .is_some_and(|rows| rows.iter().all(Value::is_object))
    {
        return Err("events must be an array of objects".into());
    }
    let batch:Batch=serde_json::from_value(input).map_err(|_|"expected requiredSources and events with run, op, step, source, kind and optional data")?;
    let expected: BTreeSet<_> = batch.required_sources.iter().collect();
    if !(1..=32).contains(&expected.len())
        || expected.len() != batch.required_sources.len()
        || expected.iter().any(|s| !valid(s))
    {
        return Err("provide 1..32 distinct required sources".into());
    }
    if !(1..=4096).contains(&batch.events.len()) {
        return Err("expected 1..4096 events".into());
    }
    let mut groups = BTreeMap::new();
    for e in &batch.events {
        if [&e.run, &e.op, &e.source, &e.kind]
            .iter()
            .any(|k| !valid(k))
        {
            return Err("invalid event identifiers".into());
        }
        let steps = groups.entry((&e.run, &e.op)).or_insert_with(BTreeMap::new);
        if steps.insert(e.step, e).is_some() {
            return Err("duplicate step within a run and operation".into());
        }
    }
    let mut reports = vec![];
    let mut incomplete = 0;
    for ((run, op), steps) in groups {
        let sources = steps.values().map(|e| &e.source).collect::<BTreeSet<_>>();
        let missing = expected.difference(&sources).collect::<Vec<_>>();
        let coverage = if missing.is_empty() {
            "complete"
        } else {
            incomplete += 1;
            "incomplete"
        };
        reports.push(json!({"run":run,"op":op,"coverage":coverage,"missingSources":missing,"events":steps.into_values().collect::<Vec<_>>()}));
    }
    Ok(
        json!({"operations":reports,"incomplete":incomplete,"order":"caller-supplied step","causality":"not inferred"}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_by_id_not_position() {
        let r=changes(json!({"key":"k","before":[{"k":7},{"k":"7","a":null},{"k":12}],"after":[{"k":"7"},{"k":7},{"k":9}]})).unwrap();
        assert_eq!(r["removed"], json!([12]));
        assert_eq!(r["added"], json!([9]));
        assert_eq!(r["positionChanges"], 2);
        assert_eq!(r["updated"][0]["fields"][0]["isPresent"], false);
        assert_eq!(r["unchanged"], 1);
    }
    #[test]
    fn reject_ambiguous_identity() {
        for x in [json!([{"k":1},{"k":1}]), json!([{"x":7}]), json!([null])] {
            assert!(changes(json!({"key":"k","before":x,"after":[]})).is_err());
        }
    }
    #[test]
    fn never_mix_runs_or_claim_success() {
        let e = json!({"run":"a","op":"same","step":1,"kind":"begin","source":"form"});
        let f = json!({"run":"b","op":"same","step":2,"kind":"end","source":"log"});
        let r = timeline(json!({"requiredSources":["form","log"],"events":[e,f]})).unwrap();
        assert_eq!(r["incomplete"], 2);
        assert!(timeline(json!({"requiredSources":["form"],"events":[e,e]})).is_err());
    }
}
