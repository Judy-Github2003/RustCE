# Progressive column filtering

Use `rustce scan` when each row is a new observation and each column always represents the same item. Supply all the observations together as a JSON value. An optional baseline rule filters the first row. Each later row applies one rule to columns still present. A discarded column cannot reappear.

The baseline supports `all`, `exact`, `not_equal`, `greater`, `less` and `between`. It uses the same tolerance as later rows.

## Input

The Rust library entry point `rustce::run("scan", input)` takes a `serde_json::Value` and returns `Result<serde_json::Value, String>`. It uses only values in the request. There is no persistent state. Unknown keys, missing required keys, explicit nulls, and operands of the wrong type cause errors. Every cell and rule must be valid, including those that cannot affect the final result.

| Key | Allowed values | Default |
| --- | --- | --- |
| `frames` | 1–64 arrays of numbers, all the same width, 1–65,536 columns and at most 1,000,000 numbers in total | Required |
| `baseline` | A value rule on the first row | `{"op":"all"}` |
| `rules` | One rule per row after the first, in order, 0–63 rules | Required, use `[]` for one row |
| `labels` | One string per column in original order. Duplicate labels are allowed | Each result label is `null` |
| `tolerance` | Nonnegative absolute allowance in the same units as the data | 0 |
| `offset` | Integer from 0 to 65,536 counting survivors to skip | 0 |
| `limit` | Integer from 1 to 256 controlling the number of detailed results | 256 |

## Rules

Each rule requires an `op` string. For each column, let **x** be the current observation, **r** the reference observation, **f** the first observation and **t** the tolerance. Two numbers are close when their absolute difference is at most **t**.

Only the six rules marked below accept `reference`. It must be an integer index of an earlier row, starting from zero. Rule `rules[i]` applies to row `i + 1` and can reference any row from 0 to i. Leaving it out selects row i. The same column is compared across rows. A reference never resets the survivor set.

| `op` | Other keys | Keep the column when |
| --- | --- | --- |
| `all` | None | Always. The current row still becomes the previous row for the next step |
| `changed` | Optional `reference` | x and r differ by more than t |
| `unchanged` | Optional `reference` | x is close to r |
| `increased` | Optional `reference` | x − r > t |
| `decreased` | Optional `reference` | r − x > t |
| `same_as_first` | None | x is close to f |
| `different_from_first` | None | x and f differ by more than t |
| `exact` | `value` | x is close to value |
| `not_equal` | `value` | x and value differ by more than t |
| `greater` | `value` | x − value > t |
| `less` | `value` | value − x > t |
| `between` | `value`, `high` | x is in the inclusive range from value to high, allowing t beyond either endpoint. The lower bound must be at most high |
| `increased_by` | Positive `value`, optional `reference` | x > r and x − r is close to value |
| `decreased_by` | Positive `value`, optional `reference` | x < r and r − x is close to value |

The last two rules apply tolerance to the size of the requested change. The sign of the actual change must still be correct. A change of zero never satisfies `increased_by`.

## Numbers and precision

Cells, rule operands and tolerance must be finite JSON numbers with magnitude at most 9,007,199,254,740,991 (2⁵³ − 1). This bound ensures that individual integer inputs remain distinct when converted to binary64 for comparisons. Quoted numbers are invalid. Decimal fractions and arithmetic results may round in binary64. For measured decimal quantities, choose an absolute tolerance appropriate to the instrument. For exact monetary comparisons, use integer minor units within range.

For whole-number observations and operands, the engine computes differences and change errors with signed 64-bit integer arithmetic. This preserves exact comparisons even when the difference exceeds 2⁵³. A fractional tolerance is rounded down when compared to an integer error. The history retains the input numbers. Both reported deltas can exceed the safe integer range for JavaScript numbers. Use a JSON reader that preserves 64-bit integers if that matters.

## Reading and paging results

- `width` gives the original number of columns. `counts` contains one survivor count per row, starting with the number of columns that pass the baseline. If all columns drop out, later counts remain zero.
- `indexes` always contains every final survivor's zero-based original column index, in ascending order.
- `matches` contains up to `limit` histories after skipping `offset` survivors. Each history includes all rows. The delta equals the current value minus the immediately previous value. With just one row, the previous and current values are identical and the delta is zero.
- Each match also reports `referenceIndex`, `referenceValue` and `referenceDelta` for the final rule. The reference delta equals the current value minus that earlier value. The two first-row comparison rules always use index 0. If the final rule does not compare two rows, all three fields are `null`.
- `truncated` is true if this page omits any survivors, including earlier ones. To decide whether another page exists, compare `offset + matches.length` with `indexes.length`. For the next page, send the same observations and rules with the offset advanced by the number of matches received. An offset at or beyond the survivor count returns an empty page.

The running time is linear in the number of supplied cells. The implementation validates and stores numeric rows before filtering. The detailed output is limited to 256 histories, each with at most 64 observations.
