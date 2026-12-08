//! The `sora` executable.
//!
//! - `sora`                 launches the browser window (fetches `https://example.com/`).
//! - `sora <url>`           launches the window and fetches the given URL on start.
//! - `sora fetch <url>`     fetches the URL headlessly and prints the status.
#![forbid(unsafe_code)]

use std::sync::Arc;

use sora_browser::Browser;
use sora_net::{Fetcher, HttpFetcher, Request};
use sora_render::Renderer;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

/// The URL loaded when no argument is given.
const DEFAULT_URL: &str = "https://example.com/";

/// A compact summary of a fetch, cheap to send across threads.
#[derive(Debug, Clone)]
struct FetchSummary {
    url: String,
    status: u16,
    bytes: usize,
}

/// Events delivered from background workers to the UI thread.
enum UserEvent {
    /// A background fetch finished (Ok) or failed (Err).
    Fetched(Result<FetchSummary, String>),
}

/// Application state shared across winit callbacks.
struct SoraApp {
    proxy: EventLoopProxy<UserEvent>,
    initial_url: String,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
}

impl SoraApp {
    fn spawn_fetch(&self, url: String) {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = fetch_summary(&url);
            let _ = proxy.send_event(UserEvent::Fetched(result));
        });
    }
}

impl ApplicationHandler<UserEvent> for SoraApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title("Sora")
            .with_inner_size(LogicalSize::new(1280.0, 800.0));

        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                tracing::error!(%err, "failed to create window");
                event_loop.exit();
                return;
            }
        };

        match pollster::block_on(Renderer::new(window.clone())) {
            Ok(renderer) => self.renderer = Some(renderer),
            Err(err) => {
                tracing::error!(%err, "failed to initialize renderer");
                event_loop.exit();
                return;
            }
        }

        self.window = Some(window);
        self.spawn_fetch(self.initial_url.clone());
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Fetched(Ok(summary)) => {
                tracing::info!(
                    url = %summary.url,
                    status = summary.status,
                    bytes = summary.bytes,
                    "fetch complete"
                );
                if let Some(window) = &self.window {
                    window.set_title(&format!(
                        "Sora — HTTP {} — {} ({} bytes)",
                        summary.status, summary.url, summary.bytes
                    ));
                }
            }
            UserEvent::Fetched(Err(err)) => {
                tracing::error!(%err, "fetch failed");
                if let Some(window) = &self.window {
                    window.set_title(&format!("Sora — fetch error: {err}"));
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(renderer) = self.renderer.as_mut()
                    && let Err(err) = renderer.render()
                {
                    tracing::error!(%err, "render failed");
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// Fetches `raw` and returns a summary, mapping every failure to a message.
fn fetch_summary(raw: &str) -> Result<FetchSummary, String> {
    let url = url::Url::parse(raw).map_err(|err| err.to_string())?;
    let fetcher = HttpFetcher::new().map_err(|err| err.to_string())?;
    let response = fetcher
        .fetch(Request::get(url))
        .map_err(|err| err.to_string())?;
    Ok(FetchSummary {
        url: response.url.to_string(),
        status: response.status,
        bytes: response.body.len(),
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    sora_common::logging::init();

    let args: Vec<String> = std::env::args().collect();

    // Headless fetch mode: `sora fetch <url>`.
    if args.get(1).map(String::as_str) == Some("fetch") {
        let target = args.get(2).ok_or("usage: sora fetch <url>")?;
        match fetch_summary(target) {
            Ok(summary) => {
                println!(
                    "HTTP {} — {} ({} bytes)",
                    summary.status, summary.url, summary.bytes
                );
                Ok(())
            }
            Err(err) => {
                eprintln!("fetch error: {err}");
                std::process::exit(1);
            }
        }
    } else {
        let initial_url = args
            .get(1)
            .cloned()
            .unwrap_or_else(|| DEFAULT_URL.to_string());
        run_gui(initial_url)
    }
}

fn run_gui(initial_url: String) -> Result<(), Box<dyn std::error::Error>> {
    let browser = Browser::new();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        tabs = browser.tab_count(),
        %initial_url,
        "sora starting"
    );

    let event_loop = EventLoop::<UserEvent>::with_user_event().build()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let proxy = event_loop.create_proxy();
    let mut app = SoraApp {
        proxy,
        initial_url,
        window: None,
        renderer: None,
    };

    event_loop.run_app(&mut app)?;
    Ok(())
}
