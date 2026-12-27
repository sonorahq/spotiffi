use anyhow::Result;
use reqwest::Method;
use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderValue};
use serde::Serialize;

use crate::{Session, http};

const FOLLOWING: &str = "/socialgraph/v2/following?format=json";

#[derive(Serialize)]
struct Targets<'a> {
    target_uris: &'a [&'a str],
}

impl Session {
    /// Follows accounts by their `spotify:user:` uris, or stops following them.
    pub async fn set_following(&self, uris: &[&str], following: bool) -> Result<()> {
        let method = match following {
            true => Method::POST,
            false => Method::DELETE,
        };
        let headers =
            HeaderMap::from_iter([(CONTENT_TYPE, HeaderValue::from_static("application/json"))]);
        let body = serde_json::to_vec(&Targets { target_uris: uris })?;
        http::send(self, method, FOLLOWING, headers, body.into()).await?;
        Ok(())
    }
}
