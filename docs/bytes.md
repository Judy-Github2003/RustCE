# Compare and read local bytes

Use `diff` to find which bytes changed between two versions of a file, `view` to see a small region, and `decode` to read fields whose layout you know. Each function takes a JSON object containing the supplied bytes. All three operations work in memory.

Supply two hex digits per byte. Uppercase and lowercase are equivalent. Spaces, tabs and line breaks may separate complete bytes. A prefix such as `0x`, commas, an unmatched digit or whitespace splitting a byte will cause an error.

Each hex string may contain up to 1 MiB of decoded data and up to 4 MiB of text including whitespace. Offsets and lengths count decoded bytes from zero. Unknown request fields are rejected.

## Compare two versions

Send `before` and `after` hex strings to `diff`. The result includes both byte counts, both hashes, the total number of changed bytes and at most 256 contiguous ranges. Check `truncated` before treating the ranges as a full list.

Comparison aligns the two inputs by byte offset. An insertion in the middle can therefore make many subsequent positions appear changed. Both hashes are SHA-256 over the full decoded bytes.

- `modified` counts unequal positions within the common length. `appended` and `removed` account for extra bytes at the end of the longer input.
- `changed` is the sum of those three counts. Adjacent changes form a single range, including when a modified byte borders the extra tail.
- `rangeCount` counts all ranges. Only the first 256 appear in `ranges`. When `truncated` is true, the counts and hashes still cover the entire input.

## Preview bytes

Send a `hex` string to `view`. Each row shows up to 16 bytes. The ASCII column displays bytes from 32 through 126 as characters and replaces each other byte with a period.

```json
{
  "size": 5,
  "offset": 0,
  "length": 5,
  "truncated": false,
  "rows": [{"offset":0,"hex":"2a 00 01 4f 4b","ascii":"*..OK"}]
}
```

The default offset is 0 and the default length is 256. You can request up to 4096 bytes at a time. A request that reaches past the end returns only the remaining bytes. Starting exactly at the end returns no rows. Starting beyond the end is an error.

The first row begins at the requested offset, even if that offset is between 16-byte boundaries. When `truncated` is true, advance by the returned `length` to read the next page. Use a positive length for paging.

## Decode the record

Pass `hex`, `endian` and a `fields` array to `decode`. The `values` object holds the decoded fields. The `preview` array carries their paths, absolute byte offsets and display priorities.

| Type | Length in bytes | Result |
| --- | --- | --- |
| `u8`, `u16`, `u32`, `u64` | 1, 2, 4, 8 | Unsigned integer |
| `i8`, `i16`, `i32`, `i64` | 1, 2, 4, 8 | Signed two's-complement integer |
| `f32`, `f64` | 4, 8 | Finite IEEE 754 number |
| `bool` | 1 | `00` gives false and `01` gives true |
| `utf8` | Explicit positive `length` | Strict UTF-8, preserving embedded zero bytes |
| `bytes` | Explicit positive `length` | Lowercase hex with spaces between bytes |
| `binary` | Explicit positive `length` | Bits in file order, highest bit of each byte first |
| `struct` | Child `fields` array | Nested data with offsets relative to the structure start |

Set `endian` to `little` or `big`. Byte order affects numeric fields. Consumers that store every JSON number as a double may lose precision on large 64-bit integers.

Use 1 to 256 fields per call. Names must be unique, case-sensitive, nonblank and at most 128 UTF-8 bytes long, with no control characters. All fields require a nonnegative integer offset. Omit `length` for fixed-width types. Overlapping fields are allowed, and their lengths each count toward the total read budget of 1 MiB.

A single invalid field fails the whole request. Common causes include an offset plus length beyond the supplied bytes, arithmetic overflow, duplicate names, a partial UTF-8 character, a Boolean byte other than `00` or `01`, NaN or infinity. Field indexes in errors start at zero.
