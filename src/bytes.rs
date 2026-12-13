//! Bounded operations on byte strings supplied directly by the caller.

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

const MAX_BYTES: usize = 1 << 20;
const MAX_RANGES: usize = 256;
const MAX_VIEW: usize = 4096;
const MAX_FIELDS: usize = 256;
const ROW_BYTES: usize = 16;

fn parse_hex(text: &str) -> Result<Vec<u8>, String> {
    if text.len() > MAX_BYTES * 4 {
        return Err("Hex text exceeds 4 MiB including whitespace".into());
    }
    let mut out = Vec::with_capacity((text.len() / 2).min(MAX_BYTES));
    let mut high = None;
    for (i, b) in text.bytes().enumerate() {
        let digit = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            b' ' | b'\t'..=b'\r' if high.is_none() => continue,
            _ => return Err(format!("Invalid hex input at text byte {i}")),
        };
        if let Some(first) = high.take() {
            if out.len() == MAX_BYTES {
                return Err("Decoded input exceeds 1 MiB".into());
            }
            out.push(first | digit);
        } else {
            high = Some(digit << 4);
        }
    }
    if high.is_some() {
        return Err("A hex byte must have two digits".into());
    }
    Ok(out)
}

fn render_hex(data: &[u8], spaces: bool) -> String {
    const DIGITS: &[u8] = b"0123456789abcdef";
    let mut text = String::with_capacity(data.len() * if spaces { 3 } else { 2 });
    for &b in data {
        if spaces && !text.is_empty() {
            text.push(' ');
        }
        text.push(DIGITS[usize::from(b >> 4)] as char);
        text.push(DIGITS[usize::from(b & 15)] as char);
    }
    text
}

fn sha256(data: &[u8]) -> String {
    render_hex(&Sha256::digest(data), false)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Comparison {
    before: String,
    after: String,
}

/// Compare equal byte offsets, coalescing adjacent differences into ranges.
pub fn diff(input: Value) -> Result<Value, String> {
    let Comparison { before, after } =
        parse_object(input, "Expected hex strings before and after")?;
    let before = parse_hex(&before).map_err(|e| format!("before: {e}"))?;
    let after = parse_hex(&after).map_err(|e| format!("after: {e}"))?;
    let limit = before.len().max(after.len());
    let mut ranges = Vec::new();
    let (mut index, mut changed, mut range_count) = (0usize, 0usize, 0usize);
    while index < limit {
        if before.get(index) == after.get(index) {
            index += 1;
            continue;
        }
        let offset = index;
        while index < limit && before.get(index) != after.get(index) {
            index += 1;
        }
        let length = index - offset;
        changed += length;
        range_count += 1;
        if ranges.len() < MAX_RANGES {
            ranges.push(json!({"offset": offset, "length": length}));
        }
    }
    let appended = after.len().saturating_sub(before.len());
    let removed = before.len().saturating_sub(after.len());
    Ok(json!({
        "beforeSize": before.len(), "afterSize": after.len(),
        "beforeHash": sha256(&before), "afterHash": sha256(&after),
        "changed": changed, "modified": changed - appended - removed,
        "appended": appended, "removed": removed,
        "ranges": ranges, "rangeCount": range_count, "truncated": range_count > MAX_RANGES
    }))
}

fn parse_object<T: serde::de::DeserializeOwned>(input: Value, message: &str) -> Result<T, String> {
    // Serde also accepts positional arrays for structs. This interface accepts objects only.
    if !input.is_object() {
        return Err(message.to_owned());
    }
    serde_json::from_value(input).map_err(|_| message.to_owned())
}

fn default_length() -> usize {
    256
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    hex: String,
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_length")]
    length: usize,
}

/// Render up to 4096 bytes in rows starting at the requested byte offset.
pub fn view(input: Value) -> Result<Value, String> {
    let View {
        hex,
        offset,
        length,
    } = parse_object(
        input,
        "Expected hex and optional nonnegative integer offset and length",
    )?;
    if length > MAX_VIEW {
        return Err("View length exceeds 4096 bytes".into());
    }
    let data = parse_hex(&hex)?;
    let rest = data.get(offset..).ok_or("Offset exceeds input size")?;
    let slice = &rest[..length.min(rest.len())];
    let rows: Vec<_> = slice
        .chunks(ROW_BYTES)
        .enumerate()
        .map(|(i, row)| {
            let ascii: String = row
                .iter()
                .map(|&b| {
                    if (32..=126).contains(&b) {
                        b as char
                    } else {
                        '.'
                    }
                })
                .collect();
            json!({"offset": offset + i * ROW_BYTES, "hex": render_hex(row, true), "ascii": ascii})
        })
        .collect();
    Ok(json!({
        "size": data.len(), "offset": offset, "length": slice.len(),
        "truncated": slice.len() < rest.len(), "rows": rows
    }))
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Endian {
    Little,
    Big,
}

#[derive(Clone, Copy, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Bool,
    Bytes,
    Utf8,
    Binary,
    Struct,
}

impl Kind {
    fn width(self, length: Option<usize>) -> Result<usize, &'static str> {
        let width = match self {
            Self::U8 | Self::I8 | Self::Bool => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::U64 | Self::I64 | Self::F64 => 8,
            Self::Struct => return Err("a structure requires children"),
            Self::Bytes | Self::Utf8 | Self::Binary => {
                return length
                    .filter(|&n| n > 0)
                    .ok_or("Expected a positive byte length");
            }
        };
        if length.is_some() {
            return Err("Only bytes, binary and utf8 accept length");
        }
        Ok(width)
    }

    fn read(self, bytes: &[u8], endian: Endian) -> Result<Value, &'static str> {
        macro_rules! number {
            ($ty:ty) => {{
                let array = bytes.try_into().map_err(|_| "Invalid field width")?;
                match endian {
                    Endian::Little => <$ty>::from_le_bytes(array),
                    Endian::Big => <$ty>::from_be_bytes(array),
                }
            }};
        }
        let value = match self {
            Self::U8 => json!(number!(u8)),
            Self::U16 => json!(number!(u16)),
            Self::U32 => json!(number!(u32)),
            Self::U64 => json!(number!(u64)),
            Self::I8 => json!(number!(i8)),
            Self::I16 => json!(number!(i16)),
            Self::I32 => json!(number!(i32)),
            Self::I64 => json!(number!(i64)),
            Self::F32 => finite(f64::from(number!(f32)))?,
            Self::F64 => finite(number!(f64))?,
            Self::Bool => match bytes {
                [0] => Value::Bool(false),
                [1] => Value::Bool(true),
                _ => return Err("Boolean requires 00 or 01"),
            },
            Self::Bytes => Value::String(render_hex(bytes, true)),
            Self::Struct => return Err("unexpected nested layout"),
            Self::Binary => {
                use std::fmt::Write;
                let mut s = String::with_capacity(bytes.len() * 8);
                for byte in bytes {
                    write!(&mut s, "{byte:08b}").map_err(|_| "formatting failed")?;
                }
                Value::String(s)
            }
            Self::Utf8 => Value::String(
                std::str::from_utf8(bytes)
                    .map_err(|_| "Invalid UTF-8")?
                    .to_owned(),
            ),
        };
        Ok(value)
    }
}

fn finite(value: f64) -> Result<Value, &'static str> {
    serde_json::Number::from_f64(value)
        .map(Value::Number)
        .ok_or("Nonfinite float")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    hex: String,
    endian: Endian,
    offset: usize,
}

/// Decode interpretations independently so a truncated tail does not hide valid narrow values.
pub fn inspect(input: Value) -> Result<Value, String> {
    let Selection {
        hex,
        endian,
        offset,
    } = parse_object(input, "expected hex, endian and offset")?;
    let bytes = parse_hex(&hex)?;
    let tail = bytes
        .get(offset..)
        .filter(|s| !s.is_empty())
        .ok_or("select a byte within the input")?;
    let mut values = Map::new();
    let mut unavailable = Map::new();
    for kind in [
        Kind::U8,
        Kind::I8,
        Kind::U16,
        Kind::I16,
        Kind::U32,
        Kind::I32,
        Kind::U64,
        Kind::I64,
        Kind::F32,
        Kind::F64,
        Kind::Bool,
    ] {
        let name = match kind {
            Kind::U8 => "u8",
            Kind::I8 => "i8",
            Kind::U16 => "u16",
            Kind::I16 => "i16",
            Kind::U32 => "u32",
            Kind::I32 => "i32",
            Kind::U64 => "u64",
            Kind::I64 => "i64",
            Kind::F32 => "f32",
            Kind::F64 => "f64",
            Kind::Bool => "bool",
            _ => unreachable!(),
        };
        let width = kind.width(None)?;
        match tail
            .get(..width)
            .ok_or("too few bytes")
            .and_then(|data| kind.read(data, endian))
        {
            Ok(value) => {
                values.insert(name.into(), value);
            }
            Err(reason) => {
                unavailable.insert(name.into(), json!(reason));
            }
        }
    }
    Ok(
        json!({"offset":offset,"values":values,"unavailable":unavailable,"bits":format!("{:08b}",tail[0])}),
    )
}

// Omission is allowed, explicit JSON null is not.
fn supplied_length<'de, D: Deserializer<'de>>(d: D) -> Result<Option<usize>, D::Error> {
    usize::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    name: String,
    offset: usize,
    #[serde(rename = "type")]
    kind: Kind,
    #[serde(default, deserialize_with = "supplied_length")]
    length: Option<usize>,
    #[serde(default)]
    priority: u8,
    #[serde(default)]
    fields: Option<Vec<Value>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    hex: String,
    endian: Endian,
    fields: Vec<Value>,
}

/// Decode fixed offsets. Overlapping fields share a budget of 1 MiB of reads.
pub fn decode(input: Value) -> Result<Value, String> {
    let Record {
        hex,
        endian,
        fields,
    } = parse_object(
        input,
        "Expected hex, endian (little or big) and an array of fields",
    )?;
    if !(1..=MAX_FIELDS).contains(&fields.len()) {
        return Err("Expected 1 to 256 fields".into());
    }
    let data = parse_hex(&hex)?;
    let mut cursor = Decoder {
        data: &data,
        endian,
        remaining: MAX_FIELDS,
        budget: MAX_BYTES,
        preview: Vec::new(),
    };
    let values = cursor.group(fields, 0, 0, &mut vec![])?;
    cursor
        .preview
        .sort_by_key(|entry| std::cmp::Reverse(entry["priority"].as_u64().unwrap_or(0)));
    Ok(json!({"size":data.len(),"values":values,"preview":cursor.preview}))
}

struct Decoder<'a> {
    data: &'a [u8],
    endian: Endian,
    remaining: usize,
    budget: usize,
    preview: Vec<Value>,
}

impl Decoder<'_> {
    fn group(
        &mut self,
        fields: Vec<Value>,
        base: usize,
        priority: u8,
        path: &mut Vec<String>,
    ) -> Result<Map<String, Value>, String> {
        if path.len() >= 8 || fields.is_empty() {
            return Err("expected a non-empty layout of depth at most 8".into());
        }
        self.remaining = self
            .remaining
            .checked_sub(fields.len())
            .ok_or("more than 256 fields in the layout")?;
        let mut values = Map::new();
        for (i, spec) in fields.into_iter().enumerate() {
            if spec.get("fields").is_some_and(Value::is_null) {
                return Err("fields must be an array".into());
            }
            let field: Field =
                parse_object(spec, &format!("Invalid field definition at index {i}"))?;
            let name = field.name;
            if name.trim().is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
                return Err(format!("Invalid field name at index {i}"));
            }
            if values.contains_key(&name) {
                return Err(format!("Duplicate field name at index {i}"));
            }
            let offset = base.checked_add(field.offset).ok_or("offset overflow")?;
            let rank = priority.max(field.priority);
            path.push(name.clone());
            if let Kind::Struct = field.kind {
                if field.length.is_some() {
                    return Err("struct uses relative child offsets, not length".into());
                }
                let children = field.fields.ok_or("missing child fields")?;
                let obj = self.group(children, offset, rank, path)?;
                path.pop();
                values.insert(name, Value::Object(obj));
                continue;
            }
            if field.fields.is_some() {
                return Err("only struct supports child fields".into());
            }
            let width = field
                .kind
                .width(field.length)
                .map_err(|e| format!("Field {i}: {e}"))?;
            let end = offset
                .checked_add(width)
                .ok_or_else(|| format!("Field {i}: offset overflow"))?;
            let slice = self
                .data
                .get(offset..end)
                .ok_or_else(|| format!("Field {i}: outside input"))?;
            self.budget = self
                .budget
                .checked_sub(width)
                .ok_or("Field reads exceed 1 MiB")?;
            let value = field
                .kind
                .read(slice, self.endian)
                .map_err(|e| format!("Field {i}: {e}"))?;
            self.preview.push(json!({"path":path,"offset":offset,"length":width,"type":field.kind,"priority":rank}));
            path.pop();
            values.insert(name, value);
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(hex: &str, endian: &str, fields: Value) -> Result<Value, String> {
        decode(json!({"hex": hex, "endian": endian, "fields": fields})).map(|v| v["values"].clone())
    }

    fn single(hex: &str, endian: &str, kind: &str) -> Result<Value, String> {
        record(hex, endian, json!([{"name":"n","offset":0,"type":kind}])).map(|v| v["n"].clone())
    }

    #[test]
    fn normalizes_hex_without_changing_the_hashed_bytes() {
        let v = diff(json!({"before":"\t6162 63\n","after":"61 62 63"})).unwrap();
        assert_eq!(
            v["beforeHash"],
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(v["afterHash"], v["beforeHash"]);
        assert_eq!(v["changed"], 0);
        assert_eq!(v["ranges"], json!([]));
        assert_eq!(v["truncated"], false);
        assert_eq!(parse_hex("0a FF bB").unwrap(), [10, 255, 187]);
        for bad in ["f", "0x01", "f f", "00,01", "gg", "é", "00\u{a0}01"] {
            assert!(parse_hex(bad).is_err());
        }
    }

    #[test]
    fn compares_offsets_and_merges_a_differing_tail() {
        let a = "00 01 02 03 04 05 06 07";
        let b = "00 aa bb 03 04 05 06 07";
        let v = diff(json!({"before":a,"after":b})).unwrap();
        assert_eq!(v["changed"], 2);
        assert_eq!(v["beforeSize"], 8);
        assert_eq!(v["afterSize"], 8);
        assert_eq!(v["ranges"], json!([{"offset":1,"length":2}]));
        let v = diff(json!({"before":"ff 02 05","after":"00 02 04 00 00"})).unwrap();
        assert_eq!(
            v["ranges"],
            json!([{"offset":0,"length":1},{"offset":2,"length":3}])
        );
        assert_eq!(v["changed"], 4);
        assert_eq!(v["modified"], 2);
        assert_eq!(v["appended"], 2);
        assert_eq!(v["removed"], 0);
        let v = diff(json!({"before":"00 01","after":""})).unwrap();
        assert_eq!(v["changed"], 2);
        assert_eq!(v["removed"], 2);
        assert_eq!(v["ranges"], json!([{"offset":0,"length":2}]));
        assert_eq!(diff(json!({"before":"","after":""})).unwrap()["changed"], 0);
    }

    #[test]
    fn range_cap_does_not_clip_totals() {
        for n in [MAX_RANGES, MAX_RANGES + 1] {
            let v = diff(json!({"before":"0000".repeat(n),"after":"00ff".repeat(n)})).unwrap();
            assert_eq!(v["changed"], n);
            assert_eq!(v["rangeCount"], n);
            assert_eq!(v["ranges"].as_array().unwrap().len(), MAX_RANGES);
            assert_eq!(v["truncated"], n > MAX_RANGES);
        }
    }

    #[test]
    fn preview_is_relative_to_offset_and_keeps_ascii_spaces() {
        let bytes = "ff 20 41 7e 7f 80 00 01 02 03 04 05 06 07 08 09 aa 62";
        let v = view(json!({"hex":bytes,"offset":1})).unwrap();
        assert_eq!(
            v["rows"],
            json!([
                {"offset":1,"hex":"20 41 7e 7f 80 00 01 02 03 04 05 06 07 08 09 aa","ascii":" A~............."},
                {"offset":17,"hex":"62","ascii":"b"}
            ])
        );
        assert_eq!(v["truncated"], false);
        assert_eq!(v["size"], 18);
        let v = view(json!({"hex":"ff".repeat(257)})).unwrap();
        assert_eq!(v["length"], 256);
        assert_eq!(v["truncated"], true);
        assert_eq!(
            view(json!({"hex":"01","offset":1})).unwrap()["rows"],
            json!([])
        );
        assert_eq!(
            view(json!({"hex":"01","length":0})).unwrap()["rows"],
            json!([])
        );
    }

    #[test]
    fn enforces_limits_and_exact_shapes() {
        assert_eq!(parse_hex(&"00".repeat(MAX_BYTES)).unwrap().len(), MAX_BYTES);
        assert!(parse_hex(&"00".repeat(MAX_BYTES + 1)).is_err());
        assert!(parse_hex(&" ".repeat(4 * MAX_BYTES + 1)).is_err());
        assert!(diff(json!(["00", "11"])).is_err());
        assert!(diff(json!({"before":"","after":"","extra":0})).is_err());
        assert!(view(json!({"hex":"","offset":usize::MAX})).is_err());
        assert!(view(json!({"hex":"","length":MAX_VIEW+1})).is_err());
        assert!(view(json!({"hex":"","offset":-1})).is_err());
        assert!(view(json!({"hex":"","length":null})).is_err());
        assert!(decode(json!({"hex":"","fields":[],"endian":"little"})).is_err());
    }

    #[test]
    fn respects_byte_order_and_integer_boundaries() {
        for (kind, hex, expected) in [
            ("u8", "ff", json!(255)),
            ("i8", "80", json!(-128)),
            ("u16", "0102", json!(258)),
            ("i16", "fffe", json!(-2)),
            ("u32", "ffffffff", json!(u32::MAX)),
            ("i32", "80000000", json!(i32::MIN)),
            ("u64", "ffffffffffffffff", json!(u64::MAX)),
            ("i64", "8000000000000000", json!(i64::MIN)),
            ("f32", "3fc00000", json!(1.5)),
            ("f64", "c004000000000000", json!(-2.5)),
            ("bool", "01", json!(true)),
            ("bool", "00", json!(false)),
        ] {
            assert_eq!(single(hex, "big", kind).unwrap(), expected);
            let mut bytes = parse_hex(hex).unwrap();
            bytes.reverse();
            assert_eq!(
                single(&render_hex(&bytes, false), "little", kind).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn decodes_text_and_raw_overlapping_slices() {
        let fields = json!([
            {"name":"Qty","offset":0,"type":"u16"},
            {"name":"raw","offset":2,"type":"bytes","length":3},
            {"name":"label","offset":2,"type":"utf8","length":4}
        ]);
        assert_eq!(
            record("2a 00 e2 82 ac 00", "little", fields).unwrap(),
            json!({"Qty":42,"raw":"e2 82 ac","label":"€\0"})
        );
        let fields = json!([
            {"name":"a","offset":0,"type":"bytes","length":MAX_BYTES/2+1},
            {"name":"b","offset":0,"type":"bytes","length":MAX_BYTES/2+1}
        ]);
        assert!(record(&"00".repeat(MAX_BYTES / 2 + 1), "big", fields).is_err());
    }

    #[test]
    fn rejects_invalid_numbers_and_bad_field_layouts() {
        for (hex, kind) in [
            ("7f800000", "f32"),
            ("7fc00000", "f32"),
            ("fff0000000000000", "f64"),
            ("7ff8000000000001", "f64"),
            ("02", "bool"),
            ("ff", "u16"),
            ("ef", "other"),
        ] {
            assert!(single(hex, "big", kind).is_err());
        }
        assert!(single("ff", "native", "u8").is_err());
        for spec in [
            json!({"name":"x","type":"utf8","offset":0,"length":1}),
            json!({"name":"x","type":"utf8","offset":0}),
            json!({"name":"x","type":"bytes","offset":0,"length":0}),
            json!({"name":"x","type":"bytes","offset":1,"length":usize::MAX}),
            json!({"name":"x","type":"u8","offset":0,"length":null}),
            json!({"name":"x","type":"u8","offset":0,"length":1}),
            json!({"name":"x","type":"u8","offset":0,"extra":"bad"}),
            json!({"name":"  ","type":"u8","offset":0}),
            json!({"name":"x\n","type":"u8","offset":0}),
            json!({"name":"x".repeat(129),"type":"u8","offset":0}),
            json!(["x", 0, "u8"]),
        ] {
            assert!(record("ff", "big", json!([spec])).is_err());
        }
        let field = json!({"name":"x","type":"u8","offset":0});
        assert!(record("01", "big", json!([field, field])).is_err());
        assert!(record("01", "big", Value::Array(vec![field; MAX_FIELDS + 1])).is_err());
    }
}
