//! Minimal Servo embedder: opens a winit window and renders a page with Servo.
//!
//! This mirrors Servo's `winit_minimal` example, trimmed to the essentials.
//! Servo paints to the whole window via `WindowRenderingContext` (surfman/GL).
//!
//! Run with: `cargo run --manifest-path servo-app/Cargo.toml`

use std::cell::RefCell;
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;

use servo::{
    RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder, WindowRenderingContext,
};
use url::Url;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

/// The browser's new-tab WebUI, shipped in the repo.
const NEW_TAB_PAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/newtab/index.html");

/// Resolves the local new-tab page to a `file://` URL.
fn start_url() -> Url {
    let path = std::fs::canonicalize(NEW_TAB_PAGE).unwrap_or_else(|_| PathBuf::from(NEW_TAB_PAGE));
    Url::from_file_path(path).unwrap_or_else(|()| Url::parse("about:blank").expect("valid URL"))
}

#[derive(Debug)]
struct WakerEvent;

struct AppState {
    window: Window,
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    webview: RefCell<Option<WebView>>,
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

        let display_handle = event_loop.display_handle().expect("display handle");
        let window = event_loop
            .create_window(Window::default_attributes().with_title("Sora"))
            .expect("create window");
        let window_handle = window.window_handle().expect("window handle");

        let rendering_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, window.inner_size())
                .expect("create rendering context"),
        );
        let _ = rendering_context.make_current();

        let servo = ServoBuilder::default().build();
        servo.setup_logging();

        let state = Rc::new(AppState {
            window,
            servo,
            rendering_context,
            webview: RefCell::new(None),
        });

        let url = start_url();
        let webview = WebViewBuilder::new(&state.servo, state.rendering_context.clone())
            .url(url)
            .delegate(state.clone())
            .build();
        *state.webview.borrow_mut() = Some(webview);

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
        if let App::Running(state) = self {
            state.servo.spin_event_loop();
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let App::Running(state) = self {
                    if let Some(webview) = state.webview.borrow().as_ref() {
                        webview.paint();
                    }
                    state.rendering_context.present();
                }
            }
            WindowEvent::Resized(size) => {
                if let App::Running(state) = self {
                    if let Some(webview) = state.webview.borrow().as_ref() {
                        webview.resize(size);
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let event_loop = EventLoop::<WakerEvent>::with_user_event().build()?;
    let mut app = App::Initial;
    Ok(event_loop.run_app(&mut app)?)
}
