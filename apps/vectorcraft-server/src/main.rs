//! `bezio-server [--listen ADDR] [--live ADDR] [--data DIR] [--web DIR] [--public-url URL] [--max-file-mb N] [--threads N]`

use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use vectorcraft_server::{http, live::Live, store::Store};

const USAGE: &str = "\
bezio-server: Bezio cloud files, accounts and teams

  --listen ADDR      address to listen on (default 127.0.0.1:47910; 0.0.0.0:47910 for the network)
  --live ADDR        where the live rooms listen (default: the --listen address, next port)
  --data DIR         where files are kept (default ./bezio-data, or an existing ./vectorcraft-data)
  --web DIR          also serve the web app from DIR (the web app's dist/web)
  --public-url URL   the address others reach the server at, used in share links
                     (default: this computer's network address when listening on 0.0.0.0)
  --max-file-mb N    largest document kept, in MB (default 256)
  --threads N        requests answered at once (default 8)";

struct Options {
    listen: String,
    live: Option<String>,
    data: PathBuf,
    web: Option<PathBuf>,
    public_url: Option<String>,
    max_file_mb: u64,
    threads: usize,
}

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let opts = match parse(std::env::args().skip(1)) {
        Ok(Some(o)) => o,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let store = match Store::open(&opts.data, opts.max_file_mb.saturating_mul(1 << 20)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("can't use {} for data: {e}", opts.data.display());
            return ExitCode::FAILURE;
        }
    };
    if let Some(web) = &opts.web
        && !web.join("index.html").is_file()
    {
        log::warn!("{} has no index.html: build the web app with `trunk build --release`", web.display());
    }
    let server = match tiny_http::Server::http(&opts.listen) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("can't listen on {}: {e}", opts.listen);
            return ExitCode::FAILURE;
        }
    };
    let public_url = opts.public_url.clone().or_else(|| network_url(&opts.listen));
    let store = Arc::new(store);
    let live_addr = opts.live.clone().or_else(|| next_port(&opts.listen)).unwrap_or_default();
    let live_url = match TcpListener::bind(&live_addr) {
        Ok(listener) => {
            let live = Live::new(Arc::clone(&store));
            std::thread::spawn(move || live.serve(listener));
            live_url(public_url.as_deref(), &live_addr)
        }
        Err(e) => {
            log::warn!("no live co-editing: can't listen on {live_addr}: {e}");
            None
        }
    };
    log::info!(
        "listening on http://{} · {} files in {}{}{}",
        opts.listen,
        store.count(),
        opts.data.display(),
        opts.web.as_ref().map(|w| format!(" · web app from {}", w.display())).unwrap_or_default(),
        public_url.as_ref().map(|u| format!(" · others open {u}")).unwrap_or_default()
    );
    if let Some(u) = &live_url {
        log::info!("live rooms at {u}");
    }
    http::serve(server, store, http::Site { web: opts.web, public_url, live_url }, opts.threads);
    ExitCode::SUCCESS
}

/// The address other computers reach a server listening on all interfaces (`0.0.0.0:port`) at:
/// this computer's address on the network its default route uses. `None` for a loopback or
/// specific address (that one is the address), or without a network.
fn network_url(listen: &str) -> Option<String> {
    let addr: SocketAddr = listen.parse().ok()?;
    if !addr.ip().is_unspecified() {
        return None;
    }
    // Connecting a UDP socket sends nothing: it only picks the interface the route goes through.
    let probe = UdpSocket::bind("0.0.0.0:0").ok()?;
    probe.connect("192.0.2.1:9").ok()?;
    let ip = probe.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| format!("http://{ip}:{}", addr.port()))
}

/// The address one port after `listen`.
fn next_port(listen: &str) -> Option<String> {
    let mut addr: SocketAddr = listen.parse().ok()?;
    addr.set_port(addr.port().checked_add(1)?);
    Some(addr.to_string())
}

/// The address apps open the live rooms at: the host others reach the server at (else the
/// listening one, else this computer), on the rooms' port.
fn live_url(public_url: Option<&str>, live_addr: &str) -> Option<String> {
    let addr: SocketAddr = live_addr.parse().ok()?;
    let public_host = public_url.and_then(|u| u.split("://").nth(1)).and_then(|rest| rest.split(['/', ':']).next()).filter(|h| !h.is_empty());
    let host = match public_host {
        Some(h) => h.to_string(),
        None if addr.ip().is_unspecified() => "127.0.0.1".to_string(),
        None => addr.ip().to_string(),
    };
    Some(format!("ws://{host}:{}", addr.port()))
}

/// The options in `args`; `None` for `--help`.
fn parse(mut args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
    let mut o =
        Options { listen: "127.0.0.1:47910".into(), live: None, data: PathBuf::new(), web: None, public_url: None, max_file_mb: 256, threads: 8 };
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "--listen" => o.listen = value()?,
            "--live" => o.live = Some(value()?),
            "--data" => o.data = PathBuf::from(value()?),
            "--web" => o.web = Some(PathBuf::from(value()?)),
            "--public-url" => {
                let url = value()?.trim_end_matches('/').to_string();
                if !vectorcraft_cloud::valid_server(&url) {
                    return Err(format!("--public-url takes an http:// or https:// address, not {url}"));
                }
                o.public_url = Some(url);
            }
            "--max-file-mb" => o.max_file_mb = value()?.parse().map_err(|_| "--max-file-mb takes a number")?,
            "--threads" => o.threads = value()?.parse().map_err(|_| "--threads takes a number")?,
            other => return Err(format!("unknown option {other}")),
        }
    }
    if o.data.as_os_str().is_empty() {
        // A server from before the rename keeps its files where they are.
        let legacy = PathBuf::from("vectorcraft-data");
        o.data = if !std::path::Path::new("bezio-data").exists() && legacy.is_dir() { legacy } else { PathBuf::from("bezio-data") };
    }
    Ok(Some(o))
}
