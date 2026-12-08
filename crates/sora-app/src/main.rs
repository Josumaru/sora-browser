//! The `sora` executable.
#![forbid(unsafe_code)]

use sora_browser::Browser;

fn main() {
    sora_common::logging::init();

    let browser = Browser::new();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        tabs = browser.tab_count(),
        "sora starting"
    );

    println!(
        "Sora {} — workspace scaffold OK ({} tab(s)).",
        env!("CARGO_PKG_VERSION"),
        browser.tab_count()
    );
}
