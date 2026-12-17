//! Bounded texture and failure cache for Markdown images.

use std::collections::{HashMap, HashSet, VecDeque};

use egui::{Context, TextureHandle};

/// Maximum decoded images kept alive at once.
pub(crate) const MAX_TEXTURES: usize = 32;
/// Maximum decoded RGBA bytes kept alive at once.
pub(crate) const MAX_TEXTURE_BYTES: usize = 64 * 1024 * 1024;
/// Maximum remembered failed image keys before the oldest is dropped.
pub(crate) const MAX_FAILURES: usize = 64;

struct CachedTexture {
    handle: TextureHandle,
    bytes: usize,
}

/// LRU cache of decoded textures plus a bounded set of failed URLs.
///
/// Keys for remote images are the URL itself (not a width bucket), so a resize
/// reuses the decoded texture; local images keep the bucket because they are
/// resized once at load time.
#[derive(Default)]
pub(crate) struct ImageCache {
    textures: HashMap<String, CachedTexture>,
    order: VecDeque<String>,
    bytes: usize,
    failures: HashSet<String>,
    failure_order: VecDeque<String>,
}

impl ImageCache {
    pub(crate) fn texture(&mut self, key: &str) -> Option<TextureHandle> {
        if !self.textures.contains_key(key) {
            return None;
        }
        self.touch(key);
        self.textures.get(key).map(|cached| cached.handle.clone())
    }

    pub(crate) fn insert_texture(&mut self, ctx: &Context, key: String, image: egui::ColorImage) {
        let bytes = image.resolution()[0] * image.resolution()[1] * 4;
        let handle = ctx.load_texture(
            format!("danmo-md-image-{key}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        if let Some(previous) = self.textures.remove(&key) {
            self.bytes = self.bytes.saturating_sub(previous.bytes);
            self.order.retain(|item| item != &key);
        }
        self.textures
            .insert(key.clone(), CachedTexture { handle, bytes });
        self.order.push_back(key);
        self.bytes = self.bytes.saturating_add(bytes);
        self.evict_textures();
    }

    pub(crate) fn failed(&self, key: &str) -> bool {
        self.failures.contains(key)
    }

    pub(crate) fn mark_failed(&mut self, key: String) {
        if self.failures.insert(key.clone()) {
            self.failure_order.push_back(key);
        }
        while self.failure_order.len() > MAX_FAILURES {
            if let Some(oldest) = self.failure_order.pop_front() {
                self.failures.remove(&oldest);
            }
        }
    }

    pub(crate) fn clear_failure(&mut self, key: &str) {
        if self.failures.remove(key) {
            self.failure_order.retain(|item| item != key);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.textures.clear();
        self.order.clear();
        self.bytes = 0;
        self.failures.clear();
        self.failure_order.clear();
    }

    fn touch(&mut self, key: &str) {
        self.order.retain(|item| item != key);
        self.order.push_back(key.to_owned());
    }

    fn evict_textures(&mut self) {
        while self.order.len() > MAX_TEXTURES
            || (self.bytes > MAX_TEXTURE_BYTES && self.order.len() > 1)
        {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.textures.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(width: usize, height: usize) -> egui::ColorImage {
        egui::ColorImage::filled([width, height], egui::Color32::WHITE)
    }

    #[test]
    fn texture_cache_evicts_least_recently_used() {
        let ctx = Context::default();
        let mut cache = ImageCache::default();
        for index in 0..MAX_TEXTURES {
            cache.insert_texture(&ctx, format!("k{index}"), image(4, 4));
        }
        assert_eq!(cache.textures.len(), MAX_TEXTURES);
        // Touch the oldest key so it survives the next eviction.
        assert!(cache.texture("k0").is_some());
        cache.insert_texture(&ctx, "new".to_owned(), image(4, 4));
        assert_eq!(cache.textures.len(), MAX_TEXTURES);
        assert!(cache.texture("k0").is_some());
        assert!(cache.texture("k1").is_none());
        assert!(cache.texture("new").is_some());
    }

    #[test]
    fn byte_budget_evicts_oldest_textures_before_the_entry_limit() {
        let ctx = Context::default();
        let mut cache = ImageCache::default();
        // 1024² RGBA = 4 MiB; 17 of them exceed the 64 MiB budget while still
        // below the 32-entry limit.
        for index in 0..17 {
            cache.insert_texture(&ctx, format!("k{index}"), image(1024, 1024));
        }
        assert!(cache.bytes <= MAX_TEXTURE_BYTES);
        assert!(cache.texture("k0").is_none());
        assert!(cache.texture("k16").is_some());
        cache.clear();
        assert!(cache.textures.is_empty() && cache.failures.is_empty());
    }

    #[test]
    fn failure_cache_is_bounded() {
        let mut cache = ImageCache::default();
        for index in 0..(MAX_FAILURES + 10) {
            cache.mark_failed(format!("https://example.com/{index}.png"));
        }
        assert_eq!(cache.failures.len(), MAX_FAILURES);
        assert!(!cache.failed("https://example.com/0.png"));
        assert!(cache.failed(&format!("https://example.com/{}.png", MAX_FAILURES + 9)));
        cache.clear_failure(&format!("https://example.com/{}.png", MAX_FAILURES + 9));
        assert!(!cache.failed(&format!("https://example.com/{}.png", MAX_FAILURES + 9)));
    }
}
