//! BetterOffice's Word pipeline: one layout, one display list, a raster per page.
//!
//! Adapted from BetterOffice's native viewer and from the reference's
//! `crates/office-preview/src/docx` (Apache-2.0), which drive the same engines.
//! The facade's `render_png` lays the whole document out per call; driving the
//! engines directly lets the viewer learn the page count and page sizes from
//! one layout, then paint a page without laying the document out again.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use betteroffice_fonts::{
    BundledFontOptions, BundledFonts, FontLoading, FontManager, FontPack, FontSource,
    LastResortOffice,
};
use docx_edit::{seed_from_docx, EngineSession};
use docx_layout::display_list::DisplayList;
use docx_layout::MeasureFonts;
use docx_parse::{
    is_footer_relationship, is_header_relationship, is_image_relationship,
    parse_docx_relationship_parts, parse_docx_s9_wire, resolve_relationship_target,
    RelationshipTarget, S9PackageWire, S9ParseOptions,
};
use docx_raster::{
    scoped_image_key, FontChains, GlyphCache, ImageCache, ImageMap, ImageScope, NoteKind,
    RenderResources,
};
use ooxml_text::FontStore;
use serde_json::{json, Value};

/// One laid-out page, in CSS pixels at 96 dpi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

/// A document the engine laid out once.
pub struct WordEngine {
    display_list: DisplayList,
    fonts: FontStore,
    chains: FontChains,
    images: ImageMap,
    glyphs: RefCell<GlyphCache>,
    images_cache: RefCell<ImageCache>,
    pages: Vec<PageSize>,
    /// The measurement fonts this document's display list was built with. They
    /// are session-scoped, so several open documents keep their own.
    _measure: MeasureFonts,
}

impl WordEngine {
    pub fn open(bytes: &[u8]) -> Result<Self, String> {
        let measure = MeasureFonts::default();
        let scope = measure.enter();
        let package = parse_docx_s9_wire(bytes, S9ParseOptions::default())
            .map_err(|error| error.to_string())?
            .document
            .package;
        let engine = EngineSession::new(0x0056_454c_4c4f);
        seed_from_docx(engine.doc(), bytes).map_err(|error| error.to_string())?;

        let probe = region_request(&package, None);
        let requirements = engine
            .layout_font_requirements_json(&probe.to_string())
            .map_err(|error| error.to_string())?;
        let requirements: Value =
            serde_json::from_str(&requirements).map_err(|error| error.to_string())?;
        let fonts = register_fonts(&requirements)?;
        let chain_ids = &fonts.chain_ids;

        let request = region_request(&package, Some(chain_ids));
        engine
            .layout_document_with_regions_retained_json(&request.to_string())
            .map_err(|error| error.to_string())?;
        engine
            .build_display_list_frame(&json!({ "fontChains": chain_ids }).to_string(), 0)
            .map_err(|error| error.to_string())?;
        engine
            .apply_and_layout("body", 0)
            .map_err(|error| error.to_string())?;
        let display_list = engine
            .with_display_list(Clone::clone)
            .ok_or_else(|| "文档没有产生显示列表".to_owned())?;
        drop(scope);

        let pages: Vec<PageSize> = display_list
            .pages
            .iter()
            .map(|page| PageSize {
                width: number(&page.width),
                height: number(&page.height),
            })
            .collect();
        Ok(Self {
            display_list,
            fonts: fonts.store,
            chains: fonts.chains,
            images: image_map(bytes),
            glyphs: RefCell::new(GlyphCache::default()),
            images_cache: RefCell::new(ImageCache::default()),
            pages,
            _measure: measure,
        })
    }

    pub fn pages(&self) -> &[PageSize] {
        &self.pages
    }

    /// The paragraph under a point on a page, in CSS pixels, as the display
    /// list's block key (`body:pN`); runs without one are skipped.
    pub fn paragraph_key_at(&self, page: usize, x: f32, y: f32) -> Option<String> {
        use docx_layout::display_list::Primitive;
        let page = self.display_list.pages.get(page)?;
        let (x, y) = (f64::from(x), f64::from(y));
        for primitive in page.primitives.iter().rev() {
            let bounds = match primitive {
                Primitive::GlyphRun(run) => {
                    let (mut left, mut right) = (f64::MAX, f64::MIN);
                    let (mut top, mut bottom) = (f64::MAX, f64::MIN);
                    for glyph in &run.glyphs {
                        left = left.min(glyph.x);
                        right = right.max(glyph.x + glyph.advance);
                        top = top.min(glyph.y - run.size);
                        bottom = bottom.max(glyph.y + run.size * 0.25);
                    }
                    Some((paragraph_key(&run.attrs)?, left, top, right, bottom))
                }
                Primitive::Text(run) => {
                    let size = f64::from(font_size(&run.font));
                    let left = run.x.as_f64()?;
                    let baseline = run.baseline_y.as_f64()?;
                    Some((
                        paragraph_key(&run.attrs)?,
                        left,
                        baseline - size,
                        left + run.width.as_f64()?,
                        baseline + size * 0.25,
                    ))
                }
                _ => None,
            };
            let Some((para_id, left, top, right, bottom)) = bounds else {
                continue;
            };
            if x >= left && x <= right && y >= top && y <= bottom {
                return Some(para_id);
            }
        }
        None
    }

    /// First page containing a paragraph key such as `body:p3`.
    pub fn page_of_paragraph_key(&self, key: &str) -> Option<usize> {
        use docx_layout::display_list::Primitive;
        self.display_list.pages.iter().position(|page| {
            page.primitives.iter().any(|primitive| match primitive {
                Primitive::GlyphRun(run) => paragraph_key(&run.attrs).as_deref() == Some(key),
                Primitive::Text(run) => paragraph_key(&run.attrs).as_deref() == Some(key),
                _ => false,
            })
        })
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Rasterize one zero-based page at `scale`; returns RGBA pixels.
    pub fn render(&self, page: usize, scale: f32) -> Result<(Vec<u8>, u32, u32), String> {
        let resources = RenderResources::new(&self.fonts, &self.chains, &self.images);
        let rendered = docx_raster::render_page_cached_scaled(
            &self.display_list,
            page,
            &resources,
            &mut self.glyphs.borrow_mut(),
            &mut self.images_cache.borrow_mut(),
            scale,
        )?;
        let image = image::load_from_memory_with_format(&rendered.bytes, image::ImageFormat::Png)
            .map_err(|error| error.to_string())?
            .to_rgba8();
        let (width, height) = image.dimensions();
        Ok((image.into_raw(), width, height))
    }
}

/// The px size of a CSS font shorthand such as `400 16px/24px Arial`.
fn font_size(font: &str) -> f32 {
    font.split_whitespace()
        .find_map(|token| {
            let token = token.split('/').next().unwrap_or(token);
            token
                .strip_suffix("px")
                .and_then(|value| value.parse::<f32>().ok())
        })
        .filter(|size| *size > 0.0 && size.is_finite())
        .unwrap_or(16.0)
}

/// A primitive's paragraph identity: the authored `w14:paraId` when the
/// document has one, else the layout's block key (`body:pN`).
fn paragraph_key(attrs: &docx_layout::display_list::DocAttrs) -> Option<String> {
    attrs
        .para_id
        .clone()
        .or_else(|| attrs.block_key.clone())
        .filter(|key| key.starts_with("body:"))
}

fn number(value: &serde_json::Number) -> f32 {
    value.as_f64().unwrap_or(0.0) as f32
}

/// The faces the layout asks for, registered once for measurement and once for
/// drawing under the same id; the packed Latin, international and CJK faces.
struct RegisteredFonts {
    store: FontStore,
    chains: FontChains,
    chain_ids: BTreeMap<String, Vec<u32>>,
}

/// Locate the shared BetterOffice font packs shipped as app resources.
///
/// The packs are no longer embedded in the binaries: the desktop shell and
/// backend both read the same copy (Latin + Simplified Chinese subsets) from
/// disk. Resolution order:
/// 1. `DANMO_OFFICE_FONT_DIR` / `WORK_OFFICE_FONT_DIR` env override;
/// 2. next to the executable (`fonts/`), macOS `../Resources/fonts`;
/// 3. the checked-in assets in this crate (dev builds and tests).
fn office_font_dir() -> Option<PathBuf> {
    fn has_packs(dir: &std::path::Path) -> bool {
        let cjk = dir.join("cjk").join("0.4.2");
        dir.join("latin").join("0.4.2").is_dir()
            && (cjk.join("NotoSansSC-Regular.otf.zst").is_file()
                || cjk.join("NotoSerifSC-Regular.otf.zst").is_file())
    }
    for var in ["DANMO_OFFICE_FONT_DIR", "WORK_OFFICE_FONT_DIR"] {
        if let Some(value) = std::env::var_os(var) {
            let dir = PathBuf::from(value);
            if has_packs(&dir) {
                return Some(dir);
            }
        }
    }
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join("fonts"));
            candidates.push(exe_dir.join("resources").join("fonts"));
            if let Some(parent) = exe_dir.parent() {
                candidates.push(parent.join("Resources").join("fonts"));
            }
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fonts"));
    candidates.into_iter().find(|dir| has_packs(dir))
}

fn register_fonts(requirements: &Value) -> Result<RegisteredFonts, String> {
    let font_dir = office_font_dir().ok_or_else(|| {
        "Office 字体包未找到：请随应用部署 fonts 资源目录，或设置 DANMO_OFFICE_FONT_DIR".to_owned()
    })?;
    let packs = BundledFonts::new(BundledFontOptions {
        packs: vec![FontPack::Latin, FontPack::Cjk],
        base_url: Some(font_dir),
    })
    .map_err(|error| error.to_string())?;
    let source = FontSource::Provider(Arc::new(packs));
    let manager =
        FontManager::new(&source, FontLoading::OnDemand).map_err(|error| error.to_string())?;
    let mut store = FontStore::new();
    let mut by_face: HashMap<(String, bool, bool), u32> = HashMap::new();
    let mut chain_ids: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let requirements = requirements.as_array().ok_or("字体需求不是数组")?;
    for requirement in requirements {
        let Some(key) = requirement["key"].as_str() else {
            continue;
        };
        let family = requirement["family"]
            .as_str()
            .filter(|family| !family.trim().is_empty())
            .unwrap_or("Calibri");
        let bold = requirement["bold"] == true;
        let italic = requirement["italic"] == true;
        let scripts: Vec<String> = requirement["scripts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|script| script.as_str().map(str::to_owned))
            .collect();
        let mut chain = Vec::new();
        for handle in manager.resolve(family, bold, italic, &scripts, LastResortOffice::Word) {
            let Ok(bytes) = handle.load() else {
                continue;
            };
            let id = match by_face.get(&(handle.family.clone(), handle.bold, handle.italic)) {
                Some(id) => *id,
                None => {
                    let measured = docx_layout::register_measure_font(&bytes)
                        .map_err(|error| error.to_string())?;
                    let drawn = store.register(bytes).map_err(|error| error.to_string())?;
                    if measured != drawn.to_u32() {
                        return Err(format!("字体注册 id 不一致：{family}"));
                    }
                    by_face.insert(
                        (handle.family.clone(), handle.bold, handle.italic),
                        measured,
                    );
                    measured
                }
            };
            if !chain.contains(&id) {
                chain.push(id);
            }
        }
        if chain.is_empty() {
            chain.push(ooxml_text::FontId::base_latin(bold, italic).to_u32());
        }
        chain_ids.insert(key.to_owned(), chain);
    }
    let chains = chain_ids
        .iter()
        .map(|(key, ids)| {
            (
                key.clone(),
                ids.iter()
                    .copied()
                    .map(ooxml_text::FontId::from_u32)
                    .collect(),
            )
        })
        .collect();
    Ok(RegisteredFonts {
        store,
        chains,
        chain_ids,
    })
}

/// The region layout request the engines expect: the document's sections, the
/// final one, its notes and settings, plus the measurement when fonts are known.
fn region_request(
    package: &S9PackageWire,
    font_chains: Option<&BTreeMap<String, Vec<u32>>>,
) -> Value {
    let body = &package.document;
    let mut sections: Vec<Value> = body
        .sections
        .as_deref()
        .unwrap_or_default()
        .iter()
        .filter_map(|section| {
            let properties = serde_json::to_value(&section.properties).ok()?;
            let id = section
                .id
                .clone()
                .or_else(|| properties["sectionId"].as_str().map(str::to_owned));
            Some(json!({ "sectionId": id, "properties": properties }))
        })
        .collect();
    let last = body
        .final_section_properties
        .as_ref()
        .and_then(|properties| serde_json::to_value(properties).ok())
        .unwrap_or_else(|| json!({}));
    sections.push(json!({ "sectionId": last["sectionId"].as_str(), "properties": last }));
    let watermark = sections
        .last()
        .and_then(|section| section["properties"].get("watermark"))
        .cloned()
        .unwrap_or(Value::Null);
    let mut header_watermarks = serde_json::Map::new();
    for (relationship_id, story) in package.header_entries.as_deref().unwrap_or_default() {
        let Some(mut watermark) = story
            .watermark
            .as_ref()
            .and_then(|watermark| serde_json::to_value(watermark).ok())
        else {
            continue;
        };
        if let Some(shape_box) = story
            .watermark_box
            .as_ref()
            .and_then(|shape_box| serde_json::to_value(shape_box).ok())
        {
            watermark["box"] = shape_box;
        }
        header_watermarks.insert(relationship_id.clone(), watermark);
    }
    let mut notes = Vec::new();
    for (list, kind) in [
        (package.footnotes.as_deref(), "footnote"),
        (package.endnotes.as_deref(), "endnote"),
    ] {
        notes.extend(
            list.unwrap_or_default()
                .iter()
                .filter(|note| !note.is_separator())
                .map(|note| json!({ "id": note.id as i64, "noteKind": kind, "height": 0 })),
        );
    }
    let compat = &package.settings.compatibility_flags;
    let mut regions = json!({
        "sections": sections,
        "settings": package.settings,
        "watermark": watermark,
    });
    if !header_watermarks.is_empty() {
        regions["headerWatermarks"] = Value::Object(header_watermarks);
    }
    let mut request = json!({
        "bodyStory": "body",
        "options": { "pageGap": 24 },
        "regions": regions,
        "notes": { "contents": notes },
        "renderEnv": {}
    });
    if let Some(chains) = font_chains {
        request["measurement"] = json!({
            "fontChains": chains,
            "defaults": { "fontSize": 11, "fontFamily": "Calibri" },
            "compat": {
                "noLeading": compat.no_leading,
                "doNotExpandShiftReturn": compat.do_not_expand_shift_return,
            },
            "authoritativeShaping": true,
        });
    }
    request
}

/// Every picture the package embeds, keyed as the display list names it.
fn image_map(bytes: &[u8]) -> ImageMap {
    let mut map = ImageMap::new();
    let Ok(parts) = ooxml_opc::unzip_parts(bytes) else {
        return map;
    };
    let package: HashMap<String, Vec<u8>> = parts
        .into_iter()
        .map(|(path, bytes)| (path.to_lowercase(), bytes))
        .collect();
    let Ok(relationships) = parse_docx_relationship_parts(bytes) else {
        return map;
    };
    let mut header_footer_ids = HashMap::new();
    if let Some(body) = relationships.relationship_parts.iter().find(|part| {
        part.path
            .eq_ignore_ascii_case("word/_rels/document.xml.rels")
    }) {
        for (_, relationship) in &body.relationships {
            if !(is_header_relationship(relationship) || is_footer_relationship(relationship)) {
                continue;
            }
            if let Ok(RelationshipTarget::Internal(target)) =
                resolve_relationship_target(&body.path, relationship)
            {
                header_footer_ids.insert(target.to_lowercase(), relationship.id.clone());
            }
        }
    }
    for part in &relationships.relationship_parts {
        let Some(owner) = relationship_owner(&part.path) else {
            continue;
        };
        let owner = owner.to_lowercase();
        for (_, relationship) in &part.relationships {
            if !is_image_relationship(relationship) {
                continue;
            }
            let Ok(RelationshipTarget::Internal(target)) =
                resolve_relationship_target(&part.path, relationship)
            else {
                continue;
            };
            let Some(image) = package.get(&target.to_lowercase()) else {
                continue;
            };
            let key = if owner == "word/document.xml" {
                scoped_image_key(ImageScope::Body, &relationship.id)
            } else if owner == "word/footnotes.xml" {
                scoped_image_key(ImageScope::Notes(NoteKind::Footnote), &relationship.id)
            } else if owner == "word/endnotes.xml" {
                scoped_image_key(ImageScope::Notes(NoteKind::Endnote), &relationship.id)
            } else if let Some(r_id) = header_footer_ids.get(&owner) {
                scoped_image_key(ImageScope::HeaderFooter(r_id), &relationship.id)
            } else {
                continue;
            };
            map.insert(key, image.clone());
        }
    }
    map
}

/// The part that owns a `.rels` part: `word/_rels/document.xml.rels` →
/// `word/document.xml`.
fn relationship_owner(path: &str) -> Option<String> {
    let (directory, file) = path.rsplit_once('/')?;
    let file = file.strip_suffix(".rels")?;
    let directory = directory.strip_suffix("_rels")?;
    Some(format!("{directory}{file}"))
}
