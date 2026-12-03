//! The socket between the server and a worker: each message is its length, a little-endian
//! 32-bit number, then that many bytes of JSON.
//!
//! The worker has its end as file descriptor 3. Its standard output and error stay its own, so
//! a stray `print` can't break a message (Q59).

use super::message::{Body, Message};
use super::{Cost, Pool};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::{FdFlags, dup2, fcntl_setfd, retry_on_intr};
use std::fmt;
use std::io::{Read, Write};
use std::mem::ManuallyDrop;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::time::Duration;
use tetera_ext_sdk::Stop;

/// The most bytes in a message: 16 MiB. Frames go through shared memory, so one is far
/// smaller.
pub const MAX_MESSAGE: u32 = 16 << 20;

/// The worker's end of the socket.
const WORKERS_END: RawFd = 3;

/// Why a channel can't be used any more.
#[derive(Debug)]
pub enum Broken {
    /// The other side closed it.
    Closed,
    /// The other side sent something that isn't a message it may send now.
    Protocol(String),
    /// The other side didn't answer a ping in this time.
    Silent(Duration),
    /// The system couldn't send or receive, or it took too long.
    Io(std::io::Error),
}

impl fmt::Display for Broken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => f.write_str("it closed the channel"),
            Self::Protocol(why) => write!(f, "it broke the protocol: {why}"),
            Self::Silent(limit) => {
                let s = limit.as_secs_f64();
                write!(f, "it didn't answer a ping within {s} s")
            }
            Self::Io(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                f.write_str("it took too long")
            }
            Self::Io(e) => write!(f, "the channel failed: {e}"),
        }
    }
}

impl From<std::io::Error> for Broken {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset => Self::Closed,
            _ => Self::Io(e),
        }
    }
}

/// Why a question has no answer.
#[derive(Debug)]
pub enum Failed {
    /// The other side answered with an error. The channel is still good.
    Answer {
        /// Why, in a phrase.
        message: String,
        /// Where in its code, for a log.
        trace: String,
    },
    /// The other side says that the run was cancelled. The channel is still good.
    Cancelled,
    /// The channel broke, and can't be used any more.
    Broken(Broken),
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Answer { message, .. } => f.write_str(message),
            Self::Cancelled => Stop::Cancelled.fmt(f),
            Self::Broken(why) => why.fmt(f),
        }
    }
}

impl From<Broken> for Failed {
    fn from(why: Broken) -> Self {
        Self::Broken(why)
    }
}

/// Makes `end` the process's file descriptor 3, kept open when its program starts.
fn give(end: &OwnedFd) -> std::io::Result<()> {
    // SAFETY: it is never closed here, as it is never dropped. What had the number before, if
    // anything, is the parent's, and this process won't use it.
    let mut three = ManuallyDrop::new(unsafe { OwnedFd::from_raw_fd(WORKERS_END) });
    if end.as_raw_fd() != WORKERS_END {
        dup2(end, &mut three)?;
    }
    Ok(fcntl_setfd(&*three, FdFlags::empty())?)
}

/// One end of the socket.
#[derive(Debug)]
pub struct Channel {
    stream: UnixStream,
    next: u64,
    /// If the other side is pinged: after how long, and how long it may take to answer.
    pings: Option<(Duration, Duration)>,
    /// The ping it hasn't answered yet.
    pinged: Option<u64>,
    /// The segments kept from one run to the next.
    pub(super) pool: Pool,
    /// What the last run took.
    pub(super) cost: Option<Cost>,
}

impl Channel {
    /// The channel over `stream`.
    pub fn new(stream: UnixStream) -> Self {
        Self {
            stream,
            next: 1,
            pings: None,
            pinged: None,
            pool: Pool::default(),
            cost: None,
        }
    }

    /// Starts `command` with the other end of a new channel as its file descriptor 3.
    pub fn spawn(mut command: Command) -> std::io::Result<(Child, Self)> {
        let (ours, theirs) = UnixStream::pair()?;
        let theirs = OwnedFd::from(theirs);
        // SAFETY: between the fork and the program's start, `give` makes only two system
        // calls, which are safe there; it allocates nothing and takes no lock.
        unsafe { command.pre_exec(move || give(&theirs)) };
        let child = command.spawn()?;
        // With the command goes this process's copy of the worker's end: the channel closes
        // when the worker does.
        drop(command);
        Ok((child, Self::new(ours)))
    }

    /// How long a message may keep it waiting, each way. No limit if `None`.
    pub fn set_timeout(&self, limit: Option<Duration>) -> std::io::Result<()> {
        self.stream.set_read_timeout(limit)?;
        self.stream.set_write_timeout(limit)
    }

    /// From now on, the other side is pinged when it says nothing for `quiet` while its answer is
    /// waited for. It may take as long as it likes to answer the question, but a ping only
    /// `limit`, and no longer for a message it has begun.
    pub fn set_pings(&mut self, quiet: Duration, limit: Duration) -> std::io::Result<()> {
        self.pings = Some((quiet, limit));
        self.set_timeout(Some(limit))
    }

    /// The next message but a ping's answer, the other side pinged while it says nothing.
    fn hear(&mut self) -> Result<Message, Broken> {
        let Some((quiet, limit)) = self.pings else {
            return self.receive();
        };
        loop {
            let wait = if self.pinged.is_some() { limit } else { quiet };
            if self.readable(wait)? {
                let message = self.receive()?;
                let Body::Done { .. } = message.body else {
                    return Ok(message);
                };
                if self.pinged != Some(message.id) {
                    return Ok(message);
                }
                self.pinged = None;
            } else if self.pinged.is_some() {
                return Err(Broken::Silent(limit));
            } else {
                let id = self.next;
                self.next += 1;
                self.send(&Message {
                    id,
                    body: Body::Ping,
                })?;
                self.pinged = Some(id);
            }
        }
    }

    /// Whether there is something to receive, or the socket has closed, within `limit`.
    fn readable(&self, limit: Duration) -> std::io::Result<bool> {
        let limit = Timespec::try_from(limit).map_err(std::io::Error::other)?;
        let ends = &mut [PollFd::new(&self.stream, PollFlags::IN)];
        Ok(retry_on_intr(|| poll(ends, Some(&limit)))? > 0)
    }

    /// Sends a message.
    pub fn send(&mut self, message: &Message) -> Result<(), Broken> {
        let json = serde_json::to_vec(message)
            .map_err(|e| Broken::Io(std::io::Error::other(e.to_string())))?;
        let length = u32::try_from(json.len())
            .ok()
            .filter(|n| *n <= MAX_MESSAGE)
            .ok_or_else(|| {
                Broken::Io(std::io::Error::other(format!(
                    "a message of {} bytes is longer than {MAX_MESSAGE}",
                    json.len()
                )))
            })?;
        // In one write, so that a short message goes as one.
        let mut bytes = Vec::with_capacity(4 + json.len());
        bytes.extend(length.to_le_bytes());
        bytes.extend(json);
        Ok(self.stream.write_all(&bytes)?)
    }

    /// Waits for the next message.
    pub fn receive(&mut self) -> Result<Message, Broken> {
        let length = self.take(4, true)?;
        let length = u32::from_le_bytes(length.try_into().expect("4 bytes were taken"));
        if length > MAX_MESSAGE {
            return Err(Broken::Protocol(format!(
                "a message of {length} bytes is longer than {MAX_MESSAGE}"
            )));
        }
        let json = self.take(length, false)?;
        serde_json::from_slice(&json)
            .map_err(|e| Broken::Protocol(format!("what it sent isn't a message: {e}")))
    }

    /// The next `count` bytes. The socket may close only before the first, if `at_start`.
    fn take(&mut self, count: u32, at_start: bool) -> Result<Vec<u8>, Broken> {
        let mut bytes = Vec::new();
        let got = (&self.stream)
            .take(u64::from(count))
            .read_to_end(&mut bytes)?;
        if got == 0 && at_start {
            return Err(Broken::Closed);
        }
        if got < count as usize {
            return Err(Broken::Protocol("a message cut short".into()));
        }
        Ok(bytes)
    }

    /// Answers question `id`.
    pub fn answer(
        &mut self,
        id: u64,
        answer: Result<serde_json::Value, Stop>,
    ) -> Result<(), Broken> {
        let body = match answer {
            Ok(value) => Body::Done { value },
            Err(Stop::Cancelled) => Body::Cancelled,
            Err(Stop::Failed(message)) => Body::Error {
                message,
                trace: String::new(),
            },
        };
        self.send(&Message { id, body })
    }

    /// Asks `question` and waits for the answer. The other side may ask questions of its own
    /// first: `theirs` answers each, and a question it refuses doesn't break the channel.
    pub fn ask(
        &mut self,
        question: Body,
        mut theirs: impl FnMut(Body) -> Result<serde_json::Value, Stop>,
    ) -> Result<serde_json::Value, Failed> {
        let id = self.next;
        self.next += 1;
        self.send(&Message { id, body: question })?;
        loop {
            let message = self.hear()?;
            match message.body {
                Body::Done { value } if message.id == id => return Ok(value),
                Body::Error {
                    message: why,
                    trace,
                } if message.id == id => {
                    return Err(Failed::Answer {
                        message: why,
                        trace,
                    });
                }
                Body::Cancelled if message.id == id => return Err(Failed::Cancelled),
                Body::Done { .. } | Body::Error { .. } | Body::Cancelled => {
                    return Err(Failed::Broken(Broken::Protocol(format!(
                        "an answer to question {}, when {id} was asked",
                        message.id
                    ))));
                }
                asked => {
                    let answer = theirs(asked);
                    self.answer(message.id, answer)?;
                }
            }
        }
    }
}
