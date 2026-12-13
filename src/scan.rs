//! Progressive filtering of columns in a supplied numeric matrix.

use serde_json::{Value, json};

const MAX_ABS: f64 = 9_007_199_254_740_991.0;
const PAGE_SIZE: usize = 256;

fn number(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|x| x.abs() <= MAX_ABS)
        .ok_or_else(|| "expected a finite number in the safe integer range".to_owned())
}

fn check_fields(v: &Value, allowed: &[&str]) -> Result<(), String> {
    let fields = v.as_object().ok_or("expected an object")?;
    if fields.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(format!(
            "only these keys are allowed: {}",
            allowed.join(", ")
        ));
    }
    Ok(())
}

fn optional_index(
    input: &Value,
    key: &str,
    min: usize,
    max: usize,
    default: usize,
) -> Result<usize, String> {
    let Some(value) = input.get(key) else {
        return Ok(default);
    };
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| format!("{key} must be an integer in {min}..={max}"))
}

enum Rule {
    All,
    Changed,
    Unchanged,
    Increased,
    Decreased,
    SameAsFirst,
    DifferentFromFirst,
    Exact(f64),
    NotEqual(f64),
    Greater(f64),
    Less(f64),
    Between(f64, f64),
    IncreasedBy(f64),
    DecreasedBy(f64),
}

struct Step {
    rule: Rule,
    reference: Option<usize>,
}

impl Step {
    fn parse(input: &Value, row: usize) -> Result<Self, String> {
        let rule = Rule::parse(input)?;
        let reference = if rule.allows_reference() {
            let prior = row.checked_sub(1).ok_or("baseline cannot compare rows")?;
            Some(optional_index(input, "reference", 0, prior, prior)?)
        } else if matches!(rule, Rule::SameAsFirst | Rule::DifferentFromFirst) {
            if row == 0 {
                return Err("baseline cannot compare rows".into());
            }
            Some(0)
        } else {
            None
        };
        Ok(Self { rule, reference })
    }
}

// Safe integer inputs may differ by more than 2^53. Subtracting the target
// after rounding that difference can accept an out-of-tolerance measurement.
// The maximum possible absolute error is 3 * (2^53 - 1), well within i64.
fn within(x: f64, reference: f64, target: f64, tolerance: f64) -> bool {
    if x.fract() == 0.0 && reference.fract() == 0.0 && target.fract() == 0.0 {
        let error = x as i64 - reference as i64 - target as i64;
        error.abs() <= tolerance as i64
    } else {
        (x - reference - target).abs() <= tolerance
    }
}

fn delta(current: f64, reference: f64) -> Value {
    if current.fract() == 0.0 && reference.fract() == 0.0 {
        json!(current as i64 - reference as i64)
    } else {
        json!(current - reference)
    }
}

impl Rule {
    fn allows_reference(&self) -> bool {
        matches!(
            self,
            Self::Changed
                | Self::Unchanged
                | Self::Increased
                | Self::Decreased
                | Self::IncreasedBy(_)
                | Self::DecreasedBy(_)
        )
    }

    fn parse(rule: &Value) -> Result<Self, String> {
        let op = rule
            .get("op")
            .and_then(Value::as_str)
            .ok_or("expected a string op")?;
        let mut keys = vec!["op"];
        let mut operand = || {
            keys.push("value");
            number(&rule["value"]).map_err(|e| format!("value: {e}"))
        };
        let parsed = match op {
            "all" => Self::All,
            "changed" => Self::Changed,
            "unchanged" => Self::Unchanged,
            "increased" => Self::Increased,
            "decreased" => Self::Decreased,
            "same_as_first" => Self::SameAsFirst,
            "different_from_first" => Self::DifferentFromFirst,
            "exact" => Self::Exact(operand()?),
            "not_equal" => Self::NotEqual(operand()?),
            "greater" => Self::Greater(operand()?),
            "less" => Self::Less(operand()?),
            "between" => {
                let low = operand()?;
                keys.push("high");
                let high = number(&rule["high"]).map_err(|e| format!("high: {e}"))?;
                if high < low {
                    return Err("high must be at least value".into());
                }
                Self::Between(low, high)
            }
            "increased_by" | "decreased_by" => {
                let amount = operand()?;
                if amount <= 0.0 {
                    return Err("change amount must be positive".into());
                }
                if op == "increased_by" {
                    Self::IncreasedBy(amount)
                } else {
                    Self::DecreasedBy(amount)
                }
            }
            _ => return Err("unknown op".into()),
        };
        if parsed.allows_reference() {
            keys.push("reference");
        }
        check_fields(rule, &keys)?;
        Ok(parsed)
    }

    fn accepts(&self, current: f64, reference: f64, tolerance: f64) -> bool {
        let near = |n| within(current, n, 0.0, tolerance);
        match *self {
            Self::All => true,
            Self::Changed | Self::DifferentFromFirst => !near(reference),
            Self::Unchanged | Self::SameAsFirst => near(reference),
            Self::Increased => current > reference && !near(reference),
            Self::Decreased => current < reference && !near(reference),
            Self::Exact(n) => near(n),
            Self::NotEqual(n) => !near(n),
            Self::Greater(n) => current > n && !near(n),
            Self::Less(n) => current < n && !near(n),
            Self::Between(low, high) => {
                (current >= low || near(low)) && (current <= high || near(high))
            }
            Self::IncreasedBy(n) => current > reference && within(current, reference, n, tolerance),
            Self::DecreasedBy(n) => {
                current < reference && within(current, reference, -n, tolerance)
            }
        }
    }
}

fn check_size(height: usize, width: usize) -> Result<(), String> {
    if !(1..=64).contains(&height) || !(1..=65_536).contains(&width) || height * width > 1_000_000 {
        return Err("expected 1..=64 frames, 1..=65536 columns and at most 1000000 cells".into());
    }
    Ok(())
}

/// Return survivor counts, every surviving column index, and a page of column histories.
pub fn run(input: Value) -> Result<Value, String> {
    check_fields(
        &input,
        &[
            "frames",
            "baseline",
            "rules",
            "labels",
            "tolerance",
            "offset",
            "limit",
        ],
    )?;
    let frames = input["frames"]
        .as_array()
        .ok_or("frames must be an array")?;
    let width = frames.first().and_then(Value::as_array).map_or(0, Vec::len);
    check_size(frames.len(), width)?;
    let steps = input["rules"].as_array().ok_or("rules must be an array")?;
    if steps.len() != frames.len() - 1 {
        return Err("expected one rule per transition".into());
    }
    let mut comparisons = Vec::with_capacity(frames.len());
    comparisons.push(match input.get("baseline") {
        Some(rule) => Step::parse(rule, 0).map_err(|e| format!("baseline: {e}"))?,
        None => Step {
            rule: Rule::All,
            reference: None,
        },
    });
    for (i, rule) in steps.iter().enumerate() {
        comparisons.push(Step::parse(rule, i + 1).map_err(|e| format!("rules[{i}]: {e}"))?);
    }
    let tolerance = input
        .get("tolerance")
        .map(number)
        .transpose()
        .map_err(|e| format!("tolerance: {e}"))?
        .unwrap_or(0.0);
    if tolerance < 0.0 {
        return Err("tolerance must be nonnegative".into());
    }
    let offset = optional_index(&input, "offset", 0, 65_536, 0)?;
    let limit = optional_index(&input, "limit", 1, PAGE_SIZE, PAGE_SIZE)?;
    if let Some(labels) = input.get("labels") {
        let list = labels.as_array().ok_or("labels must be an array")?;
        if list.len() != width || !list.iter().all(Value::is_string) {
            return Err("expected a string label for each column".into());
        }
    }

    // Validate every cell, even if its column would have been discarded earlier.
    let mut rows = Vec::with_capacity(frames.len());
    for (r, frame) in frames.iter().enumerate() {
        let values = frame
            .as_array()
            .ok_or_else(|| format!("frames[{r}] must be an array"))?;
        if values.len() != width {
            return Err(format!("frames[{r}] must have {width} columns"));
        }
        rows.push(
            values
                .iter()
                .enumerate()
                .map(|(c, v)| number(v).map_err(|e| format!("frames[{r}][{c}]: {e}")))
                .collect::<Result<Vec<_>, _>>()?,
        );
    }

    let mut indexes: Vec<usize> = (0..width).collect();
    let mut counts = Vec::with_capacity(frames.len());
    for (i, step) in comparisons.iter().enumerate() {
        let reference = &rows[step.reference.unwrap_or(i)];
        indexes.retain(|&c| step.rule.accepts(rows[i][c], reference[c], tolerance));
        counts.push(indexes.len());
    }

    let last = frames.len() - 1;
    let prior = last.saturating_sub(1);
    let reference = comparisons[last].reference;
    let mut matches = Vec::new();
    for &c in indexes.iter().skip(offset).take(limit) {
        let current = &frames[last][c];
        let previous = &frames[prior][c];
        let history: Vec<_> = frames.iter().map(|row| &row[c]).collect();
        matches.push(json!({
            "index": c, "label": input.get("labels").map(|list| &list[c]),
            "first": history[0], "previous": previous, "current": current,
            "delta": delta(rows[last][c], rows[prior][c]), "history": history,
            "referenceIndex": reference,
            "referenceValue": reference.map(|i| &frames[i][c]),
            "referenceDelta": reference.map(|i| delta(rows[last][c], rows[i][c]))
        }));
    }
    Ok(json!({
        "width": width, "counts": counts, "indexes": indexes, "matches": matches,
        "truncated": matches.len() < indexes.len(),
        "offset": offset, "limit": limit
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survivors_keep_original_positions_and_all_measurements() {
        let result = run(json!({
            "frames": [[100,10,30], [80,-10,10], [80,-9,10], [100,10,9]],
            "rules": [{"op":"decreased_by","value":20},{"op":"unchanged"},{"op":"same_as_first"}],
            "labels": ["north", "west", "east"]
        }))
        .unwrap();
        assert_eq!(result["counts"], json!([3, 3, 2, 1]));
        assert_eq!(result["indexes"], json!([0]));
        assert_eq!(
            result["matches"],
            json!([{
                "index":0,"label":"north","first":100,"previous":80,
                "current":100,"delta":20,"history":[100,80,80,100],
                "referenceIndex":0,"referenceValue":100,"referenceDelta":0
            }])
        );
        assert_eq!(result["truncated"], false);
    }

    #[test]
    fn tolerance_is_inclusive_and_keeps_direction_for_targeted_steps() {
        let checks = [
            (json!({"op":"all"}), vec![0, 1, 2, 3, 4]),
            (json!({"op":"changed"}), vec![0, 4]),
            (json!({"op":"unchanged"}), vec![1, 2, 3]),
            (json!({"op":"increased"}), vec![4]),
            (json!({"op":"decreased"}), vec![0]),
            (json!({"op":"same_as_first"}), vec![1, 2, 3]),
            (json!({"op":"different_from_first"}), vec![0, 4]),
            (json!({"op":"exact","value":0}), vec![1, 2, 3]),
            (json!({"op":"not_equal","value":0}), vec![0, 4]),
            (json!({"op":"greater","value":0}), vec![4]),
            (json!({"op":"less","value":0}), vec![0]),
            (
                json!({"op":"between","value":0,"high":0.75}),
                vec![1, 2, 3, 4],
            ),
            (json!({"op":"increased_by","value":0.25}), vec![3]),
            (json!({"op":"decreased_by","value":0.75}), vec![0]),
        ];
        for (rule, expected) in checks {
            let result = run(json!({
                "frames":[[0,0,0,0,0],[-1,-0.25,0,0.25,1]], "rules":[rule], "tolerance":0.25
            }))
            .unwrap();
            assert_eq!(result["indexes"], json!(expected), "{rule}");
        }
    }

    #[test]
    fn no_column_can_reenter() {
        let result = run(json!({
            "frames":[[1,2],[1,1],[0,1],[4,6]],
            "rules":[{"op":"changed"},{"op":"different_from_first"},{"op":"all"}]
        }))
        .unwrap();
        assert_eq!(result["indexes"], json!([1]));
        let empty = run(json!({
            "frames":[[1],[1],[9]], "rules":[{"op":"changed"},{"op":"all"}]
        }))
        .unwrap();
        assert_eq!(empty["counts"], json!([1, 0, 0]));
        assert_eq!(empty["truncated"], false);
    }

    #[test]
    fn pagination_never_changes_survivor_set() {
        let mut query = json!({"frames":[vec![3; 257]],"rules":[]});
        let first = run(query.clone()).unwrap();
        assert_eq!(first["matches"].as_array().unwrap().len(), PAGE_SIZE);
        assert_eq!(first["truncated"], true);
        query["offset"] = json!(256);
        query["limit"] = json!(1);
        let last = run(query.clone()).unwrap();
        assert_eq!(last["indexes"], first["indexes"]);
        assert_eq!(
            last["matches"],
            json!([{
                "index":256,"label":null,"first":3,"previous":3,"current":3,"delta":0,"history":[3],
                "referenceIndex":null,"referenceValue":null,"referenceDelta":null
            }])
        );
        assert_eq!(last["truncated"], true);
        query["offset"] = json!(257);
        assert_eq!(run(query).unwrap()["matches"], json!([]));
    }

    #[test]
    fn endpoints_are_checked_before_float_comparisons() {
        let big = 9_007_199_254_740_991_i64;
        let q = json!({"frames":[[-big,big],[big,big-1]],"rules":[{"op":"changed"}]});
        let got = run(q).unwrap();
        assert_eq!(got["matches"][0]["delta"], big * 2);
        assert_eq!(got["matches"][1]["delta"], -1);
        for value in [
            json!(big + 1),
            json!(-big - 1),
            json!(u64::MAX),
            json!(1e100),
        ] {
            assert!(run(json!({"frames":[[value]],"rules":[]})).is_err());
        }
    }

    #[test]
    fn baseline_filters_the_first_row_before_any_transition() {
        for (baseline, expected) in [
            (json!({"op":"all"}), vec![0, 1, 2, 3]),
            (json!({"op":"exact","value":4}), vec![1, 2]),
            (json!({"op":"not_equal","value":4}), vec![0, 3]),
            (json!({"op":"less","value":4}), vec![0]),
            (json!({"op":"greater","value":4}), vec![3]),
            (json!({"op":"between","value":4,"high":6}), vec![1, 2, 3]),
        ] {
            let got = run(json!({
                "frames":[[2,4,4.25,6]], "baseline":baseline, "rules":[], "tolerance":0.25
            }))
            .unwrap();
            assert_eq!(got["width"], 4);
            assert_eq!(got["counts"], json!([expected.len()]));
            assert_eq!(got["indexes"], json!(expected));
        }
        let got = run(json!({
            "frames":[[1,1],[2,2]], "baseline":{"op":"exact","value":2}, "rules":[{"op":"all"}]
        }))
        .unwrap();
        assert_eq!(got["counts"], json!([0, 0]));
    }

    #[test]
    fn earlier_reference_changes_the_comparison_but_not_the_previous_value() {
        for (rule, indexes) in [
            (json!({"op":"changed","reference":1}), vec![0, 2]),
            (json!({"op":"unchanged","reference":1}), vec![1]),
            (json!({"op":"increased","reference":1}), vec![0]),
            (json!({"op":"decreased","reference":1}), vec![2]),
            (
                json!({"op":"increased_by","value":2,"reference":1}),
                vec![0],
            ),
            (
                json!({"op":"decreased_by","value":2,"reference":1}),
                vec![2],
            ),
        ] {
            let got = run(json!({
                "frames":[[5,5,5,0],[4,6,8,4],[7,7,7,7],[6,6,6,6]],
                "baseline":{"op":"greater","value":0},
                "rules":[{"op":"all"},{"op":"all"},rule]
            }))
            .unwrap();
            assert_eq!(got["counts"], json!([3, 3, 3, indexes.len()]));
            assert_eq!(got["indexes"], json!(indexes));
            for row in got["matches"].as_array().unwrap() {
                assert_eq!(row["previous"], 7);
                assert_eq!(row["delta"], -1);
                assert_eq!(row["referenceIndex"], 1);
                let reference = row["history"][1].as_i64().unwrap();
                assert_eq!(row["referenceValue"], reference);
                assert_eq!(row["referenceDelta"], 6 - reference);
            }
        }
        let default = run(json!({
            "frames":[[1],[3],[2]],"rules":[{"op":"all"},{"op":"decreased"}]
        }))
        .unwrap();
        assert_eq!(default["matches"][0]["referenceIndex"], 1);
        assert_eq!(default["matches"][0]["referenceDelta"], -1);
    }

    #[test]
    fn integer_step_error_is_exact_even_when_the_delta_exceeds_binary64_precision() {
        let big = 9_007_199_254_740_991_i64;
        for (sign, op) in [(1_i64, "increased_by"), (-1_i64, "decreased_by")] {
            let mut q = json!({
                "frames":[[-big*sign,-big*sign],[sign,2*sign]],
                "rules":[{"op":op,"value":big}], "tolerance":1
            });
            assert_eq!(run(q.clone()).unwrap()["indexes"], json!([0]));
            q["tolerance"] = json!(1.5);
            assert_eq!(run(q.clone()).unwrap()["indexes"], json!([0]));
            q["tolerance"] = json!(2);
            let got = run(q).unwrap();
            assert_eq!(got["indexes"], json!([0, 1]));
            assert_eq!(got["matches"][1]["referenceDelta"], (big + 2) * sign);
            assert_eq!(got["matches"][1]["delta"], (big + 2) * sign);
        }
    }

    #[test]
    fn invalid_baselines_and_references_are_rejected() {
        for baseline in [
            json!(null),
            json!({"op":"changed"}),
            json!({"op":"same_as_first"}),
            json!({"op":"different_from_first"}),
            json!({"op":"decreased_by","value":1}),
            json!({"op":"exact","value":1,"reference":0}),
        ] {
            assert!(run(json!({"frames":[[1]],"baseline":baseline,"rules":[]})).is_err());
        }
        for rule in [
            json!({"op":"all","reference":0}),
            json!({"op":"same_as_first","reference":0}),
            json!({"op":"different_from_first","reference":0}),
            json!({"op":"between","value":0,"high":1,"reference":0}),
            json!({"op":"changed","reference":null}),
            json!({"op":"increased","reference":-1}),
            json!({"op":"decreased","reference":0.5}),
            json!({"op":"unchanged","reference":"0"}),
            json!({"op":"changed","reference":1}),
            json!({"op":"changed","reference":2}),
        ] {
            assert!(
                run(json!({"frames":[[3],[3]],"rules":[rule]})).is_err(),
                "{rule}"
            );
        }
    }

    #[test]
    fn dimensions_have_independent_bounds() {
        assert!(check_size(64, 15_625).is_ok());
        assert!(check_size(64, 15_626).is_err());
        assert!(check_size(65, 1).is_err());
        assert!(check_size(1, 65_536).is_ok());
        assert!(check_size(1, 65_537).is_err());
        assert!(check_size(0, 1).is_err());
        assert!(check_size(1, 0).is_err());
    }

    #[test]
    fn rejects_invalid_requests_even_after_elimination() {
        for invalid in [
            json!(null),
            json!({}),
            json!({"frames":[[1]]}),
            json!({"frames":[[1],[2]],"rules":[]}),
            json!({"frames":[[1],[2,3]],"rules":[{"op":"all"}]}),
            json!({"frames":[[1],[1],[false]],"rules":[{"op":"changed"},{"op":"all"}]}),
            json!({"frames":[[1],[1],[1]],"rules":[{"op":"changed"},{"op":"typo"}]}),
            json!({"frames":[["1"]],"rules":[]}),
        ] {
            assert!(run(invalid.clone()).is_err(), "{invalid}");
        }
        for (key, value) in [
            ("unused", json!(true)),
            ("labels", json!(null)),
            ("labels", json!([])),
            ("labels", json!([42])),
            ("tolerance", json!(-1)),
            ("tolerance", json!(null)),
            ("limit", json!(257)),
            ("limit", json!(0)),
            ("offset", json!(-1)),
            ("offset", json!(0.5)),
        ] {
            let mut request = json!({"frames":[[1]],"rules":[]});
            request[key] = value;
            assert!(run(request).is_err(), "{key}");
        }
    }

    #[test]
    fn rejects_missing_extraneous_and_invalid_operands() {
        for rule in [
            json!(null),
            json!({"op":"between","value":2}),
            json!({"op":"between","value":3,"high":2}),
            json!({"op":"increased_by","value":0}),
            json!({"op":"decreased_by","value":-1}),
            json!({"op":"changed","value":1}),
            json!({"op":"all","extra":false}),
            json!({"op":"exact","value":1,"high":1}),
            json!({"op":"exact","value":"5"}),
            json!({"op":"less"}),
            json!({"op":"greater","value":9_007_199_254_740_992_u64}),
        ] {
            assert!(
                run(json!({"frames":[[1],[2]],"rules":[rule]})).is_err(),
                "{rule}"
            );
        }
    }
}
