use std::time::Duration;

use anyhow::Result;
use flate2::{Compression, write::GzEncoder};
use reqwest::{
    Method,
    header::{self, HeaderValue},
};
use serde_json::{Value, json};

use crate::{
    Session, http,
    proto::{between_devices, connect_state::ProvidedTrack, dealer_headers},
};

const PLAYER_COMMAND: &str = "/connect-state/v1/player/command";

pub struct ConnectDevice<'a> {
    session: &'a Session,
    from: &'a str,
    to: &'a str,
    connection: &'a str,
}

pub struct Play<'a> {
    pub context_uri: &'a str,
    pub context_url: &'a str,
    pub target: Option<(&'a str, &'a str)>,
    pub position: Duration,
    pub paused: bool,
    pub shuffle: Option<bool>,
    pub repeat_context: Option<bool>,
    pub repeat_track: Option<bool>,
    pub origin: (&'a str, &'a str),
    /// The songs the context plays, in order, given in place of letting Spotify read the
    /// context, as a queue the app shuffled itself does. Empty leaves the context to Spotify.
    pub tracks: &'a [String],
}

impl Play<'_> {
    /// The command that starts this, naming only the options the caller set so the device keeps
    /// its own for the rest.
    fn command(&self) -> Value {
        let mut options = json!({
            "seek_to": self.position.as_millis() as u64,
            "initially_paused": self.paused,
        });
        for (key, value) in [
            ("shuffling_context", self.shuffle),
            ("repeating_context", self.repeat_context),
            ("repeating_track", self.repeat_track),
        ] {
            if let Some(value) = value {
                options["player_options_override"][key] = value.into();
            }
        }
        if let Some((uri, uid)) = self.target {
            let mut skip_to = json!({ "track_uri": uri });
            if !uid.is_empty() {
                skip_to["track_uid"] = uid.into();
            }
            options["skip_to"] = skip_to;
        }
        let mut context =
            json!({ "uri": self.context_uri, "url": self.context_url, "metadata": {} });
        if !self.tracks.is_empty() {
            let tracks: Vec<_> = self
                .tracks
                .iter()
                .map(|uri| json!({ "uri": uri }))
                .collect();
            context["pages"] = json!([{ "tracks": tracks }]);
        }
        json!({
            "endpoint": "play",
            "context": context,
            "play_origin": { "feature_identifier": self.origin.0, "feature_version": self.origin.1 },
            "options": options,
        })
    }
}

impl Session {
    /// Addresses a Connect device using the caller's registered device and Dealer connection ID.
    pub fn connect_device<'a>(
        &'a self,
        from: &'a str,
        to: &'a str,
        connection: &'a str,
    ) -> ConnectDevice<'a> {
        ConnectDevice {
            session: self,
            from,
            to,
            connection,
        }
    }
}

impl ConnectDevice<'_> {
    pub async fn resume(&self) -> Result<()> {
        self.send(json!({ "endpoint": "resume" })).await
    }

    pub async fn pause(&self) -> Result<()> {
        self.send(json!({ "endpoint": "pause" })).await
    }

    pub async fn next(&self) -> Result<()> {
        self.skip(true, None).await
    }

    pub async fn previous(&self) -> Result<()> {
        self.skip(false, None).await
    }

    pub async fn seek(&self, position: Duration) -> Result<()> {
        self.send(json!({ "endpoint": "seek_to", "value": position.as_millis() as u64 }))
            .await
    }

    pub async fn shuffle(&self, enabled: bool) -> Result<()> {
        self.send(json!({ "endpoint": "set_shuffling_context", "value": enabled }))
            .await
    }

    pub async fn repeat(&self, context: bool, track: bool) -> Result<()> {
        self.send(json!({ "endpoint": "set_options", "repeating_context": context, "repeating_track": track })).await
    }

    pub async fn enqueue(&self, uri: &str) -> Result<()> {
        self.send(json!({
            "endpoint": "add_to_queue",
            "track": { "uri": uri, "metadata": { "is_queued": "true" }, "provider": "queue" },
        }))
        .await
    }

    /// Sets device volume on Spotify's 0–65535 scale.
    pub async fn volume(&self, volume: u16) -> Result<()> {
        self.session
            .set_volume(self.from, self.to, self.connection, volume)
            .await
    }

    /// Transfers playback from the source device, restoring its paused state.
    pub async fn transfer(&self) -> Result<()> {
        self.session
            .transfer_playback(self.from, self.to, self.connection)
            .await
    }

    pub async fn skip_to(&self, target: &ProvidedTrack, forward: bool) -> Result<()> {
        self.skip(forward, Some(target)).await
    }

    async fn skip(&self, forward: bool, target: Option<&ProvidedTrack>) -> Result<()> {
        self.send(skip_command(forward, target)).await
    }

    /// Replaces what the device played before and plays next, in chronological order.
    pub async fn set_queue(
        &self,
        previous: &[ProvidedTrack],
        next: &[ProvidedTrack],
    ) -> Result<()> {
        self.send(queue_command(previous, next)).await
    }

    pub async fn play(&self, play: Play<'_>) -> Result<()> {
        self.send(play.command()).await
    }

    async fn send(&self, command: Value) -> Result<()> {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        serde_json::to_writer(
            &mut gzip,
            &json!({
                "command": completed(command),
                "connection_type": "wlan",
                "intent_id": format!("{:032x}", fastrand::u128(..)),
            }),
        )?;
        let mut headers = dealer_headers(self.connection)?;
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
        let path = between_devices(PLAYER_COMMAND, self.from, self.to);
        http::send(
            self.session,
            Method::POST,
            &path,
            headers,
            gzip.finish()?.into(),
        )
        .await?;
        Ok(())
    }
}

fn skip_command(forward: bool, target: Option<&ProvidedTrack>) -> Value {
    let mut command = json!({ "endpoint": if forward { "skip_next" } else { "skip_prev" } });
    if let Some(track) = target {
        command["track"] =
            json!({ "uri": track.uri, "uid": track.uid, "metadata": track.metadata });
    }
    command
}

fn queue_command(previous: &[ProvidedTrack], next: &[ProvidedTrack]) -> Value {
    let tracks = |tracks: &[ProvidedTrack]| -> Vec<Value> {
        tracks
            .iter()
            .map(|track| {
                let mut entry = json!({ "uri": track.uri, "provider": track.provider, "metadata": track.metadata });
                if !track.uid.is_empty() {
                    entry["uid"] = track.uid.as_str().into();
                }
                entry
            })
            .collect()
    };
    // without the delimiter the device fills the list up again from the context, after the
    // last song in it whose place in the context it knows
    let mut next = tracks(next);
    next.push(json!({
        "uri": "spotify:delimiter",
        "uid": "delimiter0",
        "provider": "context",
        "metadata": { "hidden": "true", "iteration": "0" },
    }));
    json!({
        "endpoint": "set_queue",
        "next_tracks": next,
        "prev_tracks": tracks(previous),
    })
}

/// Adds the options every command carries, which `play` keeps under a name of its own since its
/// `options` are what to play.
fn completed(mut command: Value) -> Value {
    let options = if command["endpoint"] == "play" {
        "play_options"
    } else {
        "options"
    };
    for key in [
        "override_restrictions",
        "only_for_local_device",
        "system_initiated",
    ] {
        command[options][key] = false.into();
    }
    command["logging_params"] = json!({});
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play<'a>() -> Play<'a> {
        Play {
            context_uri: "spotify:album:a",
            context_url: "context://spotify:album:a",
            target: None,
            position: Duration::from_millis(1500),
            paused: true,
            shuffle: None,
            repeat_context: None,
            repeat_track: None,
            origin: ("album", "1"),
            tracks: &[],
        }
    }

    #[test]
    fn play_leaves_out_what_the_caller_did_not_choose() {
        let command = completed(play().command());
        assert_eq!(
            command["options"],
            json!({ "seek_to": 1500, "initially_paused": true })
        );
        assert_eq!(command["play_options"]["system_initiated"], false);
        assert!(command["context"].get("pages").is_none());
    }

    #[test]
    fn play_names_the_chosen_song_modes_and_order() {
        let tracks = ["spotify:track:b", "spotify:track:a"].map(str::to_owned);
        let command = Play {
            target: Some(("spotify:track:a", "")),
            shuffle: Some(false),
            repeat_track: Some(true),
            tracks: &tracks,
            ..play()
        }
        .command();
        assert_eq!(
            command["options"]["player_options_override"],
            json!({ "shuffling_context": false, "repeating_track": true })
        );
        assert_eq!(
            command["options"]["skip_to"],
            json!({ "track_uri": "spotify:track:a" })
        );
        assert_eq!(
            command["context"]["pages"],
            json!([{ "tracks": [{ "uri": "spotify:track:b" }, { "uri": "spotify:track:a" }] }])
        );
    }

    #[test]
    fn a_replaced_queue_ends_with_the_delimiter() {
        let track = |id: &str, uid: &str| {
            ProvidedTrack::for_queue(id, uid.into(), "spotify:album:a", false, false, None)
        };
        let command = queue_command(&[track("a", "1")], &[track("b", "2"), track("c", "")]);
        let uids = |list: &Value| -> Vec<Option<String>> {
            let list = list.as_array().unwrap();
            list.iter()
                .map(|track| Some(track.get("uid")?.as_str()?.to_owned()))
                .collect()
        };
        assert_eq!(uids(&command["prev_tracks"]), [Some("1".into())]);
        assert_eq!(
            uids(&command["next_tracks"]),
            [Some("2".into()), None, Some("delimiter0".into())]
        );
        assert_eq!(command["next_tracks"][2]["uri"], "spotify:delimiter");
    }
}
