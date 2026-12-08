//! Sora browser shell: a winit window hosting a Servo web engine.
//!
//! Content (including the Arc-style new-tab page) is rendered by Servo. This
//! shell forwards window input to Servo and adds a few browser shortcuts:
//!
//! - `Alt+Left` / `Alt+Right` — back / forward
//! - `Ctrl+R` — reload
//! - `Ctrl+L` / `Alt+Home` — return to the new-tab page
//!
//! Run with: `cargo run --manifest-path servo-app/Cargo.toml`

mod input;

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;

use servo::{
    RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder, WindowRenderingContext,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

/// The Arc-style new-tab WebUI that ships with the repo.
const NEW_TAB_PAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/newtab/index.html");

#[derive(Debug)]
struct WakerEvent;

/// A browser navigation command triggered by a keyboard shortcut.
#[derive(Clone, Copy)]
enum NavAction {
    Back,
    Forward,
    Reload,
    Home,
}

struct AppState {
    window: Window,
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    webview: RefCell<Option<WebView>>,
    modifiers: Cell<ModifiersState>,
    cursor: Cell<PhysicalPosition<f64>>,
    newtab_url: Url,
}

impl AppState {
    fn webview_cell(&self) -> std::cell::Ref<'_, Option<WebView>> {
        self.webview.borrow()
    }

    fn forward(&self, event: servo::InputEvent) {
        if let Some(webview) = self.webview_cell().as_ref() {
            let _ = webview.notify_input_event(event);
        }
    }

    fn navigate(&self, action: NavAction) {
        let webview = self.webview_cell();
        let Some(webview) = webview.as_ref() else {
            return;
        };
        match action {
            NavAction::Back => {
                let _ = webview.go_back(1);
            }
            NavAction::Forward => {
                let _ = webview.go_forward(1);
            }
            NavAction::Reload => {
                let _ = webview.reload();
            }
            NavAction::Home => webview.load(self.newtab_url.clone()),
        }
    }

    fn paint(&self) {
        if let Some(webview) = self.webview_cell().as_ref() {
            webview.paint();
        }
        self.rendering_context.present();
    }

    fn resize(&self, size: winit::dpi::PhysicalSize<u32>) {
        if let Some(webview) = self.webview_cell().as_ref() {
            webview.resize(size);
        }
    }
}

impl servo::WebViewDelegate for AppState {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.window.request_redraw();
    }
}

enum App {
    Initial,
    Running(Rc<AppState>),
}

impl ApplicationHandler<WakerEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if matches!(self, App::Running(_)) {
            return;
        }

        let Some(state) = build_state(event_loop) else {
            event_loop.exit();
            return;
        };
        *self = App::Running(state);
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: WakerEvent) {
        if let App::Running(state) = self {
            state.servo.spin_event_loop();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let App::Running(state) = self else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::RedrawRequested => state.paint(),
            WindowEvent::Resized(size) => state.resize(size),
            WindowEvent::ModifiersChanged(modifiers) => state.modifiers.set(modifiers.state()),
            WindowEvent::CursorMoved { position, .. } => {
                state.cursor.set(position);
                state.forward(input::mouse_move(position));
            }
            WindowEvent::MouseInput {
                state: button_state,
                button,
                ..
            } => {
                if let Some(event) = input::mouse_button(button_state, button, state.cursor.get()) {
                    state.forward(event);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                state.forward(input::wheel(delta, state.cursor.get()));
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let mods = state.modifiers.get();
                if let Some(action) = shortcut(&event, mods) {
                    state.navigate(action);
                } else if let Some(event) = input::keyboard(&event, mods) {
                    state.forward(event);
                }
            }
            _ => {}
        }

        state.servo.spin_event_loop();
    }
}

/// Builds the window, Servo instance, and the initial web view.
fn build_state(event_loop: &ActiveEventLoop) -> Option<Rc<AppState>> {
    let display_handle = event_loop.display_handle().ok()?;
    let window = event_loop
        .create_window(
            Window::default_attributes()
                .with_title("Sora")
                .with_inner_size(LogicalSize::new(1280.0, 800.0)),
        )
        .ok()?;
    let window_handle = window.window_handle().ok()?;

    let rendering_context = Rc::new(
        WindowRenderingContext::new(display_handle, window_handle, window.inner_size()).ok()?,
    );
    let _ = rendering_context.make_current();

    let servo = ServoBuilder::default().build();
    servo.setup_logging();

    let newtab_url = start_url();
    let state = Rc::new(AppState {
        window,
        servo,
        rendering_context,
        webview: RefCell::new(None),
        modifiers: Cell::new(ModifiersState::empty()),
        cursor: Cell::new(PhysicalPosition::new(0.0, 0.0)),
        newtab_url: newtab_url.clone(),
    });

    let webview = WebViewBuilder::new(&state.servo, state.rendering_context.clone())
        .url(newtab_url)
        .delegate(state.clone())
        .build();
    *state.webview.borrow_mut() = Some(webview);

    Some(state)
}

/// Resolves the local new-tab page to a `file://` URL.
fn start_url() -> Url {
    let path = std::fs::canonicalize(NEW_TAB_PAGE).unwrap_or_else(|_| PathBuf::from(NEW_TAB_PAGE));
    Url::from_file_path(path).unwrap_or_else(|()| Url::parse("about:blank").expect("valid URL"))
}

/// Recognizes browser keyboard shortcuts; returns `None` for ordinary keys.
fn shortcut(event: &KeyEvent, mods: ModifiersState) -> Option<NavAction> {
    if event.state != ElementState::Pressed {
        return None;
    }
    match &event.logical_key {
        Key::Named(NamedKey::ArrowLeft) if mods.alt_key() => Some(NavAction::Back),
        Key::Named(NamedKey::ArrowRight) if mods.alt_key() => Some(NavAction::Forward),
        Key::Named(NamedKey::Home) if mods.alt_key() => Some(NavAction::Home),
        Key::Character(text) if mods.control_key() && text.eq_ignore_ascii_case("r") => {
            Some(NavAction::Reload)
        }
        Key::Character(text) if mods.control_key() && text.eq_ignore_ascii_case("l") => {
            Some(NavAction::Home)
        }
        _ => None,
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let event_loop = EventLoop::<WakerEvent>::with_user_event().build()?;
    let mut app = App::Initial;
    Ok(event_loop.run_app(&mut app)?)
}
