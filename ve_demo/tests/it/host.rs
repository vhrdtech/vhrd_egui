//! An app in the harness, the demo or a shell of the test's own, made as `ve_native::run_windows` makes it where eframe draws the windows.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

use ve_app::ve_shell::Shell as Chrome;
use ve_native::{WindowApp, WindowCx, WindowFrame};

/// The app of a window of `ve_native::run_windows`, held by the window and by the test.
struct Shared<A>(Rc<RefCell<A>>);

impl<A: WindowApp> WindowApp for Shared<A> {
    fn logic(&mut self, ctx: &egui::Context, window: &mut WindowFrame<'_>) {
        self.0.borrow_mut().logic(ctx, window);
    }

    fn ui(&mut self, ui: &mut egui::Ui, window: &mut WindowFrame<'_>) {
        self.0.borrow_mut().ui(ui, window);
    }

    fn raw_input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.0.borrow_mut().raw_input(ctx, input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.0.borrow_mut().save(storage);
    }

    fn on_exit(&mut self) {
        self.0.borrow_mut().on_exit();
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.0.borrow().clear_color(visuals)
    }

    fn persist_egui_memory(&self) -> bool {
        self.0.borrow().persist_egui_memory()
    }
}

/// `make`'s app as `run_windows` starts it where eframe draws the windows.
pub(crate) struct Host<A = ve_demo::App> {
    window: Box<dyn eframe::App>,
    app: Rc<RefCell<A>>,
}

impl<A: WindowApp + 'static> Host<A> {
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        make: impl FnOnce(&WindowCx<'_>) -> A + 'static,
    ) -> Self {
        let kept: Rc<RefCell<Option<Rc<RefCell<A>>>>> = Rc::default();
        let made = Rc::clone(&kept);
        let start = ve_native::app_creator(move |window| {
            let app = Rc::new(RefCell::new(make(window)));
            *made.borrow_mut() = Some(Rc::clone(&app));
            Ok(Box::new(Shared(app)))
        });
        let window = start(cc).expect("the app starts");
        let app = kept.borrow_mut().take().expect("made with the window");
        Self { window, app }
    }

    /// The app, to change it between two frames.
    pub(crate) fn app_mut(&self) -> RefMut<'_, A> {
        self.app.borrow_mut()
    }
}

impl Host {
    /// The shell's chrome, to read the picked page.
    pub(crate) fn chrome(&self) -> Ref<'_, Chrome> {
        Ref::map(self.app.borrow(), ve_demo::App::chrome)
    }

    /// The chrome, to change its settings as the Settings window does.
    pub(crate) fn chrome_mut(&self) -> RefMut<'_, Chrome> {
        RefMut::map(self.app.borrow_mut(), ve_demo::App::chrome_mut)
    }
}

impl<A> eframe::App for Host<A> {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.window.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.window.ui(ui, frame);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.window.save(storage);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        self.window.raw_input_hook(ctx, input);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.window.clear_color(visuals)
    }

    fn persist_egui_memory(&self) -> bool {
        self.window.persist_egui_memory()
    }
}
