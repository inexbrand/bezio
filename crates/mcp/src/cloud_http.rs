//! A small blocking HTTP/1.1 client for the Bezio cloud tools: one request per connection
//! (`Connection: close`), plain `http://` only, every answer bounded.
//!
//! The workspace has no native HTTP client (the web app uses the browser's `fetch`, the server
//! `tiny_http`), and the cloud server speaks a handful of JSON requests, so this stays on `std`.
//! Everything that comes back is untrusted: the status line, the headers and the body are parsed
//! without panicking and capped ([`MAX_HEAD_BYTES`], the caller's body limit).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Longest status line plus headers accepted.
pub(crate) const MAX_HEAD_BYTES: usize = 64 * 1024;
/// Most headers kept.
const MAX_HEADERS: usize = 100;
/// How long connecting may take.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How long one read or write may wait (a large upload or download keeps making progress).
const IO_TIMEOUT: Duration = Duration::from_secs(60);

/// A server address split up: `http://host:port/prefix`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Base {
    /// `host:port`, as connected to and sent in `Host`.
    pub authority: String,
    /// Path the API paths go below ("" or "/prefix").
    pub prefix: String,
}

/// Split `url` (`http://host[:port][/prefix]`). `https://` is refused with the reason.
pub(crate) fn parse_base(url: &str) -> Result<Base, String> {
    let url = url.trim().trim_end_matches('/');
    if url.starts_with("https://") {
        return Err(format!(
            "{url}: the MCP server's HTTP client speaks plain http:// only (no TLS yet); reach the server at its http:// address on the local network or through a tunnel (ssh -L 47910:127.0.0.1:47910 host)"
        ));
    }
    let rest = url.strip_prefix("http://").ok_or_else(|| format!("{url}: the cloud server address must start with http://"))?;
    if !vectorcraft_cloud::valid_server(url) || rest.contains('@') {
        return Err(format!("{url}: not a server address (http://host:port)"));
    }
    let (authority, prefix) = match rest.find('/') {
        Some(i) => (rest.get(..i).unwrap_or_default(), rest.get(i..).unwrap_or_default()),
        None => (rest, ""),
    };
    if authority.is_empty() || authority.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(format!("{url}: not a server address (http://host:port)"));
    }
    let authority = if authority.rsplit_once(':').is_some_and(|(_, port)| port.bytes().all(|b| b.is_ascii_digit()) && !port.is_empty())
        && !authority.ends_with(']')
    {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    Ok(Base { authority, prefix: prefix.to_string() })
}

/// One answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reply {
    pub status: u16,
    /// `(name, value)`; names as sent.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Whether `v` may go in a header as it is (no line breaks or other control characters).
pub(crate) fn header_safe(v: &str) -> bool {
    !v.chars().any(char::is_control)
}

/// Send `method path` to `base` with `headers` and `body`; read at most `max_body` bytes of
/// answer. `Err` means no complete answer came (nothing listening, a broken or oversized reply).
pub(crate) fn send(base: &Base, method: &str, path: &str, headers: &[(&str, String)], body: &[u8], max_body: usize) -> Result<Reply, String> {
    if !path.starts_with('/') || path.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(format!("bad request path {path:?}"));
    }
    if let Some((name, _)) = headers.iter().find(|(n, v)| !header_safe(n) || !header_safe(v)) {
        return Err(format!("header {name} holds a line break or control character"));
    }
    let mut stream = connect(&base.authority)?;
    let mut head = format!(
        "{method} {}{path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nUser-Agent: vectorcraft-mcp/{}\r\nAccept: */*\r\n",
        base.prefix,
        base.authority,
        env!("CARGO_PKG_VERSION")
    );
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .and_then(|()| stream.flush())
        .map_err(|e| format!("sending the request failed: {e}"))?;
    read_reply(&mut BufReader::new(stream), max_body)
}

fn connect(authority: &str) -> Result<TcpStream, String> {
    let addrs = authority.to_socket_addrs().map_err(|e| format!("can't resolve {authority}: {e}"))?;
    let mut last = format!("can't resolve {authority}");
    for addr in addrs.take(8) {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(s) => {
                s.set_read_timeout(Some(IO_TIMEOUT)).ok();
                s.set_write_timeout(Some(IO_TIMEOUT)).ok();
                s.set_nodelay(true).ok();
                return Ok(s);
            }
            Err(e) => last = format!("can't connect to {authority}: {e}"),
        }
    }
    Err(last)
}

/// One line of the head, `\r\n` or `\n` ended, counted against `budget`.
fn head_line(r: &mut impl BufRead, budget: &mut usize) -> Result<String, String> {
    let mut buf = Vec::new();
    let max = *budget;
    if !crate::server::read_line_capped(r, &mut buf, max).map_err(|e| format!("reading the answer failed: {e}"))? {
        return Err("the server closed the connection without answering".into());
    }
    if buf.len() > max {
        return Err(format!("the answer's headers are longer than {MAX_HEAD_BYTES} bytes"));
    }
    *budget = budget.saturating_sub(buf.len() + 2);
    String::from_utf8(buf).map_err(|_| "the answer's headers aren't text".to_string())
}

/// Parse a reply from `r`: status line, headers, then a `Content-Length`, chunked or
/// read-to-close body of at most `max_body` bytes.
pub(crate) fn read_reply(r: &mut impl BufRead, max_body: usize) -> Result<Reply, String> {
    let mut budget = MAX_HEAD_BYTES;
    let status_line = head_line(r, &mut budget)?;
    let mut parts = status_line.splitn(3, ' ');
    let version = parts.next().unwrap_or_default();
    if !version.starts_with("HTTP/1.") {
        return Err(format!("not an HTTP answer: {:?}", status_line.chars().take(60).collect::<String>()));
    }
    let status = parts.next().and_then(|s| s.parse::<u16>().ok()).filter(|s| (100..1000).contains(s)).ok_or("the answer has no status code")?;
    let mut headers = Vec::new();
    loop {
        let line = head_line(r, &mut budget)?;
        if line.is_empty() {
            break;
        }
        if headers.len() >= MAX_HEADERS {
            return Err(format!("the answer has more than {MAX_HEADERS} headers"));
        }
        let (name, value) = line.split_once(':').ok_or("a header of the answer has no `:`")?;
        headers.push((name.trim().to_string(), value.trim().to_string()));
    }
    let reply = Reply { status, headers, body: Vec::new() };
    let too_big = || format!("the answer is larger than {max_body} bytes");
    let body = if reply.header("Transfer-Encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        read_chunked(r, max_body)?
    } else if let Some(len) = reply.header("Content-Length") {
        let len: u64 = len.parse().map_err(|_| "the answer's Content-Length isn't a number".to_string())?;
        let len = usize::try_from(len).ok().filter(|n| *n <= max_body).ok_or_else(too_big)?;
        let mut body = Vec::new();
        r.by_ref().take(len as u64).read_to_end(&mut body).map_err(|e| format!("reading the answer failed: {e}"))?;
        if body.len() != len {
            return Err("the answer ended early".into());
        }
        body
    } else if status == 204 || status == 304 || (100..200).contains(&status) {
        Vec::new()
    } else {
        let mut body = Vec::new();
        r.by_ref().take((max_body as u64).saturating_add(1)).read_to_end(&mut body).map_err(|e| format!("reading the answer failed: {e}"))?;
        if body.len() > max_body {
            return Err(too_big());
        }
        body
    };
    Ok(Reply { body, ..reply })
}

fn read_chunked(r: &mut impl BufRead, max_body: usize) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    // Chunk-size lines and trailers have their own small budget.
    let mut budget = MAX_HEAD_BYTES;
    loop {
        let line = head_line(r, &mut budget)?;
        let size = line.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size, 16).map_err(|_| "a chunk of the answer has no size".to_string())?;
        if size == 0 {
            // Trailers, up to the empty line.
            while !head_line(r, &mut budget)?.is_empty() {}
            return Ok(body);
        }
        if size > max_body.saturating_sub(body.len()) {
            return Err(format!("the answer is larger than {max_body} bytes"));
        }
        let start = body.len();
        r.by_ref().take(size as u64).read_to_end(&mut body).map_err(|e| format!("reading the answer failed: {e}"))?;
        if body.len() - start != size {
            return Err("the answer ended early".into());
        }
        if !head_line(r, &mut budget)?.is_empty() {
            return Err("a chunk of the answer isn't followed by a line break".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &[u8], max: usize) -> Result<Reply, String> {
        read_reply(&mut std::io::Cursor::new(raw.to_vec()), max)
    }

    #[test]
    fn bases_parse_and_https_is_refused_with_the_reason() {
        assert_eq!(parse_base("http://127.0.0.1:47910/").unwrap(), Base { authority: "127.0.0.1:47910".into(), prefix: String::new() });
        assert_eq!(parse_base("http://cloud.local/bezio").unwrap(), Base { authority: "cloud.local:80".into(), prefix: "/bezio".into() });
        assert_eq!(parse_base("http://[::1]:8080").unwrap().authority, "[::1]:8080");
        assert!(parse_base("https://bezio.app").unwrap_err().contains("http:// only"));
        for bad in ["", "ftp://x", "http://", "http://a b", "http://user@host", "http://x?y", "127.0.0.1:47910"] {
            assert!(parse_base(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn replies_parse_with_length_chunks_or_close_and_stay_bounded() {
        let r = parse(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-File-Meta: %7B%7D\r\nContent-Length: 2\r\n\r\n{}", 10).unwrap();
        assert_eq!((r.status, r.body.as_slice(), r.header("x-file-meta")), (200, &b"{}"[..], Some("%7B%7D")));
        let r = parse(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x=y\r\nde\r\n0\r\nTrailer: 1\r\n\r\n", 10).unwrap();
        assert_eq!(r.body, b"abcde");
        let r = parse(b"HTTP/1.0 404 Not Found\n\n{\"error\":\"no\"}", 100).unwrap();
        assert_eq!((r.status, r.body.as_slice()), (404, &b"{\"error\":\"no\"}"[..]));
        assert_eq!(parse(b"HTTP/1.1 204 No Content\r\n\r\n", 0).unwrap().body, b"");
        for (raw, why) in [
            (&b""[..], "closed"),
            (b"SSH-2.0-OpenSSH\r\n\r\n", "not an HTTP"),
            (b"HTTP/1.1 abc\r\n\r\n", "status"),
            (b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\nhello", "larger"),
            (b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nhel", "early"),
            (b"HTTP/1.1 200 OK\r\nContent-Length: -1\r\n\r\n", "number"),
            (b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nfffffffffff\r\n", "larger"),
            (b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nzz\r\n", "size"),
            (b"HTTP/1.1 200 OK\r\n\r\n0123456789abc", "larger"),
            (b"HTTP/1.1 200 OK\r\nno colon\r\n\r\n", "`:`"),
        ] {
            let e = parse(raw, 10).unwrap_err();
            assert!(e.contains(why), "{e} for {:?}", String::from_utf8_lossy(raw));
        }
        let mut long = b"HTTP/1.1 200 OK\r\nX: ".to_vec();
        long.extend(std::iter::repeat_n(b'a', MAX_HEAD_BYTES + 10));
        assert!(parse(&long, 10).unwrap_err().contains("longer"));
        let many: String = (0..=MAX_HEADERS).map(|i| format!("H{i}: v\r\n")).collect();
        assert!(parse(format!("HTTP/1.1 200 OK\r\n{many}\r\n").as_bytes(), 10).unwrap_err().contains("headers"));
    }

    proptest::proptest! {
        /// Whatever a server (or something else on the port) sends, reading it never panics and
        /// never keeps more than it may.
        #[test]
        fn any_bytes_parse_to_an_answer_or_an_error(head in proptest::sample::select(vec![
            "",
            "HTTP/1.1 200 OK\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
            "HTTP/1.0 401 X\n\n",
        ]), tail in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..300), max in 0usize..64) {
            let mut raw = head.as_bytes().to_vec();
            raw.extend(tail);
            if let Ok(r) = parse(&raw, max) {
                proptest::prop_assert!(r.body.len() <= max);
            }
        }
    }

    #[test]
    fn requests_refuse_header_and_path_injection() {
        let base = parse_base("http://127.0.0.1:9").unwrap();
        assert!(send(&base, "GET", "/a b", &[], b"", 10).unwrap_err().contains("path"));
        assert!(send(&base, "GET", "/a", &[("X-Session", "t\r\nEvil: 1".into())], b"", 10).unwrap_err().contains("X-Session"));
    }
}
