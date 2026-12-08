#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

use sora_common::error::Result;
use url::Url;

/// An outgoing HTTP request.
#[derive(Debug, Clone)]
pub struct Request {
    /// The target URL.
    pub url: Url,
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

/// A source of HTTP responses.
///
/// The concrete transport (reqwest + rustls) is one implementation; keeping the
/// trait here lets callers depend on the boundary, not the transport.
pub trait Fetcher: Send + Sync {
    /// Fetches `request`, returning the response.
    ///
    /// # Errors
    ///
    /// Returns [`sora_common::error::Error::Network`] on transport failure.
    fn fetch(&self, request: Request) -> Result<Response>;
}
