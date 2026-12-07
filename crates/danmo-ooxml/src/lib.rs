//! Minimal OOXML package and XML helpers shared by the Word / Sheet / Slides
//! read-only surfaces.
//!
//! The goal is deliberately narrow: open a ZIP package, read a part, and parse
//! relationships. Document semantics live in the individual surface crates.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::escape::unescape;
use quick_xml::events::{BytesStart, BytesText, Event};
use quick_xml::{Reader, XmlVersion};
use zip::ZipArchive;

#[derive(Debug)]
pub enum PackageError {
    Zip(String),
    Io(String),
}

impl std::fmt::Display for PackageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Zip(message) | Self::Io(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for PackageError {}

/// A read-only OOXML ZIP package.
pub struct Package {
    archive: ZipArchive<Cursor<Vec<u8>>>,
    names: Vec<String>,
}

impl Package {
    pub fn open(bytes: Vec<u8>) -> Result<Self, PackageError> {
        let archive = ZipArchive::new(Cursor::new(bytes))
            .map_err(|error| PackageError::Zip(error.to_string()))?;
        let names = archive
            .file_names()
            .filter_map(Result::ok)
            .map(|name| name.into_owned())
            .collect();
        Ok(Self { archive, names })
    }

    pub fn part_names(&self) -> &[String] {
        &self.names
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|part| part == name)
    }

    pub fn read_bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        let actual = self.find_name(name)?;
        let mut file = self.archive.by_name(&actual).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    pub fn read_string(&mut self, name: &str) -> Option<String> {
        self.read_bytes(name)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn find_name(&self, wanted: &str) -> Option<String> {
        if self.names.iter().any(|name| name == wanted) {
            return Some(wanted.to_owned());
        }
        self.names
            .iter()
            .find(|name| name.eq_ignore_ascii_case(wanted))
            .cloned()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relationship {
    pub id: String,
    pub kind: String,
    pub target: String,
}

/// Parse a `.rels` part. Returns an empty list when the XML is malformed.
pub fn parse_relationships(xml: Option<&str>) -> Vec<Relationship> {
    let Some(xml) = xml else {
        return Vec::new();
    };
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut relationships = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element))
                if element.local_name().as_ref() == "Relationship" =>
            {
                let Some(id) = attr(&element, "Id") else {
                    continue;
                };
                let kind = attr(&element, "Type").unwrap_or_default();
                let target = attr(&element, "Target").unwrap_or_default();
                relationships.push(Relationship { id, kind, target });
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    relationships
}

/// Resolve a relationship target against the part that owns the `.rels`.
pub fn resolve_target(base_part: &str, target: &str) -> String {
    if target.starts_with('/') {
        return normalize(target.trim_start_matches('/'));
    }
    let directory = base_part.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
    if directory.is_empty() {
        normalize(target)
    } else {
        normalize(&format!("{directory}/{target}"))
    }
}

fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Read an attribute by local name (namespaces are ignored).
pub fn attr(element: &BytesStart<'_>, name: &str) -> Option<String> {
    for attribute in element.attributes().flatten() {
        if attribute.key.local_name().as_ref() == name {
            return attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|value| value.into_owned());
        }
    }
    None
}

/// Read an attribute by namespace prefix and local name, e.g. `r:id`.
pub fn attr_qualified(element: &BytesStart<'_>, prefix: &str, name: &str) -> Option<String> {
    for attribute in element.attributes().flatten() {
        let matches_prefix = attribute
            .key
            .prefix()
            .map(|value| value.as_ref() == prefix)
            .unwrap_or(false);
        if matches_prefix && attribute.key.local_name().as_ref() == name {
            return attribute
                .normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|value| value.into_owned());
        }
    }
    None
}

/// Read decoded text from a text event.
pub fn text(element: &BytesText<'_>) -> String {
    let raw = element.clone().into_inner();
    unescape(&raw)
        .map(|value| value.into_owned())
        .unwrap_or_else(|_| raw.into_owned())
}

/// Append text carried by a text-like event (text, CDATA or general reference).
/// Returns `true` when the event contributed text.
pub fn append_event_text(target: &mut String, event: &Event<'_>) -> bool {
    match event {
        Event::Text(value) => {
            target.push_str(&text(value));
            true
        }
        Event::CData(value) => {
            target.push_str(value.as_ref());
            true
        }
        Event::GeneralRef(reference) => {
            target.push_str(&decode_reference(reference.as_ref()));
            true
        }
        _ => false,
    }
}

pub fn reference_text(reference: &str) -> String {
    decode_reference(reference)
}

fn decode_reference(reference: &str) -> String {
    match reference {
        "amp" => "&".to_owned(),
        "lt" => "<".to_owned(),
        "gt" => ">".to_owned(),
        "quot" => "\"".to_owned(),
        "apos" => "'".to_owned(),
        _ => {
            if let Some(hex) = reference
                .strip_prefix("#x")
                .or_else(|| reference.strip_prefix("#X"))
            {
                if let Ok(code) = u32::from_str_radix(hex, 16) {
                    if let Some(ch) = char::from_u32(code) {
                        return ch.to_string();
                    }
                }
            }
            if let Some(decimal) = reference.strip_prefix('#') {
                if let Ok(code) = decimal.parse::<u32>() {
                    if let Some(ch) = char::from_u32(code) {
                        return ch.to_string();
                    }
                }
            }
            format!("&{reference};")
        }
    }
}

/// Parse a workbook-style relationship map (rId -> target).
pub fn relationship_map(relationships: &[Relationship]) -> HashMap<String, String> {
    relationships
        .iter()
        .map(|relationship| (relationship.id.clone(), relationship.target.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_targets() {
        assert_eq!(
            resolve_target("word/document.xml", "styles.xml"),
            "word/styles.xml"
        );
        assert_eq!(
            resolve_target("ppt/slides/slide1.xml", "../slideLayouts/slideLayout1.xml"),
            "ppt/slideLayouts/slideLayout1.xml"
        );
        assert_eq!(
            resolve_target("xl/workbook.xml", "/docProps/core.xml"),
            "docProps/core.xml"
        );
    }

    #[test]
    fn parses_relationships() {
        let xml = r#"<Relationships><Relationship Id="rId1" Type="worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;
        let relationships = parse_relationships(Some(xml));
        assert_eq!(relationships.len(), 1);
        assert_eq!(relationships[0].id, "rId1");
        assert_eq!(relationships[0].target, "worksheets/sheet1.xml");
    }

    #[test]
    fn text_and_references_are_decoded() {
        let mut reader = Reader::from_str("<t>a &amp; b &#33; 中文</t>");
        let mut decoded = String::new();
        loop {
            match reader.read_event() {
                Ok(Event::Eof) => break,
                Ok(event) => {
                    append_event_text(&mut decoded, &event);
                }
                Err(error) => panic!("{error}"),
            }
        }
        assert_eq!(decoded, "a & b ! 中文");
    }
}
