//! surfingkeys-server — the tiny HTTP service the browser userscript talks to.
//!
//! One hook, answered with `Cache-Control: no-store`:
//!
//!   GET /addressbar   send Ctrl+L (requires header `X-Surfingkeys-Request: 1`)
//!
//! The legacy `/proxy`, `/close` and `/focus` hooks were removed: nothing called
//! them, and an unauthenticated GET could switch the browser proxy to direct or
//! close the focused window from any local process or cross-site request.
//!
//! Anything else is served from `$SURFINGKEYS_DIR` (default `~/.config`), so the
//! userscript can load its own files from the same origin.
//!
//! The listener is loopback-only. `/addressbar` answers with CORS (including the
//! private-network preflight) because the userscript's `o` mapping fetches it from
//! an isolated script world with a page origin; the required custom header blocks
//! simple CSRF (`<img>`, forms, `no-cors` fetch), which cannot set that header. File
//! responses carry no CORS header: the served tree is `~/.config`, which holds
//! secrets (the SOPS age key, tokens), so no web page may read them through
//! `http://localhost:<port>`. The extension's background worker is granted
//! `<all_urls>` host permissions, so it fetches the config without CORS anyway.
//!
//! The Hyprland dispatch goes through the *newest* instance socket: the
//! signature is discovered from `/run/user/<uid>/hypr/*` on every request, which
//! keeps working across compositor restarts.
//!
//! Port of `packages/local-bin/bin/surfingkeys-server`; the Python printed five
//! debug lines per request, this one prints one.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const DEFAULT_PORT: u16 = 18888;

/// Prefix of the immutable Nix store. The served tree is nix-maid-managed, so
/// its files are symlinks that end up here (see `resolve_request`).
const STORE_ROOT: &str = "/nix/store";

fn env_or(name: &str, fallback: &str) -> String {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => value,
        _ => fallback.to_string(),
    }
}

fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => PathBuf::from(env_or("HOME", "/")).join(rest),
        None => PathBuf::from(path),
    }
}

fn port() -> u16 {
    env_or("SURFINGKEYS_PORT", &DEFAULT_PORT.to_string())
        .trim()
        .parse()
        .unwrap_or(DEFAULT_PORT)
}

fn serve_dir() -> PathBuf {
    expand(&env_or("SURFINGKEYS_DIR", "~/.config"))
}

fn uid() -> u32 {
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|output| String::from_utf8_lossy(&output.stdout).trim().parse().ok())
        .unwrap_or(1000)
}

/// `HYPRLAND_INSTANCE_SIGNATURE` of the most recently touched instance.
pub fn hyprland_signature() -> Option<String> {
    if let Ok(value) = std::env::var("HYPRLAND_INSTANCE_SIGNATURE") {
        if !value.is_empty() {
            return Some(value);
        }
    }
    let dir = match std::env::var("SURFINGKEYS_HYPR_DIR") {
        Ok(value) if !value.is_empty() => PathBuf::from(value),
        _ => PathBuf::from(format!("/run/user/{}/hypr", uid())),
    };
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates: Vec<(std::time::SystemTime, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, entry.file_name().to_string_lossy().to_string()))
        })
        .collect();
    candidates.sort_by(|left, right| left.0.cmp(&right.0));
    candidates.pop().map(|(_, name)| name)
}

/// Send one shortcut to the focused window through hyprctl.
fn dispatch(shortcut: &str) -> Result<(), String> {
    let signature = hyprland_signature().ok_or_else(|| "No Hyprland socket found".to_string())?;
    let hyprctl = env_or("SURFINGKEYS_HYPRCTL", "hyprctl");
    let status = Command::new(hyprctl)
        .args(["dispatch", &format!("hl.dsp.send_shortcut({{{shortcut}}})")])
        .env("HYPRLAND_INSTANCE_SIGNATURE", signature)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .status()
        .map_err(|exc| exc.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("hyprctl exited with {status}"))
    }
}

const HOOK_HEADER: &str = "x-surfingkeys-request";
const HOOK_HEADER_VALUE: &str = "1";

fn header_value<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    request.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if key.trim().eq_ignore_ascii_case(name) {
            Some(value.trim())
        } else {
            None
        }
    })
}

/// A non-simple custom header rules out simple CSRF (`<img>`, forms, no-cors GET).
fn hook_header_ok(request: &str) -> bool {
    header_value(request, HOOK_HEADER) == Some(HOOK_HEADER_VALUE)
}

fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .as_deref()
    {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// CORS for `/addressbar` only. The userscript's `o` mapping runs in an isolated
/// script world with a page origin, where a private-network preflight can block
/// the request; files must stay CORS-free, otherwise any web page could read
/// `~/.config` through `http://localhost:<port>`.
const HOOK_CORS: &str = "Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET\r\nAccess-Control-Allow-Headers: X-Surfingkeys-Request\r\nAccess-Control-Allow-Private-Network: true\r\nAccess-Control-Max-Age: 600\r\n";

fn respond_with(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
    extra: &str,
) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{extra}\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    respond_with(stream, status, content_type, body, "");
}

fn respond_hook(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    respond_with(stream, status, content_type, body, HOOK_CORS);
}

fn respond_preflight(stream: &mut TcpStream) {
    let head = format!(
        "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n{HOOK_CORS}\r\n"
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.flush();
}

fn is_hook(path: &str) -> bool {
    path == "/addressbar"
}

/// Where a request for a path under the served root lands.
enum Resolved {
    File(PathBuf),
    Missing,
    Forbidden,
}

/// Map a request path onto a file under `root`.
///
/// The served tree is nix-maid-managed: `~/.config/surfingkeys.js` is a symlink
/// into `~/.local/state/nix-maid/static/...`, which links to an immutable
/// `/nix/store` path. A bare `starts_with(root)` check after resolving links
/// therefore 403s the userscript's own config, so store targets are accepted
/// explicitly while every other target outside the root stays forbidden.
fn resolve_request(root: &Path, other: &str) -> Resolved {
    let relative = other.trim_start_matches('/');
    let candidate = root.join(if relative.is_empty() {
        "index.html"
    } else {
        relative
    });
    match std::fs::canonicalize(&candidate) {
        Ok(resolved) if servable(root, &resolved) => Resolved::File(resolved),
        Ok(_) => Resolved::Forbidden,
        Err(_) => Resolved::Missing,
    }
}

fn servable(root: &Path, resolved: &Path) -> bool {
    resolved.starts_with(root) || resolved.starts_with(STORE_ROOT)
}

fn handle(mut stream: TcpStream, root: &Path) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    let mut buffer = [0u8; 4096];
    let read = match stream.read(&mut buffer) {
        Ok(read) if read > 0 => read,
        _ => return,
    };
    let request = String::from_utf8_lossy(&buffer[..read]).to_string();
    let target = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/")
        .to_string();
    println!("surfingkeys: {target}");
    let path = match target.split_once('?') {
        Some((path, _)) => path.to_string(),
        None => target.clone(),
    };
    // Private-network preflight for `/addressbar` (`fetch` from userscript world).
    let method = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or("");
    if method == "OPTIONS" {
        if is_hook(&path) {
            respond_preflight(&mut stream);
        } else {
            respond(
                &mut stream,
                "405 Method Not Allowed",
                "text/plain",
                b"Method Not Allowed",
            );
        }
        return;
    }
    match path.as_str() {
        "/addressbar" => {
            if !hook_header_ok(&request) {
                respond(
                    &mut stream,
                    "403 Forbidden",
                    "text/plain",
                    b"Missing hook header",
                );
            } else {
                match dispatch("mods=\"CTRL\",key=\"L\"") {
                    Ok(()) => respond_hook(&mut stream, "200 OK", "text/plain", b"OK"),
                    Err(exc) => respond_hook(
                        &mut stream,
                        "500 Internal Server Error",
                        "text/plain",
                        exc.as_bytes(),
                    ),
                }
            }
        }
        other => match resolve_request(root, other) {
            Resolved::File(path) => match std::fs::read(&path) {
                Ok(body) => respond(&mut stream, "200 OK", content_type(&path), &body),
                Err(_) => respond(&mut stream, "404 Not Found", "text/plain", b"Not Found"),
            },
            Resolved::Forbidden => {
                respond(&mut stream, "403 Forbidden", "text/plain", b"Forbidden")
            }
            Resolved::Missing => respond(&mut stream, "404 Not Found", "text/plain", b"Not Found"),
        },
    }
}

pub fn entry() -> std::process::ExitCode {
    let port = port();
    let root = std::fs::canonicalize(serve_dir()).unwrap_or_else(|_| serve_dir());
    // Loopback only (the Python predecessor bound every interface): the served
    // tree is `~/.config`, so LAN access would expose its secrets.
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(exc) => {
            eprintln!("surfingkeys-server: cannot bind :{port}: {exc}");
            return std::process::ExitCode::from(1);
        }
    };
    println!("Serving at port {port} from {}", root.display());
    // `localhost` resolves to ::1 first for Chromium, so without an IPv6 listener
    // every browser request pays a failed connect before falling back to IPv4. Bind
    // the IPv6 loopback too; a host without IPv6 keeps the IPv4 contract only.
    match TcpListener::bind(("::1", port)) {
        Ok(v6) => {
            let root = root.clone();
            std::thread::spawn(move || {
                for stream in v6.incoming().flatten() {
                    handle(stream, &root);
                }
            });
        }
        Err(exc) => eprintln!("surfingkeys-server: no IPv6 loopback on :{port}: {exc}"),
    }
    for stream in listener.incoming().flatten() {
        handle(stream, &root);
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serve_once(root: &Path, request: &str) -> String {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback");
        let addr = listener.local_addr().expect("local addr");
        let root = root.to_path_buf();
        let worker = std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            handle(stream, &root);
        });
        let mut client = TcpStream::connect(addr).expect("connect");
        client.write_all(request.as_bytes()).expect("write request");
        let mut response = String::new();
        client.read_to_string(&mut response).expect("read response");
        worker.join().expect("join worker");
        response
    }

    #[test]
    fn header_value_is_case_insensitive() {
        let req = "GET /addressbar HTTP/1.1\r\nHost: localhost\r\nx-surfingkeys-Request: 1\r\n\r\n";
        assert_eq!(header_value(req, "X-Surfingkeys-Request"), Some("1"));
        assert_eq!(header_value(req, "x-other"), None);
    }

    #[test]
    fn hook_header_must_match_exact_value() {
        assert!(hook_header_ok(
            "GET /addressbar HTTP/1.1\r\nX-Surfingkeys-Request: 1\r\n\r\n"
        ));
        assert!(!hook_header_ok(
            "GET /addressbar HTTP/1.1\r\nX-Surfingkeys-Request: 0\r\n\r\n"
        ));
        assert!(!hook_header_ok("GET /addressbar HTTP/1.1\r\n\r\n"));
    }

    #[test]
    fn addressbar_without_header_is_403_without_cors() {
        let root = Path::new("/nonexistent-surfingkeys-root-for-test");
        let res = serve_once(
            root,
            "GET /addressbar HTTP/1.1\r\nHost: localhost\r\nOrigin: https://evil.example\r\n\r\n",
        );
        assert!(res.starts_with("HTTP/1.1 403"), "{res}");
        assert!(!res.contains("Access-Control-Allow-"), "{res}");
    }

    #[test]
    fn removed_hooks_do_not_run_or_get_cors_or_preflight() {
        let root = Path::new("/nonexistent-surfingkeys-root-for-test");
        for target in ["/proxy?mode=direct", "/close", "/focus"] {
            let req = format!(
                "GET {target} HTTP/1.1\r\nHost: localhost\r\nX-Surfingkeys-Request: 1\r\nOrigin: https://evil.example\r\n\r\n"
            );
            let res = serve_once(root, &req);
            assert!(res.starts_with("HTTP/1.1 404"), "{target}: {res}");
            assert!(!res.contains("Access-Control-Allow-"), "{res}");
        }
        let preflight = serve_once(
            root,
            "OPTIONS /proxy?mode=direct HTTP/1.1\r\nHost: localhost\r\nOrigin: https://evil.example\r\n\r\n",
        );
        assert!(preflight.starts_with("HTTP/1.1 405"), "{preflight}");
        assert!(!preflight.contains("Access-Control-Allow-"), "{preflight}");
    }

    #[test]
    fn addressbar_preflight_is_narrow_and_files_stay_cors_free() {
        let preflight = serve_once(
            Path::new("/nonexistent-surfingkeys-root-for-test"),
            "OPTIONS /addressbar HTTP/1.1\r\nHost: localhost\r\nOrigin: https://site.example\r\nAccess-Control-Request-Headers: x-surfingkeys-request\r\n\r\n",
        );
        assert!(preflight.starts_with("HTTP/1.1 204"), "{preflight}");
        assert!(
            preflight.contains("Access-Control-Allow-Headers: X-Surfingkeys-Request\r\n"),
            "{preflight}"
        );
        assert!(
            !preflight.contains("Access-Control-Allow-Headers: *"),
            "{preflight}"
        );

        let dir = std::env::temp_dir().join(format!(
            "sk-srv-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("mkdir temp root");
        std::fs::write(dir.join("sample.txt"), b"sample-body").expect("write sample");
        let res = serve_once(&dir, "GET /sample.txt HTTP/1.1\r\nHost: localhost\r\n\r\n");
        std::fs::remove_dir_all(&dir).ok();
        assert!(res.starts_with("HTTP/1.1 200"), "{res}");
        assert!(res.contains("sample-body"), "{res}");
        assert!(!res.contains("Access-Control-Allow-"), "{res}");
    }
}
