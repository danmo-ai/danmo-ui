//! PDF link annotations (URI actions) exposed as page-space rectangles.

use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_syntax::object::{Array, Dict, Name, Object};
use hayro::hayro_syntax::Pdf;

use crate::outline::named_destination;
use hayro::kurbo::Point;

use crate::text_actual::decode_pdf_text;

/// What clicking a link annotation does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdfLinkTarget {
    Url(String),
    Page(usize),
}

/// One link annotation on a page, in page view coordinates
/// (points, origin top-left, y down).
#[derive(Clone, Debug, PartialEq)]
pub struct PdfLink {
    pub rect: [f32; 4],
    pub target: PdfLinkTarget,
}

pub(crate) fn extract_page_links(
    pdf: &Pdf,
    page_index: usize,
    width: f32,
    height: f32,
) -> Vec<PdfLink> {
    let Some(page) = pdf.pages().get(page_index) else {
        return Vec::new();
    };
    let Some(annots) = page.raw().get::<Array<'_>>(b"Annots") else {
        return Vec::new();
    };
    let transform = page.initial_transform(true).to_kurbo();
    let mut links = Vec::new();
    for annot in annots.filter_iter::<Dict<'_>>() {
        if annot
            .get::<Name<'_>>(b"Subtype")
            .is_none_or(|subtype| subtype.as_ref() != b"Link")
        {
            continue;
        }
        let Some(rect_values) = annot.get::<Array<'_>>(b"Rect").map(|rect| {
            rect.iter::<hayro::hayro_syntax::object::Number>()
                .map(|value| value.as_f64())
                .collect::<Vec<_>>()
        }) else {
            continue;
        };
        if rect_values.len() != 4 {
            continue;
        }
        let (x0, y0, x1, y1) = (
            rect_values[0].min(rect_values[2]),
            rect_values[1].min(rect_values[3]),
            rect_values[0].max(rect_values[2]),
            rect_values[1].max(rect_values[3]),
        );
        let a = transform * Point::new(x0, y0);
        let b = transform * Point::new(x1, y1);
        let left = a.x.min(b.x).clamp(0.0, f64::from(width));
        let right = a.x.max(b.x).clamp(0.0, f64::from(width));
        let top = a.y.min(b.y).clamp(0.0, f64::from(height));
        let bottom = a.y.max(b.y).clamp(0.0, f64::from(height));
        if right - left < 0.5 || bottom - top < 0.5 {
            continue;
        }
        let target = if let Some(action) = annot.get::<Dict<'_>>(b"A") {
            match action.get::<Name<'_>>(b"S").as_deref() {
                Some(b"URI") => action
                    .get::<hayro::hayro_syntax::object::String<'_>>(b"URI")
                    .map(|uri| decode_pdf_text(uri.as_bytes()))
                    .map(|url| url.trim().to_owned())
                    .filter(|url| {
                        url.starts_with("http://")
                            || url.starts_with("https://")
                            || url.starts_with("mailto:")
                    })
                    .map(PdfLinkTarget::Url),
                Some(b"GoTo") => action
                    .get::<Object<'_>>(b"D")
                    .and_then(|dest| destination_page(pdf, &dest))
                    .map(PdfLinkTarget::Page),
                _ => None,
            }
        } else {
            annot
                .get::<Object<'_>>(b"Dest")
                .and_then(|dest| destination_page(pdf, &dest))
                .map(PdfLinkTarget::Page)
        };
        let Some(target) = target else {
            continue;
        };
        links.push(PdfLink {
            rect: [left as f32, top as f32, right as f32, bottom as f32],
            target,
        });
    }
    links
}

/// Resolve a PDF destination object (explicit array, action dict, or named
/// destination) to a zero-based page index.
pub(crate) fn destination_page(pdf: &Pdf, destination: &Object<'_>) -> Option<usize> {
    match destination {
        Object::Array(array) => match array.iter::<Object<'_>>().next()? {
            Object::Dict(page) => {
                let id = page.obj_id()?;
                pdf.pages()
                    .iter()
                    .position(|page| page.raw().obj_id() == Some(id))
            }
            Object::Number(number) => {
                let index = number.as_i64();
                (index >= 0 && (index as usize) < pdf.pages().len()).then_some(index as usize)
            }
            Object::String(name) => named_destination(pdf, name.as_bytes()),
            Object::Name(name) => named_destination(pdf, name.as_ref()),
            _ => None,
        },
        Object::Dict(dict) => dict
            .get::<Object<'_>>(b"D")
            .and_then(|inner| destination_page(pdf, &inner)),
        Object::String(name) => named_destination(pdf, name.as_bytes()),
        Object::Name(name) => named_destination(pdf, name.as_ref()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_plain_and_utf16_uri_strings() {
        assert_eq!(
            decode_pdf_text(b"https://example.com"),
            "https://example.com"
        );
        let utf16 = [0xFE, 0xFF, 0x00, b'h', 0x00, b'i'];
        assert_eq!(decode_pdf_text(&utf16), "hi");
    }
}
