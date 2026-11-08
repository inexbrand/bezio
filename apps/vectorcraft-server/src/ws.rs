//! Just enough WebSocket (RFC 6455) for the live rooms: the server's side of the opening
//! handshake, and reading and writing frames.

use std::io::{self, BufRead, Read, Write};

/// What [`accept`] read: the path asked for (without the query).
#[derive(Debug, PartialEq, Eq)]
pub struct Opening {
    pub path: String,
}

/// The longest handshake line read, and how many header lines at most.
const MAX_LINE: usize = 8 << 10;
const MAX_HEADERS: usize = 100;

/// Read the client's opening handshake from `r` and answer it on `w`. A request that is not a
/// WebSocket upgrade gets a 400 and an error.
pub fn accept(r: &mut impl BufRead, w: &mut impl Write) -> io::Result<Opening> {
    let mut line = String::new();
    let mut read_line = |line: &mut String| -> io::Result<()> {
        line.clear();
        let n = r.by_ref().take(MAX_LINE as u64).read_line(line)?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "connection closed"));
        }
        Ok(())
    };
    read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or_default().to_string());
    let mut key = None;
    for _ in 0..MAX_HEADERS {
        read_line(&mut line)?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((name, value)) = l.split_once(':')
            && name.trim().eq_ignore_ascii_case("sec-websocket-key")
        {
            key = Some(value.trim().to_string());
        }
    }
    let Some(key) = key.filter(|_| method == "GET") else {
        w.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not a WebSocket request"));
    };
    let answer = accept_key(&key);
    write!(w, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {answer}\r\n\r\n")?;
    w.flush()?;
    Ok(Opening { path: target.split('?').next().unwrap_or_default().to_string() })
}

/// The `Sec-WebSocket-Accept` answer to a client's key.
pub fn accept_key(key: &str) -> String {
    let mut data = key.as_bytes().to_vec();
    data.extend_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    base64(&sha1(&data))
}

/// A message read.
#[derive(Debug, PartialEq, Eq)]
pub enum Message {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong,
    Close,
}

const TEXT: u8 = 0x1;
const BINARY: u8 = 0x2;
const CLOSE: u8 = 0x8;
const PING: u8 = 0x9;
const PONG: u8 = 0xA;

/// Read one message (its fragments joined), at most `max` bytes.
pub fn read(r: &mut impl Read, max: usize) -> io::Result<Message> {
    let mut data = Vec::new();
    let mut kind = None;
    loop {
        let mut head = [0u8; 2];
        r.read_exact(&mut head)?;
        let (fin, opcode, masked) = (head[0] & 0x80 != 0, head[0] & 0x0f, head[1] & 0x80 != 0);
        let len = match head[1] & 0x7f {
            126 => {
                let mut b = [0u8; 2];
                r.read_exact(&mut b)?;
                u64::from(u16::from_be_bytes(b))
            }
            127 => {
                let mut b = [0u8; 8];
                r.read_exact(&mut b)?;
                u64::from_be_bytes(b)
            }
            n => u64::from(n),
        };
        let len = usize::try_from(len)
            .ok()
            .filter(|l| data.len().saturating_add(*l) <= max)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "message too large"))?;
        let mut mask = [0u8; 4];
        if masked {
            r.read_exact(&mut mask)?;
        }
        let mut payload = vec![0u8; len];
        r.read_exact(&mut payload)?;
        if masked {
            for (i, b) in payload.iter_mut().enumerate() {
                *b ^= mask[i % 4];
            }
        }
        match opcode {
            CLOSE => return Ok(Message::Close),
            PING => return Ok(Message::Ping(payload)),
            PONG => return Ok(Message::Pong),
            TEXT | BINARY if kind.is_none() => kind = Some(opcode),
            0 if kind.is_some() => {}
            _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "bad frame")),
        }
        data.extend_from_slice(&payload);
        if fin {
            return Ok(match kind {
                Some(TEXT) => Message::Text(String::from_utf8(data).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "text is not UTF-8"))?),
                _ => Message::Binary(data),
            });
        }
    }
}

/// Write a text message.
pub fn send_text(w: &mut impl Write, text: &str) -> io::Result<()> {
    frame(w, TEXT, text.as_bytes())
}

/// Answer a ping.
pub fn send_pong(w: &mut impl Write, data: &[u8]) -> io::Result<()> {
    frame(w, PONG, data)
}

/// Say goodbye.
pub fn send_close(w: &mut impl Write) -> io::Result<()> {
    frame(w, CLOSE, &[])
}

/// One unmasked frame (servers don't mask).
fn frame(w: &mut impl Write, opcode: u8, payload: &[u8]) -> io::Result<()> {
    let mut head = vec![0x80 | opcode];
    match payload.len() {
        n if n < 126 => head.push(n as u8),
        n if n <= usize::from(u16::MAX) => {
            head.push(126);
            head.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            head.push(127);
            head.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    w.write_all(&head)?;
    w.write_all(payload)?;
    w.flush()
}

/// SHA-1 (FIPS 180-4), which the handshake needs.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, t);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

fn base64(data: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ABC[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handshake_answers_the_rfc_example() {
        assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        let req = "GET /live/abc?x=1 HTTP/1.1\r\nHost: h\r\nUpgrade: websocket\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n";
        let mut out = Vec::new();
        let o = accept(&mut req.as_bytes(), &mut out).unwrap();
        assert_eq!(o.path, "/live/abc");
        assert!(String::from_utf8(out).unwrap().contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
        let mut out = Vec::new();
        assert!(accept(&mut "GET / HTTP/1.1\r\n\r\n".as_bytes(), &mut out).is_err());
    }

    #[test]
    fn frames_round_trip_masked_and_fragmented() {
        // A masked "Hello" from the RFC.
        let masked = [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58];
        assert_eq!(read(&mut &masked[..], 100).unwrap(), Message::Text("Hello".into()));
        // Unmasked "Hel" + "lo" fragments.
        let frags = [0x01, 0x03, 0x48, 0x65, 0x6c, 0x80, 0x02, 0x6c, 0x6f];
        assert_eq!(read(&mut &frags[..], 100).unwrap(), Message::Text("Hello".into()));
        let long = "x".repeat(70_000);
        let mut out = Vec::new();
        send_text(&mut out, &long).unwrap();
        assert_eq!(read(&mut &out[..], 100_000).unwrap(), Message::Text(long));
        assert!(read(&mut &out[..], 1000).is_err());
    }
}
