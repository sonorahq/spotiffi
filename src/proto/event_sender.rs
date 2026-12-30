//! The event sender, which is how Spotify's own players report what they streamed. A play counts
//! for the account, and shows up among its recently played, once its [`RawCoreStreamSegment`]s land.
//! The players send a [`RawCoreStream`] for the whole play along with them.
//! The schemas follow the descriptors Spotify's desktop client carries.

use std::io::Write as _;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicI64, Ordering};

use anyhow::{Context as _, Result};
use flate2::{Compression, write::GzEncoder};
use prost::Message;
use reqwest::Method;
use reqwest::header::{self, HeaderMap, HeaderValue};

use crate::{Session, http};

const PUBLISH: &str = "/gabo-receiver-service/v3/events/";

/// This run's sequence. The sender drops an event whose sequence id and number it already has,
/// so every run counts from 1 under a random id of its own.
static SEQUENCE: LazyLock<(Vec<u8>, AtomicI64)> = LazyLock::new(|| {
    let id = std::iter::repeat_with(|| fastrand::u8(..))
        .take(20)
        .collect();
    (id, AtomicI64::new(1))
});

#[derive(prost::Message)]
struct PublishEventsRequest {
    #[prost(message, repeated, tag = "1")]
    event: Vec<EventEnvelope>,
}

#[derive(prost::Message)]
struct EventEnvelope {
    #[prost(string, tag = "2")]
    event_name: String,
    #[prost(message, repeated, tag = "3")]
    event_fragment: Vec<EventFragment>,
    #[prost(bytes = "vec", tag = "4")]
    sequence_id: Vec<u8>,
    #[prost(int64, tag = "5")]
    sequence_number: i64,
}

#[derive(prost::Message)]
struct EventFragment {
    #[prost(string, tag = "1")]
    name: String,
    #[prost(bytes = "vec", tag = "2")]
    data: Vec<u8>,
}

/// `context_client_id`, the raw bytes of the app's client id. The sender ignores an event
/// without it.
#[derive(prost::Message)]
struct ClientId {
    #[prost(bytes = "vec", tag = "1")]
    value: Vec<u8>,
}

/// An event under the name Spotify knows it by, ready to [`publish`].
pub struct Event {
    name: &'static str,
    message: Vec<u8>,
}

/// One part of a track heard without a pause or a seek. The tags are Spotify's, and only the
/// fields filled here are listed. The sender ignores a play unless its first segment writes out
/// `sequence_id` 0 and its last one sets `is_last`.
#[derive(prost::Message)]
pub struct RawCoreStreamSegment {
    /// Milliseconds into the track.
    #[prost(int64, tag = "2")]
    pub start_position: i64,
    #[prost(int64, tag = "3")]
    pub end_position: i64,
    #[prost(int32, tag = "4")]
    pub ms_played: i32,
    /// `play` for a segment that goes on after a pause or a seek, or how the stream began.
    #[prost(string, tag = "5")]
    pub reason_start: String,
    /// `pause` for a segment that others follow, or how the stream ended.
    #[prost(string, tag = "6")]
    pub reason_end: String,
    /// Milliseconds since the epoch.
    #[prost(int64, tag = "8")]
    pub start_timestamp: i64,
    #[prost(int64, tag = "9")]
    pub end_timestamp: i64,
    /// Counts the segments of a stream from 0. Optional so that the 0 is sent.
    #[prost(int64, optional, tag = "12")]
    pub sequence_id: Option<i64>,
    /// The same as in [`RawCoreStream`].
    #[prost(int64, tag = "14")]
    pub core_version: i64,
    #[prost(string, tag = "15")]
    pub content_uri: String,
    #[prost(bool, tag = "18")]
    pub is_last: bool,
    /// The same as in [`RawCoreStream`].
    #[prost(string, tag = "20")]
    pub playback_stack: String,
    /// The `stream_id` of the [`RawCoreStream`] it is a part of.
    #[prost(bytes = "vec", tag = "22")]
    pub stream_id: Vec<u8>,
    #[prost(string, tag = "25")]
    pub play_context: String,
    /// How long this segment and the ones before it played.
    #[prost(int32, tag = "33")]
    pub ms_played_accumulated: i32,
}

/// One track playing from where it started to where playback left it. The tags are Spotify's,
/// and only the fields filled here are listed.
#[derive(prost::Message)]
pub struct RawCoreStream {
    /// `playbtn`, `trackdone` or `fwdbtn`.
    #[prost(string, tag = "10")]
    pub reason_start: String,
    /// `trackdone`, `fwdbtn` or `endplay`.
    #[prost(string, tag = "12")]
    pub reason_end: String,
    /// Milliseconds since the epoch.
    #[prost(int64, tag = "13")]
    pub playback_start_time: i64,
    #[prost(int32, tag = "14")]
    pub ms_played: i32,
    #[prost(bool, tag = "21")]
    pub shuffle: bool,
    #[prost(string, tag = "23")]
    pub play_context: String,
    #[prost(string, tag = "24")]
    pub content_uri: String,
    /// The build of the player core. The sender ignores a stream without a plausible one.
    #[prost(int64, tag = "37")]
    pub core_version: i64,
    /// The sender ignores a stream from a player stack it does not know.
    #[prost(string, tag = "45")]
    pub playback_stack: String,
    /// 16 random bytes, new for every stream. The sender ignores a stream without them.
    #[prost(bytes = "vec", tag = "53")]
    pub stream_id: Vec<u8>,
    /// Milliseconds since the epoch.
    #[prost(int64, tag = "56")]
    pub end_timestamp: i64,
}

impl From<&RawCoreStreamSegment> for Event {
    fn from(segment: &RawCoreStreamSegment) -> Self {
        Self {
            name: "RawCoreStreamSegment",
            message: segment.encode_to_vec(),
        }
    }
}

impl From<&RawCoreStream> for Event {
    fn from(stream: &RawCoreStream) -> Self {
        Self {
            name: "RawCoreStream",
            message: stream.encode_to_vec(),
        }
    }
}

/// Sends events in one request, gzipped as Spotify's players send them. The sender answers every
/// event it can read alike, so success says only that the request arrived.
pub async fn publish(session: &Session, events: Vec<Event>) -> Result<()> {
    let (sequence, next) = &*SEQUENCE;
    let client = ClientId {
        value: hex(session.client_id()),
    }
    .encode_to_vec();
    let fragment = |name: &str, data| EventFragment {
        name: name.to_owned(),
        data,
    };
    let request = PublishEventsRequest {
        event: events
            .into_iter()
            .map(|event| EventEnvelope {
                event_name: event.name.to_owned(),
                event_fragment: vec![
                    fragment("message", event.message),
                    fragment("context_client_id", client.clone()),
                ],
                sequence_id: sequence.clone(),
                sequence_number: next.fetch_add(1, Ordering::Relaxed),
            })
            .collect(),
    };
    let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
    gzip.write_all(&request.encode_to_vec())?;
    let headers = HeaderMap::from_iter([
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/x-protobuf"),
        ),
        (header::CONTENT_ENCODING, HeaderValue::from_static("gzip")),
    ]);
    http::send(
        session,
        Method::POST,
        PUBLISH,
        headers,
        gzip.finish()?.into(),
    )
    .await
    .context("cannot send events to Spotify")?;
    Ok(())
}

fn hex(text: &str) -> Vec<u8> {
    text.as_bytes()
        .chunks(2)
        .filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_segment_writes_out_its_zero() {
        let segment = RawCoreStreamSegment {
            sequence_id: Some(0),
            ..Default::default()
        };
        assert_eq!(segment.encode_to_vec(), [12 << 3, 0]);
    }
}
