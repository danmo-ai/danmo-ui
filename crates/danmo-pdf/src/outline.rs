//! PDF document outline (bookmarks) with resolved page targets.

use std::collections::HashSet;

use hayro::hayro_syntax::object::{
    Array, Dict, MaybeRef, Name, ObjRef, Object, String as PdfString,
};
use hayro::hayro_syntax::Pdf;

use crate::links::destination_page;
use crate::text_actual::decode_pdf_text;

/// One bookmark in the document outline. Children follow the PDF's nesting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfOutlineItem {
    pub title: String,
    pub page: Option<usize>,
    pub children: Vec<PdfOutlineItem>,
}

const MAX_ITEMS: usize = 2048;
const MAX_DEPTH: usize = 16;

pub(crate) fn extract_outline(pdf: &Pdf) -> Vec<PdfOutlineItem> {
    let Some(root) = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id()) else {
        return Vec::new();
    };
    let Some(outlines) = root.get::<Dict<'_>>(b"Outlines") else {
        return Vec::new();
    };
    let Some(first) = ref_entry(&outlines, b"First") else {
        return Vec::new();
    };
    let mut visited = HashSet::new();
    let mut count = 0usize;
    collect_chain(pdf, first, 0, &mut visited, &mut count)
}

fn ref_entry(dict: &Dict<'_>, key: &[u8]) -> Option<ObjRef> {
    match dict.get_raw::<Object<'_>>(key)? {
        MaybeRef::Ref(id) => Some(id),
        MaybeRef::NotRef(_) => None,
    }
}

fn collect_chain(
    pdf: &Pdf,
    start: ObjRef,
    depth: usize,
    visited: &mut HashSet<ObjRef>,
    count: &mut usize,
) -> Vec<PdfOutlineItem> {
    if depth > MAX_DEPTH {
        return Vec::new();
    }
    let mut items = Vec::new();
    let mut next = Some(start);
    while let Some(id) = next {
        if *count >= MAX_ITEMS || !visited.insert(id) {
            break;
        }
        let Some(dict) = pdf.xref().get::<Dict<'_>>(id.into()) else {
            break;
        };
        *count += 1;
        let title = dict
            .get::<PdfString<'_>>(b"Title")
            .map(|title| decode_pdf_text(title.as_bytes()).trim().to_owned())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "未命名书签".to_owned());
        let page = outline_page(pdf, &dict);
        let children = ref_entry(&dict, b"First")
            .map(|first| collect_chain(pdf, first, depth + 1, visited, count))
            .unwrap_or_default();
        items.push(PdfOutlineItem {
            title,
            page,
            children,
        });
        next = ref_entry(&dict, b"Next");
    }
    items
}

fn outline_page(pdf: &Pdf, item: &Dict<'_>) -> Option<usize> {
    if let Some(dest) = item.get::<Object<'_>>(b"Dest") {
        if let Some(page) = destination_page(pdf, &dest) {
            return Some(page);
        }
    }
    let action = item.get::<Dict<'_>>(b"A")?;
    if action.get::<Name<'_>>(b"S").as_deref() != Some(b"GoTo") {
        return None;
    }
    let dest = action.get::<Object<'_>>(b"D")?;
    destination_page(pdf, &dest)
}

/// Resolves a named destination from the catalog's `/Dests` dictionary or the
/// `/Names` name tree.
pub(crate) fn named_destination(pdf: &Pdf, key: &[u8]) -> Option<usize> {
    let root = pdf.xref().get::<Dict<'_>>(pdf.xref().root_id())?;
    if let Some(dests) = root.get::<Dict<'_>>(b"Dests") {
        if let Some(dest) = dests.get::<Object<'_>>(key) {
            if let Some(page) = destination_page(pdf, &dest) {
                return Some(page);
            }
        }
    }
    let names = root.get::<Dict<'_>>(b"Names")?;
    let dests = names.get::<Dict<'_>>(b"Dests")?;
    let mut visited = HashSet::new();
    find_in_name_tree(pdf, &dests, key, &mut visited)
}

fn find_in_name_tree(
    pdf: &Pdf,
    tree: &Dict<'_>,
    key: &[u8],
    visited: &mut HashSet<ObjRef>,
) -> Option<usize> {
    if let Some(id) = tree.obj_id() {
        if !visited.insert(id.into()) {
            return None;
        }
    }
    if let Some(names) = tree.get::<Array<'_>>(b"Names") {
        let mut iter = names.iter::<Object<'_>>();
        while let Some(name) = iter.next() {
            let Some(value) = iter.next() else {
                break;
            };
            let matched = match &name {
                Object::String(string) => string.as_bytes() == key,
                Object::Name(name) => name.as_ref() == key,
                _ => false,
            };
            if matched {
                if let Some(page) = destination_page(pdf, &value) {
                    return Some(page);
                }
            }
        }
    }
    if let Some(kids) = tree.get::<Array<'_>>(b"Kids") {
        for kid in kids.iter::<Dict<'_>>() {
            if let Some(page) = find_in_name_tree(pdf, &kid, key, visited) {
                return Some(page);
            }
        }
    }
    None
}
