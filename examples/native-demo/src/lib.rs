//! Native demo: the shared translucent shell and component gallery, plus
//! document and WebView pages.

mod native;
mod workbench;

use std::cell::RefCell;
use std::rc::Rc;

use danmo_ui_core::{Command, CommandId, Theme, ThemeMode};
use egui::{Context, Ui};

pub use web_demo::{Demo, Page, Wallpaper};
pub use workbench::Workbench;

use native::NativeMaterial;

struct Documents(Rc<RefCell<Workbench>>);

impl web_demo::ExtraPages for Documents {
    fn group(&self) -> &'static str {
        "文档"
    }

    fn items(&self) -> Vec<web_demo::NavItem> {
        self.0.borrow().items()
    }

    fn active(&self) -> usize {
        self.0.borrow().active_doc()
    }

    fn open(&mut self, index: usize) {
        self.0.borrow_mut().open_doc(index);
    }

    fn commands(&self) -> Vec<Command> {
        self.0.borrow().commands()
    }

    fn handle_command(&mut self, ctx: &Context, id: &CommandId) -> bool {
        self.0.borrow_mut().handle_command(ctx, id).unwrap_or(false)
    }

    fn actions(&mut self, ui: &mut Ui) {
        self.0.borrow_mut().actions(ui);
    }

    fn show(&mut self, ui: &mut Ui) {
        self.0.borrow_mut().show_ui(ui);
    }
}

pub struct NativeDemo {
    pub demo: Demo,
    documents: Rc<RefCell<Workbench>>,
    material: Option<NativeMaterial>,
    synced_mode: Option<ThemeMode>,
    window: Option<eframe::EmbeddedViews>,
}

impl NativeDemo {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let mut app = Self::new_headless(ctx);
        let mode = danmo_ui_egui::system_theme_mode(ctx).unwrap_or(ThemeMode::Light);
        app.demo.set_mode(ctx, mode);
        app.material = NativeMaterial::attach(cc, mode.is_dark());
        if let Some(material) = &app.material {
            app.demo
                .use_native_material(material.name(), material.reduce_transparency());
        }
        app
    }

    /// Construct without a window; the backdrop is simulated.
    pub fn new_headless(ctx: &Context) -> Self {
        let mut demo = Demo::new(ctx);
        let documents = Rc::new(RefCell::new(Workbench::new()));
        demo.set_extra(Documents(Rc::clone(&documents)));
        Self {
            demo,
            documents,
            material: None,
            synced_mode: None,
            window: None,
        }
    }

    /// Start on the first document page.
    pub fn documents_headless(ctx: &Context) -> Self {
        let mut app = Self::new_headless(ctx);
        app.open_doc(0);
        app
    }

    pub fn show_ui(&mut self, root: &mut Ui) {
        self.demo.show_ui(root);
        let mode = self.demo.theme_mode();
        if let Some(material) = &mut self.material {
            if self.synced_mode != Some(mode) {
                self.synced_mode = Some(mode);
                let follow = danmo_ui_egui::follows_system_theme(root.ctx());
                root.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::SetTheme(if follow {
                        egui::SystemTheme::SystemDefault
                    } else if mode.is_dark() {
                        egui::SystemTheme::Dark
                    } else {
                        egui::SystemTheme::Light
                    }));
                material.set_dark(mode.is_dark());
            }
        }
    }

    pub fn documents(&self) -> std::cell::Ref<'_, Workbench> {
        self.documents.borrow()
    }

    pub fn documents_mut(&mut self) -> std::cell::RefMut<'_, Workbench> {
        self.documents.borrow_mut()
    }

    pub fn open_doc(&mut self, index: usize) {
        self.demo.open(Page::Extra(index));
    }

    pub fn active_doc(&self) -> usize {
        self.documents().active_doc()
    }

    pub fn current_section(&self) -> usize {
        self.demo.current_section()
    }

    pub fn set_section(&mut self, index: usize) {
        self.demo.set_section(index);
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.demo.theme_mode()
    }

    pub fn theme_id(&self) -> &'static str {
        self.demo.theme_id()
    }

    pub fn set_mode(&mut self, ctx: &Context, mode: ThemeMode) {
        self.demo.set_mode(ctx, mode);
    }

    pub fn set_theme(&mut self, ctx: &Context, id: &str) {
        self.demo.set_theme(ctx, id);
    }
}

impl eframe::App for NativeDemo {
    fn ui(&mut self, root: &mut Ui, frame: &mut eframe::Frame) {
        self.window = Some(frame.embedded_views().clone());
        self.show_ui(root);
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut egui::FullOutput) {
        // Views missing from the output are hidden, so this also covers
        // leaving a WebView page.
        if let Some(window) = &self.window {
            self.documents
                .borrow_mut()
                .sync_webviews(window, ctx, &output.platform_output);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.material.is_some() {
            [0.0; 4]
        } else {
            Theme::for_mode(self.theme_mode())
                .palette
                .bg_page
                .to_normalized_gamma_f32()
        }
    }
}

/// Window options for the demo.
pub fn native_options() -> eframe::NativeOptions {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 880.0])
            .with_min_inner_size([640.0, 520.0])
            .with_title("Danmo UI")
            .with_transparent(native::SUPPORTED)
            .with_fullsize_content_view(true)
            .with_titlebar_shown(false)
            .with_title_shown(false),
        ..Default::default()
    };
    native::configure(&mut options);
    options
}
