pub const TRACK_PREFIX: &str = "spotify:track:";

pub const EPISODE_PREFIX: &str = "spotify:episode:";

/// Returns the ID from a nonempty Spotify track or episode URI. An episode keeps its whole URI as
/// its ID, so it never reads as the song with the same base-62 ID.
pub fn track_id(uri: &str) -> Option<&str> {
    if is_episode(uri) {
        return Some(uri);
    }
    uri.strip_prefix(TRACK_PREFIX).filter(|id| !id.is_empty())
}

/// The URI of an ID as [`track_id`] returns it.
pub fn track_uri(id: &str) -> String {
    match is_episode(id) {
        true => id.to_owned(),
        false => format!("{TRACK_PREFIX}{id}"),
    }
}

/// Whether an ID from [`track_id`] names an episode, which an uploaded file is too.
pub fn is_episode(id: &str) -> bool {
    id.strip_prefix(EPISODE_PREFIX)
        .is_some_and(|id| !id.is_empty())
}

/// Whether an ID from [`track_id`] holds a well-formed catalogue ID.
pub(crate) fn is_catalogue(id: &str) -> bool {
    raw_id(id.strip_prefix(EPISODE_PREFIX).unwrap_or(id)).is_some()
}

/// A borrowed catalogue ID or the inline base-62 form of a binary GID.
pub enum CatalogueId<'a> {
    Borrowed(&'a str),
    Encoded([u8; 22]),
}

impl CatalogueId<'_> {
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Borrowed(id) => id.as_bytes(),
            Self::Encoded(id) => id,
        }
    }

    pub fn into_owned(self) -> String {
        match self {
            Self::Borrowed(id) => id.to_owned(),
            Self::Encoded(id) => String::from_utf8_lossy(&id).into_owned(),
        }
    }
}

pub fn base62(gid: &[u8]) -> Option<String> {
    String::from_utf8(base62_bytes(gid)?.to_vec()).ok()
}

pub fn base62_bytes(gid: &[u8]) -> Option<[u8; 22]> {
    const DIGITS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut value = u128::from_be_bytes(gid.try_into().ok()?);
    let mut encoded = [b'0'; 22];
    for digit in encoded.iter_mut().rev() {
        *digit = DIGITS[(value % 62) as usize];
        value /= 62;
    }
    Some(encoded)
}

pub fn raw_id(id: &str) -> Option<[u8; 16]> {
    if id.len() != 22 {
        return None;
    }
    let value = id.bytes().try_fold(0_u128, |value, byte| {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'z' => byte - b'a' + 10,
            b'A'..=b'Z' => byte - b'A' + 36,
            _ => return None,
        };
        value.checked_mul(62)?.checked_add(u128::from(digit))
    })?;
    Some(value.to_be_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_ids_round_trip_and_reject_overflow() {
        for gid in [[0; 16], [0x80; 16], [0xff; 16]] {
            assert_eq!(raw_id(&base62(&gid).unwrap()), Some(gid));
        }
        assert_eq!(base62(&[0; 16]).as_deref(), Some("0000000000000000000000"));
        assert_eq!(raw_id("ZZZZZZZZZZZZZZZZZZZZZZ"), None);
        assert_eq!(raw_id("100000000000000000000!"), None);
    }

    #[test]
    fn an_episode_never_reads_as_a_song() {
        let episode = "spotify:episode:000000000000000000000a";
        assert_eq!(track_id(episode), Some(episode));
        assert_eq!(track_uri(episode), episode);
        assert_eq!(track_id("spotify:track:a"), Some("a"));
        assert_eq!(track_uri("a"), "spotify:track:a");
        assert_eq!(track_id("spotify:episode:"), None);
        assert_eq!(track_id("spotify:local:a"), None);
    }
}
