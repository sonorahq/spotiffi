use std::collections::{HashMap, HashSet};

use anyhow::Result;
use bytes::Bytes;

use crate::{Session, http};

pub(crate) const ENDPOINT: &str = "/extended-metadata/v0/extended-metadata";

#[derive(prost::Message)]
pub struct Artist {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub gid: Option<Bytes>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    // #[prost(sint32, optional, tag = "3")]
    // pub popularity: Option<i32>,
    #[prost(message, repeated, tag = "4")]
    pub top_tracks: Vec<TopTracks>,
    #[prost(message, repeated, tag = "5")]
    pub album_group: Vec<AlbumGroup>,
    #[prost(message, repeated, tag = "6")]
    pub single_group: Vec<AlbumGroup>,
    #[prost(message, repeated, tag = "7")]
    pub compilation_group: Vec<AlbumGroup>,
    #[prost(message, repeated, tag = "8")]
    pub appears_on_group: Vec<AlbumGroup>,
    // #[prost(string, repeated, tag = "9")]
    // pub genre: Vec<String>,
    // #[prost(message, repeated, tag = "10")]
    // pub external_id: Vec<ExternalId>,
    #[prost(message, repeated, tag = "11")]
    pub portrait: Vec<Image>,
    #[prost(message, repeated, tag = "12")]
    pub biography: Vec<Biography>,
    // #[prost(message, repeated, tag = "13")]
    // pub activity_period: Vec<ActivityPeriod>,
    // #[prost(message, repeated, tag = "14")]
    // pub restriction: Vec<Restriction>,
    // #[prost(message, repeated, tag = "15")]
    // pub related: Vec<Artist>,
    // #[prost(bool, optional, tag = "16")]
    // pub is_portrait_album_cover: Option<bool>,
    #[prost(message, optional, tag = "17")]
    pub portrait_group: Option<ImageGroup>,
    // #[prost(message, repeated, tag = "18")]
    // pub sale_period: Vec<SalePeriod>,
    // #[prost(message, repeated, tag = "19")]
    // pub localized_name: Vec<LocalizedName>,
    // #[prost(message, repeated, tag = "20")]
    // pub availability: Vec<Availability>,
    // #[prost(int64, optional, tag = "21")]
    // pub index_version: Option<i64>,
}

#[derive(prost::Message)]
pub struct TopTracks {
    #[prost(string, optional, tag = "1")]
    pub country: Option<String>,
    #[prost(message, repeated, tag = "2")]
    pub tracks: Vec<TrackReference>,
}

#[derive(prost::Message)]
pub struct Album {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub gid: Option<Bytes>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(message, repeated, tag = "3")]
    pub artist: Vec<Artist>,
    #[prost(enumeration = "AlbumType", optional, tag = "4")]
    pub album_type: Option<i32>,
    #[prost(string, optional, tag = "5")]
    pub label: Option<String>,
    #[prost(message, optional, tag = "6")]
    pub date: Option<Date>,
    // #[prost(sint32, optional, tag = "7")]
    // pub popularity: Option<i32>,
    // #[prost(string, repeated, tag = "8")]
    // pub genre: Vec<String>,
    #[prost(message, repeated, tag = "9")]
    pub cover: Vec<Image>,
    // #[prost(message, repeated, tag = "10")]
    // pub external_id: Vec<ExternalId>,
    #[prost(message, repeated, tag = "11")]
    pub disc: Vec<Disc>,
    // #[prost(string, repeated, tag = "12")]
    // pub review: Vec<String>,
    #[prost(message, repeated, tag = "13")]
    pub copyright: Vec<Copyright>,
    // #[prost(message, repeated, tag = "14")]
    // pub restriction: Vec<Restriction>,
    // #[prost(message, repeated, tag = "15")]
    // pub related: Vec<Album>,
    // #[prost(message, repeated, tag = "16")]
    // pub sale_period: Vec<SalePeriod>,
    #[prost(message, optional, tag = "17")]
    pub cover_group: Option<ImageGroup>,
    // #[prost(string, optional, tag = "18")]
    // pub original_title: Option<String>,
    // #[prost(string, optional, tag = "19")]
    // pub version_title: Option<String>,
    // #[prost(string, optional, tag = "20")]
    // pub type_str: Option<String>,
    // #[prost(message, repeated, tag = "21")]
    // pub visibility_block: Vec<VisibilityBlock>,
    // #[prost(int64, optional, tag = "22")]
    // pub earliest_live_timestamp: Option<i64>,
    // #[prost(message, repeated, tag = "23")]
    // pub availability: Vec<Availability>,
    // #[prost(message, repeated, tag = "24")]
    // pub windowed_track: Vec<WindowedTrack>,
    // #[prost(message, optional, tag = "25")]
    // pub licensor: Option<Licensor>,
    // #[prost(int64, optional, tag = "26")]
    // pub version: Option<i64>,
    // #[prost(string, optional, tag = "27")]
    // pub feed_gid: Option<String>,
    // #[prost(string, optional, tag = "28")]
    // pub delivery_id: Option<String>,
    // #[prost(message, repeated, tag = "29")]
    // pub localized_name: Vec<LocalizedName>,
    // #[prost(int64, optional, tag = "30")]
    // pub index_version: Option<i64>,
    /// The instant a countdown ends, in Unix seconds.
    #[prost(int64, optional, tag = "42")]
    pub prerelease_end_date: Option<i64>,
    // #[prost(message, optional, tag = "44")]
    // pub content_access_status: Option<ContentAccessStatus>,
}

#[derive(Debug, prost::Enumeration)]
pub enum AlbumType {
    Album = 1,
    Single = 2,
    Compilation = 3,
    Ep = 4,
    Audiobook = 5,
    Podcast = 6,
}

#[derive(prost::Message)]
pub struct Track {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub gid: Option<Bytes>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(message, optional, tag = "3")]
    pub album: Option<Album>,
    #[prost(message, repeated, tag = "4")]
    pub artist: Vec<Artist>,
    #[prost(sint32, tag = "5")]
    pub track_number: i32,
    #[prost(sint32, tag = "6")]
    pub disc_number: i32,
    #[prost(sint32, optional, tag = "7")]
    pub duration_ms: Option<i32>,
    #[prost(sint32, tag = "8")]
    pub popularity: i32,
    #[prost(bool, optional, tag = "9")]
    pub explicit: Option<bool>,
    #[prost(message, repeated, tag = "10")]
    pub external_id: Vec<ExternalId>,
    // #[prost(message, repeated, tag = "11")]
    // pub restriction: Vec<Restriction>,
    #[prost(message, repeated, tag = "12")]
    pub file: Vec<AudioFile>,
    #[prost(message, repeated, tag = "13")]
    pub alternative: Vec<TrackReference>,
    // #[prost(message, repeated, tag = "14")]
    // pub sale_period: Vec<SalePeriod>,
    // #[prost(message, repeated, tag = "15")]
    // pub preview: Vec<AudioFile>,
    // #[prost(string, repeated, tag = "16")]
    // pub tags: Vec<String>,
    // #[prost(int64, optional, tag = "17")]
    // pub earliest_live_timestamp: Option<i64>,
    // #[prost(bool, optional, tag = "18")]
    // pub has_lyrics: Option<bool>,
    // #[prost(message, repeated, tag = "19")]
    // pub availability: Vec<Availability>,
    // #[prost(string, repeated, tag = "20")]
    // pub lyrics_country: Vec<String>,
    // #[prost(message, optional, tag = "21")]
    // pub licensor: Option<Licensor>,
    #[prost(string, repeated, tag = "22")]
    pub language_of_performance: Vec<String>,
    // #[prost(message, repeated, tag = "23")]
    // pub localized_name: Vec<LocalizedName>,
    // #[prost(message, optional, tag = "24")]
    // pub original_audio: Option<Audio>,
    // #[prost(message, repeated, tag = "25")]
    // pub content_rating: Vec<ContentRating>,
    // #[prost(int64, optional, tag = "26")]
    // pub index_version: Option<i64>,
    // #[prost(string, optional, tag = "27")]
    // pub original_title: Option<String>,
    // #[prost(string, optional, tag = "28")]
    // pub version_title: Option<String>,
    #[prost(message, repeated, tag = "32")]
    pub artist_with_role: Vec<ArtistWithRole>,
    // #[prost(string, optional, tag = "36")]
    // pub canonical_uri: Option<String>,
    // TrackV4 responses contain tags 37, 39, 43, and 44, but the local APK
    // descriptors give them no names. Tags 40, 42, and 45–50 are unverified.
    // Observed a nested message at inner tag 1 with varints at tags 1–4.
    // #[prost(bytes, optional, tag = "37")]
    // pub field_37: Option<Vec<u8>>,
    // #[prost(message, repeated, tag = "38")]
    // pub original_video: Vec<Video>,
    // Observed a nested message at inner tag 1 with a varint at tag 3 and length-delimited data at tag 10.
    // #[prost(bytes, optional, tag = "39")]
    // pub field_39: Option<Vec<u8>>,
    // #[prost(message, repeated, tag = "41")]
    // pub audio_formats: Vec<TrackAudioFormat>,
    // Observed varint values 0 and 1. The semantic type is unverified.
    // #[prost(uint64, optional, tag = "43")]
    // pub field_43: Option<u64>,
    // Observed a nested message at inner tag 2 with varints at tags 1 and 2.
    // #[prost(bytes, optional, tag = "44")]
    // pub field_44: Option<Vec<u8>>,
    // #[prost(message, optional, tag = "51")]
    // pub content_access_status: Option<ContentAccessStatus>,
}

/// The GID from a nested Track whose full metadata is fetched separately.
#[derive(prost::Message)]
pub struct TrackReference {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub gid: Option<Bytes>,
}

#[derive(prost::Message)]
pub struct ExternalId {
    #[prost(string, optional, tag = "1")]
    pub kind: Option<String>,
    #[prost(string, optional, tag = "2")]
    pub id: Option<String>,
}

#[derive(prost::Message)]
pub struct ArtistWithRole {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub artist_gid: Option<Bytes>,
    #[prost(string, optional, tag = "2")]
    pub artist_name: Option<String>,
    #[prost(int32, optional, tag = "3")]
    pub role: Option<i32>,
    // #[prost(message, repeated, tag = "4")]
    // pub localized_name: Vec<LocalizedName>,
}

#[derive(prost::Message)]
pub struct AlbumGroup {
    #[prost(message, repeated, tag = "1")]
    pub album: Vec<Album>,
}

#[derive(prost::Message)]
pub struct Date {
    #[prost(sint32, optional, tag = "1")]
    pub year: Option<i32>,
    #[prost(sint32, optional, tag = "2")]
    pub month: Option<i32>,
    #[prost(sint32, optional, tag = "3")]
    pub day: Option<i32>,
    // #[prost(sint32, optional, tag = "4")]
    // pub hour: Option<i32>,
    // #[prost(sint32, optional, tag = "5")]
    // pub minute: Option<i32>,
}

#[derive(prost::Message)]
pub struct Image {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub file_id: Option<Bytes>,
    #[prost(enumeration = "ImageSize", optional, tag = "2")]
    pub size: Option<i32>,
    #[prost(sint32, optional, tag = "3")]
    pub width: Option<i32>,
    // #[prost(sint32, optional, tag = "4")]
    // pub height: Option<i32>,
}

#[derive(Debug, prost::Enumeration)]
pub enum ImageSize {
    Default = 0,
    Small = 1,
    Large = 2,
    Xlarge = 3,
}

#[derive(prost::Message)]
pub struct ImageGroup {
    #[prost(message, repeated, tag = "1")]
    pub image: Vec<Image>,
}

#[derive(prost::Message)]
pub struct Biography {
    #[prost(string, optional, tag = "1")]
    pub text: Option<String>,
    // #[prost(message, repeated, tag = "2")]
    // pub portrait: Vec<Image>,
    // #[prost(message, repeated, tag = "3")]
    // pub portrait_group: Vec<ImageGroup>,
}

#[derive(prost::Message)]
pub struct Disc {
    // #[prost(sint32, optional, tag = "1")]
    // pub number: Option<i32>,
    // #[prost(string, optional, tag = "2")]
    // pub name: Option<String>,
    #[prost(message, repeated, tag = "3")]
    pub track: Vec<TrackReference>,
}

#[derive(prost::Message)]
pub struct Copyright {
    #[prost(enumeration = "CopyrightType", optional, tag = "1")]
    pub r#type: Option<i32>,
    #[prost(string, optional, tag = "2")]
    pub text: Option<String>,
}

#[derive(Debug, PartialEq, prost::Enumeration)]
pub enum CopyrightType {
    P = 0,
    C = 1,
}

#[derive(prost::Message)]
pub struct AudioFile {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub file_id: Option<Bytes>,
    #[prost(int32, optional, tag = "2")]
    pub format: Option<i32>,
}

/// A podcast episode or a file the listener uploaded, which Spotify keeps as an episode of a show
/// named "Local Files".
#[derive(prost::Message)]
pub struct Episode {
    #[prost(bytes = "bytes", optional, tag = "1")]
    pub gid: Option<Bytes>,
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
    #[prost(sint32, optional, tag = "7")]
    pub duration_ms: Option<i32>,
    #[prost(message, repeated, tag = "12")]
    pub audio: Vec<AudioFile>,
    #[prost(message, optional, tag = "68")]
    pub cover_image: Option<ImageGroup>,
    #[prost(bool, optional, tag = "70")]
    pub explicit: Option<bool>,
    #[prost(message, optional, tag = "71")]
    pub show: Option<EpisodeShow>,
}

/// What an entity belongs to: an episode to its show, and an uploaded file to the playlist of
/// uploads.
#[derive(prost::Message)]
pub struct Identity {
    #[prost(message, optional, tag = "4")]
    pub parent: Option<IdentityParent>,
}

#[derive(prost::Message)]
pub struct IdentityParent {
    #[prost(string, tag = "2")]
    pub uri: String,
}

#[derive(prost::Message)]
pub struct EpisodeShow {
    #[prost(string, optional, tag = "2")]
    pub name: Option<String>,
}

#[derive(prost::Message)]
pub struct IdentityProfile {
    #[prost(message, optional, tag = "2")]
    pub name: Option<IdentityName>,
    #[prost(message, repeated, tag = "3")]
    pub images: Vec<IdentityImage>,
}

#[derive(prost::Message)]
pub struct IdentityName {
    #[prost(string, tag = "1")]
    pub value: String,
}

#[derive(prost::Message)]
pub struct IdentityImage {
    #[prost(int32, tag = "1")]
    pub width: i32,
    #[prost(string, tag = "3")]
    pub url: String,
}

#[derive(prost::Message)]
pub struct Reputation {
    #[prost(int64, optional, tag = "1")]
    pub total_established_user_relationships: Option<i64>,
    // #[prost(bool, optional, tag = "2")]
    // pub is_verified: Option<bool>,
    #[prost(int64, optional, tag = "3")]
    pub total_plays: Option<i64>,
    #[prost(int64, optional, tag = "4")]
    pub monthly_listeners: Option<i64>,
    // #[prost(message, optional, tag = "7")]
    // pub chart_position: Option<ChartPosition>,
    // #[prost(message, optional, tag = "8")]
    // pub rating: Option<Rating>,
    #[prost(message, optional, tag = "9")]
    pub verification: Option<Verification>,
}

#[derive(prost::Message)]
pub struct Verification {
    /// Present when Spotify believes the artist's identity is made by AI, the badge its apps
    /// show as an AI persona.
    #[prost(message, optional, tag = "3")]
    pub ai_persona: Option<AiPersona>,
}

/// Spotify's judgement that an artist is an AI persona. It says whether it confirmed that or
/// only finds it likely, which is left out here, so the message reads as present or not.
#[derive(prost::Message)]
pub struct AiPersona {}

#[derive(prost::Message)]
pub struct VisualIdentity {
    // #[prost(message, optional, tag = "1")]
    // pub square_cover_image: Option<VisualImage>,
    // #[prost(message, optional, tag = "2")]
    // pub sixteen_by_nine_cover_image: Option<VisualImage>,
    // #[prost(message, optional, tag = "3")]
    // pub nine_by_sixteen_cover_image: Option<VisualImage>,
    // #[prost(message, optional, tag = "4")]
    // pub nine_by_sixteen_cover_video: Option<VisualVideo>,
    // #[prost(message, optional, tag = "5")]
    // pub square_full_bleed_image: Option<VisualImage>,
    #[prost(message, optional, tag = "6")]
    pub wide_full_bleed_image: Option<VisualImage>,
    // #[prost(message, optional, tag = "7")]
    // pub curated_color: Option<CuratedColor>,
}

#[derive(prost::Message)]
pub struct VisualImage {
    #[prost(message, repeated, tag = "1")]
    pub instances: Vec<VisualImageInstance>,
    // #[prost(message, optional, tag = "2")]
    // pub extracted_color_set: Option<ColorSetContrastOptions>,
    // #[prost(int32, optional, tag = "3")]
    // pub mask: Option<i32>,
}

#[derive(prost::Message)]
pub struct VisualImageInstance {
    #[prost(message, optional, tag = "1")]
    pub flat_file: Option<FlatFile>,
    #[prost(int32, tag = "2")]
    pub size: i32,
}

#[derive(prost::Message)]
pub struct FlatFile {
    #[prost(string, tag = "1")]
    pub cdn_url: String,
}

#[derive(prost::Message)]
pub struct TrackDescriptors {
    #[prost(message, repeated, tag = "1")]
    pub descriptors: Vec<TrackDescriptor>,
}

/// A descriptor label and its categories, including genre (1).
#[derive(prost::Message)]
pub struct TrackDescriptor {
    #[prost(string, tag = "1")]
    pub text: String,
    // #[prost(float, tag = "2")]
    // pub weight: f32,
    #[prost(int32, repeated, tag = "3")]
    pub categories: Vec<i32>,
    // #[prost(string, tag = "4")]
    // pub concept_uri: String,
    #[prost(string, tag = "5")]
    pub localized_term: String,
}

#[derive(prost::Message)]
pub struct AudioAttributes {
    #[prost(double, tag = "1")]
    pub bpm: f64,
    // #[prost(bytes = "bytes", optional, tag = "2")]
    // pub key: Option<Bytes>,
}

#[derive(prost::Message)]
pub struct RelatedEntities {
    #[prost(message, repeated, tag = "1")]
    pub entities: Vec<RelatedEntity>,
}

#[derive(prost::Message)]
pub struct RelatedEntity {
    #[prost(string, tag = "1")]
    pub uri: String,
}

#[derive(prost::Message)]
pub struct RelatedCreators {
    #[prost(message, repeated, tag = "1")]
    pub sections: Vec<RelatedEntities>,
}

#[derive(prost::Message)]
struct ExtensionQuery {
    #[prost(enumeration = "ExtensionKind", tag = "1")]
    pub extension_kind: i32,
    // #[prost(string, tag = "2")]
    // pub etag: String,
}

#[derive(prost::Message)]
struct EntityRequest {
    #[prost(string, tag = "1")]
    pub entity_uri: String,
    #[prost(message, repeated, tag = "2")]
    pub query: Vec<ExtensionQuery>,
}

#[derive(prost::Message)]
struct BatchedEntityRequest {
    // #[prost(message, optional, tag = "1")]
    // pub header: Option<BatchedEntityRequestHeader>,
    #[prost(message, repeated, tag = "2")]
    pub entity_request: Vec<EntityRequest>,
}

#[derive(prost::Message)]
struct EntityExtensionDataArray {
    // #[prost(message, optional, tag = "1")]
    // pub header: Option<EntityExtensionDataArrayHeader>,
    #[prost(enumeration = "ExtensionKind", tag = "2")]
    pub extension_kind: i32,
    #[prost(message, repeated, tag = "3")]
    pub extension_data: Vec<EntityExtensionData>,
}

#[derive(prost::Message)]
struct BatchedExtensionResponse {
    // #[prost(message, optional, tag = "1")]
    // pub header: Option<BatchedExtensionResponseHeader>,
    #[prost(message, repeated, tag = "2")]
    pub extended_metadata: Vec<EntityExtensionDataArray>,
}

#[derive(prost::Message)]
struct EntityExtensionData {
    // #[prost(message, optional, tag = "1")]
    // pub header: Option<EntityExtensionDataHeader>,
    #[prost(string, tag = "2")]
    entity_uri: String,
    #[prost(message, optional, tag = "3")]
    extension_data: Option<Payload>,
}

// /// Status reported for an individual metadata result.
// #[derive(prost::Message)]
// pub struct EntityExtensionDataHeader {
//     #[prost(int32, tag = "1")]
//     pub status_code: i32,
//     #[prost(string, tag = "2")]
//     pub etag: String,
//     #[prost(string, tag = "3")]
//     pub locale: String,
//     #[prost(int64, tag = "4")]
//     pub cache_ttl_in_seconds: i64,
//     // #[prost(int64, tag = "5")]
//     // pub offline_ttl_in_seconds: i64,
// }

pub trait MetadataMessage: prost::Message + Default {}

impl<T: prost::Message + Default> MetadataMessage for T {}

#[derive(Clone)]
pub struct MetadataPayload(Bytes);

impl MetadataPayload {
    pub fn from_bytes(bytes: Bytes) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn decode<M: MetadataMessage>(&self) -> std::result::Result<M, prost::DecodeError> {
        M::decode(self.0.clone())
    }
}

#[derive(prost::Message)]
struct Payload {
    // #[prost(string, tag = "1")]
    // pub type_url: String,
    #[prost(bytes = "bytes", tag = "2")]
    value: Bytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, prost::Enumeration)]
pub enum ExtensionKind {
    Unknown = 0,
    TrackDescriptor = 6,
    ArtistV4 = 8,
    AlbumV4 = 9,
    TrackV4 = 10,
    EpisodeV4 = 12,
    UserProfile = 15,
    RelatedReleases = 153,
    RelatedCreatorsSection = 165,
    IdentityTrait = 178,
    VisualIdentity = 179,
    OnPlatformReputation = 185,
    ListMetadataV2 = 205,
    ArtistHeadline = 206,
    AudioAttributesV2 = 222,
    SearchGenreMetadata = 280,
}

#[derive(prost::Message)]
pub struct ArtistHeadline {
    #[prost(message, optional, tag = "1")]
    pub release: Option<HeadlineRelease>,
}

#[derive(prost::Message)]
pub struct HeadlineRelease {
    #[prost(string, tag = "1")]
    pub uri: String,
}

// #[derive(prost::Message)]
// pub struct TopTracks {
//     #[prost(string, optional, tag = "1")]
//     pub country: Option<String>,
//     #[prost(message, repeated, tag = "2")]
//     pub track: Vec<Track>,
// }
//
// #[derive(prost::Message)]
// pub struct ActivityPeriod {
//     #[prost(sint32, optional, tag = "1")]
//     pub start_year: Option<i32>,
//     #[prost(sint32, optional, tag = "2")]
//     pub end_year: Option<i32>,
//     #[prost(sint32, optional, tag = "3")]
//     pub decade: Option<i32>,
// }
//
// #[derive(prost::Message)]
// pub struct Restriction {
//     #[prost(int32, repeated, packed = "false", tag = "1")]
//     pub catalogue: Vec<i32>,
//     #[prost(oneof = "CountryRestriction", tags = "2, 3")]
//     pub country_restriction: Option<CountryRestriction>,
//     #[prost(int32, optional, tag = "4")]
//     pub r#type: Option<i32>,
//     #[prost(string, repeated, tag = "5")]
//     pub catalogue_str: Vec<String>,
// }
//
// #[derive(prost::Oneof)]
// pub enum CountryRestriction {
//     #[prost(string, tag = "2")]
//     CountriesAllowed(String),
//     #[prost(string, tag = "3")]
//     CountriesForbidden(String),
// }
//
// #[derive(prost::Message)]
// pub struct SalePeriod {
//     #[prost(message, repeated, tag = "1")]
//     pub restriction: Vec<Restriction>,
//     #[prost(message, optional, tag = "2")]
//     pub start: Option<Date>,
//     #[prost(message, optional, tag = "3")]
//     pub end: Option<Date>,
// }
//
// #[derive(prost::Message)]
// pub struct Availability {
//     #[prost(string, repeated, tag = "1")]
//     pub catalogue_str: Vec<String>,
//     #[prost(message, optional, tag = "2")]
//     pub start: Option<Date>,
// }
//
// #[derive(prost::Message)]
// pub struct Licensor {
//     #[prost(bytes, optional, tag = "1")]
//     pub uuid: Option<Vec<u8>>,
// }
//
// #[derive(prost::Message)]
// pub struct Audio {
//     #[prost(bytes, optional, tag = "1")]
//     pub uuid: Option<Vec<u8>>,
//     #[prost(int32, optional, tag = "2")]
//     pub format: Option<i32>,
// }
//
// #[derive(prost::Message)]
// pub struct Video {
//     #[prost(bytes = "bytes", optional, tag = "1")]
//     pub gid: Option<Bytes>,
// }
//
// #[derive(prost::Message)]
// pub struct ContentRating {
//     #[prost(string, optional, tag = "1")]
//     pub country: Option<String>,
//     #[prost(string, repeated, tag = "2")]
//     pub tag: Vec<String>,
// }
//
// #[derive(prost::Message)]
// pub struct TrackAudioFormat {
//     #[prost(message, optional, tag = "1")]
//     pub original_audio: Option<Audio>,
// }

#[derive(prost::Message)]
pub struct SearchGenreMetadata {
    #[prost(string, tag = "1")]
    pub name: String,
    #[prost(string, tag = "2")]
    pub image_url: String,
}

pub type MetadataKey = (ExtensionKind, String);

/// Groups the queries by entity and asks for each pair once.
fn batch<'a>(queries: impl IntoIterator<Item = (&'a str, ExtensionKind)>) -> BatchedEntityRequest {
    let mut positions = HashMap::new();
    let mut request = BatchedEntityRequest::default();
    for (uri, kind) in queries {
        let index = *positions.entry(uri).or_insert_with(|| {
            request.entity_request.push(EntityRequest {
                entity_uri: uri.to_owned(),
                query: Vec::new(),
            });
            request.entity_request.len() - 1
        });
        let query = &mut request.entity_request[index].query;
        if !query.iter().any(|item| item.extension_kind == kind as i32) {
            query.push(ExtensionQuery {
                extension_kind: kind as i32,
            });
        }
    }
    request
}

/// Indexes the payloads by the pair that asked for them, dropping anything `request` did not ask
/// for. A pair Spotify has no payload for is missing.
fn index(
    request: &BatchedEntityRequest,
    response: BatchedExtensionResponse,
) -> HashMap<MetadataKey, MetadataPayload> {
    let requested: HashSet<_> = request
        .entity_request
        .iter()
        .flat_map(|entity| {
            let uri = entity.entity_uri.as_str();
            entity
                .query
                .iter()
                .map(move |item| (item.extension_kind, uri))
        })
        .collect();
    let mut indexed = HashMap::new();
    for group in response.extended_metadata {
        let Ok(kind) = ExtensionKind::try_from(group.extension_kind) else {
            continue;
        };
        for entry in group.extension_data {
            let Some(payload) = entry.extension_data else {
                continue;
            };
            if requested.contains(&(group.extension_kind, entry.entity_uri.as_str())) {
                indexed
                    .entry((kind, entry.entity_uri))
                    .or_insert(MetadataPayload(payload.value));
            }
        }
    }
    indexed
}

impl Session {
    /// Loads each requested URI and extension pair once and indexes its payload.
    pub async fn extended_metadata<'a>(
        &self,
        queries: impl IntoIterator<Item = (&'a str, ExtensionKind)>,
    ) -> Result<HashMap<MetadataKey, MetadataPayload>> {
        let request = batch(queries);
        if request.entity_request.is_empty() {
            return Ok(HashMap::new());
        }
        let response = http::read_rpc(self, ENDPOINT, &request).await?;
        Ok(index(&request, response))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pair_is_asked_for_once_and_only_those_are_kept() {
        use ExtensionKind::{AlbumV4, TrackV4, UserProfile};
        let request = batch([
            ("a", TrackV4),
            ("b", TrackV4),
            ("a", AlbumV4),
            ("a", TrackV4),
        ]);
        let asked: Vec<_> = request
            .entity_request
            .iter()
            .map(|entity| (entity.entity_uri.as_str(), entity.query.len()))
            .collect();
        assert_eq!(asked, [("a", 2), ("b", 1)]);

        let group = |kind: ExtensionKind, entries: &[(&str, Option<&'static str>)]| {
            EntityExtensionDataArray {
                extension_kind: kind as i32,
                extension_data: entries
                    .iter()
                    .map(|(uri, value)| EntityExtensionData {
                        entity_uri: (*uri).to_owned(),
                        extension_data: value.map(|value| Payload {
                            value: value.into(),
                        }),
                    })
                    .collect(),
            }
        };
        let response = BatchedExtensionResponse {
            extended_metadata: vec![
                group(
                    TrackV4,
                    &[("a", Some("song")), ("b", None), ("c", Some("x"))],
                ),
                group(UserProfile, &[("a", Some("x"))]),
            ],
        };
        let indexed = index(&request, response);
        assert_eq!(indexed.len(), 1);
        assert_eq!(indexed[&(TrackV4, "a".to_owned())].as_bytes(), b"song");
    }
}
