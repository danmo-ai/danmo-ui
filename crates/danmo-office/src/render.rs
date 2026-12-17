//! Per-page raster export: Word pages, slides and PDF pages as PNG.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use danmo_pdf::PdfDocument;
use danmo_slides::Presentation;
use danmo_word::WordDocument;

use crate::{atomic_write, OfficeDocument, OfficeError};

/// One rendered page, encoded as PNG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

impl RenderedImage {
    /// Explicit host export to a file.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), OfficeError> {
        atomic_write(path.as_ref(), &self.png)
    }
}

/// How to rasterize: `scale` for Word and Slides (1.0 is the document's own
/// size), `width` for PDF target pixels (default 1024).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    pub scale: f32,
    pub width: Option<f32>,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            width: None,
        }
    }
}

impl RenderOptions {
    pub fn scale(scale: f32) -> Self {
        Self { scale, width: None }
    }

    pub fn width(width: f32) -> Self {
        Self {
            scale: 1.0,
            width: Some(width),
        }
    }
}

pub fn render_word_page(
    document: &WordDocument,
    page: usize,
    scale: f32,
) -> Result<RenderedImage, OfficeError> {
    let (rgba, width, height) = document
        .render_page(page, scale)
        .map_err(|error| OfficeError::Engine(error.0))?;
    encode_png(rgba, width, height)
}

pub fn render_slide(
    presentation: &Presentation,
    slide: usize,
    scale: f32,
) -> Result<RenderedImage, OfficeError> {
    let (rgba, width, height) = presentation
        .render_slide(slide, scale)
        .map_err(|error| OfficeError::Engine(error.0))?;
    encode_png(rgba, width, height)
}

pub fn render_pdf_page(
    document: &PdfDocument,
    page: usize,
    target_width: f32,
) -> Result<RenderedImage, OfficeError> {
    let rendered = document
        .render_page(page, target_width)
        .map_err(|error| OfficeError::Engine(error.to_string()))?;
    encode_png(rendered.rgba, rendered.width, rendered.height)
}

/// Rasterize one page of any pageable family. Workbooks have no headless
/// rasterizer and are refused plainly.
pub fn render_page(
    document: &OfficeDocument,
    page: usize,
    options: RenderOptions,
) -> Result<RenderedImage, OfficeError> {
    match document {
        OfficeDocument::Word(word) => render_word_page(word, page, options.scale),
        OfficeDocument::Slides(presentation) => render_slide(presentation, page, options.scale),
        OfficeDocument::Pdf(pdf) => render_pdf_page(pdf, page, options.width.unwrap_or(1024.0)),
        OfficeDocument::Sheet(_) => Err(OfficeError::unsupported_operation(
            "表格没有无头渲染器，无法导出图片",
        )),
    }
}

/// Export every page as `page-001.png`, `page-002.png`, … into `dir`,
/// creating it if needed. Returns the written paths in page order.
pub fn export_pages(
    document: &OfficeDocument,
    dir: impl AsRef<Path>,
    options: RenderOptions,
) -> Result<Vec<PathBuf>, OfficeError> {
    let count = document
        .page_count()
        .ok_or_else(|| OfficeError::unsupported_operation("表格没有可导出的页面"))?;
    let dir = dir.as_ref();
    std::fs::create_dir_all(dir)
        .map_err(|error| OfficeError::Io(format!("无法创建 {}：{error}", dir.display())))?;
    let mut paths = Vec::with_capacity(count);
    for page in 0..count {
        let image = render_page(document, page, options)?;
        let path = dir.join(format!("page-{:03}.png", page + 1));
        image.save(&path)?;
        paths.push(path);
    }
    Ok(paths)
}

fn encode_png(rgba: Vec<u8>, width: u32, height: u32) -> Result<RenderedImage, OfficeError> {
    let image = image::RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| OfficeError::Engine("渲染像素与尺寸不符".to_owned()))?;
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| OfficeError::Engine(error.to_string()))?;
    Ok(RenderedImage { width, height, png })
}
