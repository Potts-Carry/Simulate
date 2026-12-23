//! The bridge's small HTTP/1.1 reader and writer: size and time limits, and the rule for who
//! may call it.
//!
//! A web page can reach a server on the user's own machine, so a request is refused when a
//! browser says it comes from any page not served by this machine, or when its `Host` is a
//! domain name (a rebound one would otherwise look local).

use std::io::{Read, Write};
use std::net::{IpAddr, TcpStream};
use std::time::{Duration, Instant};

/// Largest request accepted, head and body together.
pub(super) const MAX_REQUEST_BYTES: usize = 256 * 1024;
/// Longest a client may take to send its whole request.
const REQUEST_DEADLINE: Duration = Duration::from_secs(5);
/// Longest wait for one read or write.
const IO_TIMEOUT: Duration = Duration::from_secs(2);

/// One parsed request.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Request {
    pub(super) method: String,
    pub(super) path: String,
    pub(super) query: String,
    pub(super) origin: Option<String>,
    pub(super) host: Option<String>,
    pub(super) body: String,
}

/// A status line and a JSON body.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Reply {
    pub(super) status: &'static str,
    pub(super) body: String,
}

impl Reply {
    /// A successful reply holding `value`.
    pub(super) fn json(value: &impl serde::Serialize) -> Self {
        match serde_json::to_string(value) {
            Ok(body) => Self {
                status: "200 OK",
                body,
            },
            Err(err) => Self::error("500 Internal Server Error", &err.to_string()),
        }
    }

    /// A failure whose `message` is carried as a properly escaped JSON string.
    pub(super) fn error(status: &'static str, message: &str) -> Self {
        Self {
            status,
            body: serde_json::json!({ "error": message }).to_string(),
        }
    }
}

/// Reads one request, or the reply that refuses it.
pub(super) fn read_request(stream: &mut TcpStream) -> Result<Request, Reply> {
    let timeouts = stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(IO_TIMEOUT)));
    if let Err(err) = timeouts {
        return Err(Reply::error("500 Internal Server Error", &err.to_string()));
    }
    let started = Instant::now();
    let mut received = Vec::with_capacity(4096);
    let mut chunk = [0_u8; 4096];
    loop {
        if let Some(total) = expected_length(&received)? {
            if received.len() >= total {
                received.truncate(total);
                return parse_request(&received);
            }
        } else if received.len() > MAX_REQUEST_BYTES {
            return Err(too_large());
        }
        if started.elapsed() > REQUEST_DEADLINE {
            return Err(Reply::error("408 Request Timeout", "request took too long"));
        }
        match stream.read(&mut chunk) {
            Ok(0) => return Err(Reply::error("400 Bad Request", "request ended early")),
            Ok(n) => received.extend_from_slice(chunk.get(..n).unwrap_or(&[])),
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Reply::error("408 Request Timeout", "request took too long")),
        }
    }
}

fn too_large() -> Reply {
    Reply::error("413 Content Too Large", "request is over 256 KiB")
}

/// Length of the whole request once its head has arrived.
fn expected_length(received: &[u8]) -> Result<Option<usize>, Reply> {
    let Some(end) = received.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Ok(None);
    };
    let head = String::from_utf8_lossy(received.get(..end).unwrap_or(&[]));
    let length = match header(&head, "content-length") {
        None => 0,
        Some(text) => text
            .parse::<usize>()
            .map_err(|_| Reply::error("400 Bad Request", "bad content-length"))?,
    };
    let total = end.saturating_add(4).saturating_add(length);
    if total > MAX_REQUEST_BYTES {
        return Err(too_large());
    }
    Ok(Some(total))
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

pub(super) fn parse_request(received: &[u8]) -> Result<Request, Reply> {
    let bad = |message| Reply::error("400 Bad Request", message);
    let text = std::str::from_utf8(received).map_err(|_| bad("request is not UTF-8"))?;
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| bad("request has no end of head"))?;
    let mut words = head.lines().next().unwrap_or("").split_whitespace();
    let (Some(method), Some(target)) = (words.next(), words.next()) else {
        return Err(bad("bad request line"));
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    Ok(Request {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        origin: header(head, "origin").map(str::to_owned),
        host: header(head, "host").map(str::to_owned),
        body: body.to_owned(),
    })
}

/// Refuses a request that a page from another site, or a rebound domain name, may have sent.
pub(super) fn check_caller(request: &Request) -> Result<(), Reply> {
    let refused = |message| Err(Reply::error("403 Forbidden", message));
    if let Some(host) = &request.host
        && !is_literal_host(host)
    {
        return refused("host must be localhost or an IP address");
    }
    match &request.origin {
        Some(origin) if !is_local_origin(origin) => refused("origin is not on this machine"),
        _ => Ok(()),
    }
}

/// Host name of an `authority` without its port or IPv6 brackets.
fn host_name(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        return rest.split_once(']').map_or(rest, |(host, _)| host);
    }
    authority
        .split_once(':')
        .map_or(authority, |(host, _)| host)
}

fn is_literal_host(authority: &str) -> bool {
    let host = host_name(authority);
    host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok()
}

fn is_local_origin(origin: &str) -> bool {
    let Some((_, authority)) = origin.split_once("://") else {
        return false;
    };
    let host = host_name(authority);
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// Writes `reply`, letting `origin` read it when there is one. The origin has been checked.
pub(super) fn write_reply(
    stream: &mut TcpStream,
    reply: &Reply,
    origin: Option<&str>,
) -> std::io::Result<()> {
    let access = origin.map_or_else(String::new, |origin| {
        format!(
            "Access-Control-Allow-Origin: {origin}\r\n\
             Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
             Access-Control-Allow-Headers: content-type\r\n"
        )
    });
    let Reply { status, body } = reply;
    let text = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: application/json\r\n\
         Content-Length: {}\r\n\
         Vary: Origin\r\n\
         {access}Connection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(text.as_bytes())?;
    stream.flush()
}
