//! A package installed on a server, over HTTP, and the server's restart.

use crate::at;
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a connection may take to be made.
const CONNECT: Duration = Duration::from_secs(5);
/// How long an answer may take.
const ANSWER: Duration = Duration::from_secs(10);
/// How long an install may take: a Python extension's libraries are downloaded.
const INSTALL: Duration = Duration::from_secs(1_200);
/// How long between two looks at a server that restarts.
const LOOK: Duration = Duration::from_millis(100);

/// A Tetera server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    /// Its host and port.
    host: String,
    /// How long it may take to answer, but to an install.
    answer: Duration,
}

/// A package that a server took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Its extension's ID.
    pub id: String,
    /// Its extension's version.
    pub version: String,
    /// Whether it wasn't there before.
    pub changed: bool,
}

/// What a server's last start did with an extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// Nothing: the start was before this version.
    Before,
    /// It loaded it.
    Loaded,
    /// It didn't, for this reason.
    Not(String),
}

impl Server {
    /// The server at `url`, such as `http://127.0.0.1:8310`.
    pub fn at(url: &str) -> Result<Self, String> {
        let host = url
            .strip_prefix("http://")
            .map(|rest| rest.trim_end_matches('/'))
            .filter(|host| !host.is_empty() && !host.contains(['/', '?', '#', '@']))
            .ok_or_else(|| format!("`{url}` isn't a server, such as http://127.0.0.1:8310"))?;
        let port = host.rsplit_once(':').map(|(_, port)| port.parse::<u16>());
        Ok(Self {
            host: match port {
                Some(Ok(_)) => host.to_owned(),
                Some(Err(_)) => return Err(format!("`{url}` has a port that isn't a number")),
                None => format!("{host}:80"),
            },
            answer: ANSWER,
        })
    }

    /// Uploads the package at `path`. A refusal says why.
    pub fn install(&self, path: &Path) -> Result<Installed, String> {
        let package = fs::read(path).map_err(|e| at("reading", path, e))?;
        let kind = "application/octet-stream";
        let (status, answer) =
            self.exchange("POST", "/extensions/packages", kind, &package, INSTALL)?;
        let text = |name: &str| answer[name].as_str().map(str::to_owned);
        match (status, text("id"), text("version")) {
            (200, Some(id), Some(version)) => Ok(Installed {
                id,
                version,
                changed: answer["changed"] == true,
            }),
            _ => Err(text("error").unwrap_or_else(|| format!("{}: status {status}", self.host))),
        }
    }

    /// What the server's last start did with `installed`.
    pub fn start_of(&self, installed: &Installed) -> Result<Start, String> {
        let plan = self.get("/extensions/plan")?;
        let found = plan.as_array().and_then(|all| {
            all.iter()
                .find(|e| e["id"] == *installed.id && e["version"] == *installed.version)
        });
        Ok(match found {
            None => Start::Before,
            Some(e) if e["does"] == "load" => Start::Loaded,
            Some(e) => Start::Not(
                e["why"]
                    .as_str()
                    .or(e["does"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
            ),
        })
    }

    /// Restarts the server, and waits until it is back, for up to `within`: what its start did
    /// with `installed`. Each version of an extension is one package, so the start that has it
    /// in its plan is a new one.
    pub fn restart(&self, installed: &Installed, within: Duration) -> Result<Start, String> {
        let asked = self.invoke("/power/request", &json!({ "action": "restart_service" }))?;
        if asked["dry_run"] == true {
            return Err(format!("{} only says what a restart would do", self.host));
        }
        let until = Instant::now() + within;
        let confirm = json!({ "token": asked["token"] });
        // The restart may cut its own answer off.
        let confirmed = self.post("/power/confirm", &confirm).ok();
        while Instant::now() < until {
            match self.start_of(installed) {
                Ok(Start::Before) | Err(_) => {}
                started => return started,
            }
            if let Some(href) = confirmed.as_ref().and_then(|c| c["href"].as_str())
                && let Ok(now) = self.get(path_of(href))
                && now["status"] == "error"
            {
                return Err(format!("it can't restart: {}", said(&now)));
            }
            std::thread::sleep(LOOK);
        }
        Err(format!(
            "{} isn't back with {} {} after {} s",
            self.host,
            installed.id,
            installed.version,
            within.as_secs()
        ))
    }

    /// Invokes the action at `path` with `body`, and waits for it: its output.
    fn invoke(&self, path: &str, body: &Value) -> Result<Value, String> {
        let mut now = self.post(path, body)?;
        let until = Instant::now() + self.answer;
        while now["status"] == "pending" || now["status"] == "running" {
            if Instant::now() > until {
                return Err(format!("{path} doesn't end"));
            }
            std::thread::sleep(LOOK / 10);
            now = self.get(path_of(now["href"].as_str().unwrap_or_default()))?;
        }
        if now["status"] == "completed" {
            Ok(now["output"].clone())
        } else {
            Err(format!("{path}: {}", said(&now)))
        }
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let body = body.to_string();
        let (status, answer) = self.exchange(
            "POST",
            path,
            "application/json",
            body.as_bytes(),
            self.answer,
        )?;
        match status {
            200..300 => Ok(answer),
            _ => Err(format!("{path}: status {status}")),
        }
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        match self.exchange("GET", path, "application/json", b"", self.answer)? {
            (200, answer) => Ok(answer),
            (status, _) => Err(format!("{path}: status {status}")),
        }
    }

    /// Sends `method path` with `body`, over a connection of its own, and waits for up to
    /// `within` for each part of the answer: its status, and its JSON.
    fn exchange(
        &self,
        method: &str,
        path: &str,
        kind: &str,
        body: &[u8],
        within: Duration,
    ) -> Result<(u16, Value), String> {
        let failed = |e: std::io::Error| format!("{} doesn't answer: {e}", self.host);
        let mut addresses = self.host.to_socket_addrs().map_err(failed)?;
        let address = addresses
            .next()
            .ok_or_else(|| format!("{} isn't found", self.host))?;
        let mut stream = TcpStream::connect_timeout(&address, CONNECT).map_err(failed)?;
        stream
            .set_write_timeout(Some(self.answer))
            .map_err(failed)?;
        let head = format!(
            "{method} {path} HTTP/1.0\r\nHost: {}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
            self.host,
            body.len()
        );
        // A server may refuse a package before it has all of it: its answer says why.
        let sent = stream
            .write_all(head.as_bytes())
            .and_then(|()| stream.write_all(body));
        let wait = if sent.is_ok() { within } else { self.answer };
        stream.set_read_timeout(Some(wait)).map_err(failed)?;
        let mut answer = Vec::new();
        let read = stream.read_to_end(&mut answer);
        let end = answer.windows(4).position(|w| w == b"\r\n\r\n");
        let Some(end) = end else {
            sent.and(read.map(drop)).map_err(failed)?;
            return Err(format!("{} isn't a web server", self.host));
        };
        let status = String::from_utf8_lossy(&answer[..end])
            .split_whitespace()
            .nth(1)
            .and_then(|status| status.parse().ok());
        let status = status.ok_or_else(|| format!("{} isn't a web server", self.host))?;
        let json = serde_json::from_slice(&answer[end + 4..]).unwrap_or(Value::Null);
        Ok((status, json))
    }
}

/// An invocation's error, in words.
fn said(invocation: &Value) -> String {
    let error = &invocation["error"];
    let detail = error["detail"].as_str().map(str::to_owned);
    detail.unwrap_or_else(|| error.to_string())
}

/// The path of `href`, which may have a server before it.
fn path_of(href: &str) -> &str {
    let after = href.split_once("://").map(|(_, rest)| rest);
    match after {
        Some(rest) => rest.find('/').map_or("/", |at| &rest[at..]),
        None => href,
    }
}

#[cfg(test)]
mod tests;
