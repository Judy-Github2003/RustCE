//! Interchange for flat, inert group names. Other table constructs are refused.
use quick_xml::{
    Reader,
    escape::{escape, unescape},
    events::Event,
};
use serde::Deserialize;
use serde_json::{Value, json};

const START: &str = r#"CheatTable CheatEngineTableVersion="45""#;
const MAX_XML: usize = 1_048_576;
const FORMAT: &str = "expected a flat v45 group-only label table";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Out {
    labels: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct In {
    xml: String,
}

fn validate(name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || name.len() > 512
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}'))
    {
        return Err(
            "expected nonblank labels of at most 512 UTF-8 bytes without control characters".into(),
        );
    }
    Ok(())
}

pub fn export(input: Value) -> Result<Value, String> {
    let Out { labels } = serde_json::from_value(input).map_err(|_| "provide a labels array")?;
    if !(1..=256).contains(&labels.len()) {
        return Err("expected 1..256 labels".into());
    }
    let mut xml =
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{START}>\n<CheatEntries>\n");
    for (pos, text) in labels.iter().enumerate() {
        validate(text)?;
        xml.push_str(&format!("<CheatEntry><ID>{}</ID><Description>\"{}\"</Description><GroupHeader>1</GroupHeader></CheatEntry>\n",pos+1,escape(text.as_str())));
    }
    xml.push_str("</CheatEntries>\n<UserdefinedSymbols/>\n</CheatTable>\n");
    Ok(json!({"xml":xml}))
}

fn raw(r: &mut Reader<&[u8]>, tag: &str) -> Option<String> {
    match r.read_event().ok()? {
        Event::Start(el) if &*el == tag => {
            let text = r.read_text(el.name()).ok()?;
            if text.contains('<') || text.contains("]]>") {
                return None;
            }
            Some(unescape(&text).ok()?.into_owned())
        }
        _ => None,
    }
}

fn read_table(doc: &str) -> Option<Vec<String>> {
    let mut r = Reader::from_str(doc.strip_prefix('\u{feff}').unwrap_or(doc));
    r.config_mut().trim_text(true);
    let mut root = r.read_event().ok()?;
    if let Event::Decl(d) = root {
        if !matches!(
            &*d,
            r#"xml version="1.0" encoding="UTF-8""#
                | r#"xml version="1.0" encoding="utf-8""#
                | r#"xml version="1.0""#
        ) {
            return None;
        }
        root = r.read_event().ok()?;
    }
    if !matches!(root,Event::Start(s) if &*s==START) {
        return None;
    }
    if !matches!(r.read_event().ok()?,Event::Start(s) if &*s=="CheatEntries") {
        return None;
    }
    let mut ids = std::collections::BTreeSet::new();
    let mut labels = vec![];
    loop {
        match r.read_event().ok()? {
            Event::End(s) if &*s == "CheatEntries" && !labels.is_empty() => break,
            Event::Start(s) if &*s == "CheatEntry" && labels.len() < 256 => {}
            _ => return None,
        }
        let id = raw(&mut r, "ID")?.parse::<u32>().ok()?;
        if !ids.insert(id) {
            return None;
        }
        let name = raw(&mut r, "Description")?;
        let text = name.strip_prefix('"')?.strip_suffix('"')?;
        validate(text).ok()?;
        labels.push(text.to_owned());
        if raw(&mut r, "GroupHeader")? != "1"
            || !matches!(r.read_event().ok()?,Event::End(s) if &*s=="CheatEntry")
        {
            return None;
        }
    }
    let mut end = r.read_event().ok()?;
    if matches!(&end,Event::Empty(s) if &**s=="UserdefinedSymbols") {
        end = r.read_event().ok()?;
    }
    if !matches!(end,Event::End(s) if &*s=="CheatTable")
        || !matches!(r.read_event().ok()?, Event::Eof)
    {
        return None;
    }
    Some(labels)
}

pub fn import(input: Value) -> Result<Value, String> {
    let In { xml } = serde_json::from_value(input).map_err(|_| FORMAT)?;
    if xml.len() > MAX_XML {
        return Err("table exceeds 1 MiB".into());
    }
    let labels = read_table(&xml).ok_or(FORMAT)?;
    Ok(json!({"labels":labels,"version":45}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_and_xml() {
        let set = json!(["数量", "A&B <data> \"quote\"", "x + y"]);
        let xml = export(json!({"labels":set})).unwrap();
        assert_eq!(import(xml).unwrap()["labels"], set);
    }
    #[test]
    fn refuses_active_content_and_extra_documents() {
        let xml = export(json!({"labels":["one","two"]})).unwrap()["xml"]
            .as_str()
            .unwrap()
            .to_owned();
        for example in [
            xml.repeat(2),
            xml.replace("<ID>2", "<ID>1"),
            xml.replace("one", "<nested/>"),
            xml.replace("<UserdefinedSymbols/>", "<LuaScript/>"),
            xml.replace("one", "&foreign;"),
            format!("<!DOCTYPE other>{xml}"),
        ] {
            assert!(import(json!({"xml":example})).is_err());
        }
    }
}
