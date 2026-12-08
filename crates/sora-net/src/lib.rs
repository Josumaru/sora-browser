#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

use std::time::Duration;

use sora_common::error::{Error, Result};
use url::Url;

/// An outgoing HTTP request.
#[derive(Debug, Clone)]
pub struct Request {
    /// The target URL.
    pub url: Url,
}

impl Request {
    /// Creates a GET request for `url`.
    #[must_use]
    pub fn get(url: Url) -> Self {
        Self { url }
    }
}

/// An HTTP response with its decoded body.
#[derive(Debug, Clone)]
pub struct Response {
    /// The final URL after redirects.
    pub url: Url,
    /// The HTTP status code.
    pub status: u16,
    /// The raw response body.
    pub body: Vec<u8>,
}

impl Response {
    /// Whether the status code is in the 2xx range.
    #[must_use]
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The body decoded as UTF-8, replacing invalid sequences.
    #[must_use]
    pub fn text_lossy(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// A source of HTTP responses.
///
/// The concrete transport (reqwest + rustls) is one implementation; keeping the
/// trait here lets callers depend on the boundary, not the transport.
pub trait Fetcher: Send + Sync {
    /// Fetches `request`, returning the response.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Network`] on transport failure.
    fn fetch(&self, request: Request) -> Result<Response>;
}

/// The default [`Fetcher`]: a blocking `reqwest` client over `rustls`.
pub struct HttpFetcher {
    client: reqwest::blocking::Client,
}

impl HttpFetcher {
    /// Builds a fetcher with a Sora user agent and a 30s request timeout.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Network`] if the underlying client cannot be built.
    pub fn new() -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("Sora/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|err| Error::Network(format!("client build: {err}")))?;
        Ok(Self { client })
    }
}

impl Fetcher for HttpFetcher {
    fn fetch(&self, request: Request) -> Result<Response> {
        let response = self
            .client
            .get(request.url)
            .send()
            .map_err(|err| Error::Network(err.to_string()))?;

        let status = response.status().as_u16();
        let url = response.url().clone();
        let body = response
            .bytes()
            .map_err(|err| Error::Network(err.to_string()))?
            .to_vec();

        Ok(Response { url, status, body })
    }
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::{Request, Response};

    fn response(status: u16, body: &str) -> Response {
        Response {
            url: Url::parse("https://example.com/").unwrap(),
            status,
            body: body.as_bytes().to_vec(),
        }
    }

    #[test]
    fn success_range_covers_2xx_only() {
        assert!(response(200, "").is_success());
        assert!(response(204, "").is_success());
        assert!(!response(301, "").is_success());
        assert!(!response(404, "").is_success());
    }

    #[test]
    fn text_lossy_survives_invalid_utf8() {
        let mut resp = response(200, "");
        resp.body = vec![0xff, b'h', b'i'];
        assert!(resp.text_lossy().contains("hi"));
    }

    #[test]
    fn request_get_sets_url() {
        let req = Request::get(Url::parse("https://example.com/").unwrap());
        assert_eq!(req.url.as_str(), "https://example.com/");
    }
}
