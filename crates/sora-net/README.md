# sora-net

Networking for Sora: HTTP fetching, response caching and a cookie jar.

Implemented with `reqwest` (HTTP/2-3) and `rustls` (TLS 1.3, no OpenSSL). The
public surface is the `Fetcher` boundary so the transport stays swappable and
testable (e.g. an in-memory fetcher for tests).