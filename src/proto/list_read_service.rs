use std::collections::HashMap;

use anyhow::{Context as _, Result};
use bytes::Bytes;

use crate::proto::playlist_v2::Capabilities;
use crate::{Session, http};

const GET_LISTS: &str = "/playlist/spotify.list.v1.ListReadService/GetLists";

#[derive(prost::Message)]
struct GetListsRequest {
    #[prost(message, repeated, tag = "1")]
    pub requests: Vec<GetListRequest>,
}

#[derive(prost::Message)]
struct GetListRequest {
    #[prost(message, required, tag = "1")]
    pub identifier: ListIdentifier,
    #[prost(message, required, tag = "2")]
    pub options: RequestOptions,
}

#[derive(prost::Message)]
struct ListIdentifier {
    #[prost(string, tag = "1")]
    pub uri: String,
    #[prost(bytes = "bytes", tag = "2")]
    pub revision: Bytes,
}

#[derive(prost::Message)]
struct RequestOptions {
    #[prost(message, required, tag = "4")]
    pub requested_fields: RequestedFields,
    #[prost(message, optional, tag = "6")]
    pub pagination: Option<Pagination>,
}

#[derive(prost::Message)]
struct Pagination {
    #[prost(int32, tag = "1")]
    pub length: i32,
    #[prost(int32, tag = "3")]
    pub offset: i32,
}

#[derive(prost::Message)]
struct RequestedFields {
    #[prost(message, required, tag = "2")]
    pub list_response: ListResponseRequestedFields,
}

#[derive(prost::Message)]
struct ListResponseRequestedFields {
    #[prost(message, required, tag = "1")]
    pub entity: ListEntityRequestedFields,
}

#[derive(prost::Message)]
struct ListEntityRequestedFields {
    #[prost(message, optional, tag = "1")]
    pub attributes: Option<AttributesRequestedFields>,
    #[prost(message, optional, tag = "2")]
    pub items: Option<ItemRequestedFields>,
    #[prost(message, optional, tag = "3")]
    pub meta_items: Option<MetaItemsRequestedFields>,
}

#[derive(prost::Message)]
struct ItemRequestedFields {
    #[prost(message, optional, tag = "2")]
    pub attributes: Option<AttributesRequestedFields>,
}

#[derive(prost::Message)]
struct AttributesRequestedFields {
    #[prost(enumeration = "AttributeKind", repeated, tag = "1")]
    pub requested_field: Vec<i32>,
}

#[derive(prost::Message)]
struct GetListsResponse {
    // Decode each embedded message separately so malformed entries cannot hide good rows.
    #[prost(bytes = "bytes", repeated, tag = "1")]
    responses: Vec<Bytes>,
}

impl GetListsResponse {
    /// Decodes one result independently of the other entries in its batch.
    fn list(&self, index: usize) -> Result<(ListEntity, Bytes)> {
        use prost::Message as _;
        let bytes = self
            .responses
            .get(index)
            .context("missing Spotify list result")?;
        let result = GetListResponse::decode(bytes.clone())?;
        let info = result.info.unwrap_or_default();
        if let Some(error) = info.request_error {
            anyhow::bail!("Spotify could not read the playlist: {}", error.message);
        }
        let entity = result
            .entity
            .context("Spotify omitted the playlist items")?;
        Ok((entity, info.revision))
    }
}

#[derive(prost::Message)]
struct GetListResponse {
    #[prost(message, optional, tag = "1")]
    pub entity: Option<ListEntity>,
    #[prost(message, optional, tag = "2")]
    pub info: Option<ResponseInfo>,
}

#[derive(prost::Message)]
pub struct ListEntity {
    #[prost(message, optional, tag = "1")]
    pub attributes: Option<Attributes>,
    #[prost(message, repeated, tag = "2")]
    pub items: Vec<ListItem>,
    #[prost(map = "string, message", tag = "3")]
    pub meta_items: HashMap<String, ProjectedMetaItem>,
}

#[derive(prost::Message)]
struct MetaItemsRequestedFields {
    #[prost(message, optional, tag = "1")]
    pub attributes: Option<AttributesRequestedFields>,
}

#[derive(PartialEq, prost::Message)]
pub struct ProjectedMetaItem {
    #[prost(message, optional, tag = "1")]
    pub attributes: Option<Attributes>,
    // #[prost(message, optional, tag = "2")]
    // pub info: Option<ResponseInfo>,
}

#[derive(prost::Message)]
pub struct ListItem {
    #[prost(message, optional, tag = "2")]
    pub attributes: Option<Attributes>,
}

#[derive(PartialEq, prost::Message)]
pub struct Attributes {
    #[prost(string, tag = "1")]
    pub uri: String,
    // #[prost(bytes = "bytes", optional, tag = "2")]
    // pub revision: Option<Bytes>,
    #[prost(string, tag = "3")]
    pub name: String,
    // #[prost(string, optional, tag = "4")]
    // pub description: Option<String>,
    #[prost(message, optional, tag = "5")]
    pub updated_at: Option<prost_types::Timestamp>,
    #[prost(string, optional, tag = "6")]
    pub added_by_username: Option<String>,
    #[prost(string, tag = "7")]
    pub owner_username: String,
    // #[prost(message, optional, tag = "8")]
    // pub created_at: Option<prost_types::Timestamp>,
    #[prost(message, optional, tag = "9")]
    pub capabilities: Option<Capabilities>,
    // #[prost(message, optional, tag = "10")]
    // pub geoblock: Option<Geoblock>,
    // #[prost(int32, optional, tag = "11")]
    // pub status_code: Option<i32>,
    // #[prost(bool, optional, tag = "12")]
    // pub abuse_reporting_enabled: Option<bool>,
    #[prost(int64, optional, tag = "13")]
    pub approximate_length: Option<i64>,
    // #[prost(message, optional, tag = "14")]
    // pub available_signals: Option<SignalsList>,
    #[prost(bool, optional, tag = "15")]
    pub published_to_profile: Option<bool>,
    // #[prost(message, optional, tag = "16")]
    // pub recommendation_info: Option<RecommendationInfo>,
    // #[prost(message, optional, tag = "17")]
    // pub ai_curation: Option<AiCuration>,
    #[prost(message, optional, tag = "18")]
    pub added_at: Option<prost_types::Timestamp>,
    // #[prost(bool, optional, tag = "19")]
    // pub deleted_by_owner: Option<bool>,
    #[prost(bytes = "bytes", tag = "20")]
    pub picture_file_id: Bytes,
    #[prost(message, optional, tag = "21")]
    pub picture_sizes: Option<PictureSizes>,
    // #[prost(string, optional, tag = "22")]
    // pub client_id: Option<String>,
    #[prost(string, optional, tag = "23")]
    pub format: Option<String>,
    #[prost(message, optional, tag = "24")]
    pub format_attributes: Option<FormatAttributes>,
    // #[prost(bytes, optional, tag = "25")]
    // pub sequence_context_template: Option<Vec<u8>>,
    // #[prost(bytes, optional, tag = "26")]
    // pub sequence_child_template: Option<Vec<u8>>,
    // #[prost(message, optional, tag = "27")]
    // pub source_lens: Option<Lens>,
    // #[prost(message, optional, tag = "28")]
    // pub save_source: Option<SaveSource>,
}

/// Format-specific string attributes, including a Browse card's navigation URI.
#[derive(PartialEq, prost::Message)]
pub struct FormatAttributes {
    #[prost(map = "string, string", tag = "1")]
    pub entries: HashMap<String, String>,
}

#[derive(PartialEq, prost::Message)]
pub struct PictureSizes {
    #[prost(message, repeated, tag = "1")]
    pub picture_size: Vec<ProjectedPictureSize>,
}

#[derive(PartialEq, prost::Message)]
pub struct ProjectedPictureSize {
    #[prost(string, tag = "1")]
    pub target_name: String,
    #[prost(string, tag = "2")]
    pub url: String,
}

#[derive(prost::Message)]
struct ResponseInfo {
    #[prost(message, optional, tag = "1")]
    pub request_error: Option<RequestError>,
    #[prost(bytes = "bytes", tag = "7")]
    pub revision: Bytes,
}

#[derive(prost::Message)]
struct RequestError {
    #[prost(string, tag = "6")]
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, prost::Enumeration)]
pub enum AttributeKind {
    Unspecified = 0,
    Uri = 1,
    Name = 3,
    UpdatedAt = 5,
    AddedByUsername = 6,
    OwnerUsername = 7,
    Capabilities = 9,
    ApproximateLength = 13,
    PublishedToProfile = 15,
    AddedAt = 18,
    PictureFileId = 20,
    PictureSizes = 21,
    Format = 23,
    FormatListAttributes = 24,
}

pub struct ListQuery {
    pub uri: String,
    pub page: Option<i32>,
    pub offset: i32,
}

impl ListQuery {
    pub fn playlist(id: &str, page: Option<i32>) -> Self {
        Self {
            uri: format!("spotify:playlist:{id}"),
            page,
            offset: 0,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct ListProjection<'a> {
    pub list: &'a [AttributeKind],
    pub items: &'a [AttributeKind],
    pub referenced: &'a [AttributeKind],
}

impl ListProjection<'_> {
    fn fields(self) -> RequestedFields {
        fn attributes(kinds: &[AttributeKind]) -> Option<AttributesRequestedFields> {
            (!kinds.is_empty()).then(|| AttributesRequestedFields {
                requested_field: kinds.iter().map(|kind| *kind as i32).collect(),
            })
        }
        RequestedFields {
            list_response: ListResponseRequestedFields {
                entity: ListEntityRequestedFields {
                    attributes: attributes(self.list),
                    items: attributes(self.items).map(|attributes| ItemRequestedFields {
                        attributes: Some(attributes),
                    }),
                    meta_items: attributes(self.referenced).map(|attributes| {
                        MetaItemsRequestedFields {
                            attributes: Some(attributes),
                        }
                    }),
                },
            },
        }
    }
}

/// Asks for every distinct list once, since a duplicate can fail the entire request, and says
/// which request answers each query.
fn batch(
    queries: &[ListQuery],
    projection: ListProjection<'_>,
) -> (Vec<GetListRequest>, Vec<usize>) {
    let mut slots = HashMap::new();
    let mut requests = Vec::new();
    let order = queries
        .iter()
        .map(|query| {
            *slots
                .entry((&query.uri, query.page, query.offset))
                .or_insert_with(|| {
                    let index = requests.len();
                    requests.push(GetListRequest {
                        identifier: ListIdentifier {
                            uri: query.uri.clone(),
                            revision: Bytes::new(),
                        },
                        options: RequestOptions {
                            requested_fields: projection.fields(),
                            pagination: query.page.map(|length| Pagination {
                                length,
                                offset: query.offset,
                            }),
                        },
                    });
                    index
                })
        })
        .collect();
    (requests, order)
}

impl Session {
    pub async fn get_list(
        &self,
        query: &ListQuery,
        projection: ListProjection<'_>,
    ) -> Result<(ListEntity, Bytes)> {
        self.get_lists(std::slice::from_ref(query), projection)
            .await?
            .pop()
            .context("Spotify omitted the list")?
    }

    /// Reads list projections in input order, with independent results for each entry.
    pub async fn get_lists(
        &self,
        queries: &[ListQuery],
        projection: ListProjection<'_>,
    ) -> Result<Vec<Result<(ListEntity, Bytes)>>> {
        if queries.is_empty() {
            return Ok(Vec::new());
        }
        let (requests, order) = batch(queries, projection);
        let count = requests.len();
        let response: GetListsResponse =
            http::read_rpc(self, GET_LISTS, &GetListsRequest { requests }).await?;
        anyhow::ensure!(
            response.responses.len() == count,
            "Spotify returned the wrong number of lists"
        );
        Ok(queries
            .iter()
            .zip(order)
            .map(|(query, index)| {
                response
                    .list(index)
                    .with_context(|| format!("cannot read {}", query.uri))
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use prost::Message as _;

    use super::*;

    #[test]
    fn a_list_asked_for_twice_is_requested_once() {
        let queries = [
            ListQuery::playlist("a", None),
            ListQuery::playlist("b", None),
            ListQuery::playlist("a", None),
            ListQuery::playlist("a", Some(50)),
        ];
        let (requests, order) = batch(&queries, ListProjection::default());
        let uris: Vec<_> = requests.iter().map(|list| &list.identifier.uri).collect();
        assert_eq!(
            uris,
            [
                "spotify:playlist:a",
                "spotify:playlist:b",
                "spotify:playlist:a"
            ]
        );
        assert_eq!(order, [0, 1, 0, 2]);
    }

    #[test]
    fn a_broken_list_does_not_hide_the_others_in_its_batch() {
        let readable = GetListResponse {
            entity: Some(ListEntity::default()),
            info: Some(ResponseInfo {
                request_error: None,
                revision: Bytes::from_static(b"rev"),
            }),
        };
        let refused = GetListResponse {
            entity: None,
            info: Some(ResponseInfo {
                request_error: Some(RequestError {
                    message: "gone".into(),
                }),
                revision: Bytes::new(),
            }),
        };
        let answer = GetListsResponse {
            responses: vec![
                Bytes::from_static(b"\xff"),
                refused.encode_to_vec().into(),
                readable.encode_to_vec().into(),
            ],
        };
        assert!(answer.list(0).is_err());
        assert!(answer.list(1).unwrap_err().to_string().contains("gone"));
        assert_eq!(answer.list(2).unwrap().1, "rev");
        assert!(answer.list(3).is_err());
    }
}
