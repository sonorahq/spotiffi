use std::collections::HashMap;
use std::io::Read as _;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use bytes::Bytes;
use flate2::read::MultiGzDecoder;
use futures::{SinkExt as _, StreamExt as _};
use prost::Message as ProtoMessage;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::sync::mpsc::{
    Receiver, Sender, UnboundedSender, channel, error::TrySendError, unbounded_channel,
};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
    tungstenite::{Error as SocketError, Message as Frame, http::StatusCode},
};

use crate::{
    Session,
    auth::AuthError,
    proto::connect_state::{Context, ProvidedTrack, TransferOptions},
};

const PLAYER_COMMAND: &str = "hm://connect-state/v1/player/command";
const CONNECTION: &str = "hm://pusher/v1/connections";
const PING_INTERVAL: Duration = Duration::from_secs(30);
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(3);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const RETRY_FIRST: Duration = Duration::from_secs(5);
const RETRY_LAST: Duration = Duration::from_secs(60);
const MAX_DECODED: u64 = 16 * 1024 * 1024;
const EVENT_CAPACITY: usize = 16;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct Message {
    pub uri: String,
    payload: PayloadValue,
}

enum PayloadValue {
    Empty,
    Raw(Bytes),
    Json(Value),
}

/// A remote command and the identifiers a device echoes in its next state update.
#[derive(Deserialize)]
pub struct Request {
    pub message_id: u32,
    pub sent_by_device_id: String,
    pub command: Command,
}

/// One socket worker and its ordered stream of events. Dropping it closes the connection.
pub struct Dealer {
    task: JoinHandle<()>,
    events: Receiver<Event>,
}

pub enum Event {
    Connected(String),
    Disconnected,
    Message(Message),
    Command(Box<Request>, Reply),
}

/// The reply is tied to the socket that received the command, even across reconnects.
pub struct Reply {
    key: String,
    frames: UnboundedSender<Frame>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Envelope {
    Message {
        uri: String,
        #[serde(default)]
        headers: HashMap<String, String>,
        #[serde(default)]
        payloads: Vec<Payload>,
    },
    Request {
        message_ident: String,
        key: String,
        #[serde(default)]
        headers: HashMap<String, String>,
        payload: Option<Compressed>,
    },
    Pong,
    #[serde(other)]
    Unknown,
}

#[derive(Deserialize)]
struct Compressed {
    compressed: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Payload {
    String(String),
    Bytes(Vec<u8>),
    Json(Value),
}

impl Dealer {
    pub fn start(session: Arc<Session>) -> Self {
        let (send, events) = channel(EVENT_CAPACITY);
        let task = tokio::spawn(run(session, send));
        Self { task, events }
    }

    pub async fn next(&mut self) -> Option<Event> {
        self.events.recv().await
    }
}

impl Drop for Dealer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Message {
    pub fn decode_json<M: serde::de::DeserializeOwned>(self) -> Result<M> {
        let PayloadValue::Json(value) = self.payload else {
            anyhow::bail!("expected a JSON Dealer payload");
        };
        Ok(serde_json::from_value(value)?)
    }

    pub fn has_protobuf(&self) -> bool {
        matches!(&self.payload, PayloadValue::Raw(_))
    }

    pub(crate) fn into_protobuf(self) -> Option<Bytes> {
        match self.payload {
            PayloadValue::Raw(bytes) => Some(bytes),
            _ => None,
        }
    }

    pub fn decode_protobuf<M: ProtoMessage + Default>(self) -> Result<M> {
        let bytes = self
            .into_protobuf()
            .context("expected a protobuf Dealer payload")?;
        Ok(M::decode(bytes)?)
    }
}

impl Reply {
    pub fn send(self, success: bool) {
        let _ = self.frames.send(self.frame(success));
    }

    fn frame(&self, success: bool) -> Frame {
        let body = json!({"type": "reply", "key": self.key, "payload": {"success": success}});
        Frame::Text(body.to_string().into())
    }
}

/// Compares Dealer topics without treating similarly named routes as the same prefix.
pub fn topic(uri: &str, prefix: &str) -> bool {
    let uri = uri.split('?').next().unwrap_or_default();
    uri == prefix
        || uri
            .strip_prefix(prefix)
            .is_some_and(|tail| tail.starts_with('/'))
}

async fn run(session: Arc<Session>, events: Sender<Event>) {
    let mut delay = RETRY_FIRST;
    loop {
        let result = match connect(&session).await {
            Ok(mut socket) => receive(&mut socket, &events, &mut delay).await,
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            log::warn!("spotify: dealer disconnected: {error:#}");
            if matches!(
                error.downcast_ref::<AuthError>(),
                Some(AuthError::Credentials)
            ) {
                return;
            }
        }
        // The socket is closed. Enqueue the disconnect before starting a new registration.
        if events.send(Event::Disconnected).await.is_err() {
            return;
        }
        tokio::select! {
            () = events.closed() => return,
            () = sleep(delay) => delay = (delay * 2).min(RETRY_LAST),
        }
    }
}

async fn connect(session: &Session) -> Result<Socket> {
    let urls = &session.dealer_urls().await?;
    let tls = &crate::http::websocket_tls()?;
    session
        .authorized(refused, |token| async move {
            let mut last = None;
            for mut url in urls.iter().cloned() {
                url.query_pairs_mut().append_pair("access_token", &token);
                let connector = Some(Connector::Rustls(tls.clone()));
                let connecting =
                    connect_async_tls_with_config(url.as_str(), None, false, connector);
                match timeout(CONNECT_TIMEOUT, connecting).await {
                    Ok(Ok((socket, _))) => return Ok(socket),
                    Ok(Err(error)) => {
                        let error = error.into();
                        if refused(&error) {
                            return Err(error);
                        }
                        last = Some(error);
                    }
                    Err(elapsed) => last = Some(elapsed.into()),
                }
            }
            Err(last.unwrap_or_else(|| anyhow::anyhow!("Spotify returned no Dealer host")))
                .context("cannot open Spotify Dealer WebSocket")
        })
        .await
}

/// Whether Dealer turned the socket away for its bearer.
fn refused(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref(),
        Some(SocketError::Http(response)) if response.status() == StatusCode::UNAUTHORIZED
    )
}

/// One deadline covers connection setup and the two phases of the heartbeat.
#[derive(PartialEq, Eq)]
enum Heartbeat {
    Announcement,
    Ready,
    Pong,
}

async fn receive(
    socket: &mut Socket,
    events: &Sender<Event>,
    reconnect_delay: &mut Duration,
) -> Result<()> {
    let deadline = sleep(CONNECT_TIMEOUT);
    tokio::pin!(deadline);
    let mut heartbeat = Heartbeat::Announcement;
    let (send, mut replies) = unbounded_channel();

    loop {
        tokio::select! {
            () = events.closed() => return Ok(()),
            () = &mut deadline => {
                match heartbeat {
                    Heartbeat::Announcement => anyhow::bail!("no Spotify Dealer connection ID"),
                    Heartbeat::Pong => anyhow::bail!("Spotify Dealer did not answer ping"),
                    Heartbeat::Ready => {}
                }
                timeout(HEARTBEAT_TIMEOUT, socket.send(Frame::Text(r#"{"type":"ping"}"#.into()))).await??;
                deadline.as_mut().reset(Instant::now() + HEARTBEAT_TIMEOUT);
                heartbeat = Heartbeat::Pong;
            }
            Some(reply) = replies.recv() => timeout(HEARTBEAT_TIMEOUT, socket.send(reply)).await??,
            frame = socket.next() => match frame.transpose()? {
                Some(frame @ (Frame::Text(_) | Frame::Binary(_))) => {
                    let envelope = match serde_json::from_slice(&frame.into_data()) {
                        Ok(Envelope::Pong) => {
                            if heartbeat == Heartbeat::Pong {
                                heartbeat = Heartbeat::Ready;
                                deadline.as_mut().reset(Instant::now() + PING_INTERVAL);
                            }
                            continue;
                        }
                        Ok(envelope) => envelope,
                        Err(error) => {
                            log::debug!("spotify: invalid Dealer frame: {error}");
                            continue;
                        }
                    };
                    let event = match event(envelope, &send) {
                        Ok(Some(event)) => event,
                        Ok(None) => continue,
                        Err(error) => {
                            log::debug!("spotify: invalid Dealer event: {error:#}");
                            continue;
                        }
                    };
                    if heartbeat == Heartbeat::Announcement && matches!(event, Event::Connected(_)) {
                        *reconnect_delay = RETRY_FIRST;
                        heartbeat = Heartbeat::Ready;
                        deadline.as_mut().reset(Instant::now() + PING_INTERVAL);
                    }
                    if heartbeat != Heartbeat::Announcement {
                        match events.try_send(event) {
                            Ok(()) => {}
                            Err(TrySendError::Closed(_)) => return Ok(()),
                            Err(TrySendError::Full(event)) => {
                                if let Event::Command(_, reply) = event {
                                    let _ = timeout(HEARTBEAT_TIMEOUT, socket.send(reply.frame(false))).await;
                                }
                                anyhow::bail!("Spotify Dealer event backlog exceeded {EVENT_CAPACITY}");
                            }
                        }
                    } else if let Event::Command(_, reply) = event {
                        reply.send(false);
                    }
                }
                Some(Frame::Ping(_)) => timeout(HEARTBEAT_TIMEOUT, socket.flush()).await??,
                Some(Frame::Close(_)) | None => return Ok(()),
                Some(_) => {}
            },
        }
    }
}

fn event(envelope: Envelope, frames: &UnboundedSender<Frame>) -> Result<Option<Event>> {
    match envelope {
        Envelope::Message {
            uri,
            headers,
            payloads,
        } => {
            if topic(&uri, CONNECTION) {
                let id = header(&headers, "Spotify-Connection-Id")
                    .filter(|id| !id.is_empty())
                    .context("missing Spotify connection ID")?;
                return Ok(Some(Event::Connected(id.to_owned())));
            }
            anyhow::ensure!(payloads.len() <= 1, "multiple Spotify Dealer payloads");
            let payload = match payloads.into_iter().next() {
                None => PayloadValue::Empty,
                Some(Payload::Json(json)) => PayloadValue::Json(json),
                // some topics carry their JSON as text, which base64 can never look like
                Some(Payload::String(value)) if value.starts_with(['{', '[']) => {
                    PayloadValue::Json(serde_json::from_str(&value)?)
                }
                Some(Payload::String(value)) => {
                    PayloadValue::Raw(decode(STANDARD.decode(value)?, &headers)?.into())
                }
                Some(Payload::Bytes(bytes)) => PayloadValue::Raw(decode(bytes, &headers)?.into()),
            };
            Ok(Some(Event::Message(Message { payload, uri })))
        }
        Envelope::Request {
            message_ident,
            key,
            headers,
            payload,
        } => {
            let reply = Reply {
                key,
                frames: frames.clone(),
            };
            if topic(&message_ident, PLAYER_COMMAND)
                && let Some(payload) = payload
            {
                let request = STANDARD
                    .decode(payload.compressed)
                    .map_err(anyhow::Error::from)
                    .and_then(|bytes| decode(bytes, &headers))
                    .and_then(|bytes| Ok(serde_json::from_slice(&bytes)?));
                match request {
                    Ok(request) => return Ok(Some(Event::Command(Box::new(request), reply))),
                    Err(_) => log::debug!("spotify: invalid Dealer player command"),
                }
            }
            reply.send(false);
            Ok(None)
        }
        Envelope::Pong | Envelope::Unknown => Ok(None),
    }
}

fn header<'a>(headers: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn decode(bytes: Vec<u8>, headers: &HashMap<String, String>) -> Result<Vec<u8>> {
    let decoded = if header(headers, "Transfer-Encoding")
        .is_some_and(|encoding| encoding.eq_ignore_ascii_case("gzip"))
    {
        let mut decoded = Vec::new();
        MultiGzDecoder::new(bytes.as_slice())
            .take(MAX_DECODED + 1)
            .read_to_end(&mut decoded)?;
        decoded
    } else {
        bytes
    };
    anyhow::ensure!(
        decoded.len() as u64 <= MAX_DECODED,
        "Spotify Dealer payload exceeds the response limit"
    );
    Ok(decoded)
}

#[derive(Deserialize)]
#[serde(tag = "endpoint", rename_all = "snake_case")]
pub enum Command {
    Transfer {
        data: String,
    },
    Play(Box<PlayCommand>),
    Pause,
    Resume,
    SkipNext {
        track: Option<Box<ProvidedTrack>>,
    },
    SkipPrev {
        track: Option<Box<ProvidedTrack>>,
    },
    SeekTo {
        value: u64,
    },
    SetShufflingContext {
        value: bool,
    },
    SetRepeatingContext {
        value: bool,
    },
    SetRepeatingTrack {
        value: bool,
    },
    SetOptions {
        shuffling_context: Option<bool>,
        repeating_context: Option<bool>,
        repeating_track: Option<bool>,
        /// Named player modes the command sets, such as smart shuffle's.
        modes: Option<std::collections::HashMap<String, String>>,
    },
    AddToQueue {
        track: Box<ProvidedTrack>,
    },
    SetQueue {
        next_tracks: Vec<ProvidedTrack>,
    },
    /// Names the collection that plays now again, with the smart shuffle lens on its url to
    /// switch smart shuffle on and without it to switch it off.
    UpdateContext {
        context: Option<ContextRef>,
    },
    #[serde(other)]
    Unknown,
}

/// The collection an `update_context` command names, and the url that carries its lens.
#[derive(Deserialize)]
pub struct ContextRef {
    pub uri: Option<String>,
    pub url: Option<String>,
}

#[derive(Deserialize)]
pub struct PlayCommand {
    pub context: Context,
    #[serde(default)]
    pub options: PlayOptions,
}

#[derive(Default, Deserialize)]
pub struct PlayOptions {
    pub skip_to: Option<Skip>,
    pub seek_to: Option<u64>,
    pub initially_paused: Option<bool>,
    pub player_options_override: Option<TransferOptions>,
}

#[derive(Debug, Deserialize)]
pub struct Skip {
    pub track_uri: Option<String>,
    pub track_uid: Option<String>,
    pub track_index: Option<u32>,
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use flate2::{Compression, write::GzEncoder};
    use tokio::net::TcpListener;
    use tokio_tungstenite::{accept_async, connect_async};

    use super::*;

    fn gzip(bytes: &[u8]) -> String {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(bytes).unwrap();
        STANDARD.encode(gzip.finish().unwrap())
    }

    /// Reads one frame the way the socket worker does, along with the replies it queued.
    fn read(frame: Value) -> (Result<Option<Event>>, Vec<Frame>) {
        let (send, mut replies) = unbounded_channel();
        let event = event(serde_json::from_value(frame).unwrap(), &send);
        let replies = std::iter::from_fn(|| replies.try_recv().ok()).collect();
        (event, replies)
    }

    fn command(ident: &str, body: &str) -> Value {
        json!({
            "type": "request",
            "key": "the key",
            "message_ident": ident,
            "headers": { "Transfer-Encoding": "gzip" },
            "payload": { "compressed": gzip(body.as_bytes()) },
        })
    }

    #[test]
    fn a_topic_covers_its_subpaths_and_no_similar_names() {
        for (uri, expected) in [
            ("hm://collection/collection", true),
            ("hm://collection/collection/listener/json", true),
            ("hm://collection/collection?since=1", true),
            ("hm://collection/collections", false),
            ("hm://collection", false),
        ] {
            assert_eq!(topic(uri, "hm://collection/collection"), expected, "{uri}");
        }
    }

    #[test]
    fn commands_reach_the_app_and_unreadable_ones_are_declined() {
        let body = r#"{"message_id":7,"sent_by_device_id":"phone","command":
            {"endpoint":"seek_to","value":1500}}"#;
        let (event, replies) = read(command(PLAYER_COMMAND, body));
        let Ok(Some(Event::Command(request, reply))) = event else {
            panic!("expected a command");
        };
        assert_eq!(
            (request.message_id, request.sent_by_device_id.as_str()),
            (7, "phone")
        );
        assert!(matches!(request.command, Command::SeekTo { value: 1500 }));
        assert!(replies.is_empty());
        assert_eq!(
            serde_json::from_slice::<Value>(&reply.frame(true).into_data()).unwrap(),
            json!({"type": "reply", "key": "the key", "payload": {"success": true}})
        );

        for declined in [
            command(PLAYER_COMMAND, "{}"),
            command("hm://another/service", body),
        ] {
            let (event, replies) = read(declined);
            assert!(matches!(event, Ok(None)));
            assert_eq!(replies.len(), 1);
            assert!(replies[0].to_text().unwrap().contains(r#""success":false"#));
        }
    }

    #[test]
    fn an_endpoint_this_client_does_not_know_is_still_a_command() {
        let body = r#"{"message_id":1,"sent_by_device_id":"phone","command":
            {"endpoint":"invented_tomorrow","value":{}}}"#;
        let (event, _) = read(command(PLAYER_COMMAND, body));
        let Ok(Some(Event::Command(request, _))) = event else {
            panic!("expected a command");
        };
        assert!(matches!(request.command, Command::Unknown));
    }

    #[test]
    fn json_arrives_as_an_object_or_as_text() {
        let body = json!({ "reason": "USER_JOINED" });
        for payload in [body.clone(), body.to_string().into()] {
            let (event, _) = read(json!({
                "type": "message",
                "uri": "social-connect/v2/session_update",
                "payloads": [payload],
            }));
            let Ok(Some(Event::Message(message))) = event else {
                panic!("expected a message");
            };
            assert!(!message.has_protobuf());
            assert_eq!(message.decode_json::<Value>().unwrap(), body);
        }
    }

    #[test]
    fn rootlist_notices_carry_the_revision_in_either_field() {
        let revision = |fields: &[u8]| {
            let (event, _) = read(json!({
                "type": "message",
                "uri": "hm://playlist/v2/user/listener/rootlist",
                "headers": { "transfer-encoding": "GZIP" },
                "payloads": [gzip(fields)],
            }));
            let Ok(Some(Event::Message(message))) = event else {
                panic!("expected a message");
            };
            message.rootlist_revision("listener")
        };
        let named = |uri: &str| {
            let mut fields = vec![0x0a, uri.len() as u8];
            fields.extend_from_slice(uri.as_bytes());
            fields.extend_from_slice(b"\x12\x03rev");
            fields
        };
        assert_eq!(revision(b"\x0a\x03rev").unwrap(), "rev");
        assert_eq!(
            revision(&named("spotify:user:listener:rootlist")).unwrap(),
            "rev"
        );
        assert_eq!(revision(&named("spotify:user:friend:rootlist")), None);
        assert_eq!(revision(b""), None);
    }

    #[tokio::test]
    async fn commands_wait_for_the_connection_id() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = format!("ws://{}", listener.local_addr()?);
        let (client, server) = tokio::join!(connect_async(&address), async {
            Ok::<_, anyhow::Error>(accept_async(listener.accept().await?.0).await?)
        });
        let (mut client, mut spotify) = (client?.0, server?);
        let (send, mut events) = channel(EVENT_CAPACITY);
        let worker = tokio::spawn(async move {
            let mut delay = RETRY_LAST;
            receive(&mut client, &send, &mut delay).await?;
            Ok::<_, anyhow::Error>(delay)
        });

        let body = r#"{"message_id":1,"sent_by_device_id":"phone","command":{"endpoint":"pause"}}"#;
        let pause = Frame::Text(command(PLAYER_COMMAND, body).to_string().into());
        spotify.send(pause.clone()).await?;
        let reply = spotify.next().await.context("no reply")??;
        assert!(reply.to_text()?.contains(r#""success":false"#));

        let announcement = json!({
            "type": "message",
            "uri": "hm://pusher/v1/connections/abc",
            "headers": { "spotify-connection-id": "abc" },
        });
        spotify
            .send(Frame::Text(announcement.to_string().into()))
            .await?;
        spotify.send(pause).await?;
        assert!(matches!(events.recv().await, Some(Event::Connected(id)) if id == "abc"));
        assert!(matches!(events.recv().await, Some(Event::Command(..))));

        spotify.close(None).await?;
        assert_eq!(worker.await??, RETRY_FIRST);
        Ok(())
    }
}
