//! Read-only Slides (pptx) surface.
//!
//! Extracts title and body text from each slide and presents it as a 16:9
//! reading canvas with a thumbnail strip. Shapes, animations and media are not
//! rendered; this is the read-only capability slice.

use egui::{Color32, CornerRadius, RichText, ScrollArea, Sense, Vec2};
use quick_xml::events::Event;
use quick_xml::Reader;

use danmo_document_core::{
    DocumentCapabilities, DocumentKind, DocumentMeta, DocumentView, EngineSnapshot, SavePolicy,
};
use danmo_ooxml::{
    append_event_text, attr, attr_qualified, relationship_map, resolve_target, Package,
};
use danmo_ui_core::Icon;
use danmo_ui_egui::{theme, Button, ControlSize, IconButton};

#[derive(Debug)]
pub struct SlidesError(pub String);

impl std::fmt::Display for SlidesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SlidesError {}

#[derive(Clone, Debug, Default)]
pub struct Slide {
    pub title: String,
    pub body: Vec<String>,
    pub notes: Vec<String>,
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

#[derive(Clone, Debug, Default)]
pub struct Presentation {
    pub slides: Vec<Slide>,
    pub title: String,
}

impl Presentation {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, SlidesError> {
        let mut package = Package::open(bytes).map_err(|error| SlidesError(error.to_string()))?;
        let presentation_xml = package
            .read_string("ppt/presentation.xml")
            .ok_or_else(|| SlidesError("缺少 ppt/presentation.xml".to_owned()))?;
        let rels = package.read_string("ppt/_rels/presentation.xml.rels");
        let target_map = relationship_map(&danmo_ooxml::parse_relationships(rels.as_deref()));

        let slide_ids = parse_slide_ids(&presentation_xml);
        let mut slides = Vec::with_capacity(slide_ids.len());
        for relationship_id in slide_ids {
            let Some(target) = target_map.get(&relationship_id) else {
                continue;
            };
            let part = resolve_target("ppt/presentation.xml", target);
            let Some(xml) = package.read_string(&part) else {
                continue;
            };
            slides.push(parse_slide(&xml));
        }
        if slides.is_empty() {
            slides.push(Slide::default());
        }
        let title = slides
            .iter()
            .find(|slide| !slide.title.is_empty())
            .map(|slide| slide.title.clone())
            .unwrap_or_else(|| "Presentation".to_owned());
        Ok(Self { slides, title })
    }

    pub fn slide_count(&self) -> usize {
        self.slides.len()
    }

    pub fn slide(&self, index: usize) -> Option<&Slide> {
        self.slides.get(index)
    }
}

fn parse_slide_ids(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut ids = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) | Ok(Event::Empty(element))
                if element.local_name().as_ref() == "sldId" =>
            {
                if let Some(id) =
                    attr_qualified(&element, "r", "id").or_else(|| attr(&element, "id"))
                {
                    ids.push(id);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    ids
}

fn parse_slide(xml: &str) -> Slide {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    struct Shape {
        title: bool,
        paragraphs: Vec<String>,
        current: String,
    }

    let mut shapes: Vec<Shape> = Vec::new();
    let mut shape: Option<Shape> = None;
    let mut in_text = false;
    let mut in_paragraph = false;

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => match element.local_name().as_ref() {
                "sp" => {
                    shape = Some(Shape {
                        title: false,
                        paragraphs: Vec::new(),
                        current: String::new(),
                    });
                }
                "ph" if shape.is_some() => {
                    let placeholder = attr(&element, "type").unwrap_or_default();
                    if placeholder == "title" || placeholder == "ctrTitle" {
                        if let Some(shape) = &mut shape {
                            shape.title = true;
                        }
                    }
                }
                "p" if shape.is_some() => {
                    in_paragraph = true;
                    if let Some(shape) = &mut shape {
                        shape.current.clear();
                    }
                }
                "t" => in_text = true,
                _ => {}
            },
            Ok(Event::End(element)) => match element.local_name().as_ref() {
                "t" => in_text = false,
                "p" if in_paragraph => {
                    in_paragraph = false;
                    if let Some(shape) = &mut shape {
                        let text = shape.current.trim().to_owned();
                        if !text.is_empty() {
                            shape.paragraphs.push(text);
                        }
                    }
                }
                "sp" => {
                    if let Some(shape) = shape.take() {
                        if !shape.paragraphs.is_empty() {
                            shapes.push(shape);
                        }
                    }
                    in_text = false;
                    in_paragraph = false;
                }
                _ => {}
            },
            Ok(event) if in_text => {
                if let Some(shape) = &mut shape {
                    append_event_text(&mut shape.current, &event);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    let mut slide = Slide::default();
    for shape in shapes {
        if shape.title {
            slide.title = shape.paragraphs.join("\n");
        } else {
            slide.body.extend(shape.paragraphs);
        }
    }
    if slide.title.is_empty() && !slide.body.is_empty() {
        slide.title = slide.body.remove(0);
    }
    slide
}

pub struct SlidesView {
    presentation: Presentation,
    meta: DocumentMeta,
    current: usize,
    show_thumbnails: bool,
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
                    edit: false,
                    save: false,
                    save_copy: false,
                    search: false,
                    selection: true,
                    export: false,
                    toc: false,
                },
                save_policy: SavePolicy::SaveCopyOnly,
                load_state: danmo_document_core::LoadState::Ready,
                source_path: None,
                dirty: false,
            },
            presentation,
            current: 0,
            show_thumbnails: true,
        }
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

        ui.horizontal_top(|ui| {
            if self.show_thumbnails {
                ui.allocate_ui_with_layout(
                    Vec2::new(136.0, ui.available_height()),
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
        egui::Frame::new()
            .fill(theme.palette.bg_base)
            .inner_margin(egui::Margin::symmetric(6, 6))
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("slides-thumbs")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, slide) in self.presentation.slides.iter().enumerate() {
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 86.0),
                                Sense::click(),
                            );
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
                                egui::Pos2::new(rect.left() + 8.0, rect.top() + 6.0),
                                Vec2::new(rect.width() - 16.0, 60.0),
                            );
                            ui.painter()
                                .rect_filled(thumb, CornerRadius::same(3), Color32::WHITE);
                            let galley = ui.painter().layout(
                                truncate(&slide.title, 14),
                                theme.font_id(danmo_ui_core::TextRole::Caption),
                                Color32::from_rgb(0x22, 0x22, 0x26),
                                thumb.width() - 10.0,
                            );
                            ui.painter().with_clip_rect(thumb.shrink(4.0)).galley(
                                egui::Pos2::new(thumb.left() + 5.0, thumb.top() + 5.0),
                                galley,
                                Color32::from_rgb(0x22, 0x22, 0x26),
                            );
                            let number = ui.painter().layout_no_wrap(
                                (index + 1).to_string(),
                                theme.font_id(danmo_ui_core::TextRole::Caption),
                                theme.palette.label_tertiary,
                            );
                            ui.painter().galley(
                                egui::Pos2::new(
                                    rect.center().x - number.size().x / 2.0,
                                    rect.bottom() - 15.0,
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
                    });
            });
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let theme = theme(ui.ctx());
        let available = ui.available_size();
        let slide = self.presentation.slide(self.current);
        ScrollArea::vertical()
            .id_salt("slides-canvas")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(16.0);
                let width = (available.x - 40.0).clamp(300.0, 900.0);
                let height = width * 9.0 / 16.0;
                ui.horizontal_top(|ui| {
                    ui.add_space(((ui.available_width() - width) / 2.0).max(4.0));
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
                    ui.painter().rect_filled(
                        rect.expand(1.0),
                        CornerRadius::same(3),
                        theme.palette.shadow,
                    );
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(2), Color32::WHITE);
                    if let Some(slide) = slide {
                        let title = ui.painter().layout(
                            slide.title.clone(),
                            egui::FontId::proportional(30.0),
                            Color32::from_rgb(0x18, 0x18, 0x1c),
                            width - 96.0,
                        );
                        ui.painter().galley(
                            egui::Pos2::new(rect.left() + 48.0, rect.top() + 42.0),
                            title,
                            Color32::from_rgb(0x18, 0x18, 0x1c),
                        );
                        let mut y = rect.top() + 116.0;
                        for line in &slide.body {
                            let galley = ui.painter().layout(
                                format!("•  {line}"),
                                egui::FontId::proportional(18.0),
                                Color32::from_rgb(0x3a, 0x3a, 0x40),
                                width - 120.0,
                            );
                            let height = galley.size().y;
                            if y + height > rect.bottom() - 40.0 {
                                break;
                            }
                            ui.painter().galley(
                                egui::Pos2::new(rect.left() + 48.0, y),
                                galley,
                                Color32::from_rgb(0x3a, 0x3a, 0x40),
                            );
                            y += height + 8.0;
                        }
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                egui::Pos2::new(rect.left(), rect.bottom() - 4.0),
                                Vec2::new(rect.width(), 4.0),
                            ),
                            CornerRadius::ZERO,
                            theme.palette.accent,
                        );
                    }
                    let page_number = ui.painter().layout_no_wrap(
                        (self.current + 1).to_string(),
                        egui::FontId::proportional(12.0),
                        Color32::from_rgb(0x8a, 0x8a, 0x90),
                    );
                    ui.painter().galley(
                        egui::Pos2::new(rect.right() - 28.0, rect.bottom() - 26.0),
                        page_number,
                        Color32::from_rgb(0x8a, 0x8a, 0x90),
                    );
                    if response.clicked() && self.current + 1 < self.presentation.slide_count() {
                        self.current += 1;
                    }
                });
                ui.add_space(40.0);
            });
    }
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let mut value: String = text.chars().take(max.saturating_sub(1)).collect();
        value.push('…');
        value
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
    fn view_reports_copy_only() {
        let view = SlidesView::from_bytes(SAMPLE.to_vec()).expect("view");
        assert_eq!(view.meta().save_policy, SavePolicy::SaveCopyOnly);
        assert_eq!(view.presentation().slide_count(), 2);
    }

    #[test]
    fn truncation_keeps_short_text() {
        assert_eq!(truncate("abc", 10), "abc");
        assert_eq!(truncate("abcdef", 4), "abc…");
    }
}
