//! Read-only Slides (pptx) surface on top of BetterOffice's native PPTX engine.
//!
//! BetterOffice parses the deck and rasterizes slides; this crate keeps slide
//! text for copy and the thumbnail strip, and paints rendered slides as egui
//! textures. Editing and write-back stay out of scope.

use std::collections::HashMap;

use egui::{
    Color32, CornerRadius, RichText, ScrollArea, Sense, TextureHandle, TextureOptions, Vec2,
};

use betteroffice_pptx::{
    EditCtx, PngTarget, Presentation as Deck, PresetShapeDraft, RenderOptions, ShapeDraft,
    ShapeRect, TextParagraphDraft, TextRunDraft, TextStyle,
};

/// Px per English Metric Unit, the unit a deck's geometry uses.
const EMU_PER_PX: f64 = 9525.0;

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ui_core::Icon;
use danmo_ui_egui::{
    menu_item, ribbon_action, ribbon_divider, ribbon_group, ribbon_toggle, theme, Button,
    ControlSize, IconButton, MenuButton,
};

const DEFAULT_ASPECT: f32 = 16.0 / 9.0;

/// Rendered slides (canvas and thumbnails) kept as GPU textures.
const MAX_CACHED_SLIDES: usize = 48;

#[derive(Debug)]
pub struct SlidesError(pub String);

impl std::fmt::Display for SlidesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SlidesError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slide {
    pub index: usize,
    pub title: String,
    pub body: Vec<String>,
}

impl Slide {
    pub fn plain_text(&self) -> String {
        let mut text = String::new();
        if !self.title.is_empty() {
            text.push_str(&self.title);
        }
        for line in &self.body {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(line);
        }
        text
    }
}

/// Bytes and content type of an image the host picks.
pub type ImageSource = (Vec<u8>, String);

type ImagePicker = Box<dyn Fn() -> Option<ImageSource>>;

/// A shape copied for pasting: its preset geometry, rect and resolved fill.
#[derive(Clone)]
pub struct ShapeClip {
    pub geometry: String,
    pub rect: (f32, f32, f32, f32),
    pub fill: Option<String>,
}

/// What a shape's text story looks like, for the toolbar's toggle states.
pub struct StoryFace {
    pub id: String,
    pub style: TextStyle,
    pub length: u32,
    pub alignment: Option<String>,
}

/// A shape as an outline lists it: identity, preset geometry, rect in CSS
/// pixels and its first text story, when it has one.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeSummary {
    pub id: String,
    pub geometry: String,
    pub rect: (f32, f32, f32, f32),
    pub story: Option<(String, String)>,
}

/// A rectangle in CSS pixels as the engine's EMU.
fn shape_rect(rect: (f32, f32, f32, f32)) -> ShapeRect {
    let emu = |px: f32| (f64::from(px) * EMU_PER_PX).round() as i64;
    ShapeRect {
        x: emu(rect.0),
        y: emu(rect.1),
        width: emu(rect.2.max(1.0)),
        height: emu(rect.3.max(1.0)),
    }
}

/// A loaded deck: the engine plus the text view of every slide.
pub struct Presentation {
    pub slides: Vec<Slide>,
    pub title: String,
    engine: Deck,
    snapshot: Option<betteroffice_pptx::DeckSnapshot>,
}

fn build_slides(snapshot: &betteroffice_pptx::DeckSnapshot) -> Vec<Slide> {
    let mut slides = Vec::with_capacity(snapshot.slides.len());
    for (index, slide) in snapshot.slides.iter().enumerate() {
        let mut texts = Vec::new();
        for shape in &slide.shapes {
            for story in &shape.text_stories {
                let text = story.plain_text();
                if !text.trim().is_empty() {
                    texts.push(text);
                }
            }
        }
        let mut title = slide.title.clone().unwrap_or_default();
        if title.trim().is_empty() {
            if let Some(first) = texts.first().cloned() {
                title = first;
                texts.remove(0);
            }
        }
        let mut body: Vec<String> = texts
            .iter()
            .flat_map(|text| text.lines().map(str::trim))
            .filter(|line| !line.is_empty() && *line != title.as_str())
            .map(str::to_owned)
            .collect();
        if title.is_empty() && !body.is_empty() {
            title = body.remove(0);
        }
        slides.push(Slide { index, title, body });
    }
    slides
}

impl Presentation {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SlidesError> {
        let engine = Deck::open(&bytes).map_err(|error| SlidesError(error.to_string()))?;
        let snapshot = engine
            .snapshot()
            .map_err(|error| SlidesError(error.to_string()))?;
        let slides = build_slides(&snapshot);
        let title = slides
            .iter()
            .find(|slide| !slide.title.trim().is_empty())
            .map(|slide| slide.title.clone())
            .unwrap_or_else(|| "Slides".to_owned());
        Ok(Self {
            slides,
            title,
            engine,
            snapshot: Some(snapshot),
        })
    }

    pub fn slide_count(&self) -> usize {
        self.slides.len()
    }

    pub fn slide(&self, index: usize) -> Option<&Slide> {
        self.slides.get(index)
    }

    /// The shape under a slide-space point, with its first text story when it has one.
    pub fn shape_at(
        &self,
        index: usize,
        x: f32,
        y: f32,
    ) -> Option<(String, Option<(String, String)>)> {
        let hit = self.engine.hit_test(index, x, y).ok().flatten()?;
        let shape_id = match hit {
            betteroffice_pptx::HitTestResult::Text { shape_id, .. }
            | betteroffice_pptx::HitTestResult::Shape { shape_id } => shape_id,
        };
        let snapshot = self.snapshot.as_ref()?;
        let shape = snapshot
            .slides
            .get(index)?
            .shapes
            .iter()
            .find(|shape| shape.id == shape_id)?;
        let story = shape
            .text_stories
            .first()
            .map(|story| (story.id.clone(), story.plain_text()));
        Some((shape_id, story))
    }

    /// The text story of the shape under a slide-space point, and its text.
    pub fn story_at(&self, index: usize, x: f32, y: f32) -> Option<(String, String)> {
        self.shape_at(index, x, y).and_then(|(_, story)| story)
    }

    /// Replace a story's paragraphs with `lines`, keeping the first run's style.
    pub fn set_story_lines(&mut self, story_id: &str, lines: &[String]) -> Result<(), SlidesError> {
        let original = self
            .engine
            .story(story_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        let style = original
            .paragraphs
            .first()
            .and_then(|paragraph| paragraph.runs.first())
            .map(|run| run.style.clone())
            .unwrap_or_default();
        let drafts: Vec<TextParagraphDraft> = lines
            .iter()
            .map(|line| TextParagraphDraft {
                alignment: None,
                bullet: None,
                runs: vec![TextRunDraft {
                    text: line.clone(),
                    style: style.clone(),
                }],
            })
            .collect();
        self.engine
            .set_story_paragraphs(&EditCtx::local("danmo-ui"), story_id, &drafts)
            .map_err(|error| SlidesError(error.to_string()))?;
        let snapshot = self
            .engine
            .snapshot()
            .map_err(|error| SlidesError(error.to_string()))?;
        let slides = build_slides(&snapshot);
        self.slides = slides;
        self.snapshot = Some(snapshot);
        Ok(())
    }

    /// The slide's size in CSS pixels (`render_png` at scale 1.0).
    pub fn slide_size(&self) -> (f32, f32) {
        match &self.snapshot {
            Some(snapshot) => (
                snapshot.width_emu as f32 / 9525.0,
                snapshot.height_emu as f32 / 9525.0,
            ),
            None => (1280.0, 720.0),
        }
    }

    /// Re-read the deck after an edit.
    fn refresh(&mut self) -> Result<(), SlidesError> {
        let snapshot = self
            .engine
            .snapshot()
            .map_err(|error| SlidesError(error.to_string()))?;
        self.slides = build_slides(&snapshot);
        self.snapshot = Some(snapshot);
        Ok(())
    }

    fn slide_id(&self, index: usize) -> Option<String> {
        self.snapshot
            .as_ref()?
            .slides
            .get(index)
            .map(|slide| slide.id.clone())
    }

    /// How many shapes a slide holds.
    pub fn shape_count(&self, slide: usize) -> usize {
        self.snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.slides.get(slide))
            .map_or(0, |slide| slide.shapes.len())
    }

    /// A shape's rectangle in CSS pixels.
    pub fn shape_rect(&self, slide: usize, shape_id: &str) -> Option<(f32, f32, f32, f32)> {
        let shape = self
            .snapshot
            .as_ref()?
            .slides
            .get(slide)?
            .shapes
            .iter()
            .find(|shape| shape.id == shape_id)?;
        Some((
            shape.x as f32 / EMU_PER_PX as f32,
            shape.y as f32 / EMU_PER_PX as f32,
            shape.width as f32 / EMU_PER_PX as f32,
            shape.height as f32 / EMU_PER_PX as f32,
        ))
    }

    /// Every shape on a slide in paint order, with its first text story.
    pub fn shape_summaries(&self, slide: usize) -> Vec<ShapeSummary> {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return Vec::new();
        };
        let Some(slide) = snapshot.slides.get(slide) else {
            return Vec::new();
        };
        slide
            .shapes
            .iter()
            .map(|shape| ShapeSummary {
                id: shape.id.clone(),
                geometry: shape.geometry.clone(),
                rect: (
                    shape.x as f32 / EMU_PER_PX as f32,
                    shape.y as f32 / EMU_PER_PX as f32,
                    shape.width as f32 / EMU_PER_PX as f32,
                    shape.height as f32 / EMU_PER_PX as f32,
                ),
                story: shape
                    .text_stories
                    .first()
                    .map(|story| (story.id.clone(), story.plain_text())),
            })
            .collect()
    }

    /// Add a preset shape (rect, ellipse, roundRect, line…) over a rect in CSS pixels.
    pub fn add_shape(
        &mut self,
        slide: usize,
        geometry: &str,
        rect: (f32, f32, f32, f32),
        fill: Option<&str>,
    ) -> Result<String, SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let draft = PresetShapeDraft {
            name: format!(
                "{} {}",
                geometry,
                self.slides.get(slide).map_or(0, |s| s.index + 1)
            ),
            geometry: geometry.to_owned(),
            rect: shape_rect(rect),
            fill: fill.map(str::to_owned),
        };
        let receipt = self
            .engine
            .add_shape(&EditCtx::local("danmo-ui"), &slide_id, &draft)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()?;
        Ok(receipt.shape_id)
    }

    /// Add a text box over a rect in CSS pixels.
    pub fn add_text_box(
        &mut self,
        slide: usize,
        rect: (f32, f32, f32, f32),
        text: &str,
    ) -> Result<String, SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let draft = ShapeDraft {
            name: "文本框".to_owned(),
            rect: shape_rect(rect),
            text: text.to_owned(),
            style: TextStyle::default(),
        };
        let receipt = self
            .engine
            .add_text_box(&EditCtx::local("danmo-ui"), &slide_id, &draft)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()?;
        Ok(receipt.shape_id)
    }

    /// The text story of a shape and the style its first run carries.
    pub fn shape_story(&self, slide: usize, shape_id: &str) -> Option<StoryFace> {
        let shape = self
            .snapshot
            .as_ref()?
            .slides
            .get(slide)?
            .shapes
            .iter()
            .find(|shape| shape.id == shape_id)?;
        let story = shape.text_stories.first()?;
        let paragraph = story.paragraphs.first();
        let style = paragraph
            .and_then(|paragraph| paragraph.runs.first())
            .map(|run| run.style.clone())
            .unwrap_or_default();
        Some(StoryFace {
            id: story.id.clone(),
            style,
            length: story.length,
            alignment: paragraph.and_then(|paragraph| paragraph.alignment.clone()),
        })
    }

    /// The story's length in UTF-16 code units, the offsets `format_text` takes.
    pub fn story_utf16_len(&self, story_id: &str) -> Option<u32> {
        self.engine.story(story_id).ok().map(|story| story.length)
    }

    /// Apply a style patch to one range of a story, in UTF-16 code units.
    pub fn format_story_range(
        &mut self,
        story_id: &str,
        start: u32,
        end: u32,
        patch: &betteroffice_pptx::TextStylePatch,
    ) -> Result<(), SlidesError> {
        self.engine
            .format_text(&EditCtx::local("danmo-ui"), story_id, start, end, patch)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Apply a style patch to a story's whole text.
    pub fn format_story(
        &mut self,
        story_id: &str,
        patch: &betteroffice_pptx::TextStylePatch,
    ) -> Result<(), SlidesError> {
        let story = self
            .engine
            .story(story_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.engine
            .format_text(
                &EditCtx::local("danmo-ui"),
                story_id,
                0,
                story.length,
                patch,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Align a story's paragraphs: `l`, `ctr` or `r`.
    pub fn align_story(&mut self, story_id: &str, alignment: &str) -> Result<(), SlidesError> {
        let story = self
            .engine
            .story(story_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.engine
            .set_paragraph_alignment(
                &EditCtx::local("danmo-ui"),
                story_id,
                0,
                story.length,
                Some(alignment),
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Insert a slide after `index` with the deck's default layout.
    pub fn insert_slide(&mut self, index: usize) -> Result<(), SlidesError> {
        self.engine
            .insert_slide(&EditCtx::local("danmo-ui"), index as u32 + 1, None)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Move the slide at `from` so it lands at `to`.
    pub fn move_slide(&mut self, from: usize, to: usize) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(from)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .move_slide(&EditCtx::local("danmo-ui"), &slide_id, to as u32)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Duplicate the slide at `index` right after it.
    pub fn duplicate_slide(&mut self, index: usize) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(index)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .duplicate_slide(&EditCtx::local("danmo-ui"), &slide_id, index as u32 + 1)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// A shape's preset geometry, rect and resolved fill, for a copy.
    pub fn shape_copy(&self, slide: usize, shape_id: &str) -> Option<ShapeClip> {
        let shape = self
            .snapshot
            .as_ref()?
            .slides
            .get(slide)?
            .shapes
            .iter()
            .find(|shape| shape.id == shape_id)?;
        let rect = self.shape_rect(slide, shape_id)?;
        Some(ShapeClip {
            geometry: shape.geometry.clone(),
            rect,
            fill: shape.resolved_fill_color.clone(),
        })
    }

    /// Delete the slide at `index`.
    pub fn delete_slide(&mut self, index: usize) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(index)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .delete_slide(&EditCtx::local("danmo-ui"), &slide_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Fill a shape, or clear its fill with `None`.
    pub fn set_shape_fill(
        &mut self,
        slide: usize,
        shape_id: &str,
        fill: Option<&str>,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .set_shape_fill(&EditCtx::local("danmo-ui"), &slide_id, shape_id, fill)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Set a shape's outline; `None` removes it.
    pub fn set_shape_stroke(
        &mut self,
        slide: usize,
        shape_id: &str,
        color: Option<&str>,
        width_pt: Option<f64>,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let stroke = betteroffice_pptx::ShapeStroke {
            color: color.map(str::to_owned),
            width_pt,
        };
        self.engine
            .set_shape_stroke(&EditCtx::local("danmo-ui"), &slide_id, shape_id, &stroke)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Move a shape to the front or the back of its slide's paint order.
    pub fn arrange_shape(
        &mut self,
        slide: usize,
        shape_id: &str,
        front: bool,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let context = EditCtx::local("danmo-ui");
        if front {
            self.engine
                .bring_shape_to_front(&context, &slide_id, shape_id)
                .map_err(|error| SlidesError(error.to_string()))?;
        } else {
            self.engine
                .send_shape_to_back(&context, &slide_id, shape_id)
                .map_err(|error| SlidesError(error.to_string()))?;
        }
        self.refresh()
    }

    /// Insert an image over a rect in CSS pixels.
    pub fn add_picture(
        &mut self,
        slide: usize,
        rect: (f32, f32, f32, f32),
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<String, SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let draft = betteroffice_pptx::PictureDraft {
            name: "图片".to_owned(),
            rect: shape_rect(rect),
            content_type: content_type.to_owned(),
            media_bytes: bytes,
        };
        let receipt = self
            .engine
            .add_picture(&EditCtx::local("danmo-ui"), &slide_id, &draft)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()?;
        Ok(receipt.shape_id)
    }

    /// Move a shape to an absolute position in slide pixels.
    pub fn move_shape(
        &mut self,
        slide: usize,
        shape_id: &str,
        x: f32,
        y: f32,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let emu = |px: f32| (f64::from(px) * EMU_PER_PX).round() as i64;
        self.engine
            .move_shape(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                shape_id,
                emu(x),
                emu(y),
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Resize a shape in slide pixels.
    pub fn resize_shape(
        &mut self,
        slide: usize,
        shape_id: &str,
        width: f32,
        height: f32,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let emu = |px: f32| (f64::from(px) * EMU_PER_PX).round() as i64;
        self.engine
            .resize_shape(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                shape_id,
                emu(width.max(1.0)),
                emu(height.max(1.0)),
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Delete a shape from a slide.
    pub fn remove_shape(&mut self, slide: usize, shape_id: &str) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .remove_shape(&EditCtx::local("danmo-ui"), &slide_id, shape_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    pub fn can_undo(&self) -> bool {
        self.engine.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.engine.can_redo()
    }

    pub fn undo(&mut self) -> Result<bool, SlidesError> {
        let applied = self.engine.undo();
        self.refresh()?;
        Ok(applied)
    }

    pub fn redo(&mut self) -> Result<bool, SlidesError> {
        let applied = self.engine.redo();
        self.refresh()?;
        Ok(applied)
    }

    /// The deck as the engine saves it, for the host to write out.
    pub fn save_bytes(&self) -> Result<Vec<u8>, SlidesError> {
        self.engine
            .save()
            .map_err(|error| SlidesError(error.to_string()))
    }

    /// Rasterize one zero-based slide; scale 1.0 is the deck's own size.
    pub fn render_slide(
        &self,
        index: usize,
        scale: f32,
    ) -> Result<(Vec<u8>, u32, u32), SlidesError> {
        let rendered = self
            .engine
            .render_png(
                PngTarget { slide: index },
                &RenderOptions {
                    scale,
                    ..Default::default()
                },
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        let image = image::load_from_memory_with_format(&rendered.bytes, image::ImageFormat::Png)
            .map_err(|error| SlidesError(error.to_string()))?
            .to_rgba8();
        let (width, height) = image.dimensions();
        Ok((image.into_raw(), width, height))
    }
}

/// What a click or drag on the canvas does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Text,
    Shape(&'static str),
}

impl Tool {
    fn geometry(self) -> Option<&'static str> {
        match self {
            Self::Shape(geometry) => Some(geometry),
            _ => None,
        }
    }
}

/// A shape being dragged out on the canvas, in slide pixels.
struct DragShape {
    start: (f32, f32),
    current: (f32, f32),
}

/// Which part of a selected shape a drag moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handle {
    Move,
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// An in-progress move or resize of the selected shape, in slide pixels.
struct Transforming {
    shape_id: String,
    handle: Handle,
    start: (f32, f32),
    current: (f32, f32),
    rect: (f32, f32, f32, f32),
}

impl Transforming {
    fn target(&self) -> (f32, f32, f32, f32) {
        let (mut x, mut y, mut w, mut h) = self.rect;
        let (dx, dy) = (self.current.0 - self.start.0, self.current.1 - self.start.1);
        match self.handle {
            Handle::Move => {
                x += dx;
                y += dy;
            }
            Handle::North => {
                y += dy;
                h -= dy;
            }
            Handle::South => h += dy,
            Handle::West => {
                x += dx;
                w -= dx;
            }
            Handle::East => w += dx,
            Handle::NorthEast => {
                y += dy;
                h -= dy;
                w += dx;
            }
            Handle::NorthWest => {
                x += dx;
                y += dy;
                w -= dx;
                h -= dy;
            }
            Handle::SouthEast => {
                w += dx;
                h += dy;
            }
            Handle::SouthWest => {
                x += dx;
                w -= dx;
                h += dy;
            }
        }
        (x, y, w.max(24.0), h.max(24.0))
    }
}

fn handle_at(rect: (f32, f32, f32, f32), point: (f32, f32), radius: f32) -> Option<Handle> {
    let (x, y, w, h) = rect;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let near_x = |px: f32| (px - point.0).abs() <= radius;
    let near_y = |py: f32| (py - point.1).abs() <= radius;
    let corners = [
        (x, y, Handle::NorthWest),
        (x + w, y, Handle::NorthEast),
        (x, y + h, Handle::SouthWest),
        (x + w, y + h, Handle::SouthEast),
    ];
    for (hx, hy, handle) in corners {
        if near_x(hx) && near_y(hy) {
            return Some(handle);
        }
    }
    if near_y(y) && (point.0 - cx).abs() <= w / 2.0 {
        return Some(Handle::North);
    }
    if near_y(y + h) && (point.0 - cx).abs() <= w / 2.0 {
        return Some(Handle::South);
    }
    if near_x(x) && (point.1 - cy).abs() <= h / 2.0 {
        return Some(Handle::West);
    }
    if near_x(x + w) && (point.1 - cy).abs() <= h / 2.0 {
        return Some(Handle::East);
    }
    if point.0 >= x && point.0 <= x + w && point.1 >= y && point.1 <= y + h {
        return Some(Handle::Move);
    }
    None
}

/// The eight handle positions of a rect, as (x, y, handle).
fn handles(rect: (f32, f32, f32, f32)) -> [(f32, f32, Handle); 8] {
    let (x, y, w, h) = rect;
    [
        (x, y, Handle::NorthWest),
        (x + w / 2.0, y, Handle::North),
        (x + w, y, Handle::NorthEast),
        (x + w, y + h / 2.0, Handle::East),
        (x + w, y + h, Handle::SouthEast),
        (x + w / 2.0, y + h, Handle::South),
        (x, y + h, Handle::SouthWest),
        (x, y + h / 2.0, Handle::West),
    ]
}

/// The text story being edited on the current slide.
struct SlideEditing {
    slide: usize,
    story_id: String,
    buffer: String,
    /// The buffer this edit started from; unchanged text is not rewritten on commit.
    original: String,
    /// The selected character range in the buffer, when the editor has a selection.
    range: Option<(usize, usize)>,
    focus: bool,
}

/// A palette colour as the `#rrggbb` an engine fill takes.
fn fill_hex(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

pub struct SlidesView {
    presentation: Presentation,
    meta: DocumentMeta,
    current: usize,
    show_thumbnails: bool,
    aspect: f32,
    textures: HashMap<(usize, u32), TextureHandle>,
    /// Insertion order of `textures`, oldest first.
    order: Vec<(usize, u32)>,
    editing: Option<SlideEditing>,
    dirty: bool,
    error: Option<String>,
    tool: Tool,
    selected: Option<String>,
    drag: Option<DragShape>,
    /// A shape copied within this view, pasted 24px down the diagonal.
    copied: Option<ShapeClip>,
    transform: Option<Transforming>,
    image_picker: Option<ImagePicker>,
    /// A thumbnail being dragged to a new position.
    thumb_drag: Option<usize>,
}

impl SlidesView {
    pub fn new(presentation: Presentation) -> Self {
        let title = presentation.title.clone();
        Self {
            meta: DocumentMeta {
                id: danmo_document_core::DocumentId::new(title.clone()),
                title,
                kind: DocumentKind::Slides,
                capabilities: DocumentCapabilities {
                    read: true,
                    edit: true,
                    save: true,
                    save_copy: true,
                    search: false,
                    selection: false,
                    export: true,
                    toc: false,
                },
                save_policy: SavePolicy::Editable,
                load_state: danmo_document_core::LoadState::Ready,
                source_path: None,
                dirty: false,
            },
            presentation,
            current: 0,
            show_thumbnails: true,
            aspect: DEFAULT_ASPECT,
            textures: HashMap::new(),
            order: Vec::new(),
            editing: None,
            dirty: false,
            error: None,
            tool: Tool::Select,
            selected: None,
            drag: None,
            copied: None,
            transform: None,
            image_picker: None,
            thumb_drag: None,
        }
    }

    /// Let the host supply images for the toolbar's insert-image button.
    pub fn with_image_picker(mut self, picker: impl Fn() -> Option<ImageSource> + 'static) -> Self {
        self.image_picker = Some(Box::new(picker));
        self
    }

    /// Read-only deck chrome: slide navigation, thumbnails and text copy stay
    /// available, while shape/story editing and slide reordering are disabled.
    pub fn read_only(mut self) -> Self {
        self.meta.save_policy = SavePolicy::ReadOnly;
        self.meta.capabilities.edit = false;
        self.meta.capabilities.save = false;
        self.meta.capabilities.save_copy = false;
        self.editing = None;
        self.selected = None;
        self.thumb_drag = None;
        self.transform = None;
        self
    }

    fn editable(&self) -> bool {
        self.meta.capabilities.edit && self.meta.save_policy.allows_write_back()
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SlidesError> {
        Ok(Self::new(Presentation::from_bytes(bytes)?))
    }

    pub fn presentation(&self) -> &Presentation {
        &self.presentation
    }

    pub fn current_slide(&self) -> usize {
        self.current
    }

    pub fn set_current(&mut self, index: usize) {
        self.current = index.min(self.presentation.slide_count().saturating_sub(1));
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.handle_shortcuts(ui);
        let theme = theme(ui.ctx());
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if IconButton::new(Icon::ChevronLeft, "上一页")
                        .enabled(self.current > 0)
                        .show(ui)
                        .clicked()
                    {
                        self.current = self.current.saturating_sub(1);
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} / {}",
                            self.current + 1,
                            self.presentation.slide_count()
                        ))
                        .size(12.0)
                        .color(theme.palette.label_secondary),
                    );
                    if IconButton::new(Icon::ChevronRight, "下一页")
                        .enabled(self.current + 1 < self.presentation.slide_count())
                        .show(ui)
                        .clicked()
                    {
                        self.current += 1;
                    }
                    if IconButton::new(Icon::PanelRight, "缩略图")
                        .selected(self.show_thumbnails)
                        .show(ui)
                        .clicked()
                    {
                        self.show_thumbnails = !self.show_thumbnails;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Button::new("复制本页文本")
                            .icon(Icon::Copy)
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            if let Some(slide) = self.presentation.slide(self.current) {
                                ui.ctx().copy_text(slide.plain_text());
                            }
                        }
                    });
                });
            });

        if self.editable() {
            self.show_tools(ui);
        }

        if let Some(error) = self.error.clone() {
            egui::Frame::new()
                .fill(theme.palette.bg_page)
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(error).size(11.5).color(theme.palette.danger));
                        if ui.small_button("关闭").clicked() {
                            self.error = None;
                        }
                    });
                });
        }

        ui.horizontal_top(|ui| {
            if self.show_thumbnails {
                ui.allocate_ui_with_layout(
                    Vec2::new(148.0, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.thumbnails(ui),
                );
                ui.add_space(10.0);
            }
            self.canvas(ui);
        });
    }

    fn thumbnails(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let count = self.presentation.slide_count();
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(6, 6))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("slides-thumbs")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let mut hovered_target = None;
                        for index in 0..count {
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 92.0),
                                if self.editable() {
                                    Sense::click_and_drag()
                                } else {
                                    Sense::click()
                                },
                            );
                            if self.editable() && response.drag_started() {
                                self.thumb_drag = Some(index);
                            }
                            if ui.rect_contains_pointer(rect) {
                                hovered_target = Some(index);
                            }
                            let selected = index == self.current;
                            if selected {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(theme.radius.button),
                                    theme.palette.accent_tint,
                                );
                            } else if response.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(theme.radius.button),
                                    theme.palette.surface_inset_hover,
                                );
                            }
                            let thumb = egui::Rect::from_min_size(
                                egui::Pos2::new(rect.left() + 6.0, rect.top() + 6.0),
                                Vec2::new(rect.width() - 12.0, 66.0),
                            );
                            ui.painter()
                                .rect_filled(thumb, CornerRadius::same(3), Color32::WHITE);
                            if ui.is_rect_visible(rect) {
                                if let Ok(texture) = self.slide_texture(ui.ctx(), index, 0.12) {
                                    ui.painter().image(
                                        texture.id(),
                                        thumb,
                                        egui::Rect::from_min_max(
                                            egui::Pos2::ZERO,
                                            egui::Pos2::new(1.0, 1.0),
                                        ),
                                        Color32::WHITE,
                                    );
                                }
                            }
                            let number = ui.painter().layout_no_wrap(
                                (index + 1).to_string(),
                                theme.font_id(danmo_ui_core::TextRole::Caption),
                                theme.palette.label_tertiary,
                            );
                            ui.painter().galley(
                                egui::Pos2::new(
                                    rect.center().x - number.size().x / 2.0,
                                    rect.bottom() - 17.0,
                                ),
                                number,
                                theme.palette.label_tertiary,
                            );
                            if response.clicked() {
                                self.current = index;
                            }
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::Role::Button,
                                    true,
                                    selected,
                                    format!("幻灯片 {}", index + 1),
                                )
                            });
                        }
                        if let Some(from) = self.thumb_drag.filter(|_| self.editable()) {
                            let released = ui.input(|input| input.pointer.any_released());
                            if let (true, Some(to)) = (released, hovered_target) {
                                if from != to {
                                    if let Err(error) = self.presentation.move_slide(from, to) {
                                        self.error = Some(error.to_string());
                                    } else {
                                        self.current = to;
                                        self.dirty = true;
                                        self.textures.clear();
                                        self.order.clear();
                                    }
                                }
                            }
                            if released {
                                self.thumb_drag = None;
                            }
                        }
                    });
            });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let available = ui.available_size();
        let current = self.current;
        let mut add: Option<(Tool, (f32, f32, f32, f32))> = None;
        let mut open_story: Option<(String, String)> = None;
        let mut select: Option<Option<String>> = None;
        ScrollArea::vertical()
            .id_salt("slides-canvas")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(16.0);
                let width = (available.x - 40.0).clamp(320.0, 1100.0);
                let height = width / self.aspect.max(0.2);
                ui.horizontal_top(|ui| {
                    ui.add_space(((ui.available_width() - width) / 2.0).max(4.0));
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(width, height),
                        if self.editable() {
                            Sense::click_and_drag()
                        } else {
                            Sense::click()
                        },
                    );
                    let (slide_w, slide_h) = self.presentation.slide_size();
                    let to_slide = |pos: egui::Pos2| {
                        (
                            ((pos.x - rect.left()) / rect.width() * slide_w).clamp(0.0, slide_w),
                            ((pos.y - rect.top()) / rect.height() * slide_h).clamp(0.0, slide_h),
                        )
                    };
                    ui.painter().rect_filled(
                        rect.expand(1.0),
                        CornerRadius::same(3),
                        theme.palette.shadow,
                    );
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(2), Color32::WHITE);
                    let scale = (width / 1280.0 * ui.ctx().pixels_per_point()).clamp(0.1, 4.0);
                    match self.slide_texture(ui.ctx(), current, scale) {
                        Ok(texture) => {
                            ui.painter().image(
                                texture.id(),
                                rect,
                                egui::Rect::from_min_max(
                                    egui::Pos2::ZERO,
                                    egui::Pos2::new(1.0, 1.0),
                                ),
                                Color32::WHITE,
                            );
                        }
                        Err(error) => {
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("第 {} 页无法渲染：{error}", current + 1),
                                theme.font_id(danmo_ui_core::TextRole::Caption),
                                theme.palette.danger,
                            );
                        }
                    }
                    // Selection outline with the eight resize handles.
                    if let Some(shape_id) = self.selected.clone() {
                        if let Some(shape) = self.presentation.shape_rect(current, &shape_id) {
                            let sx = width / slide_w;
                            let sy = height / slide_h;
                            let to_screen = |x: f32, y: f32| rect.min + Vec2::new(x * sx, y * sy);
                            let outline = egui::Rect::from_min_size(
                                to_screen(shape.0, shape.1),
                                Vec2::new(shape.2 * sx, shape.3 * sy),
                            );
                            ui.painter().rect_stroke(
                                outline,
                                CornerRadius::ZERO,
                                egui::Stroke::new(1.5, theme.palette.accent),
                                egui::StrokeKind::Outside,
                            );
                            for (hx, hy, _) in handles(shape) {
                                let center = to_screen(hx, hy);
                                let handle = egui::Rect::from_center_size(center, Vec2::splat(7.0));
                                ui.painter().rect_filled(
                                    handle,
                                    CornerRadius::same(1),
                                    Color32::WHITE,
                                );
                                ui.painter().rect_stroke(
                                    handle,
                                    CornerRadius::same(1),
                                    egui::Stroke::new(1.0, theme.palette.accent),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if self.tool == Tool::Select {
                                if response.drag_started() {
                                    if let Some(pos) = response.interact_pointer_pos() {
                                        let point = to_slide(pos);
                                        let radius = (8.0 / sx.min(sy)).max(2.0);
                                        if let Some(handle) = handle_at(shape, point, radius) {
                                            self.transform = Some(Transforming {
                                                shape_id: shape_id.clone(),
                                                handle,
                                                start: point,
                                                current: point,
                                                rect: shape,
                                            });
                                        }
                                    }
                                }
                                if response.dragged() {
                                    if let Some(pos) = response.interact_pointer_pos() {
                                        let point = to_slide(pos);
                                        if let Some(transform) = &mut self.transform {
                                            transform.current = point;
                                        }
                                    }
                                }
                                if response.drag_stopped() {
                                    self.commit_transform();
                                }
                            }
                        }
                    }
                    // The transform in progress.
                    if let Some(transform) = &self.transform {
                        let (x, y, w, h) = transform.target();
                        let sx = width / slide_w;
                        let sy = height / slide_h;
                        let preview = egui::Rect::from_min_size(
                            rect.min + Vec2::new(x * sx, y * sy),
                            Vec2::new(w * sx, h * sy),
                        );
                        ui.painter().rect_stroke(
                            preview,
                            CornerRadius::ZERO,
                            egui::Stroke::new(1.0, theme.palette.accent),
                            egui::StrokeKind::Outside,
                        );
                    }
                    // Drag preview for a shape tool.
                    if let Some(drag) = &self.drag {
                        let sx = width / slide_w;
                        let sy = height / slide_h;
                        let preview = egui::Rect::from_two_pos(
                            rect.min + Vec2::new(drag.start.0 * sx, drag.start.1 * sy),
                            rect.min + Vec2::new(drag.current.0 * sx, drag.current.1 * sy),
                        );
                        ui.painter().rect_stroke(
                            preview,
                            CornerRadius::same(2),
                            egui::Stroke::new(1.0, theme.palette.accent),
                            egui::StrokeKind::Inside,
                        );
                    }

                    if self.tool == Tool::Select {
                        if response.double_clicked() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let (x, y) = to_slide(pos);
                                if let Some((shape_id, story)) =
                                    self.presentation.shape_at(current, x, y)
                                {
                                    self.selected = Some(shape_id);
                                    open_story = story;
                                }
                            }
                        } else if response.clicked() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let (x, y) = to_slide(pos);
                                select = Some(
                                    self.presentation
                                        .shape_at(current, x, y)
                                        .map(|(shape_id, _)| shape_id),
                                );
                            }
                        }
                    } else {
                        if response.drag_started() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let start = to_slide(pos);
                                self.drag = Some(DragShape {
                                    start,
                                    current: start,
                                });
                            }
                        }
                        if response.dragged() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let current = to_slide(pos);
                                if let Some(drag) = &mut self.drag {
                                    drag.current = current;
                                }
                            }
                        }
                        if response.drag_stopped() {
                            if let Some(drag) = self.drag.take() {
                                let rect_px = (
                                    drag.start.0.min(drag.current.0),
                                    drag.start.1.min(drag.current.1),
                                    (drag.start.0 - drag.current.0).abs().max(24.0),
                                    (drag.start.1 - drag.current.1).abs().max(24.0),
                                );
                                add = Some((self.tool, rect_px));
                            }
                        }
                    }
                });
                ui.add_space(24.0);
            });

        if let Some(selection) = select {
            self.selected = selection;
            self.editing = None;
        }
        if let Some((story_id, text)) = open_story {
            self.editing = self.editable().then_some(SlideEditing {
                slide: current,
                story_id,
                buffer: text.clone(),
                original: text,
                range: None,
                focus: true,
            });
        }
        if let Some((tool, rect_px)) = add {
            let fill = fill_hex(theme.palette.accent);
            let result = match tool.geometry() {
                Some(geometry) => {
                    self.presentation
                        .add_shape(current, geometry, rect_px, Some(&fill))
                }
                None => self.presentation.add_text_box(current, rect_px, ""),
            };
            match result {
                Ok(shape_id) => {
                    self.dirty = true;
                    self.tool = Tool::Select;
                    self.selected = Some(shape_id.clone());
                    self.textures.clear();
                    self.order.clear();
                    if tool == Tool::Text {
                        if let Some((story_id, text)) = self
                            .presentation
                            .shape_at(current, rect_px.0 + 2.0, rect_px.1 + 2.0)
                            .and_then(|(_, story)| story)
                        {
                            self.editing = self.editable().then_some(SlideEditing {
                                slide: current,
                                story_id,
                                buffer: text.clone(),
                                original: text,
                                range: None,
                                focus: true,
                            });
                        }
                    }
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }

        if self.editable() {
            self.show_editor(ui);
        }
    }

    /// Apply the drag in progress through the engine.
    fn commit_transform(&mut self) {
        let Some(transform) = self.transform.take() else {
            return;
        };
        let (x, y, w, h) = transform.target();
        let slide = self.current;
        if let Err(error) = self
            .presentation
            .move_shape(slide, &transform.shape_id, x, y)
        {
            self.error = Some(error.to_string());
        } else if transform.handle != Handle::Move {
            if let Err(error) = self
                .presentation
                .resize_shape(slide, &transform.shape_id, w, h)
            {
                self.error = Some(error.to_string());
            }
        }
        self.dirty = true;
        self.textures.clear();
        self.order.clear();
    }

    /// Common shortcuts: undo, redo, delete, copy/paste a shape, duplicate the slide.
    fn handle_shortcuts(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (undo, redo, delete, copy, paste, duplicate) = ui.input(|input| {
            let command = input.modifiers.command;
            let shift = input.modifiers.shift;
            (
                command && !shift && input.key_pressed(egui::Key::Z),
                command && shift && input.key_pressed(egui::Key::Z),
                input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
                command && input.key_pressed(egui::Key::C),
                command && input.key_pressed(egui::Key::V),
                command && input.key_pressed(egui::Key::D),
            )
        });
        let mut changed = false;
        if undo || redo {
            let result = if undo {
                self.presentation.undo()
            } else {
                self.presentation.redo()
            };
            if let Err(error) = result {
                self.error = Some(error.to_string());
            }
            self.selected = None;
            changed = true;
        }
        if delete {
            if let Some(shape_id) = self.selected.take() {
                if let Err(error) = self.presentation.remove_shape(self.current, &shape_id) {
                    self.error = Some(error.to_string());
                }
                changed = true;
            }
        }
        if copy {
            if let Some(shape_id) = &self.selected {
                self.copied = self.presentation.shape_copy(self.current, shape_id);
            }
        }
        if paste {
            if let Some(clip) = self.copied.clone() {
                let moved = (
                    clip.rect.0 + 24.0,
                    clip.rect.1 + 24.0,
                    clip.rect.2,
                    clip.rect.3,
                );
                match self.presentation.add_shape(
                    self.current,
                    &clip.geometry,
                    moved,
                    clip.fill.as_deref(),
                ) {
                    Ok(shape_id) => {
                        self.selected = Some(shape_id);
                        changed = true;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
        let (left, right, up, down, shift) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowLeft),
                input.key_pressed(egui::Key::ArrowRight),
                input.key_pressed(egui::Key::ArrowUp),
                input.key_pressed(egui::Key::ArrowDown),
                input.modifiers.shift,
            )
        });
        if (left || right || up || down) && !ui.ctx().egui_wants_keyboard_input() {
            if let (Some(shape_id), Some((x, y, _, _))) = (
                self.selected.clone(),
                self.selected
                    .as_ref()
                    .and_then(|shape_id| self.presentation.shape_rect(self.current, shape_id)),
            ) {
                let step = if shift { 10.0 } else { 1.0 };
                let (dx, dy) = (
                    if left {
                        -step
                    } else if right {
                        step
                    } else {
                        0.0
                    },
                    if up {
                        -step
                    } else if down {
                        step
                    } else {
                        0.0
                    },
                );
                if let Err(error) =
                    self.presentation
                        .move_shape(self.current, &shape_id, x + dx, y + dy)
                {
                    self.error = Some(error.to_string());
                }
                changed = true;
            }
        }
        if duplicate {
            if let Err(error) = self.presentation.duplicate_slide(self.current) {
                self.error = Some(error.to_string());
            } else {
                self.current = (self.current + 1).min(self.presentation.slide_count() - 1);
                changed = true;
            }
        }
        if changed {
            self.dirty = true;
            self.textures.clear();
            self.order.clear();
        }
    }

    /// Shape tools, history and shape deletion.
    fn show_tools(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let mut invalidate = false;
        let mut insert_slide = false;
        let mut delete_slide = false;
        let mut insert_image = false;
        let face = self
            .selected
            .as_ref()
            .and_then(|shape_id| self.presentation.shape_story(self.current, shape_id));
        let bold = face
            .as_ref()
            .and_then(|face| face.style.bold)
            .unwrap_or(false);
        let italic = face
            .as_ref()
            .and_then(|face| face.style.italic)
            .unwrap_or(false);
        let underline = face
            .as_ref()
            .and_then(|face| face.style.underline.clone())
            .is_some_and(|value| value != "none");
        let alignment = face.as_ref().and_then(|face| face.alignment.clone());
        let size = face
            .as_ref()
            .and_then(|face| face.style.font_size_pt)
            .unwrap_or(18.0);
        let shape_id = self.selected.clone();
        let mut fill_choice: Option<Option<String>> = None;
        let mut stroke_choice: Option<Option<f64>> = None;
        let mut arrange: Option<bool> = None;

        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ribbon_group(ui, "历史", |ui| {
                        if ribbon_action(ui, Icon::Undo, "撤销", self.presentation.can_undo()) {
                            if let Err(error) = self.presentation.undo() {
                                self.error = Some(error.to_string());
                            }
                            invalidate = true;
                        }
                        if ribbon_action(ui, Icon::Redo, "恢复", self.presentation.can_redo()) {
                            if let Err(error) = self.presentation.redo() {
                                self.error = Some(error.to_string());
                            }
                            invalidate = true;
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "幻灯片", |ui| {
                        if ribbon_action(ui, Icon::Plus, "新建幻灯片", true) {
                            insert_slide = true;
                        }
                        if ribbon_action(
                            ui,
                            Icon::Trash,
                            "删除幻灯片",
                            self.presentation.slide_count() > 1,
                        ) {
                            delete_slide = true;
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "工具", |ui| {
                        if ribbon_toggle(ui, Icon::Pointer, "选择", self.tool == Tool::Select) {
                            self.tool = Tool::Select;
                            self.drag = None;
                        }
                        if ribbon_toggle(ui, Icon::TextBox, "文本框", self.tool == Tool::Text) {
                            self.tool = Tool::Text;
                            self.drag = None;
                        }
                        if ribbon_action(ui, Icon::File, "插入图片", self.image_picker.is_some())
                        {
                            insert_image = true;
                        }
                        MenuButton::new("形状")
                            .icon(Icon::Square)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, geometry) in [
                                    ("矩形", "rect"),
                                    ("圆角矩形", "roundRect"),
                                    ("椭圆", "ellipse"),
                                    ("三角形", "triangle"),
                                    ("菱形", "diamond"),
                                    ("五角星", "star5"),
                                    ("右箭头", "rightArrow"),
                                    ("燕尾形", "chevron"),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        self.tool = Tool::Shape(geometry);
                                        self.drag = None;
                                    }
                                }
                            });
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "字体", |ui| {
                        let enabled = face.is_some();
                        if ribbon_toggle(ui, Icon::Bold, "加粗", bold) && enabled {
                            if let Some(face) = &face {
                                let patch = betteroffice_pptx::TextStylePatch {
                                    bold: Some(!bold),
                                    ..Default::default()
                                };
                                if let Err(error) = self.presentation.format_story(&face.id, &patch)
                                {
                                    self.error = Some(error.to_string());
                                }
                                invalidate = true;
                            }
                        }
                        if ribbon_toggle(ui, Icon::Italic, "倾斜", italic) && enabled {
                            if let Some(face) = &face {
                                let patch = betteroffice_pptx::TextStylePatch {
                                    italic: Some(!italic),
                                    ..Default::default()
                                };
                                if let Err(error) = self.presentation.format_story(&face.id, &patch)
                                {
                                    self.error = Some(error.to_string());
                                }
                                invalidate = true;
                            }
                        }
                        if ribbon_toggle(ui, Icon::Underline, "下划线", underline) && enabled {
                            if let Some(face) = &face {
                                let patch = betteroffice_pptx::TextStylePatch {
                                    underline: Some(if underline { "none" } else { "sng" }.into()),
                                    ..Default::default()
                                };
                                if let Err(error) = self.presentation.format_story(&face.id, &patch)
                                {
                                    self.error = Some(error.to_string());
                                }
                                invalidate = true;
                            }
                        }
                        if ribbon_action(ui, Icon::Minus, "减小字号", enabled) {
                            if let Some(face) = &face {
                                let patch = betteroffice_pptx::TextStylePatch {
                                    font_size_pt: Some((size - 2.0).max(6.0)),
                                    ..Default::default()
                                };
                                if let Err(error) = self.presentation.format_story(&face.id, &patch)
                                {
                                    self.error = Some(error.to_string());
                                }
                                invalidate = true;
                            }
                        }
                        let _ = ui.label(
                            RichText::new(format!("{size:.0}"))
                                .size(11.0)
                                .color(theme.palette.label_secondary),
                        );
                        if ribbon_action(ui, Icon::Plus, "增大字号", enabled) {
                            if let Some(face) = &face {
                                let patch = betteroffice_pptx::TextStylePatch {
                                    font_size_pt: Some(size + 2.0),
                                    ..Default::default()
                                };
                                if let Err(error) = self.presentation.format_story(&face.id, &patch)
                                {
                                    self.error = Some(error.to_string());
                                }
                                invalidate = true;
                            }
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "文本", |ui| {
                        let enabled = face.is_some();
                        for (icon, label, value) in [
                            (Icon::AlignLeft, "左对齐", "l"),
                            (Icon::AlignCenter, "居中", "ctr"),
                            (Icon::AlignRight, "右对齐", "r"),
                        ] {
                            let selected = alignment.as_deref() == Some(value);
                            if ribbon_toggle(ui, icon, label, selected) && enabled {
                                if let Some(face) = &face {
                                    if let Err(error) =
                                        self.presentation.align_story(&face.id, value)
                                    {
                                        self.error = Some(error.to_string());
                                    }
                                    invalidate = true;
                                }
                            }
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "形状", |ui| {
                        MenuButton::new("填充颜色")
                            .icon(Icon::Palette)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if menu_item(ui, "无填充", None, None, false).clicked() {
                                    fill_choice = Some(None);
                                }
                                for (label, color) in [
                                    ("强调色", fill_hex(theme.palette.accent)),
                                    ("浅强调", fill_hex(theme.palette.accent_tint)),
                                    ("白色", "#ffffff".to_owned()),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        fill_choice = Some(Some(color));
                                    }
                                }
                            });
                        MenuButton::new("边框颜色")
                            .icon(Icon::Square)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if menu_item(ui, "无边框", None, None, false).clicked() {
                                    stroke_choice = Some(None);
                                }
                                for (label, width) in [("1 磅", 1.0), ("2 磅", 2.0)] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        stroke_choice = Some(Some(width));
                                    }
                                }
                            });
                        MenuButton::new("排列")
                            .icon(Icon::MoreHorizontal)
                            .icon_only(true)
                            .show(ui, |ui| {
                                if menu_item(ui, "置于顶层", None, None, false).clicked() {
                                    arrange = Some(true);
                                }
                                if menu_item(ui, "置于底层", None, None, false).clicked() {
                                    arrange = Some(false);
                                }
                                ui.separator();
                                if menu_item(ui, "复制图形", None, None, false).clicked() {
                                    if let Some(shape_id) = shape_id.clone() {
                                        self.copied =
                                            self.presentation.shape_copy(self.current, &shape_id);
                                    }
                                }
                                if menu_item(ui, "粘贴图形", None, None, !self.copied.is_some())
                                    .clicked()
                                {
                                    if let Some(clip) = self.copied.clone() {
                                        let moved = (
                                            clip.rect.0 + 24.0,
                                            clip.rect.1 + 24.0,
                                            clip.rect.2,
                                            clip.rect.3,
                                        );
                                        match self.presentation.add_shape(
                                            self.current,
                                            &clip.geometry,
                                            moved,
                                            clip.fill.as_deref(),
                                        ) {
                                            Ok(shape_id) => self.selected = Some(shape_id),
                                            Err(error) => self.error = Some(error.to_string()),
                                        }
                                        invalidate = true;
                                    }
                                }
                                if menu_item(ui, "删除图形", None, None, false).clicked() {
                                    if let Some(shape_id) = shape_id.clone() {
                                        if let Err(error) =
                                            self.presentation.remove_shape(self.current, &shape_id)
                                        {
                                            self.error = Some(error.to_string());
                                        }
                                        invalidate = true;
                                    }
                                }
                            });
                    });
                });
            });

        if let Some(shape_id) = &shape_id {
            if let Some(fill) = &fill_choice {
                if let Err(error) =
                    self.presentation
                        .set_shape_fill(self.current, shape_id, fill.as_deref())
                {
                    self.error = Some(error.to_string());
                }
                invalidate = true;
            }
            if let Some(width) = stroke_choice {
                let stroke = width.map(|width| (fill_hex(theme.palette.label_secondary), width));
                if let Err(error) = self.presentation.set_shape_stroke(
                    self.current,
                    shape_id,
                    stroke.as_ref().map(|(color, _)| color.as_str()),
                    stroke.as_ref().map(|(_, width)| *width),
                ) {
                    self.error = Some(error.to_string());
                }
                invalidate = true;
            }
            if let Some(front) = arrange {
                if let Err(error) = self
                    .presentation
                    .arrange_shape(self.current, shape_id, front)
                {
                    self.error = Some(error.to_string());
                }
                invalidate = true;
            }
        }
        if insert_image {
            if let Some((bytes, content_type)) =
                self.image_picker.as_ref().and_then(|picker| picker())
            {
                match image::load_from_memory(&bytes) {
                    Ok(image) => {
                        let (width, height) = (image.width(), image.height());
                        let aspect = width as f32 / height.max(1) as f32;
                        let (slide_w, slide_h) = self.presentation.slide_size();
                        let max_w = slide_w * 0.4;
                        let max_h = slide_h * 0.4;
                        let (w, h) = if max_w / aspect <= max_h {
                            (max_w, max_w / aspect)
                        } else {
                            (max_h * aspect, max_h)
                        };
                        let rect = ((slide_w - w) / 2.0, (slide_h - h) / 2.0, w, h);
                        match self.presentation.add_picture(
                            self.current,
                            rect,
                            bytes,
                            &content_type,
                        ) {
                            Ok(shape_id) => {
                                self.selected = Some(shape_id);
                                invalidate = true;
                            }
                            Err(error) => self.error = Some(error.to_string()),
                        }
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            }
        }
        if insert_slide {
            if let Err(error) = self.presentation.insert_slide(self.current) {
                self.error = Some(error.to_string());
            } else {
                self.current = (self.current + 1).min(self.presentation.slide_count() - 1);
                invalidate = true;
            }
        }
        if delete_slide {
            if let Err(error) = self.presentation.delete_slide(self.current) {
                self.error = Some(error.to_string());
            } else {
                self.current = self
                    .current
                    .min(self.presentation.slide_count().saturating_sub(1));
                invalidate = true;
            }
        }
        if invalidate {
            self.dirty = true;
            self.textures.clear();
            self.order.clear();
        }
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        let Some(mut editing) = self.editing.take() else {
            return;
        };
        let theme = theme(ui.ctx());
        let mut buffer = std::mem::take(&mut editing.buffer);
        let mut commit = false;
        let mut cancel = false;
        let mut format: Option<betteroffice_pptx::TextStylePatch> = None;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_hairline))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("编辑文字")
                            .size(11.5)
                            .color(theme.palette.label_secondary),
                    );
                    if IconButton::new(Icon::Bold, "加粗")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        format = Some(betteroffice_pptx::TextStylePatch {
                            bold: Some(true),
                            ..Default::default()
                        });
                    }
                    if IconButton::new(Icon::Italic, "斜体")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        format = Some(betteroffice_pptx::TextStylePatch {
                            italic: Some(true),
                            ..Default::default()
                        });
                    }
                    if IconButton::new(Icon::Underline, "下划线")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        format = Some(betteroffice_pptx::TextStylePatch {
                            underline: Some("sng".to_owned()),
                            ..Default::default()
                        });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        commit = Button::new("提交")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked();
                        cancel = Button::new("取消")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked();
                    });
                });
                let response = ui.add(
                    egui::TextEdit::multiline(&mut buffer)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                if let Some(state) = egui::text_edit::TextEditState::load(ui.ctx(), response.id) {
                    if let Some(range) = state.cursor.char_range() {
                        let (start, end) = (
                            usize::from(range.primary.index),
                            usize::from(range.secondary.index),
                        );
                        editing.range = Some((start.min(end), start.max(end)));
                    }
                }
                if editing.focus {
                    response.request_focus();
                    editing.focus = false;
                }
                if ui.input(|input| input.key_pressed(egui::Key::Enter) && input.modifiers.command)
                {
                    commit = true;
                }
            });
        editing.buffer = buffer;
        if let Some(patch) = format {
            let story_len = self
                .presentation
                .story_utf16_len(&editing.story_id)
                .unwrap_or(0);
            let (start, end) = match editing.range {
                Some((start, end)) if start != end => {
                    let to_utf16 = |index: usize| {
                        editing
                            .buffer
                            .chars()
                            .take(index)
                            .map(|ch| ch.len_utf16() as u32)
                            .sum::<u32>()
                    };
                    (to_utf16(start), to_utf16(end))
                }
                _ => (0, story_len),
            };
            match self
                .presentation
                .format_story_range(&editing.story_id, start, end, &patch)
            {
                Ok(()) => {
                    self.dirty = true;
                    self.textures.clear();
                    self.order.clear();
                }
                Err(error) => self.error = Some(error.to_string()),
            }
            self.editing = Some(editing);
            return;
        }
        if commit {
            self.editing = Some(editing);
            self.commit();
        } else if !cancel {
            self.editing = Some(editing);
        }
    }

    /// Commit the open text editor to the engine and re-render its slide.
    pub fn commit(&mut self) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        if editing.buffer == editing.original {
            return;
        }
        let lines: Vec<String> = editing.buffer.lines().map(str::to_owned).collect();
        match self.presentation.set_story_lines(&editing.story_id, &lines) {
            Ok(()) => {
                self.dirty = true;
                self.textures
                    .retain(|(index, _), _| *index != editing.slide);
                self.order.retain(|(index, _)| *index != editing.slide);
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The deck as the engine saves it.
    pub fn save_bytes(&self) -> Result<Vec<u8>, SlidesError> {
        self.presentation.save_bytes()
    }

    fn slide_texture(
        &mut self,
        ctx: &egui::Context,
        index: usize,
        scale: f32,
    ) -> Result<&TextureHandle, SlidesError> {
        let bucket = (scale * 10.0).round().max(1.0) as u32;
        if !self.textures.contains_key(&(index, bucket)) {
            let (pixels, width, height) = self.presentation.render_slide(index, scale)?;
            if width > 0 && height > 0 {
                self.aspect = width as f32 / height as f32;
            }
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [width as usize, height as usize],
                &pixels,
            );
            let texture = ctx.load_texture(
                format!("danmo-slide-{index}-{bucket}"),
                image,
                TextureOptions::LINEAR,
            );
            self.textures.insert((index, bucket), texture);
            self.order.push((index, bucket));
            while self.order.len() > MAX_CACHED_SLIDES {
                let oldest = self.order.remove(0);
                self.textures.remove(&oldest);
            }
        }
        Ok(self
            .textures
            .get(&(index, bucket))
            .expect("texture inserted above"))
    }
}

impl DocumentView for SlidesView {
    fn meta(&self) -> &DocumentMeta {
        &self.meta
    }

    fn snapshot(&self) -> Option<EngineSnapshot> {
        None
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        SlidesView::show(self, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../assets/samples/sample.pptx");

    #[test]
    fn parses_slide_text() {
        let presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        assert_eq!(presentation.slide_count(), 2);
        let first = presentation.slide(0).expect("slide");
        assert!(first.title.contains("Slides Surface"));
        assert!(first.body.iter().any(|line| line.contains("只读")));
    }

    #[test]
    fn renders_slides() {
        let presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let (pixels, width, height) = presentation.render_slide(0, 0.5).expect("render slide");
        assert!(width > 300 && height > 180);
        assert_eq!(pixels.len(), (width * height * 4) as usize);
    }

    #[test]
    fn edits_slide_text_through_the_engine() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let (story, text) = presentation
            .story_at(0, 100.0, 60.0)
            .expect("title story under the title placeholder");
        assert!(text.contains("Slides Surface"));
        presentation
            .set_story_lines(&story, &["改过的标题".to_owned()])
            .expect("edit story");
        assert_eq!(presentation.slide(0).expect("slide").title, "改过的标题");
        assert!(!presentation.save_bytes().expect("save").is_empty());
    }

    #[test]
    fn draws_and_removes_shapes_through_the_engine() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let before = presentation.shape_count(0);
        let shape = presentation
            .add_shape(0, "rect", (100.0, 100.0, 200.0, 120.0), Some("#4f8cff"))
            .expect("add shape");
        assert_eq!(presentation.shape_count(0), before + 1);
        assert!(presentation.shape_rect(0, &shape).is_some());
        let hit = presentation
            .shape_at(0, 200.0, 160.0)
            .expect("shape under the point");
        assert_eq!(hit.0, shape);
        presentation.remove_shape(0, &shape).expect("remove shape");
        assert_eq!(presentation.shape_count(0), before);
        assert!(presentation.shape_rect(0, &shape).is_none());
    }

    #[test]
    fn undo_restores_a_drawn_shape() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let before = presentation.shape_count(0);
        presentation
            .add_shape(0, "ellipse", (80.0, 80.0, 160.0, 120.0), None)
            .expect("add ellipse");
        assert!(presentation.can_undo());
        presentation.undo().expect("undo");
        assert_eq!(presentation.shape_count(0), before);
        presentation.redo().expect("redo");
        assert_eq!(presentation.shape_count(0), before + 1);
    }

    #[test]
    fn formats_a_range_of_a_story() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story_id = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|story| story.length > 3)
            .expect("story")
            .id
            .clone();
        presentation
            .format_story_range(
                &story_id,
                0,
                3,
                &betteroffice_pptx::TextStylePatch {
                    bold: Some(true),
                    ..Default::default()
                },
            )
            .expect("format range");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|story| story.id == story_id)
            .expect("story");
        assert!(story
            .paragraphs
            .iter()
            .flat_map(|paragraph| paragraph.runs.iter())
            .any(|run| run.style.bold == Some(true)));
    }

    #[test]
    fn moves_a_slide() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let first = presentation.slide(0).expect("slide").title.clone();
        let second = presentation.slide(1).expect("slide").title.clone();
        presentation.move_slide(0, 1).expect("move slide");
        assert_eq!(presentation.slide(0).expect("slide").title, second);
        assert_eq!(presentation.slide(1).expect("slide").title, first);
    }

    #[test]
    fn inserts_a_picture() {
        const IMAGE: &[u8] = include_bytes!("../../../assets/samples/architecture.png");
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let before = presentation.shape_count(0);
        let shape = presentation
            .add_picture(0, (100.0, 100.0, 200.0, 120.0), IMAGE.to_vec(), "image/png")
            .expect("add picture");
        assert_eq!(presentation.shape_count(0), before + 1);
        assert!(presentation.shape_rect(0, &shape).is_some());
    }

    #[test]
    fn moves_and_resizes_a_shape() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let shape = presentation
            .add_shape(0, "rect", (100.0, 100.0, 200.0, 120.0), None)
            .expect("add shape");
        presentation
            .move_shape(0, &shape, 300.0, 200.0)
            .expect("move");
        let rect = presentation.shape_rect(0, &shape).expect("rect");
        assert!((rect.0 - 300.0).abs() < 2.0);
        assert!((rect.1 - 200.0).abs() < 2.0);
        presentation
            .resize_shape(0, &shape, 420.0, 260.0)
            .expect("resize");
        let rect = presentation.shape_rect(0, &shape).expect("rect");
        assert!((rect.2 - 420.0).abs() < 2.0);
        assert!((rect.3 - 260.0).abs() < 2.0);
    }

    #[test]
    fn duplicates_and_deletes_slides() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        assert_eq!(presentation.slide_count(), 2);
        presentation.duplicate_slide(0).expect("duplicate");
        assert_eq!(presentation.slide_count(), 3);
        presentation.delete_slide(1).expect("delete");
        assert_eq!(presentation.slide_count(), 2);
        presentation.undo().expect("undo");
        assert!(presentation.slide_count() >= 2);
    }

    #[test]
    fn view_reports_editable() {
        let view = SlidesView::from_bytes(SAMPLE.to_vec()).expect("view");
        assert_eq!(view.meta().save_policy, SavePolicy::Editable);
        assert_eq!(view.presentation().slide_count(), 2);
        let read_only = SlidesView::from_bytes(SAMPLE.to_vec())
            .expect("view")
            .read_only();
        assert_eq!(read_only.meta().save_policy, SavePolicy::ReadOnly);
        assert!(!read_only.meta().capabilities.edit);
    }
}
