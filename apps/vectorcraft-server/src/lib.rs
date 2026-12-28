//! Bezio's cloud file server: documents kept on disk, opened and saved with tokens, shared
//! with edit or view links, and the web app served beside them.
//!
//! Protocol: `vectorcraft_cloud`. Running it: `docs/cloud.md`.

#![doc(test(attr(deny(unsafe_code))))]

pub mod accounts;
pub mod http;
pub mod live;
pub mod store;
pub mod ws;
