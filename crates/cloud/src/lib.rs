//! Cloud files: documents kept on a `bezio-server`, opened, saved back and shared by link.
//!
//! This crate is the protocol both sides share; it does no I/O, so it builds for wasm32 too.
//!
//! There are no accounts. Every request carries a token in `Authorization: Bearer <token>`, and the
//! token decides what it may do ([`Access`]): the owner token comes back from the upload and can do
//! everything, a share link's token can edit or only view. The server keeps only hashes of tokens.
//!
//! | Request                                  | Access | Body → answer                         |
//! |------------------------------------------|--------|---------------------------------------|
//! | `POST   /api/files`  (`X-File-Name`)     | —      | document bytes → [`Uploaded`]         |
//! | `GET    /api/files/{id}`                 | view   | → document bytes (+ `X-File-Meta`)    |
//! | `GET    /api/files/{id}/meta`            | view   | → [`FileMeta`]                        |
//! | `PUT    /api/files/{id}` (`X-Base-Version`) | edit | document bytes → [`FileMeta`] (409 when stale) |
//! | `PATCH  /api/files/{id}`                 | owner  | [`Rename`] → [`FileMeta`]             |
//! | `DELETE /api/files/{id}`                 | owner  | → 204                                 |
//! | `GET    /api/files/{id}/links`           | owner  | → `[LinkInfo]`                        |
//! | `POST   /api/files/{id}/links`           | owner  | [`CreateLink`] → [`NewLink`]          |
//! | `DELETE /api/files/{id}/links/{link}`    | owner  | → 204                                 |
//!
//! Errors answer with a status code and an [`ApiError`] body.

#![doc(test(attr(deny(unsafe_code))))]

use serde::{Deserialize, Serialize};

/// Path prefix of every API request.
pub const API: &str = "/api/files";
/// `GET`: the server's [`ServerInfo`] (no token).
pub const INFO: &str = "/api/info";

pub mod account;
pub mod live;

/// What the server says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    /// The address other people reach the web app at (`http://192.168.1.20:47910`), for share
    /// links copied on the server's own machine, where the page itself is `localhost`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    /// Where the live rooms are (`ws://192.168.1.20:47911`); without it, none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_url: Option<String>,
}
/// Header carrying a new file's name on upload, percent-encoded ([`encode_header`]).
pub const FILE_NAME_HEADER: &str = "X-File-Name";
/// Header with the version a save is based on; a save over a newer version is refused (409).
pub const BASE_VERSION_HEADER: &str = "X-Base-Version";
/// Header with the file's [`FileMeta`] as percent-encoded JSON, beside a downloaded document.
pub const META_HEADER: &str = "X-File-Meta";
/// The fragment key a share link carries: `#cloud=<id>.<token>`.
pub const FRAGMENT_KEY: &str = "cloud";
/// The fragment key naming the server, when it isn't the page's own origin.
pub const SERVER_KEY: &str = "server";

/// Longest file name kept, in characters.
pub const MAX_NAME_CHARS: usize = 200;
/// Length of an id and of a token: 128 random bits, hex.
pub const SECRET_HEX_LEN: usize = 32;

/// What a token may do with a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Access {
    /// Open the file.
    View,
    /// Open it and save new versions.
    Edit,
    /// Everything: rename, remove, make and revoke share links.
    Owner,
}

impl Access {
    /// Whether this access may save new versions.
    pub fn can_edit(self) -> bool {
        self >= Access::Edit
    }

    /// Whether this access may manage the file (rename, remove, links).
    pub fn is_owner(self) -> bool {
        self == Access::Owner
    }

    /// The word used in the protocol.
    pub fn as_str(self) -> &'static str {
        match self {
            Access::View => "view",
            Access::Edit => "edit",
            Access::Owner => "owner",
        }
    }
}

/// A cloud file as a token sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMeta {
    pub id: String,
    pub name: String,
    /// Size of the current version in bytes.
    pub size: u64,
    /// Counts saves: 1 after the upload, one more for each save.
    pub version: u64,
    /// When the current version was saved, Unix seconds.
    pub updated: u64,
    /// What the token asking may do.
    pub access: Access,
}

/// The answer to an upload: the new file and its owner token (shown only this once).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uploaded {
    pub meta: FileMeta,
    pub token: String,
}

/// A rename request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rename {
    pub name: String,
}

/// A request for a new share link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateLink {
    /// [`Access::Edit`] or [`Access::View`]; a link never gives ownership.
    pub access: Access,
}

/// A share link as the owner lists it (its token is not kept, only its hash).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkInfo {
    pub id: String,
    pub access: Access,
    /// When it was made, Unix seconds.
    pub created: u64,
}

/// A new share link, with the token to put in it (shown only this once).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewLink {
    pub info: LinkInfo,
    pub token: String,
}

/// The body of an error answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    pub error: String,
    /// For a refused save (409): the version in the cloud.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
}

/// A file the app remembers: where it is and the token it was opened with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudRef {
    /// The server's base URL without a trailing slash (`https://host:port`); empty for the page's
    /// own origin.
    #[serde(default)]
    pub server: String,
    pub id: String,
    pub token: String,
    pub name: String,
    pub access: Access,
    /// The version last opened or saved here.
    #[serde(default)]
    pub version: u64,
    #[serde(default)]
    pub updated: u64,
}

impl CloudRef {
    /// The reference to a file `meta` describes, on `server`, opened with `token`.
    pub fn new(server: &str, token: &str, meta: &FileMeta) -> CloudRef {
        CloudRef {
            server: server.trim_end_matches('/').to_string(),
            id: meta.id.clone(),
            token: token.to_string(),
            name: meta.name.clone(),
            access: meta.access,
            version: meta.version,
            updated: meta.updated,
        }
    }

    /// Take in what the server said about the file now.
    pub fn update(&mut self, meta: &FileMeta) {
        self.name = meta.name.clone();
        self.access = meta.access;
        self.version = meta.version;
        self.updated = meta.updated;
    }

    /// Whether `other` is the same file on the same server.
    pub fn same_file(&self, other: &CloudRef) -> bool {
        self.id == other.id && self.server == other.server
    }

    /// The URL of the file (`…/api/files/<id>`), `rest` appended (`/meta`, `/links`…).
    pub fn url(&self, rest: &str) -> String {
        format!("{}{API}/{}{rest}", self.server, self.id)
    }
}

/// What a share link points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareLink {
    /// The server, when it isn't the page's own origin.
    pub server: Option<String>,
    pub id: String,
    pub token: String,
}

impl ShareLink {
    /// The link's URL fragment, without `#`: `cloud=<id>.<token>[&server=<url>]`. The token stays
    /// in the fragment, which browsers never send to a server.
    pub fn fragment(&self) -> String {
        let mut f = format!("{FRAGMENT_KEY}={}.{}", self.id, self.token);
        if let Some(s) = &self.server {
            f.push_str(&format!("&{SERVER_KEY}={}", encode_header(s)));
        }
        f
    }

    /// The full link: `base` (the web app's address) with the fragment.
    pub fn url(&self, base: &str) -> String {
        let base = base.split('#').next().unwrap_or_default();
        format!("{base}#{}", self.fragment())
    }

    /// Read a link's fragment (with or without `#`, or a whole URL); `None` when it holds no valid
    /// cloud link.
    pub fn parse(text: &str) -> Option<ShareLink> {
        let fragment = text.rsplit_once('#').map_or(text, |(_, f)| f);
        let mut cloud = None;
        let mut server = None;
        for part in fragment.split('&') {
            let (k, v) = part.split_once('=')?;
            match k {
                FRAGMENT_KEY => cloud = Some(v),
                SERVER_KEY => server = Some(decode_header(v)?),
                _ => {}
            }
        }
        let (id, token) = cloud?.split_once('.')?;
        if !valid_secret(id) || !valid_secret(token) {
            return None;
        }
        let server = server.filter(|s| valid_server(s)).map(|s| s.trim_end_matches('/').to_string());
        Some(ShareLink { server, id: id.to_string(), token: token.to_string() })
    }
}

/// Whether `s` has the shape of an id or token: [`SECRET_HEX_LEN`] lowercase hex digits.
pub fn valid_secret(s: &str) -> bool {
    s.len() == SECRET_HEX_LEN && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Whether `s` is an `http://` or `https://` URL a link may name as its server.
pub fn valid_server(s: &str) -> bool {
    let rest = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty() && r.len() < 256 && !r.contains(['#', '?', ' ', '"', '<', '>', '\\']))
}

/// Whether `s` is the `http(s)` address of this same machine: `localhost`, `127.0.0.1` or `[::1]`,
/// with or without a port, and nothing else after it.
pub fn is_loopback(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://").or_else(|| s.strip_prefix("http://")) else { return false };
    let rest = rest.trim_end_matches('/');
    ["localhost", "127.0.0.1", "[::1]"].iter().any(|host| {
        rest.strip_prefix(host)
            .is_some_and(|port| port.is_empty() || port.strip_prefix(':').is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
    })
}

/// The server a web app at `origin` signs in to and keeps new files on: empty for the page's own
/// origin, else a base URL.
///
/// `named` is what the page itself says (its site's owner chose it). `query` comes from the address,
/// which anyone can write into a link: a server named there would be sent the passwords typed into
/// the real site, so it counts only while developing, from this machine to this machine.
pub fn configured_server(origin: &str, named: Option<&str>, query: Option<&str>) -> String {
    query
        .filter(|q| is_loopback(origin) && is_loopback(q))
        .or(named)
        .map(|s| s.trim().trim_end_matches('/'))
        .filter(|s| valid_server(s) && *s != origin)
        .unwrap_or_default()
        .to_string()
}

/// A file name as kept: control characters and path separators dropped, trimmed, at most
/// [`MAX_NAME_CHARS`] characters, "Untitled" when nothing is left.
pub fn clean_name(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control() && !matches!(c, '/' | '\\')).take(MAX_NAME_CHARS).collect();
    let trimmed = kept.trim();
    if trimmed.is_empty() { "Untitled".to_string() } else { trimmed.to_string() }
}

/// Percent-encode `s` for an HTTP header or a URL fragment (everything but unreserved ASCII).
pub fn encode_header(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Undo [`encode_header`]; `None` for a malformed escape or text that isn't UTF-8.
pub fn decode_header(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The error text in an error answer's body, or the body itself when it isn't an [`ApiError`].
pub fn error_text(body: &[u8]) -> String {
    match serde_json::from_slice::<ApiError>(body) {
        Ok(e) => e.error,
        Err(_) => String::from_utf8_lossy(body).chars().take(300).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";
    const TOKEN: &str = "fedcba9876543210fedcba9876543210";

    #[test]
    fn share_links_round_trip_through_their_fragment() {
        let here = ShareLink { server: None, id: ID.into(), token: TOKEN.into() };
        assert_eq!(here.url("http://localhost:47910/#old"), format!("http://localhost:47910/#cloud={ID}.{TOKEN}"));
        assert_eq!(ShareLink::parse(&here.url("http://localhost:47910/")), Some(here));
        let there = ShareLink { server: Some("https://cloud.example:8443".into()), id: ID.into(), token: TOKEN.into() };
        assert_eq!(ShareLink::parse(&format!("#{}", there.fragment())), Some(there));
    }

    #[test]
    fn malformed_links_are_refused() {
        for bad in ["", "#cloud=", "#cloud=abc.def", &format!("#cloud={ID}"), &format!("#cloud={ID}.{}", TOKEN.to_uppercase())] {
            assert_eq!(ShareLink::parse(bad), None, "{bad}");
        }
        // A server that isn't an http(s) URL is ignored, not followed.
        let link = ShareLink::parse(&format!("#cloud={ID}.{TOKEN}&server=javascript%3Aalert(1)")).unwrap();
        assert_eq!(link.server, None);
    }

    /// A link can't choose where people sign in: only the page can, or a developer's own machine.
    #[test]
    fn the_address_names_a_server_only_on_the_same_machine() {
        let site = "https://bezio.example";
        let evil = Some("https://evil.example");
        assert_eq!(configured_server(site, None, evil), "");
        assert_eq!(configured_server(site, None, Some("http://localhost:47910")), "");
        assert_eq!(configured_server(site, Some("https://cloud.example/"), evil), "https://cloud.example");
        assert_eq!(configured_server(site, Some(site), None), "", "the page's own origin");
        assert_eq!(configured_server(site, Some("javascript:alert(1)"), None), "");

        let dev = "http://localhost:8080";
        assert_eq!(configured_server(dev, None, Some("http://127.0.0.1:47910/")), "http://127.0.0.1:47910");
        assert_eq!(configured_server(dev, None, evil), "");
        for lookalike in [
            "http://localhost.evil.example",
            "http://localhost@evil.example",
            "http://localhost:80@evil.example",
            "http://127.0.0.1.evil.example",
            "http://localhost:47910/x",
            "http://localhost:",
            "localhost:47910",
        ] {
            assert!(!is_loopback(lookalike), "{lookalike}");
            assert_eq!(configured_server(dev, None, Some(lookalike)), "", "{lookalike}");
        }
        assert!(is_loopback("http://[::1]:47910") && is_loopback("https://localhost"));
    }

    #[test]
    fn names_are_cleaned_and_headers_round_trip() {
        assert_eq!(clean_name("  a/b\\c\n.vectorcraft "), "abc.vectorcraft");
        assert_eq!(clean_name("\u{0}\t "), "Untitled");
        assert_eq!(clean_name(&"x".repeat(500)).chars().count(), MAX_NAME_CHARS);
        let name = "Макет «Обложка» 1/2.vectorcraft";
        assert_eq!(decode_header(&encode_header(name)).as_deref(), Some(name));
        assert_eq!(decode_header("%E"), None);
        assert_eq!(decode_header("%FF"), None);
    }

    #[test]
    fn access_levels_order_what_they_allow() {
        assert!(!Access::View.can_edit() && Access::Edit.can_edit() && Access::Owner.can_edit());
        assert!(Access::Owner.is_owner() && !Access::Edit.is_owner());
        assert_eq!(serde_json::to_string(&Access::Edit).unwrap(), "\"edit\"");
    }
}
