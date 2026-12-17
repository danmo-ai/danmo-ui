//! Read-only Slides (pptx) surface on top of BetterOffice's native PPTX engine.
//!
//! BetterOffice parses the deck and rasterizes slides; this crate keeps slide
//! text for copy and the thumbnail strip, and paints rendered slides as egui
//! textures. Editing and write-back stay out of scope.

use std::collections::{BTreeMap, HashMap};

use egui::{
    Color32, CornerRadius, RichText, ScrollArea, Sense, TextureHandle, TextureOptions, Ui, Vec2,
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
    ButtonVariant, ControlSize, IconButton, MenuButton, TextInput,
};

const DEFAULT_ASPECT: f32 = 16.0 / 9.0;

/// Rendered slides (canvas and thumbnails) kept as GPU textures.
const MAX_CACHED_SLIDES: usize = 48;

fn replace_text_case_insensitive(
    text: &str,
    query: &str,
    replacement: &str,
    all: bool,
) -> (String, usize) {
    let needle: Vec<char> = query.chars().collect();
    if needle.is_empty() {
        return (text.to_owned(), 0);
    }
    let haystack: Vec<char> = text.chars().collect();
    let mut output = String::new();
    let mut index = 0usize;
    let mut count = 0usize;
    while index < haystack.len() {
        let matches = index + needle.len() <= haystack.len()
            && (0..needle.len()).all(|offset| {
                haystack[index + offset]
                    .to_lowercase()
                    .eq(needle[offset].to_lowercase())
            });
        if matches && (all || count == 0) {
            output.push_str(replacement);
            index += needle.len();
            count += 1;
        } else {
            output.push(haystack[index]);
            index += 1;
        }
    }
    (output, count)
}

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
    pub notes: String,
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

/// One review comment anchored on a slide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideComment {
    pub id: String,
    pub slide: usize,
    pub author: String,
    pub text: String,
    pub resolved: bool,
    pub created: Option<String>,
    pub parent_id: Option<String>,
}

/// Bytes and content type of an image the host picks.
pub type ImageSource = (Vec<u8>, String);

type ImagePicker = Box<dyn Fn() -> Option<ImageSource>>;

/// Alignment of one shape against the slide bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeAlignment {
    Left,
    HorizontalCenter,
    Right,
    Top,
    VerticalCenter,
    Bottom,
}

/// One slide layout a deck offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideLayoutInfo {
    pub part_path: String,
    pub name: String,
    pub layout_type: Option<String>,
}

/// A shape copied for pasting: geometry, rect, fill, stroke and text-box text.
#[derive(Clone)]
pub struct ShapeClip {
    pub geometry: String,
    pub rect: (f32, f32, f32, f32),
    pub fill: Option<String>,
    pub stroke: Option<(Option<String>, f64)>,
    pub text_box: bool,
    pub text: Option<String>,
}

/// What a shape's text story looks like, for the toolbar's toggle states.
pub struct StoryFace {
    pub id: String,
    pub style: TextStyle,
    pub length: u32,
    pub alignment: Option<String>,
    pub bullets: bool,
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
        slides.push(Slide {
            index,
            title,
            body,
            notes: slide.notes.clone(),
        });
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

    /// The shape under a slide-space point, with the text story that was hit.
    pub fn shape_at(
        &self,
        index: usize,
        x: f32,
        y: f32,
    ) -> Option<(String, Option<(String, String)>)> {
        let hit = self.engine.hit_test(index, x, y).ok().flatten()?;
        let (shape_id, hit_story) = match hit {
            betteroffice_pptx::HitTestResult::Text {
                shape_id, story_id, ..
            } => (shape_id, Some(story_id)),
            betteroffice_pptx::HitTestResult::Shape { shape_id } => (shape_id, None),
        };
        let shape = self.shape_snapshot(index, &shape_id)?;
        let story = hit_story
            .and_then(|story_id| shape.text_stories.iter().find(|story| story.id == story_id))
            .or_else(|| shape.text_stories.first())
            .map(|story| (story.id.clone(), story.plain_text()));
        Some((shape_id, story))
    }

    fn shape_snapshot(
        &self,
        slide: usize,
        shape_id: &str,
    ) -> Option<&betteroffice_pptx::ShapeSnapshot> {
        self.snapshot
            .as_ref()?
            .slides
            .get(slide)?
            .shapes
            .iter()
            .find(|shape| shape.id == shape_id)
    }

    /// A table shape's dimensions as `(rows, columns)`.
    pub fn table_dimensions(&self, slide: usize, shape_id: &str) -> Option<(usize, usize)> {
        let shape = self.shape_snapshot(slide, shape_id)?;
        let betteroffice_pptx::GraphicFrameData::Table(table) = shape.graphic.as_ref()? else {
            return None;
        };
        Some((table.rows.len(), table.grid.len()))
    }

    /// The row and column of a table cell by its text story id.
    pub fn table_cell_of_story(
        &self,
        slide: usize,
        shape_id: &str,
        story_id: &str,
    ) -> Option<(usize, usize)> {
        let (_, columns) = self.table_dimensions(slide, shape_id)?;
        if columns == 0 {
            return None;
        }
        let shape = self.shape_snapshot(slide, shape_id)?;
        let index = shape
            .text_stories
            .iter()
            .position(|story| story.id == story_id)?;
        Some((index / columns, index % columns))
    }

    /// The text story of table cell `(row, column)` as `(story_id, text)`.
    pub fn table_cell_story(
        &self,
        slide: usize,
        shape_id: &str,
        row: usize,
        column: usize,
    ) -> Option<(String, String)> {
        let (rows, columns) = self.table_dimensions(slide, shape_id)?;
        if row >= rows || column >= columns {
            return None;
        }
        let shape = self.shape_snapshot(slide, shape_id)?;
        let story = shape.text_stories.get(row * columns + column)?;
        Some((story.id.clone(), story.plain_text()))
    }

    /// The table cell under a slide-space point as `(shape_id, story_id, row, column)`.
    pub fn table_cell_at(
        &self,
        slide: usize,
        x: f32,
        y: f32,
    ) -> Option<(String, String, usize, usize)> {
        let hit = self.engine.hit_test(slide, x, y).ok().flatten()?;
        let betteroffice_pptx::HitTestResult::Text {
            shape_id, story_id, ..
        } = hit
        else {
            return None;
        };
        let (row, column) = self.table_cell_of_story(slide, &shape_id, &story_id)?;
        Some((shape_id, story_id, row, column))
    }

    /// The text story of the shape under a slide-space point, and its text.
    pub fn story_at(&self, index: usize, x: f32, y: f32) -> Option<(String, String)> {
        self.shape_at(index, x, y).and_then(|(_, story)| story)
    }

    fn styled_line_runs(
        line: &str,
        paragraph: Option<&betteroffice_pptx::ParagraphSnapshot>,
        fallback: &TextStyle,
    ) -> Vec<TextRunDraft> {
        let Some(paragraph) = paragraph else {
            return vec![TextRunDraft {
                text: line.to_owned(),
                style: fallback.clone(),
            }];
        };
        let old_chars: Vec<(char, &TextStyle)> = paragraph
            .runs
            .iter()
            .flat_map(|run| run.text.chars().map(move |ch| (ch, &run.style)))
            .collect();
        let old_text: String = old_chars.iter().map(|(ch, _)| *ch).collect();
        if old_text == line {
            return paragraph
                .runs
                .iter()
                .map(|run| TextRunDraft {
                    text: run.text.clone(),
                    style: run.style.clone(),
                })
                .collect();
        }
        let paragraph_style = paragraph
            .runs
            .first()
            .map(|run| run.style.clone())
            .unwrap_or_else(|| fallback.clone());
        if old_chars.is_empty() {
            return vec![TextRunDraft {
                text: line.to_owned(),
                style: paragraph_style,
            }];
        }
        let new_chars: Vec<char> = line.chars().collect();
        let prefix = old_chars
            .iter()
            .zip(&new_chars)
            .take_while(|((old, _), new)| old == *new)
            .count();
        let max_suffix = old_chars.len().min(new_chars.len()) - prefix;
        let suffix = old_chars
            .iter()
            .rev()
            .zip(new_chars.iter().rev())
            .take(max_suffix)
            .take_while(|((old, _), new)| old == *new)
            .count();
        let old_mid_end = old_chars.len() - suffix;
        let new_mid_end = new_chars.len() - suffix;
        let mut runs: Vec<TextRunDraft> = Vec::new();
        let mut push_char = |ch: char, style: &TextStyle| {
            if let Some(last) = runs.last_mut() {
                if last.style == *style {
                    last.text.push(ch);
                    return;
                }
            }
            runs.push(TextRunDraft {
                text: ch.to_string(),
                style: style.clone(),
            });
        };
        for (ch, style) in &old_chars[..prefix] {
            push_char(*ch, style);
        }
        if new_mid_end > prefix {
            let style = if prefix > 0 {
                old_chars[prefix - 1].1
            } else if old_mid_end < old_chars.len() {
                old_chars[old_mid_end].1
            } else {
                old_chars[0].1
            };
            for ch in &new_chars[prefix..new_mid_end] {
                push_char(*ch, style);
            }
        }
        for (offset, (ch, style)) in old_chars[old_mid_end..].iter().enumerate() {
            let _ = ch;
            push_char(new_chars[new_mid_end + offset], style);
        }
        if runs.is_empty() {
            runs.push(TextRunDraft {
                text: String::new(),
                style: paragraph_style,
            });
        }
        runs
    }

    /// Replace a story's paragraphs with `lines`, preserving per-paragraph run
    /// styles, bullets and alignment where paragraphs survive.
    pub fn set_story_lines(&mut self, story_id: &str, lines: &[String]) -> Result<(), SlidesError> {
        let original = self
            .engine
            .story(story_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        let fallback = original
            .paragraphs
            .first()
            .and_then(|paragraph| paragraph.runs.first())
            .map(|run| run.style.clone())
            .unwrap_or_default();
        let drafts: Vec<TextParagraphDraft> = lines
            .iter()
            .enumerate()
            .map(|(index, line)| {
                let template = original
                    .paragraphs
                    .get(index)
                    .or_else(|| original.paragraphs.last());
                let runs = if index < original.paragraphs.len() {
                    Self::styled_line_runs(line, template, &fallback)
                } else {
                    let style = template
                        .and_then(|paragraph| paragraph.runs.first())
                        .map(|run| run.style.clone())
                        .unwrap_or_else(|| fallback.clone());
                    vec![TextRunDraft {
                        text: line.clone(),
                        style,
                    }]
                };
                TextParagraphDraft {
                    alignment: None,
                    bullet: None,
                    runs,
                }
            })
            .collect();
        self.engine
            .set_story_paragraphs(&EditCtx::local("danmo-ui"), story_id, &drafts)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Split the paragraph containing `index` (UTF-16 offset) into two paragraphs.
    pub fn insert_paragraph_break(
        &mut self,
        story_id: &str,
        index: u32,
    ) -> Result<(), SlidesError> {
        self.engine
            .insert_paragraph_break(&EditCtx::local("danmo-ui"), story_id, index)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Merge the paragraph boundary at `index` (UTF-16 offset).
    pub fn delete_paragraph_break(
        &mut self,
        story_id: &str,
        index: u32,
    ) -> Result<(), SlidesError> {
        self.engine
            .delete_paragraph_break(&EditCtx::local("danmo-ui"), story_id, index)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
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

    /// A shape's preset geometry name.
    pub fn shape_geometry(&self, slide: usize, shape_id: &str) -> Option<String> {
        self.shape_snapshot(slide, shape_id)
            .map(|shape| shape.geometry.clone())
    }

    /// A shape's current preset adjustment values.
    pub fn shape_adjustments(&self, slide: usize, shape_id: &str) -> Option<BTreeMap<String, f64>> {
        self.shape_snapshot(slide, shape_id)
            .map(|shape| shape.adjust_values.clone())
    }

    /// Apply preset adjustment values to a shape (engine clamps them).
    pub fn set_shape_adjustments(
        &mut self,
        slide: usize,
        shape_id: &str,
        adjustments: &BTreeMap<String, f64>,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .set_shape_adjust(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                shape_id,
                adjustments,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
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

    /// Insert a table row before or after `row`, filling new cells with `cells`.
    pub fn insert_table_row(
        &mut self,
        slide: usize,
        shape_id: &str,
        row: usize,
        after: bool,
        cells: &[String],
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let position = if after {
            betteroffice_pptx::TableInsertPosition::After
        } else {
            betteroffice_pptx::TableInsertPosition::Before
        };
        self.engine
            .insert_table_row(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                shape_id,
                row as u32,
                position,
                cells,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Delete table row `row`; the last remaining row cannot be removed.
    pub fn delete_table_row(
        &mut self,
        slide: usize,
        shape_id: &str,
        row: usize,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .delete_table_row(&EditCtx::local("danmo-ui"), &slide_id, shape_id, row as u32)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Insert a table column before or after `column`, filling new cells with `cells`.
    pub fn insert_table_column(
        &mut self,
        slide: usize,
        shape_id: &str,
        column: usize,
        after: bool,
        cells: &[String],
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let position = if after {
            betteroffice_pptx::TableInsertPosition::After
        } else {
            betteroffice_pptx::TableInsertPosition::Before
        };
        self.engine
            .insert_table_column(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                shape_id,
                column as u32,
                position,
                cells,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Insert a table column copying the selected column's width instead of splitting it.
    pub fn insert_table_column_copy_width(
        &mut self,
        slide: usize,
        shape_id: &str,
        column: usize,
        after: bool,
        cells: &[String],
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let position = if after {
            betteroffice_pptx::TableInsertPosition::After
        } else {
            betteroffice_pptx::TableInsertPosition::Before
        };
        self.engine
            .insert_table_column_with_width(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                shape_id,
                column as u32,
                position,
                cells,
                betteroffice_pptx::TableColumnWidth::Copy,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Delete table column `column`; the last remaining column cannot be removed.
    pub fn delete_table_column(
        &mut self,
        slide: usize,
        shape_id: &str,
        column: usize,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .delete_table_column(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                shape_id,
                column as u32,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Every slide layout the deck carries.
    pub fn slide_layouts(&self) -> Vec<SlideLayoutInfo> {
        self.engine
            .layouts()
            .iter()
            .map(|layout| SlideLayoutInfo {
                part_path: layout.part_path.clone(),
                name: layout
                    .name
                    .clone()
                    .filter(|name| !name.trim().is_empty())
                    .or_else(|| layout.layout_type.clone())
                    .unwrap_or_else(|| layout.part_path.clone()),
                layout_type: layout.layout_type.clone(),
            })
            .collect()
    }

    /// The part path of the layout assigned to a slide.
    pub fn current_layout(&self, slide: usize) -> Option<String> {
        self.snapshot
            .as_ref()?
            .slides
            .get(slide)?
            .layout_part_path
            .clone()
    }

    /// Change a slide's layout, matching its placeholders to the target
    /// layout's placeholders by type / index.
    pub fn set_slide_layout(
        &mut self,
        slide: usize,
        layout_part_path: &str,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let target_placeholders = {
            let layout = self
                .engine
                .layouts()
                .iter()
                .find(|layout| layout.part_path == layout_part_path)
                .ok_or_else(|| SlidesError("幻灯片版式不存在".to_owned()))?;
            let mut collected = Vec::new();
            collect_layout_placeholders(&layout.shapes, &mut collected);
            collected
        };
        let mut source_shapes = Vec::new();
        if let Some(snapshot) = self.snapshot.as_ref() {
            if let Some(source) = snapshot.slides.get(slide) {
                collect_snapshot_placeholders(&source.shapes, &mut source_shapes);
            }
        }
        let mut used = vec![false; target_placeholders.len()];
        let mut mapping = Vec::new();
        for (shape_id, placeholder) in source_shapes {
            let Some(index) = target_placeholders.iter().enumerate().position(
                |(candidate_index, (_, target))| {
                    !used[candidate_index] && placeholder.matches(target)
                },
            ) else {
                continue;
            };
            used[index] = true;
            mapping.push((shape_id, target_placeholders[index].0));
        }
        self.engine
            .set_slide_layout(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                layout_part_path,
                &mapping,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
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
            bullets: paragraph
                .is_some_and(|paragraph| bullet_active(paragraph.bullet_json.as_deref())),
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

    /// Search every shape's text across all slides, case-insensitively.
    /// Returns `(slide index, shape id)` hits in slide order.
    pub fn search_text(&self, query: &str) -> Vec<(usize, String)> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let mut hits = Vec::new();
        for (index, slide) in snapshot.slides.iter().enumerate() {
            for shape in &slide.shapes {
                let matched = shape
                    .text_stories
                    .iter()
                    .any(|story| story.plain_text().to_lowercase().contains(&needle));
                if matched {
                    hits.push((index, shape.id.clone()));
                    if hits.len() >= 500 {
                        return hits;
                    }
                }
            }
        }
        hits
    }

    /// Replace case-insensitive matches in one story, keeping every paragraph's
    /// alignment, bullets and run styles. `all` replaces every match; otherwise
    /// only the first match in the story is replaced.
    pub fn replace_in_story(
        &mut self,
        story_id: &str,
        query: &str,
        replacement: &str,
        all: bool,
    ) -> Result<usize, SlidesError> {
        if query.trim().is_empty() {
            return Err(SlidesError("查找内容不能为空".to_owned()));
        }
        let story = self
            .engine
            .story(story_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        let mut total = 0usize;
        let mut changed = false;
        let mut drafts = Vec::with_capacity(story.paragraphs.len());
        for paragraph in &story.paragraphs {
            let mut paragraph_changed = false;
            let mut runs = Vec::with_capacity(paragraph.runs.len());
            for run in &paragraph.runs {
                let (text, count) = if all || total == 0 {
                    replace_text_case_insensitive(&run.text, query, replacement, all)
                } else {
                    (run.text.clone(), 0)
                };
                if count > 0 {
                    paragraph_changed = true;
                    total += count;
                }
                runs.push(TextRunDraft {
                    text,
                    style: run.style.clone(),
                });
            }
            if paragraph_changed {
                changed = true;
            }
            drafts.push(TextParagraphDraft {
                alignment: paragraph.alignment.clone(),
                bullet: None,
                runs,
            });
        }
        if changed {
            self.engine
                .set_story_paragraphs(&EditCtx::local("danmo-ui"), story_id, &drafts)
                .map_err(|error| SlidesError(error.to_string()))?;
            self.refresh()?;
        }
        Ok(total)
    }

    /// Replace text across every shape on every slide. Returns the number of
    /// occurrences replaced.
    pub fn replace_all(&mut self, query: &str, replacement: &str) -> Result<usize, SlidesError> {
        if query.trim().is_empty() {
            return Err(SlidesError("查找内容不能为空".to_owned()));
        }
        let stories: Vec<String> = self
            .snapshot
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .slides
                    .iter()
                    .flat_map(|slide| slide.shapes.iter())
                    .flat_map(|shape| shape.text_stories.iter())
                    .map(|story| story.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        let mut total = 0usize;
        for story_id in stories {
            total += self.replace_in_story(&story_id, query, replacement, true)?;
        }
        if total > 0 {
            self.refresh()?;
        }
        Ok(total)
    }

    /// Turn bullets on or off for every paragraph of a story while keeping
    /// its run styles and alignment.
    pub fn set_story_bullets(&mut self, story_id: &str, bullet: bool) -> Result<(), SlidesError> {
        let story = self
            .engine
            .story(story_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        let drafts: Vec<TextParagraphDraft> = story
            .paragraphs
            .iter()
            .map(|paragraph| TextParagraphDraft {
                alignment: paragraph.alignment.clone(),
                bullet: Some(bullet),
                runs: paragraph
                    .runs
                    .iter()
                    .map(|run| TextRunDraft {
                        text: run.text.clone(),
                        style: run.style.clone(),
                    })
                    .collect(),
            })
            .collect();
        self.engine
            .set_story_paragraphs(&EditCtx::local("danmo-ui"), story_id, &drafts)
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

    /// A shape's outline colour and width in points, when it has an explicit
    /// or resolved outline.
    pub fn shape_stroke(&self, slide: usize, shape_id: &str) -> Option<(Option<String>, f64)> {
        let snapshot = self.snapshot.as_ref()?;
        let shape = snapshot
            .slides
            .get(slide)?
            .shapes
            .iter()
            .find(|shape| shape.id == shape_id)?;
        let outline = shape.outline.as_ref()?;
        let color = shape
            .resolved_outline_color
            .clone()
            .or_else(|| outline.color.as_ref().and_then(|color| color.rgb.clone()))?;
        let width_pt = outline.width.map(|width| width / 12_700.0).unwrap_or(1.0);
        Some((Some(color), width_pt))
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
        let stroke = self.shape_stroke(slide, shape_id);
        let text = shape
            .text_stories
            .first()
            .map(|story| story.plain_text())
            .filter(|text| !text.is_empty());
        Some(ShapeClip {
            geometry: shape.geometry.clone(),
            rect,
            fill: shape.resolved_fill_color.clone(),
            stroke,
            text_box: shape.text_box,
            text,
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

    /// Comments across the deck, mapped onto slide indexes.
    pub fn comments(&self) -> Vec<SlideComment> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        snapshot
            .comments
            .iter()
            .filter_map(|comment| {
                let slide = snapshot
                    .slides
                    .iter()
                    .position(|slide| slide.id == comment.slide_id)?;
                Some(SlideComment {
                    id: comment.id.clone(),
                    slide,
                    author: comment.author.clone(),
                    text: comment.text.clone(),
                    resolved: comment.resolved,
                    created: comment.created.clone(),
                    parent_id: comment.parent_id.clone(),
                })
            })
            .collect()
    }

    /// Add a top-level comment anchored at the slide's top-left corner.
    pub fn add_slide_comment(
        &mut self,
        index: usize,
        author: &str,
        text: &str,
    ) -> Result<String, SlidesError> {
        let slide_id = self
            .slide_id(index)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let initials: String = author.chars().take(2).collect();
        if matches!(
            self.engine.comment_flavor(),
            Ok(betteroffice_pptx::CommentFlavor::Legacy)
        ) {
            self.engine
                .set_comment_flavor(
                    &EditCtx::local("danmo-ui"),
                    betteroffice_pptx::CommentFlavor::Modern,
                )
                .map_err(|error| SlidesError(error.to_string()))?;
        }
        let receipt = self
            .engine
            .add_comment(
                &EditCtx::local("danmo-ui"),
                &slide_id,
                author,
                &initials,
                text,
                "2026-01-01T00:00:00Z",
                0,
                0,
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()?;
        Ok(receipt.comment_id)
    }

    /// Reply to a top-level slide comment; replies cannot be nested below replies.
    pub fn reply_to_comment(
        &mut self,
        comment_id: &str,
        text: &str,
        author: &str,
    ) -> Result<String, SlidesError> {
        let author = author.trim();
        let text = text.trim();
        if author.is_empty() {
            return Err(SlidesError("请输入回复作者".to_owned()));
        }
        if text.is_empty() {
            return Err(SlidesError("回复内容不能为空".to_owned()));
        }
        let initials: String = author.chars().take(2).collect();
        if matches!(
            self.engine.comment_flavor(),
            Ok(betteroffice_pptx::CommentFlavor::Legacy)
        ) {
            self.engine
                .set_comment_flavor(
                    &EditCtx::local("danmo-ui"),
                    betteroffice_pptx::CommentFlavor::Modern,
                )
                .map_err(|error| SlidesError(error.to_string()))?;
        }
        let receipt = self
            .engine
            .reply_to_comment(
                &EditCtx::local("danmo-ui"),
                comment_id,
                author,
                &initials,
                text,
                "2026-01-01T00:00:00Z",
            )
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()?;
        Ok(receipt.comment_id)
    }

    /// Set a slide's background fill to a solid `#rrggbb`, or clear it with `None`.
    pub fn set_slide_background(
        &mut self,
        index: usize,
        color: Option<&str>,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(index)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let fill = color.map(|color| betteroffice_pptx::ShapeFill {
            fill_type: "solid".to_owned(),
            color: Some(betteroffice_pptx::ColorValue::from_attribute(
                color.trim_start_matches('#'),
            )),
            gradient: None,
        });
        self.engine
            .set_slide_background(&EditCtx::local("danmo-ui"), &slide_id, fill.as_ref())
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Mark a comment resolved or reopen it.
    pub fn set_comment_resolved(
        &mut self,
        comment_id: &str,
        resolved: bool,
    ) -> Result<(), SlidesError> {
        self.engine
            .set_comment_status(&EditCtx::local("danmo-ui"), comment_id, resolved)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Remove a comment from the deck.
    pub fn remove_comment(&mut self, comment_id: &str) -> Result<(), SlidesError> {
        self.engine
            .remove_comment(&EditCtx::local("danmo-ui"), comment_id)
            .map_err(|error| SlidesError(error.to_string()))?;
        self.refresh()
    }

    /// Set a slide's speaker notes; empty text clears them.
    pub fn set_slide_notes(&mut self, index: usize, text: &str) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(index)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        self.engine
            .set_slide_notes(&EditCtx::local("danmo-ui"), &slide_id, text)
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

    /// Move a shape one step forward (later) or backward (earlier) in paint order.
    pub fn arrange_shape_step(
        &mut self,
        slide: usize,
        shape_id: &str,
        forward: bool,
    ) -> Result<(), SlidesError> {
        let slide_id = self
            .slide_id(slide)
            .ok_or_else(|| SlidesError("幻灯片不存在".to_owned()))?;
        let context = EditCtx::local("danmo-ui");
        if forward {
            self.engine
                .bring_shape_forward(&context, &slide_id, shape_id)
                .map_err(|error| SlidesError(error.to_string()))?;
        } else {
            self.engine
                .send_shape_backward(&context, &slide_id, shape_id)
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

    /// Paste a copied shape at `clip.rect` offset by `offset`, keeping fill,
    /// stroke and (for text boxes) the text content.
    pub fn paste_shape(
        &mut self,
        slide: usize,
        clip: &ShapeClip,
        offset: (f32, f32),
    ) -> Result<String, SlidesError> {
        let moved = (
            clip.rect.0 + offset.0,
            clip.rect.1 + offset.1,
            clip.rect.2,
            clip.rect.3,
        );
        let shape_id = if clip.text_box {
            self.add_text_box(slide, moved, clip.text.as_deref().unwrap_or(""))?
        } else {
            self.add_shape(slide, &clip.geometry, moved, clip.fill.as_deref())?
        };
        if let Some((color, width)) = &clip.stroke {
            self.set_shape_stroke(slide, &shape_id, color.as_deref(), Some(*width))?;
        }
        Ok(shape_id)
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

    /// Align a shape to an edge or the center of its slide in slide pixels.
    pub fn align_shape(
        &mut self,
        slide: usize,
        shape_id: &str,
        alignment: ShapeAlignment,
    ) -> Result<(), SlidesError> {
        let Some((x, y, width, height)) = self.shape_rect(slide, shape_id) else {
            return Err(SlidesError("形状不存在".to_owned()));
        };
        let (slide_w, slide_h) = self.slide_size();
        let (x, y) = match alignment {
            ShapeAlignment::Left => (0.0, y),
            ShapeAlignment::HorizontalCenter => (((slide_w - width) / 2.0).max(0.0), y),
            ShapeAlignment::Right => ((slide_w - width).max(0.0), y),
            ShapeAlignment::Top => (x, 0.0),
            ShapeAlignment::VerticalCenter => (x, ((slide_h - height) / 2.0).max(0.0)),
            ShapeAlignment::Bottom => (x, (slide_h - height).max(0.0)),
        };
        self.move_shape(slide, shape_id, x, y)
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

/// A table structure action from the ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableAction {
    InsertRowBefore,
    InsertRowAfter,
    DeleteRow,
    InsertColumnBefore,
    InsertColumnAfter,
    InsertColumnBeforeCopy,
    InsertColumnAfterCopy,
    DeleteColumn,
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

fn shape_adjustment_presets(geometry: &str) -> Vec<(&'static str, Vec<(&'static str, f64)>)> {
    match geometry {
        "roundRect" => vec![
            ("直角", vec![("adj", 0.0)]),
            ("小圆角", vec![("adj", 0.08)]),
            ("中圆角", vec![("adj", 0.16)]),
            ("大圆角", vec![("adj", 0.3)]),
            ("胶囊", vec![("adj", 0.5)]),
        ],
        "star5" => vec![
            ("尖锐五角星", vec![("adj", 0.1)]),
            ("标准五角星", vec![("adj", 0.19)]),
            ("圆润五角星", vec![("adj", 0.3)]),
            ("饱满五角星", vec![("adj", 0.45)]),
        ],
        "rightArrow" => vec![
            ("细箭头", vec![("adj1", 0.25), ("adj2", 0.5)]),
            ("标准箭头", vec![("adj1", 0.5), ("adj2", 0.5)]),
            ("粗箭头", vec![("adj1", 0.75), ("adj2", 0.5)]),
            ("短箭头", vec![("adj1", 0.5), ("adj2", 0.25)]),
            ("长箭头", vec![("adj1", 0.5), ("adj2", 0.75)]),
        ],
        "triangle" => vec![
            ("左偏三角形", vec![("adj", 0.2)]),
            ("等腰三角形", vec![("adj", 0.5)]),
            ("右偏三角形", vec![("adj", 0.8)]),
        ],
        "chevron" => vec![
            ("浅燕尾", vec![("adj", 0.25)]),
            ("标准燕尾", vec![("adj", 0.5)]),
            ("深燕尾", vec![("adj", 0.8)]),
        ],
        _ => Vec::new(),
    }
}

fn collect_layout_placeholders(
    shapes: &[betteroffice_pptx::ShapeNode],
    out: &mut Vec<(u32, betteroffice_pptx::Placeholder)>,
) {
    for shape in shapes {
        match shape {
            betteroffice_pptx::ShapeNode::Shape(shape) => {
                if let Some(placeholder) = &shape.base.placeholder {
                    out.push((shape.base.id, placeholder.clone()));
                }
            }
            betteroffice_pptx::ShapeNode::Picture(shape) => {
                if let Some(placeholder) = &shape.base.placeholder {
                    out.push((shape.base.id, placeholder.clone()));
                }
            }
            betteroffice_pptx::ShapeNode::GraphicFrame(shape) => {
                if let Some(placeholder) = &shape.base.placeholder {
                    out.push((shape.base.id, placeholder.clone()));
                }
            }
            betteroffice_pptx::ShapeNode::Group(group) => {
                if let Some(placeholder) = &group.base.placeholder {
                    out.push((group.base.id, placeholder.clone()));
                }
                collect_layout_placeholders(&group.children, out);
            }
        }
    }
}

fn collect_snapshot_placeholders(
    shapes: &[betteroffice_pptx::ShapeSnapshot],
    out: &mut Vec<(String, betteroffice_pptx::Placeholder)>,
) {
    for shape in shapes {
        if let Some(placeholder) = &shape.placeholder {
            out.push((shape.id.clone(), placeholder.clone()));
        }
        collect_snapshot_placeholders(&shape.children, out);
    }
}

fn bullet_active(json: Option<&str>) -> bool {
    let Some(json) = json else {
        return false;
    };
    let compact = json.replace(' ', "");
    !compact.is_empty() && compact != "null" && !compact.contains("\"type\":\"none\"")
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
    /// Row and column of the active table cell on the selected table shape.
    selected_cell: Option<(usize, usize)>,
    drag: Option<DragShape>,
    /// A shape copied within this view, pasted 24px down the diagonal.
    copied: Option<ShapeClip>,
    transform: Option<Transforming>,
    image_picker: Option<ImagePicker>,
    /// A thumbnail being dragged to a new position.
    thumb_drag: Option<usize>,
    notes_open: bool,
    notes_slide: usize,
    notes_draft: String,
    notes_dirty: bool,
    comments_open: bool,
    comment_reply_to: Option<String>,
    comment_reply_draft: String,
    search_open: bool,
    search: String,
    search_hits: Vec<(usize, String)>,
    search_index: usize,
    replace_open: bool,
    replace_with: String,
    replace_status: Option<String>,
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
            selected_cell: None,
            drag: None,
            copied: None,
            transform: None,
            image_picker: None,
            thumb_drag: None,
            notes_open: false,
            notes_slide: 0,
            notes_draft: String::new(),
            notes_dirty: false,
            comments_open: false,
            comment_reply_to: None,
            comment_reply_draft: String::new(),
            search_open: false,
            search: String::new(),
            search_hits: Vec::new(),
            search_index: 0,
            replace_open: false,
            replace_with: String::new(),
            replace_status: None,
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
        self.set_read_only(true);
        self
    }

    /// Switch between read-only preview and editable mode (reveals the
    /// editing ribbon when editable).
    pub fn set_read_only(&mut self, read_only: bool) {
        if read_only {
            self.meta.save_policy = SavePolicy::ReadOnly;
            self.meta.capabilities.edit = false;
            self.meta.capabilities.save = false;
            self.meta.capabilities.save_copy = false;
            self.editing = None;
            self.selected = None;
            self.thumb_drag = None;
            self.transform = None;
        } else {
            self.meta.save_policy = SavePolicy::Editable;
            self.meta.capabilities.edit = true;
            self.meta.capabilities.save = true;
            self.meta.capabilities.save_copy = true;
        }
    }

    pub fn is_read_only(&self) -> bool {
        !self.editable()
    }

    /// Clear the dirty flag after the host has persisted the deck.
    pub fn mark_clean(&mut self) {
        self.dirty = false;
        self.meta.dirty = false;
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

    /// Select a shape on a slide, clearing any active table cell.
    pub fn select_shape(&mut self, slide: usize, shape_id: &str) {
        self.current = slide.min(self.presentation.slide_count().saturating_sub(1));
        self.selected = Some(shape_id.to_owned());
        self.selected_cell = None;
        self.editing = None;
    }

    /// Row and column of the active table cell on the selected shape.
    pub fn selected_table_cell(&self) -> Option<(usize, usize)> {
        self.selected_cell
    }

    pub fn notes_open(&self) -> bool {
        self.notes_open
    }

    pub fn set_notes_open(&mut self, open: bool) {
        if open && !self.notes_open {
            self.sync_notes();
        }
        self.notes_open = open;
    }

    pub fn comments_open(&self) -> bool {
        self.comments_open
    }

    pub fn set_comments_open(&mut self, open: bool) {
        self.comments_open = open;
    }

    fn sync_notes(&mut self) {
        self.notes_slide = self.current;
        self.notes_draft = self
            .presentation
            .slide(self.current)
            .map(|slide| slide.notes.clone())
            .unwrap_or_default();
        self.notes_dirty = false;
    }

    pub fn set_current(&mut self, index: usize) {
        self.current = index.min(self.presentation.slide_count().saturating_sub(1));
        self.selected_cell = None;
    }

    /// Whether the toolbar search field is open.
    pub fn search_open(&self) -> bool {
        self.search_open
    }

    /// Open the toolbar search field.
    pub fn open_search(&mut self) {
        self.search_open = true;
    }

    /// The current slide text search query.
    pub fn search(&self) -> &str {
        &self.search
    }

    /// Number of matching shapes across the deck.
    pub fn search_hits(&self) -> usize {
        self.search_hits.len()
    }

    /// Zero-based index of the active search hit.
    pub fn search_index(&self) -> usize {
        self.search_index
    }

    /// The selected shape id, including a shape chosen by search.
    pub fn selected_shape(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Whether the replace field is shown alongside search.
    pub fn replace_open(&self) -> bool {
        self.replace_open
    }

    /// Replace matching text in the selected shape when `all` is false, or
    /// across every slide when true.
    pub fn replace_text(
        &mut self,
        query: &str,
        replacement: &str,
        all: bool,
    ) -> Result<usize, SlidesError> {
        let count = if all {
            self.presentation.replace_all(query, replacement)?
        } else {
            let story_id = self
                .selected
                .as_deref()
                .and_then(|shape| {
                    self.presentation
                        .shape_story(self.current, shape)
                        .map(|story| story.id)
                })
                .or_else(|| {
                    self.search_hits
                        .get(self.search_index)
                        .and_then(|(slide, shape)| {
                            self.presentation
                                .shape_story(*slide, shape)
                                .map(|story| story.id)
                        })
                });
            match story_id {
                Some(story_id) => {
                    self.presentation
                        .replace_in_story(&story_id, query, replacement, false)?
                }
                None => return Ok(0),
            }
        };
        if count > 0 {
            self.dirty = true;
            self.textures.clear();
            self.order.clear();
            self.editing = None;
            self.search_hits = self.presentation.search_text(&self.search);
            if self.search_hits.is_empty() {
                self.search_index = 0;
            } else {
                self.search_index = self.search_index.min(self.search_hits.len() - 1);
                let (slide, shape) = self.search_hits[self.search_index].clone();
                self.focus_search_hit(slide, shape);
            }
        }
        Ok(count)
    }

    /// Update the search query and select its first matching shape.
    pub fn set_search(&mut self, query: impl Into<String>) {
        self.search = query.into();
        self.search_hits = self.presentation.search_text(&self.search);
        self.search_index = 0;
        if let Some((slide, shape)) = self.search_hits.first().cloned() {
            self.focus_search_hit(slide, shape);
        }
    }

    /// Jump to the next matching shape, wrapping at the end.
    pub fn next_search_hit(&mut self) {
        if self.search_hits.is_empty() {
            return;
        }
        self.search_index = (self.search_index + 1) % self.search_hits.len();
        let (slide, shape) = self.search_hits[self.search_index].clone();
        self.focus_search_hit(slide, shape);
    }

    /// Jump to the previous matching shape, wrapping at the start.
    pub fn prev_search_hit(&mut self) {
        if self.search_hits.is_empty() {
            return;
        }
        self.search_index = if self.search_index == 0 {
            self.search_hits.len() - 1
        } else {
            self.search_index - 1
        };
        let (slide, shape) = self.search_hits[self.search_index].clone();
        self.focus_search_hit(slide, shape);
    }

    fn focus_search_hit(&mut self, slide: usize, shape: String) {
        self.editing = None;
        self.current = slide.min(self.presentation.slide_count().saturating_sub(1));
        self.selected = Some(shape);
        self.selected_cell = None;
        self.error = None;
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.handle_shortcuts(ui);
        let theme = theme(ui.ctx());
        let mut do_replace = false;
        let mut do_replace_all = false;
        let mut replace = self.replace_with.clone();
        let replace_status = self.replace_status.clone();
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
                        .font(theme.font_id(danmo_ui_core::TextRole::Caption))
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
                    if IconButton::new(Icon::Search, "搜索幻灯片")
                        .selected(self.search_open)
                        .show(ui)
                        .clicked()
                    {
                        if self.search_open {
                            self.search_open = false;
                            self.replace_open = false;
                            self.replace_status = None;
                            self.search.clear();
                            self.search_hits.clear();
                            self.search_index = 0;
                        } else {
                            self.search_open = true;
                        }
                    }
                    if self.search_open {
                        let mut query = self.search.clone();
                        let search_response = TextInput::new(&mut query)
                            .placeholder("搜索幻灯片…")
                            .accessible_name("搜索幻灯片")
                            .icon(Icon::Search)
                            .width(140.0)
                            .show(ui);
                        if search_response.changed() {
                            self.set_search(query);
                        }
                        if !self.search.is_empty() {
                            ui.label(
                                RichText::new(format!(
                                    "{}/{}",
                                    if self.search_hits.is_empty() {
                                        0
                                    } else {
                                        self.search_index + 1
                                    },
                                    self.search_hits.len()
                                ))
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                            );
                            if IconButton::new(Icon::ChevronUp, "上一个命中")
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                self.prev_search_hit();
                            }
                            if IconButton::new(Icon::ChevronDown, "下一个命中")
                                .size(ControlSize::Small)
                                .show(ui)
                                .clicked()
                            {
                                self.next_search_hit();
                            }
                        }
                        if IconButton::new(Icon::Edit, "替换")
                            .size(ControlSize::Small)
                            .selected(self.replace_open)
                            .show(ui)
                            .clicked()
                        {
                            self.replace_open = !self.replace_open;
                        }
                        if self.replace_open {
                            TextInput::new(&mut replace)
                                .placeholder("替换为…")
                                .accessible_name("替换为")
                                .width(120.0)
                                .show(ui);
                            let can_replace = self.editable() && !self.search.trim().is_empty();
                            if Button::new("替换")
                                .size(ControlSize::Small)
                                .enabled(can_replace)
                                .show(ui)
                                .clicked()
                            {
                                do_replace = true;
                            }
                            if Button::new("全部替换")
                                .size(ControlSize::Small)
                                .enabled(can_replace)
                                .show(ui)
                                .clicked()
                            {
                                do_replace_all = true;
                            }
                            if let Some(status) = &replace_status {
                                ui.label(
                                    RichText::new(status)
                                        .font(theme.small_font())
                                        .color(theme.palette.label_tertiary),
                                );
                            }
                        }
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
                        ui.add_space(4.0);
                        if Button::new("演讲者备注")
                            .icon(Icon::FileText)
                            .size(ControlSize::Small)
                            .selected(self.notes_open)
                            .show(ui)
                            .clicked()
                        {
                            let open = !self.notes_open;
                            self.set_notes_open(open);
                        }
                        ui.add_space(4.0);
                        if Button::new("批注")
                            .icon(Icon::List)
                            .size(ControlSize::Small)
                            .selected(self.comments_open)
                            .show(ui)
                            .clicked()
                        {
                            self.comments_open = !self.comments_open;
                        }
                    });
                });
            });

        self.replace_with = replace;
        if do_replace || do_replace_all {
            let query = self.search.clone();
            let replacement = self.replace_with.clone();
            match self.replace_text(&query, &replacement, do_replace_all) {
                Ok(0) => self.replace_status = Some("未找到匹配".to_owned()),
                Ok(count) => self.replace_status = Some(format!("已替换 {count} 处")),
                Err(error) => self.replace_status = Some(error.to_string()),
            }
        }

        if self.notes_open && self.notes_slide != self.current {
            self.sync_notes();
        }
        if self.editable() {
            self.show_tools(ui);
        }

        if let Some(error) = self.error.clone() {
            egui::Frame::new()
                .fill(theme.palette.bg_page)
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(error)
                                .font(theme.small_font())
                                .color(theme.palette.danger),
                        );
                        if ui.small_button("关闭").clicked() {
                            self.error = None;
                        }
                    });
                });
        }

        let notes_height = if self.notes_open { 150.0 } else { 0.0 };
        let main_height = (ui.available_height() - notes_height).max(160.0);
        let total_width = ui.available_width();
        let comments_width = 260.0_f32.min((total_width * 0.34).max(180.0));
        let thumbnails_width = if self.show_thumbnails { 158.0 } else { 0.0 };
        let canvas_width = (total_width
            - thumbnails_width
            - if self.comments_open {
                comments_width + 12.0
            } else {
                0.0
            })
        .max(220.0);
        ui.allocate_ui_with_layout(
            Vec2::new(total_width, main_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.horizontal_top(|ui| {
                    if self.show_thumbnails {
                        ui.allocate_ui_with_layout(
                            Vec2::new(148.0, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| self.thumbnails(ui),
                        );
                        ui.add_space(10.0);
                    }
                    ui.allocate_ui_with_layout(
                        Vec2::new(canvas_width, ui.available_height()),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.canvas(ui),
                    );
                    if self.comments_open {
                        ui.add_space(8.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(comments_width, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| self.show_comments(ui),
                        );
                    }
                });
            },
        );
        if self.notes_open {
            self.show_notes(ui);
        }
    }

    fn show_notes(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let editable = self.editable();
        let mut save = false;
        let mut close = false;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_hairline))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("备注")
                            .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                            .color(theme.palette.label_secondary),
                    );
                    if !editable {
                        ui.label(
                            RichText::new("只读")
                                .font(theme.small_font())
                                .color(theme.palette.label_tertiary),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if IconButton::new(Icon::Close, "关闭备注")
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            close = true;
                        }
                        if editable
                            && Button::new(if self.notes_dirty {
                                "保存备注 *"
                            } else {
                                "保存备注"
                            })
                            .variant(ButtonVariant::Primary)
                            .size(ControlSize::Small)
                            .show(ui)
                            .clicked()
                        {
                            save = true;
                        }
                    });
                });
                ui.add_space(4.0);
                let response = ui.add_enabled(
                    editable,
                    egui::TextEdit::multiline(&mut self.notes_draft)
                        .id(egui::Id::unique("slides-notes"))
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("为当前幻灯片添加演讲者备注…")
                        .font(theme.font_id(danmo_ui_core::TextRole::Body))
                        .text_color(theme.palette.label_primary),
                );
                if response.changed() {
                    self.notes_dirty = true;
                }
            });
        if save {
            match self
                .presentation
                .set_slide_notes(self.current, &self.notes_draft)
            {
                Ok(()) => {
                    self.notes_dirty = false;
                    self.dirty = true;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if close {
            self.notes_open = false;
        }
    }

    fn show_comments(&mut self, ui: &mut Ui) {
        let theme = theme(ui.ctx());
        let editable = self.editable();
        let raw: Vec<SlideComment> = self
            .presentation
            .comments()
            .into_iter()
            .filter(|comment| comment.slide == self.current)
            .collect();
        let mut comments: Vec<SlideComment> = Vec::with_capacity(raw.len());
        for root in raw.iter().filter(|comment| comment.parent_id.is_none()) {
            comments.push(root.clone());
            comments.extend(
                raw.iter()
                    .filter(|reply| reply.parent_id.as_deref() == Some(root.id.as_str()))
                    .cloned(),
            );
        }
        for comment in &raw {
            if !comments.iter().any(|shown| shown.id == comment.id) {
                comments.push(comment.clone());
            }
        }
        let mut reply_draft = std::mem::take(&mut self.comment_reply_draft);
        let replying_to = self.comment_reply_to.clone();
        let mut resolve_action: Option<(String, bool)> = None;
        let mut delete_action: Option<String> = None;
        let mut start_reply: Option<String> = None;
        let mut cancel_reply = false;
        let mut send_reply: Option<String> = None;
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .stroke(egui::Stroke::new(1.0, theme.palette.border_hairline))
            .corner_radius(CornerRadius::same(theme.radius.control))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(format!("批注 ({})", comments.len()))
                        .font(theme.font_id(danmo_ui_core::TextRole::Nav))
                        .color(theme.palette.label_primary),
                );
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .id_salt("slides-comments")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if comments.is_empty() {
                            ui.label(
                                RichText::new("本页没有批注")
                                    .font(theme.small_font())
                                    .color(theme.palette.label_quaternary),
                            );
                        }
                        for comment in &comments {
                            let is_reply = comment.parent_id.is_some();
                            egui::Frame::new()
                                .fill(theme.palette.surface_inset)
                                .stroke(egui::Stroke::new(1.0, theme.palette.border_subtle))
                                .corner_radius(CornerRadius::same(theme.radius.button))
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    let mut meta = comment.author.clone();
                                    if comment.resolved {
                                        meta.push_str(" · 已解决");
                                    }
                                    if is_reply {
                                        meta.push_str(" · 回复");
                                    }
                                    if !meta.is_empty() {
                                        ui.label(
                                            RichText::new(meta)
                                                .font(theme.small_font())
                                                .color(theme.palette.label_tertiary),
                                        );
                                    }
                                    let text = if comment.text.is_empty() {
                                        "（无正文）"
                                    } else {
                                        comment.text.as_str()
                                    };
                                    let body = if is_reply {
                                        format!("↳ {text}")
                                    } else {
                                        text.to_owned()
                                    };
                                    ui.label(
                                        RichText::new(body)
                                            .font(theme.font_id(danmo_ui_core::TextRole::Caption))
                                            .color(theme.palette.label_secondary),
                                    );
                                    if editable {
                                        ui.add_space(4.0);
                                        if replying_to.as_deref() == Some(comment.id.as_str()) {
                                            TextInput::new(&mut reply_draft)
                                                .placeholder("输入回复…")
                                                .accessible_name("回复内容")
                                                .show(ui);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                if Button::new("发送回复")
                                                    .size(ControlSize::Small)
                                                    .show(ui)
                                                    .clicked()
                                                {
                                                    send_reply = Some(comment.id.clone());
                                                }
                                                if Button::new("取消回复")
                                                    .size(ControlSize::Small)
                                                    .show(ui)
                                                    .clicked()
                                                {
                                                    cancel_reply = true;
                                                }
                                            });
                                        } else {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                if !is_reply {
                                                    let toggle = if comment.resolved {
                                                        "重新打开"
                                                    } else {
                                                        "标记已解决"
                                                    };
                                                    let toggle_label =
                                                        format!("{toggle}：{}", comment.author);
                                                    if Button::new(&toggle_label)
                                                        .size(ControlSize::Small)
                                                        .show(ui)
                                                        .clicked()
                                                    {
                                                        resolve_action = Some((
                                                            comment.id.clone(),
                                                            !comment.resolved,
                                                        ));
                                                    }
                                                    let reply_label =
                                                        format!("回复批注：{}", comment.author);
                                                    if IconButton::new(Icon::Send, &reply_label)
                                                        .size(ControlSize::Small)
                                                        .show(ui)
                                                        .clicked()
                                                    {
                                                        start_reply = Some(comment.id.clone());
                                                    }
                                                }
                                                let delete_label =
                                                    format!("删除批注：{}", comment.author);
                                                if IconButton::new(Icon::Trash, &delete_label)
                                                    .size(ControlSize::Small)
                                                    .show(ui)
                                                    .clicked()
                                                {
                                                    delete_action = Some(comment.id.clone());
                                                }
                                            });
                                        }
                                    }
                                });
                            ui.add_space(6.0);
                        }
                    });
            });
        if let Some((comment_id, resolved)) = resolve_action {
            match self
                .presentation
                .set_comment_resolved(&comment_id, resolved)
            {
                Ok(()) => self.dirty = true,
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if let Some(comment_id) = delete_action {
            match self.presentation.remove_comment(&comment_id) {
                Ok(()) => {
                    self.dirty = true;
                    if self.comment_reply_to.as_deref() == Some(comment_id.as_str()) {
                        self.comment_reply_to = None;
                        reply_draft.clear();
                    }
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if let Some(comment_id) = start_reply {
            self.comment_reply_to = Some(comment_id);
            reply_draft.clear();
        }
        if cancel_reply {
            self.comment_reply_to = None;
            reply_draft.clear();
        }
        if let Some(comment_id) = send_reply {
            match self
                .presentation
                .reply_to_comment(&comment_id, reply_draft.trim(), "Danmo")
            {
                Ok(_) => {
                    self.dirty = true;
                    self.comment_reply_to = None;
                    reply_draft.clear();
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        self.comment_reply_draft = reply_draft;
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
                                self.selected_cell = None;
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
        let mut click_cell: Option<Option<(usize, usize)>> = None;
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
                                    self.selected_cell = self
                                        .presentation
                                        .table_cell_at(current, x, y)
                                        .map(|(_, _, row, column)| (row, column));
                                    open_story = story;
                                }
                            }
                        } else if response.clicked() {
                            if let Some(pos) = response.interact_pointer_pos() {
                                let (x, y) = to_slide(pos);
                                click_cell = Some(
                                    self.presentation
                                        .table_cell_at(current, x, y)
                                        .map(|(_, _, row, column)| (row, column)),
                                );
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
            self.selected_cell = click_cell.flatten();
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
        let mut duplicate_slide = false;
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
        let bullets = face.as_ref().is_some_and(|face| face.bullets);
        let strike = face
            .as_ref()
            .and_then(|face| face.style.strike.as_deref())
            .is_some_and(|value| matches!(value, "sngStrike" | "dblStrike"));
        let size = face
            .as_ref()
            .and_then(|face| face.style.font_size_pt)
            .unwrap_or(18.0);
        let shape_id = self.selected.clone();
        let current_stroke = shape_id
            .as_ref()
            .and_then(|id| self.presentation.shape_stroke(self.current, id));
        let current_stroke_color = current_stroke
            .as_ref()
            .and_then(|(color, _)| color.clone())
            .unwrap_or_else(|| fill_hex(theme.palette.label_secondary));
        let current_stroke_width = current_stroke
            .as_ref()
            .map(|(_, width)| *width)
            .unwrap_or(1.0);
        let mut fill_choice: Option<Option<String>> = None;
        let mut stroke_choice: Option<Option<(String, f64)>> = None;
        let mut arrange: Option<bool> = None;
        let mut arrange_step: Option<bool> = None;
        let mut align_shape: Option<ShapeAlignment> = None;
        let mut background_choice: Option<Option<String>> = None;
        let mut layout_choice: Option<String> = None;
        let mut adjustment_choice: Option<Vec<(&'static str, f64)>> = None;
        let layouts = self.presentation.slide_layouts();
        let adjustment_presets = shape_id
            .as_deref()
            .and_then(|id| self.presentation.shape_geometry(self.current, id))
            .map(|geometry| shape_adjustment_presets(&geometry))
            .unwrap_or_default();
        let mut table_action: Option<TableAction> = None;
        let table_dims = shape_id
            .as_deref()
            .and_then(|id| self.presentation.table_dimensions(self.current, id));
        let table_cell = match (table_dims, self.selected_cell) {
            (Some((rows, columns)), Some((row, column))) => (
                row.min(rows.saturating_sub(1)),
                column.min(columns.saturating_sub(1)),
            ),
            _ => (0, 0),
        };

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
                        if ribbon_action(ui, Icon::Copy, "复制幻灯片", true) {
                            duplicate_slide = true;
                        }
                        if ribbon_action(
                            ui,
                            Icon::Trash,
                            "删除幻灯片",
                            self.presentation.slide_count() > 1,
                        ) {
                            delete_slide = true;
                        }
                        MenuButton::new("幻灯片设置")
                            .icon(Icon::Palette)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for layout in &layouts {
                                    if menu_item(ui, &layout.name, None, None, false).clicked() {
                                        layout_choice = Some(layout.part_path.clone());
                                    }
                                }
                                ui.separator();
                                if menu_item(ui, "默认背景", None, None, false).clicked() {
                                    background_choice = Some(None);
                                }
                                for (label, color) in [
                                    ("强调色", fill_hex(theme.palette.accent)),
                                    ("浅强调", fill_hex(theme.palette.accent_tint)),
                                    ("深色", fill_hex(theme.palette.label_primary)),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        background_choice = Some(Some(color));
                                    }
                                }
                            });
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
                        if ribbon_toggle(ui, Icon::Minus, "删除线", strike) && enabled {
                            if let Some(face) = &face {
                                let patch = betteroffice_pptx::TextStylePatch {
                                    strike: Some(
                                        if strike { "noStrike" } else { "sngStrike" }.to_owned(),
                                    ),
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
                                .font(theme.small_font())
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
                        MenuButton::new("字号预设")
                            .icon(Icon::TextBox)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for preset in [
                                    10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0,
                                    40.0, 48.0, 54.0, 60.0, 72.0,
                                ] {
                                    if menu_item(
                                        ui,
                                        &format!("{preset:.0} pt"),
                                        None,
                                        None,
                                        !enabled,
                                    )
                                    .clicked()
                                        && enabled
                                    {
                                        if let Some(face) = &face {
                                            let patch = betteroffice_pptx::TextStylePatch {
                                                font_size_pt: Some(preset),
                                                ..Default::default()
                                            };
                                            if let Err(error) =
                                                self.presentation.format_story(&face.id, &patch)
                                            {
                                                self.error = Some(error.to_string());
                                            }
                                            invalidate = true;
                                        }
                                    }
                                }
                            });
                        MenuButton::new("文字颜色")
                            .icon(Icon::Palette)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, color) in [
                                    ("主要文字", fill_hex(theme.palette.label_primary)),
                                    ("强调色", fill_hex(theme.palette.accent)),
                                    ("危险色", fill_hex(theme.palette.danger)),
                                    ("白色", "#ffffff".to_owned()),
                                ] {
                                    if menu_item(ui, label, None, None, !enabled).clicked()
                                        && enabled
                                    {
                                        if let Some(face) = &face {
                                            let patch = betteroffice_pptx::TextStylePatch {
                                                color: Some(color),
                                                ..Default::default()
                                            };
                                            if let Err(error) =
                                                self.presentation.format_story(&face.id, &patch)
                                            {
                                                self.error = Some(error.to_string());
                                            }
                                            invalidate = true;
                                        }
                                    }
                                }
                            });
                        MenuButton::new("文字位置")
                            .icon(Icon::MoreHorizontal)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, value) in
                                    [("正常", 0.0), ("上标", 30.0), ("下标", -25.0)]
                                {
                                    if menu_item(ui, label, None, None, !enabled).clicked()
                                        && enabled
                                    {
                                        if let Some(face) = &face {
                                            let patch = betteroffice_pptx::TextStylePatch {
                                                baseline_pct: Some(value),
                                                ..Default::default()
                                            };
                                            if let Err(error) =
                                                self.presentation.format_story(&face.id, &patch)
                                            {
                                                self.error = Some(error.to_string());
                                            }
                                            invalidate = true;
                                        }
                                    }
                                }
                            });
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
                        if ribbon_toggle(ui, Icon::List, "项目符号", bullets) && enabled {
                            if let Some(face) = &face {
                                if let Err(error) =
                                    self.presentation.set_story_bullets(&face.id, !bullets)
                                {
                                    self.error = Some(error.to_string());
                                }
                                invalidate = true;
                            }
                        }
                    });
                    ribbon_divider(ui);
                    ribbon_group(ui, "表格", |ui| {
                        let enabled = table_dims.is_some();
                        MenuButton::new("表格行列")
                            .icon(Icon::Grid)
                            .icon_only(true)
                            .show(ui, |ui| {
                                let rows = table_dims.map_or(0, |(rows, _)| rows);
                                let columns = table_dims.map_or(0, |(_, columns)| columns);
                                for (label, action, allowed) in [
                                    ("上方插入行", TableAction::InsertRowBefore, enabled),
                                    ("下方插入行", TableAction::InsertRowAfter, enabled),
                                    ("删除行", TableAction::DeleteRow, enabled && rows > 1),
                                    ("左侧插入列", TableAction::InsertColumnBefore, enabled),
                                    ("右侧插入列", TableAction::InsertColumnAfter, enabled),
                                    (
                                        "左侧插入同宽列",
                                        TableAction::InsertColumnBeforeCopy,
                                        enabled,
                                    ),
                                    (
                                        "右侧插入同宽列",
                                        TableAction::InsertColumnAfterCopy,
                                        enabled,
                                    ),
                                    ("删除列", TableAction::DeleteColumn, enabled && columns > 1),
                                ] {
                                    if menu_item(ui, label, None, None, !allowed).clicked()
                                        && allowed
                                    {
                                        table_action = Some(action);
                                    }
                                }
                            });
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
                                for (label, color) in [
                                    ("主题描边", fill_hex(theme.palette.label_secondary)),
                                    ("强调色", fill_hex(theme.palette.accent)),
                                    ("危险色", fill_hex(theme.palette.danger)),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        stroke_choice = Some(Some((color, current_stroke_width)));
                                    }
                                }
                            });
                        MenuButton::new("边框粗细")
                            .icon(Icon::MoreHorizontal)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, width) in [("1 磅", 1.0), ("2 磅", 2.0)] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        stroke_choice =
                                            Some(Some((current_stroke_color.clone(), width)));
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
                                if menu_item(ui, "上移一层", None, None, false).clicked() {
                                    arrange_step = Some(true);
                                }
                                if menu_item(ui, "下移一层", None, None, false).clicked() {
                                    arrange_step = Some(false);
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
                                        match self.presentation.paste_shape(
                                            self.current,
                                            &clip,
                                            (24.0, 24.0),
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
                                ui.separator();
                                if adjustment_presets.is_empty() {
                                    menu_item(ui, "形状无可调参数", None, None, true);
                                } else {
                                    for (label, adjustments) in &adjustment_presets {
                                        if menu_item(ui, label, None, None, false).clicked() {
                                            adjustment_choice = Some(adjustments.clone());
                                        }
                                    }
                                }
                            });
                        MenuButton::new("对齐幻灯片")
                            .icon(Icon::AlignCenter)
                            .icon_only(true)
                            .show(ui, |ui| {
                                for (label, value) in [
                                    ("左对齐", ShapeAlignment::Left),
                                    ("水平居中", ShapeAlignment::HorizontalCenter),
                                    ("右对齐", ShapeAlignment::Right),
                                    ("顶部对齐", ShapeAlignment::Top),
                                    ("垂直居中", ShapeAlignment::VerticalCenter),
                                    ("底部对齐", ShapeAlignment::Bottom),
                                ] {
                                    if menu_item(ui, label, None, None, false).clicked() {
                                        align_shape = Some(value);
                                    }
                                }
                            });
                    });
                });
            });

        if let (Some(shape_id), Some(action), Some((rows, columns))) =
            (&shape_id, table_action, table_dims)
        {
            let (row, column) = table_cell;
            let result = match action {
                TableAction::InsertRowBefore => self.presentation.insert_table_row(
                    self.current,
                    shape_id,
                    row,
                    false,
                    &vec![String::new(); columns],
                ),
                TableAction::InsertRowAfter => self.presentation.insert_table_row(
                    self.current,
                    shape_id,
                    row,
                    true,
                    &vec![String::new(); columns],
                ),
                TableAction::DeleteRow => {
                    self.presentation
                        .delete_table_row(self.current, shape_id, row)
                }
                TableAction::InsertColumnBefore => self.presentation.insert_table_column(
                    self.current,
                    shape_id,
                    column,
                    false,
                    &vec![String::new(); rows],
                ),
                TableAction::InsertColumnAfter => self.presentation.insert_table_column(
                    self.current,
                    shape_id,
                    column,
                    true,
                    &vec![String::new(); rows],
                ),
                TableAction::InsertColumnBeforeCopy => {
                    self.presentation.insert_table_column_copy_width(
                        self.current,
                        shape_id,
                        column,
                        false,
                        &vec![String::new(); rows],
                    )
                }
                TableAction::InsertColumnAfterCopy => {
                    self.presentation.insert_table_column_copy_width(
                        self.current,
                        shape_id,
                        column,
                        true,
                        &vec![String::new(); rows],
                    )
                }
                TableAction::DeleteColumn => {
                    self.presentation
                        .delete_table_column(self.current, shape_id, column)
                }
            };
            match result {
                Ok(()) => {
                    self.selected_cell = Some(match action {
                        TableAction::InsertRowBefore => (row + 1, column),
                        TableAction::InsertRowAfter => (row, column),
                        TableAction::DeleteRow => (row.min(rows.saturating_sub(2)), column),
                        TableAction::InsertColumnBefore | TableAction::InsertColumnBeforeCopy => {
                            (row, column + 1)
                        }
                        TableAction::InsertColumnAfter | TableAction::InsertColumnAfterCopy => {
                            (row, column)
                        }
                        TableAction::DeleteColumn => (row, column.min(columns.saturating_sub(2))),
                    });
                    invalidate = true;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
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
            if let Some(stroke) = stroke_choice {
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
            if let Some(forward) = arrange_step {
                if let Err(error) =
                    self.presentation
                        .arrange_shape_step(self.current, shape_id, forward)
                {
                    self.error = Some(error.to_string());
                }
                invalidate = true;
            }
            if let Some(alignment) = align_shape {
                if let Err(error) = self
                    .presentation
                    .align_shape(self.current, shape_id, alignment)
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
        if duplicate_slide {
            if let Err(error) = self.presentation.duplicate_slide(self.current) {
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
        if let Some(background) = background_choice {
            match self
                .presentation
                .set_slide_background(self.current, background.as_deref())
            {
                Ok(()) => {
                    self.dirty = true;
                    invalidate = true;
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if let Some(layout) = layout_choice {
            match self.presentation.set_slide_layout(self.current, &layout) {
                Ok(()) => invalidate = true,
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        if let (Some(shape_id), Some(adjustments)) = (&shape_id, adjustment_choice) {
            let adjustments: BTreeMap<String, f64> = adjustments
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect();
            match self
                .presentation
                .set_shape_adjustments(self.current, shape_id, &adjustments)
            {
                Ok(()) => invalidate = true,
                Err(error) => self.error = Some(error.to_string()),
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
                            .font(theme.small_font())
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
                    if IconButton::new(Icon::Minus, "删除线")
                        .size(ControlSize::Small)
                        .show(ui)
                        .clicked()
                    {
                        format = Some(betteroffice_pptx::TextStylePatch {
                            strike: Some("sngStrike".to_owned()),
                            ..Default::default()
                        });
                    }
                    MenuButton::new("文字颜色")
                        .icon(Icon::Palette)
                        .icon_only(true)
                        .show(ui, |ui| {
                            for (label, color) in [
                                ("主要文字", fill_hex(theme.palette.label_primary)),
                                ("强调色", fill_hex(theme.palette.accent)),
                                ("危险色", fill_hex(theme.palette.danger)),
                            ] {
                                if menu_item(ui, label, None, None, false).clicked() {
                                    format = Some(betteroffice_pptx::TextStylePatch {
                                        color: Some(color),
                                        ..Default::default()
                                    });
                                }
                            }
                        });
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
    fn sets_and_clears_slide_background_through_the_engine() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        presentation
            .set_slide_background(0, Some("#4f8cff"))
            .expect("background");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let background = snapshot.slides[0]
            .background
            .as_ref()
            .expect("background fill");
        assert_eq!(background.fill_type, "solid");
        assert!(background
            .color
            .as_ref()
            .and_then(|color| color.rgb.as_deref())
            .is_some_and(
                |rgb| rgb.eq_ignore_ascii_case("4f8cff") || rgb.eq_ignore_ascii_case("#4f8cff")
            ));
        presentation
            .set_slide_background(0, None)
            .expect("clear background");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        assert!(snapshot.slides[0].background.is_none());
    }

    #[test]
    fn edits_slide_comments_through_the_engine() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        assert!(presentation.comments().is_empty());
        let id = presentation
            .add_slide_comment(0, "Ada", "请补充数据来源")
            .expect("add comment");
        let comments = presentation.comments();
        assert_eq!(comments.len(), 1);
        assert_eq!(comments[0].id, id);
        assert_eq!(comments[0].slide, 0);
        assert_eq!(comments[0].author, "Ada");
        assert_eq!(comments[0].text, "请补充数据来源");
        assert!(!comments[0].resolved);
        presentation
            .set_comment_resolved(&id, true)
            .expect("resolve");
        assert!(presentation.comments()[0].resolved);
        presentation
            .set_comment_resolved(&id, false)
            .expect("reopen");
        assert!(!presentation.comments()[0].resolved);
        assert!(presentation.reply_to_comment(&id, "   ", "Bob").is_err());
        assert!(presentation.reply_to_comment(&id, "已补充", "  ").is_err());
        let reply = presentation
            .reply_to_comment(&id, "已补充", "Bob")
            .expect("reply");
        let comments = presentation.comments();
        assert_eq!(comments.len(), 2);
        let reply_comment = comments
            .iter()
            .find(|comment| comment.id == reply)
            .expect("reply comment");
        assert_eq!(reply_comment.author, "Bob");
        assert_eq!(reply_comment.text, "已补充");
        assert_eq!(reply_comment.slide, 0);
        assert_eq!(reply_comment.parent_id.as_deref(), Some(id.as_str()));
        assert!(presentation
            .reply_to_comment(&reply, "嵌套回复", "Bob")
            .is_err());
        presentation.remove_comment(&id).expect("remove");
        assert!(presentation.comments().is_empty());
    }

    #[test]
    fn edits_speaker_notes_through_the_engine() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        assert!(presentation.slide(0).expect("slide").notes.is_empty());
        presentation
            .set_slide_notes(0, "第一页讲解要点")
            .expect("set notes");
        assert_eq!(
            presentation.slide(0).expect("slide").notes,
            "第一页讲解要点"
        );
        presentation.set_slide_notes(0, "").expect("clear notes");
        assert!(presentation.slide(0).expect("slide").notes.is_empty());
    }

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
    fn replaces_text_across_slides_and_preserves_runs() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        assert!(presentation.replace_all("  ", "x").is_err());
        let count = presentation.replace_all("slides", "Deck").expect("replace");
        assert!(count >= 1);
        assert!(presentation.search_text("slides").is_empty());
        let (_story, text) = presentation.story_at(0, 100.0, 60.0).expect("title story");
        assert!(text.contains("Deck Surface"));
        let reopened =
            Presentation::from_bytes(presentation.save_bytes().expect("save")).expect("reopen");
        assert!(reopened
            .slide(0)
            .expect("slide")
            .plain_text()
            .contains("Deck Surface"));
    }

    #[test]
    fn edits_story_lines_preserving_styles_and_breaks() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let shape = presentation
            .add_text_box(0, (60.0, 60.0, 260.0, 120.0), "第一段")
            .expect("text box");
        let story_id = presentation.shape_story(0, &shape).expect("story face").id;
        let patch = |bold: Option<bool>, italic: Option<bool>, underline: Option<&str>| {
            betteroffice_pptx::TextStylePatch {
                bold,
                italic,
                underline: underline.map(str::to_owned),
                ..Default::default()
            }
        };
        presentation
            .set_story_lines(
                &story_id,
                &["第一段".into(), "第二段".into(), "第三段".into()],
            )
            .expect("three paragraphs");
        presentation
            .format_story_range(&story_id, 0, 3, &patch(Some(true), None, None))
            .expect("bold first");
        presentation
            .format_story_range(&story_id, 4, 7, &patch(None, Some(true), None))
            .expect("italic second");
        presentation
            .format_story_range(&story_id, 8, 11, &patch(None, None, Some("sng")))
            .expect("underline third");
        presentation
            .set_story_bullets(&story_id, true)
            .expect("bullets");
        presentation
            .set_story_lines(
                &story_id,
                &[
                    "第一段改".into(),
                    "第二段".into(),
                    "第三段".into(),
                    "第四段".into(),
                ],
            )
            .expect("edited lines");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|story| story.id == story_id)
            .expect("story");
        assert_eq!(story.paragraphs.len(), 4);
        let text = |paragraph: &betteroffice_pptx::ParagraphSnapshot| {
            paragraph
                .runs
                .iter()
                .map(|run| run.text.as_str())
                .collect::<String>()
        };
        assert_eq!(text(&story.paragraphs[0]), "第一段改");
        assert_eq!(text(&story.paragraphs[1]), "第二段");
        assert_eq!(text(&story.paragraphs[2]), "第三段");
        assert_eq!(text(&story.paragraphs[3]), "第四段");
        assert!(story.paragraphs[0]
            .runs
            .iter()
            .all(|run| run.style.bold == Some(true)));
        assert!(story.paragraphs[1]
            .runs
            .iter()
            .all(|run| run.style.italic == Some(true)));
        assert!(story.paragraphs[2]
            .runs
            .iter()
            .all(|run| run.style.underline.as_deref() == Some("sng")));
        assert!(story.paragraphs[3]
            .runs
            .iter()
            .all(|run| run.style.underline.as_deref() == Some("sng")));
        assert!(story
            .paragraphs
            .iter()
            .all(|paragraph| bullet_active(paragraph.bullet_json.as_deref())));
        let break_shape = presentation
            .add_text_box(0, (60.0, 220.0, 200.0, 80.0), "abcd")
            .expect("break text box");
        let break_story = presentation
            .shape_story(0, &break_shape)
            .expect("break story")
            .id;
        presentation
            .insert_paragraph_break(&break_story, 2)
            .expect("split paragraph");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|story| story.id == break_story)
            .expect("break story snapshot");
        assert_eq!(story.paragraphs.len(), 2);
        assert_eq!(story.paragraphs[0].runs[0].text, "ab");
        assert_eq!(story.paragraphs[1].runs[0].text, "cd");
        presentation
            .delete_paragraph_break(&break_story, 2)
            .expect("join paragraph");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|story| story.id == break_story)
            .expect("joined story snapshot");
        assert_eq!(story.paragraphs.len(), 1);
        assert_eq!(story.paragraphs[0].runs[0].text, "abcd");
        presentation
            .set_story_lines(&break_story, &["ok".into()])
            .expect("saveable story");
        let reopened =
            Presentation::from_bytes(presentation.save_bytes().expect("save")).expect("reopen");
        assert!(reopened.shape_count(0) >= 2);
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
    fn styles_shape_stroke_through_the_engine() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let shape = presentation
            .add_shape(0, "rect", (90.0, 90.0, 120.0, 80.0), None)
            .expect("shape");
        presentation
            .set_shape_stroke(0, &shape, Some("#ff0000"), Some(2.0))
            .expect("stroke");
        let (color, width) = presentation
            .shape_stroke(0, &shape)
            .expect("stroke snapshot");
        assert!(color.is_some());
        assert_eq!(width, 2.0);
        let clip = presentation.shape_copy(0, &shape).expect("copy shape");
        let (clip_color, clip_width) = clip.stroke.expect("copied stroke");
        assert!(clip_color.is_some());
        assert_eq!(clip_width, 2.0);
        presentation
            .set_shape_stroke(0, &shape, None, None)
            .expect("clear stroke");
        assert!(presentation.shape_stroke(0, &shape).is_none());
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
    fn toggles_story_bullets_preserving_runs() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let (story, _) = presentation
            .story_at(0, 100.0, 60.0)
            .expect("title story under the title placeholder");
        presentation
            .set_story_bullets(&story, true)
            .expect("bullets on");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story_snapshot = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|item| item.id == story)
            .expect("story");
        assert!(story_snapshot
            .paragraphs
            .iter()
            .all(|paragraph| bullet_active(paragraph.bullet_json.as_deref())));
        presentation
            .set_story_bullets(&story, false)
            .expect("bullets off");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story_snapshot = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|item| item.id == story)
            .expect("story");
        assert!(story_snapshot
            .paragraphs
            .iter()
            .all(|paragraph| !bullet_active(paragraph.bullet_json.as_deref())));
        let reopened =
            Presentation::from_bytes(presentation.save_bytes().expect("save")).expect("reopen");
        assert!(reopened.shape_count(0) > 0);
    }

    #[test]
    fn copies_and_pastes_a_text_box_with_its_text() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let shape = presentation
            .add_text_box(0, (80.0, 80.0, 200.0, 60.0), "复制文本")
            .expect("add text box");
        let clip = presentation.shape_copy(0, &shape).expect("copy text box");
        assert!(clip.text_box);
        assert_eq!(clip.text.as_deref(), Some("复制文本"));
        let pasted = presentation
            .paste_shape(0, &clip, (24.0, 24.0))
            .expect("paste text box");
        assert_ne!(pasted, shape);
        let rect = presentation.shape_rect(0, &pasted).expect("pasted rect");
        assert!((rect.0 - 104.0).abs() < 2.0);
        let summary = presentation
            .shape_summaries(0)
            .into_iter()
            .find(|summary| summary.id == pasted)
            .expect("pasted summary");
        assert_eq!(
            summary.story.map(|(_, text)| text).as_deref(),
            Some("复制文本")
        );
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
    fn aligns_a_shape_to_the_slide() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("deck");
        let shape = presentation
            .add_shape(0, "rect", (100.0, 80.0, 120.0, 60.0), Some("#ff0000"))
            .expect("add shape");
        let (slide_w, slide_h) = presentation.slide_size();
        presentation
            .align_shape(0, &shape, ShapeAlignment::Left)
            .expect("left");
        let (x, y, _, _) = presentation.shape_rect(0, &shape).expect("rect");
        assert!(x.abs() < 0.1 && (y - 80.0).abs() < 0.1);
        presentation
            .align_shape(0, &shape, ShapeAlignment::HorizontalCenter)
            .expect("center");
        let (x, _, _, _) = presentation.shape_rect(0, &shape).expect("rect");
        assert!((x - (slide_w - 120.0) / 2.0).abs() < 0.2);
        presentation
            .align_shape(0, &shape, ShapeAlignment::Right)
            .expect("right");
        let (x, _, _, _) = presentation.shape_rect(0, &shape).expect("rect");
        assert!((x - (slide_w - 120.0)).abs() < 0.2);
        presentation
            .align_shape(0, &shape, ShapeAlignment::Bottom)
            .expect("bottom");
        let (_, y, _, _) = presentation.shape_rect(0, &shape).expect("rect");
        assert!((y - (slide_h - 60.0)).abs() < 0.2);
        assert!(presentation
            .align_shape(0, "missing", ShapeAlignment::Left)
            .is_err());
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
    fn formats_story_color_strike_and_baseline() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story_id = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|story| story.length > 0)
            .expect("story")
            .id
            .clone();
        presentation
            .format_story(
                &story_id,
                &betteroffice_pptx::TextStylePatch {
                    color: Some("#ff5500".to_owned()),
                    strike: Some("sngStrike".to_owned()),
                    baseline_pct: Some(30.0),
                    ..Default::default()
                },
            )
            .expect("format story");
        let snapshot = presentation.snapshot.as_ref().expect("snapshot");
        let story = snapshot.slides[0]
            .shapes
            .iter()
            .flat_map(|shape| shape.text_stories.iter())
            .find(|story| story.id == story_id)
            .expect("story");
        let run = story
            .paragraphs
            .iter()
            .flat_map(|paragraph| paragraph.runs.iter())
            .find(|run| !run.text.is_empty())
            .expect("run");
        assert_eq!(
            run.style
                .color
                .as_deref()
                .map(|color| color.trim_start_matches('#').to_ascii_lowercase()),
            Some("ff5500".to_owned()),
            "run style: {:?}",
            run.style
        );
        assert_eq!(run.style.strike.as_deref(), Some("sngStrike"));
        assert_eq!(run.style.baseline_pct, Some(30.0));
        let reopened =
            Presentation::from_bytes(presentation.save_bytes().expect("save")).expect("reopen");
        assert!(reopened.shape_count(0) > 0);
    }

    #[test]
    fn moves_shape_one_step_in_paint_order() {
        let mut presentation = Presentation::from_bytes(SAMPLE.to_vec()).expect("parse pptx");
        let first = presentation
            .add_shape(0, "rect", (100.0, 100.0, 80.0, 60.0), Some("#ff0000"))
            .expect("first");
        let second = presentation
            .add_shape(0, "ellipse", (120.0, 120.0, 80.0, 60.0), Some("#00ff00"))
            .expect("second");
        let order = |p: &Presentation| -> Vec<String> {
            p.shape_summaries(0)
                .into_iter()
                .map(|shape| shape.id)
                .collect()
        };
        let before = order(&presentation);
        assert_eq!(before.last(), Some(&second));
        presentation
            .arrange_shape_step(0, &first, true)
            .expect("bring forward");
        let after = order(&presentation);
        assert_eq!(after.last(), Some(&first));
        presentation
            .arrange_shape_step(0, &first, false)
            .expect("send backward");
        assert_eq!(order(&presentation).last(), Some(&second));
        assert!(presentation.arrange_shape_step(0, "missing", true).is_err());
    }

    #[test]
    fn searches_slide_text_and_selects_matching_shape() {
        let mut view = SlidesView::from_bytes(SAMPLE.to_vec()).expect("view");
        view.set_search("Slides");
        assert!(view.search_hits() >= 1);
        assert_eq!(view.current_slide(), 0);
        assert!(view.selected_shape().is_some());
        view.set_search("e");
        let total = view.search_hits();
        assert!(total > 1, "deck should have several matching shapes");
        let first_slide = view.current_slide();
        view.next_search_hit();
        assert_eq!(view.search_index(), 1);
        view.prev_search_hit();
        assert_eq!(view.search_index(), 0);
        assert_eq!(view.current_slide(), first_slide);
        view.set_search("no-such-slide-text-xyz");
        assert_eq!(view.search_hits(), 0);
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
