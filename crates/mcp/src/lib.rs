//! Bezio's MCP server.
//!
//! [Model Context Protocol](https://modelcontextprotocol.io) over stdio: newline-delimited
//! JSON-RPC 2.0, hand-written (no async runtime). The server exposes Bezio as a set of MCP
//! tools and resources and forwards everything to a [`Backend`]:
//!
//! - [`agents::LiveBackend`] (plain `bezio-cli mcp`) sends each call to the open window
//!   while the launcher's switch lets agents use Bezio, through the connection file
//!   the window publishes ([`agents::Window`]). While agents may not use it, calls go to a
//!   [`Headless`] session; while they may but Bezio is closed, the closed-app choice of
//!   Preferences › AI Integrations (or `--when-closed`) starts the app, uses a headless session in
//!   the agent folders, or answers with an error.
//! - [`Remote`] talks to a running desktop app through its loopback JSON-lines control channel
//!   (`bezio --control 7979`, `bezio-cli mcp --connect`, deprecated): one
//!   `{"id","method","params"}` line in, one `{"id","ok","result"|"error"}` line out.
//! - [`Headless`] hosts an in-process [`vectorcraft_engine::Session`] and implements the same
//!   control-channel method names itself (rendering screenshots with `vectorcraft-render`), so agents
//!   can draw and look at the result without a window.
//!
//! The cloud tools (`cloud_sign_in`, `list_files`, `open_cloud_file`, `save_to_cloud`, …) reach a
//! Bezio cloud server (`bezio-server`) over HTTP with the session kept in [`Cloud`].
//!
//! Entry points: [`Server::serve`] (stdio loop) and [`Server::handle_line`] (one message).
#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

pub mod agents;
mod backend;
mod cloud;
mod cloud_http;
mod headless;
mod intake;
pub mod logging;
mod prompts;
mod resources;
mod server;
mod tools;
mod ui_catalog;

pub use backend::{Backend, Remote, control_token};
pub use cloud::{CLOUD_URL_ENV, Cloud, DEFAULT_CLOUD_URL, SESSION_ENV};
pub use headless::Headless;
pub use prompts::{PROMPTS, PromptArg, PromptDef};
pub use resources::{DOC_JSON_URI, DOC_URI, TEMPLATES};
pub use server::{PROTOCOL_VERSION, Server};
pub use tools::{ToolResult, call_tool, tool_definitions};

/// Default control-channel address of the desktop app.
pub const DEFAULT_ADDR: &str = "127.0.0.1:7979";

#[cfg(test)]
mod tests;
