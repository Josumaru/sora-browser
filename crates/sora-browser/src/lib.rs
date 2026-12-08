#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

use sora_common::error::Result;
use url::Url;

/// The top-level browser: a set of tabs and the active one.
#[derive(Debug, Default)]
pub struct Browser {
    tabs: Vec<Tab>,
    active: Option<usize>,
}

impl Browser {
    /// Creates an empty browser.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of open tabs.
    #[must_use]
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Opens a new tab for `url` and makes it active.
    pub fn open(&mut self, url: Url) {
        self.tabs.push(Tab {
            url,
            title: String::new(),
        });
        self.active = Some(self.tabs.len() - 1);
    }

    /// Returns the active tab, if any.
    #[must_use]
    pub fn active(&self) -> Option<&Tab> {
        self.active.and_then(|i| self.tabs.get(i))
    }
}

/// A single browsing tab.
#[derive(Debug, Clone)]
pub struct Tab {
    /// The current URL.
    pub url: Url,
    /// The document title, once known.
    pub title: String,
}

/// The engine boundary the browser drives.
///
/// Concrete engines (native Sora, Servo, Blitz) implement this trait so they can
/// be swapped without touching `sora-browser`.
pub trait Engine: Send {
    /// Loads the document at `url`.
    ///
    /// # Errors
    ///
    /// Returns an error if the document cannot be fetched or parsed.
    fn load(&mut self, url: &Url) -> Result<()>;
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::Browser;

    #[test]
    fn open_adds_and_activates_tab() {
        let mut browser = Browser::new();
        assert_eq!(browser.tab_count(), 0);

        browser.open(Url::parse("https://example.com").unwrap());

        assert_eq!(browser.tab_count(), 1);
        assert_eq!(
            browser.active().unwrap().url.as_str(),
            "https://example.com/"
        );
    }
}
