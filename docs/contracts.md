# Data contracts

The [Rust library](../src/lib.rs), CLI and MCP server expose ten operations. They consume supplied values. The tools do not open paths, fetch URLs or execute commands. Byte offsets, frame numbers and column indexes in the API start at zero.

## Requests and responses

- **CLI** — Data operations read one UTF-8 JSON object from standard input, up to 16 MiB. Success writes one JSON result to standard output. Errors go to standard error with exit status 2. The `schema` command accepts a tool name and prints its input schema. `status` requires no input and returns the engine version, tool names and input policy.
- **MCP** — The server uses standard input and output. The optional `--tools` argument accepts a comma-separated list of distinct built-in names. Only listed tools are discoverable and callable. The server checks the 16 MiB limit on serialized arguments after parsing the message. Client limits may be smaller.
- **Desktop** — The desktop reads user-selected files locally and passes data to Rust. It displays integer results outside JavaScript's safe range as decimal strings.

## Numerical comparison

[`scan`](scan.md) takes `frames` and `rules`. Each frame is a row of finite numbers in the same column order. Supply one rule per transition. An optional `baseline` filters the first frame. Only surviving columns continue to the next frame.

| Input | Constraint |
| --- | --- |
| Frames | 1–64 rows, 1–65,536 columns, up to 1,000,000 cells in total |
| Numeric magnitude | At most 9,007,199,254,740,991 |
| `labels` | Optional array of one string per column |
| `tolerance` | Nonnegative, default zero |
| `offset` and `limit` | Skip 0–65,536 surviving columns and return 1–256 histories per page |

The result contains per-frame counts, every surviving column index and a page of histories. The desktop also accepts a rectangular numeric table or a JSON matrix. It fills omitted rules with unrestricted comparisons. Desktop exports can include `watch`, a list of up to 256 distinct column indexes. This field belongs to the desktop workspace and must be omitted from a direct `scan` request.

## Byte interpretation

[Byte inputs](bytes.md) use hexadecimal pairs. Each string is limited to 4 MiB of text and 1 MiB of decoded bytes. Offsets and lengths count decoded bytes. Typed operations use `little` or `big` byte order.

| Operation | Contract |
| --- | --- |
| `diff` | Compare `before` and `after` at equal offsets. Counts include unmatched trailing bytes. SHA-256 digests and totals cover both complete inputs. At most 256 contiguous changed ranges are returned. |
| `view` | Return hex and ASCII in rows of up to 16 bytes. The page starts at `offset` and spans up to 4,096 bytes. |
| `inspect` | Return the selected byte as eight bits and decode available scalar readings from that offset. Each unavailable reading has a reason in `unavailable`. |
| `decode` | Read a supplied field layout. The request may contain up to 256 fields across eight levels. Total bytes read across fields may not exceed 1 MiB, including overlapping reads. |

A `struct` has a nonempty `fields` array. Child offsets are relative to the parent. The `bytes`, `utf8` and `binary` types require a positive byte length. Binary output follows file order with the most significant bit first in each byte. Field priority ranges from 0 to 255. Children inherit at least their parent's priority. The preview sorts by descending priority and then declaration order.

## Identity and events

**`changes`** compares `before` and `after` arrays of up to 10,000 records each. The `key` field names a nonblank property of at most 128 UTF-8 bytes. Its value must be an integer or a nonblank string of at most 256 UTF-8 bytes, unique on each side. Numeric and string identities are distinct. Presence flags distinguish missing properties from explicit nulls. Position changes count shared identities whose indexes differ, including shifts caused by insertions.

**`timeline`** groups 1–4,096 supplied events by the exact pair `run` and `op`. Each event also requires `source`, `kind` and an unsigned 32-bit `step` unique within the group. The `data` field is optional. The `requiredSources` array contains 1–32 distinct names. Text identifiers must be nonblank, contain no control characters and fit within 96 UTF-8 bytes. Complete coverage means every required source contributed at least one event. Coverage alone cannot establish causality or successful completion.

## Flat labels

`labels_export` converts an ordered `labels` array to an XML string. `labels_import` accepts an `xml` string up to 1 MiB and returns labels in document order. Both operations require 1–256 nonblank labels, each at most 512 UTF-8 bytes and free of control characters.

The supported CT v45 subset uses a flat `CheatEntries` list. Each entry contains a unique unsigned 32-bit `ID`, a quoted `Description` and a `GroupHeader` of 1, in that order. Export regenerates IDs. An empty `UserdefinedSymbols` element may follow the list. Scripts, active entries and external entities are rejected.
