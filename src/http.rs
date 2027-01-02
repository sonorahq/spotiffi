use std::future::Future;
use std::io::Read as _;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{Context as _, Result};
use bytes::Bytes;
use flate2::read::MultiGzDecoder;
use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url, header};
use rustls_platform_verifier::BuilderVerifierExt as _;
use serde::Deserialize;
use tokio::sync::OnceCell;

use crate::Session;

const DISCOVERY: &str =
    "https://apresolve.spotify.com/v2?type=accesspoint&type=dealer&type=spclient";
pub(crate) const PROTOBUF: &str = "application/x-protobuf";
const API_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a waiting request hears nothing before its HTTP/2 connection is pinged. A network that
/// went away leaves the connection in the pool, where it would time out every request after it.
const PING_AFTER: Duration = Duration::from_secs(5);
/// How long the answer to that ping may take before the connection is given up.
const PING_TIMEOUT: Duration = Duration::from_secs(5);
// Catalogue reads can batch hundreds of entities and several extensions per entity.
const MAX_API_BODY: usize = 32 * 1024 * 1024;
const MAX_DECODED_BODY: usize = 128 * 1024 * 1024;
/// How long a read Spotify turned away as one too many waits before asking once more. The error
/// keeps only the status of the answer, so the pause is fixed rather than what Spotify asked for.
const THROTTLED_PAUSE: Duration = Duration::from_secs(2);

static HTTP: OnceCell<Client> = OnceCell::const_new();

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct Endpoints {
    pub(crate) accesspoint: Vec<String>,
    pub(crate) spclient: ApiHosts,
    pub(crate) dealer: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(crate) struct ApiHosts {
    pub(crate) regional: Vec<String>,
    pub(crate) global: Vec<String>,
}

pub(crate) async fn discover() -> Result<Endpoints> {
    let response = request(|client| client.get(DISCOVERY))
        .await?
        .error_for_status()?;
    Ok(serde_json::from_slice(&whole_body(response).await?)?)
}

/// Accepts Spotify hosts from discovery before sending any account bearer to them.
pub(crate) fn regional_url(scheme: &str, address: &str) -> Option<Url> {
    let url = Url::parse(&format!("{scheme}://{address}")).ok()?;
    let host = url.host_str()?;
    (host.ends_with(".spotify.com")
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

/// Calls a read-only protobuf RPC, which may be retried on a transient failure.
pub(crate) async fn read_rpc<T: prost::Message + Default>(
    session: &Session,
    path: &str,
    request: &impl prost::Message,
) -> Result<T> {
    let body = read_proto(session, path, PROTOBUF, request).await?;
    decode(path, body)
}

pub(crate) async fn read_proto(
    session: &Session,
    path: &str,
    mime: &'static str,
    message: &impl prost::Message,
) -> Result<Bytes> {
    read(
        session,
        Method::POST,
        path,
        protobuf_post_headers(mime, header::HeaderMap::new()),
        message.encode_to_vec().into(),
    )
    .await
}

pub(crate) async fn post_proto(
    session: &Session,
    path: &str,
    mime: &'static str,
    headers: header::HeaderMap,
    message: &impl prost::Message,
) -> Result<Bytes> {
    send(
        session,
        Method::POST,
        path,
        protobuf_post_headers(mime, headers),
        message.encode_to_vec().into(),
    )
    .await
}

pub(crate) async fn get<T: prost::Message + Default>(
    session: &Session,
    path: &str,
    headers: header::HeaderMap,
) -> Result<T> {
    let body = read(session, Method::GET, path, headers, Bytes::new()).await?;
    decode(path, body)
}

pub(crate) async fn get_json<T: serde::de::DeserializeOwned>(
    session: &Session,
    path: &str,
    headers: header::HeaderMap,
) -> Result<T> {
    let body = read(session, Method::GET, path, headers, Bytes::new()).await?;
    serde_json::from_slice(&body)
        .with_context(|| format!("cannot decode Spotify response from {path}"))
}

fn protobuf_post_headers(mime: &'static str, mut headers: header::HeaderMap) -> header::HeaderMap {
    headers.extend(proto_headers(mime));
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(mime));
    headers
}

/// Tries distinct discovery hosts in regional-first order. A sole host gets one retry.
async fn read_hosts<'a, T, F: Future<Output = Result<T>>>(
    hosts: &'a [Url],
    mut read: impl FnMut(&'a Url) -> F,
) -> Result<T> {
    let (first, rest) = hosts
        .split_first()
        .context("Spotify discovery returned no API host")?;
    let mut result = read(first).await;
    for host in rest.iter().chain(rest.is_empty().then_some(first)) {
        if !result.as_ref().is_err_and(transient) {
            break;
        }
        result = read(host).await;
    }
    result
}

fn retryable(error: &reqwest::Error) -> bool {
    match error.status() {
        Some(status) => matches!(
            status,
            StatusCode::REQUEST_TIMEOUT
                | StatusCode::INTERNAL_SERVER_ERROR
                | StatusCode::BAD_GATEWAY
                | StatusCode::SERVICE_UNAVAILABLE
                | StatusCode::GATEWAY_TIMEOUT
        ),
        None => error.is_timeout() || error.is_request() || error.is_body(),
    }
}

fn decode<T: prost::Message + Default>(path: &str, body: Bytes) -> Result<T> {
    T::decode(body).with_context(|| format!("cannot decode Spotify response from {path}"))
}

pub(crate) fn proto_headers(mime: &'static str) -> header::HeaderMap {
    header::HeaderMap::from_iter([(header::ACCEPT, header::HeaderValue::from_static(mime))])
}

pub(crate) async fn send(
    session: &Session,
    method: Method,
    path: &str,
    headers: header::HeaderMap,
    body: Bytes,
) -> Result<Bytes> {
    let hosts = session.api_urls().await?;
    session
        .authorized(unauthorized, |token| {
            send_to(
                &hosts[0],
                method.clone(),
                path,
                token,
                headers.clone(),
                body.clone(),
            )
        })
        .await
}

/// Sends a request that changes nothing, which is asked again on a transient failure.
pub(crate) async fn read(
    session: &Session,
    method: Method,
    path: &str,
    headers: header::HeaderMap,
    body: Bytes,
) -> Result<Bytes> {
    let hosts = session.api_urls().await?;
    let (method, headers, body) = (&method, &headers, &body);
    let attempt = || {
        session.authorized(unauthorized, |token| {
            read_hosts(hosts, move |base| {
                send_to(
                    base,
                    method.clone(),
                    path,
                    token.clone(),
                    headers.clone(),
                    body.clone(),
                )
            })
        })
    };
    match attempt().await {
        Err(error) if status(&error) == Some(StatusCode::TOO_MANY_REQUESTS) => {
            log::debug!("spotify: {path} was throttled, asking once more");
            tokio::time::sleep(THROTTLED_PAUSE).await;
            attempt().await
        }
        result => result,
    }
}

async fn send_to(
    base: &Url,
    method: Method,
    path: &str,
    token: String,
    headers: header::HeaderMap,
    body: Bytes,
) -> Result<Bytes> {
    let url = base.join(path)?;
    anyhow::ensure!(url.origin() == base.origin(), "invalid Spotify API path");
    request_at(method, url, token, headers, body).await
}

pub fn status(error: &anyhow::Error) -> Option<StatusCode> {
    error
        .downcast_ref::<reqwest::Error>()
        .and_then(reqwest::Error::status)
}

/// Whether Spotify turned the request away for its bearer.
fn unauthorized(error: &anyhow::Error) -> bool {
    status(error) == Some(StatusCode::UNAUTHORIZED)
}

/// Whether an answer means the service cannot take requests right now, which says nothing about
/// the account that asked.
pub(crate) fn unavailable(status: StatusCode) -> bool {
    status.is_server_error()
        || matches!(
            status,
            StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS
        )
}

/// Whether an HTTP failure is likely to clear on retry. Callers handle throttling separately.
pub fn transient(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<reqwest::Error>()
        .is_some_and(retryable)
}

/// Posts to a code-defined API endpoint on a dedicated Spotify host.
pub(crate) async fn post_service(
    session: &Session,
    endpoint: &'static str,
    headers: header::HeaderMap,
    body: Bytes,
) -> Result<Bytes> {
    let url = Url::parse(endpoint)?;
    anyhow::ensure!(
        url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|host| host.ends_with(".spotify.com"))
            && url.username().is_empty()
            && url.password().is_none(),
        "invalid dedicated Spotify API endpoint"
    );
    session
        .authorized(unauthorized, |token| {
            request_at(
                Method::POST,
                url.clone(),
                token,
                headers.clone(),
                body.clone(),
            )
        })
        .await
}

async fn request_at(
    method: Method,
    url: Url,
    token: String,
    headers: header::HeaderMap,
    body: Bytes,
) -> Result<Bytes> {
    let metadata =
        method == Method::POST && url.path() == crate::proto::extended_metadata::ENDPOINT;
    let build = |client: &Client| {
        client
            .request(method.clone(), url.clone())
            .bearer_auth(&token)
            .headers(headers.clone())
            .header(header::ACCEPT_ENCODING, "gzip")
            .body(body.clone())
    };
    let response = request(&build).await?;
    let retry_body = metadata && response.version() == reqwest::Version::HTTP_2;
    match response_bytes(response).await {
        Err(error)
            if retry_body
                && error
                    .chain()
                    .any(|cause| cause.to_string().contains("too_many_data_frames")) =>
        {
            // Repeating the same metadata read on HTTP/2 can hit the same frame budget.
            static HTTP1: OnceCell<Client> = OnceCell::const_new();
            let client = HTTP1
                .get_or_try_init(|| async { api_client().http1_only().build() })
                .await?;
            response_bytes(build(client).send().await?).await
        }
        result => result,
    }
}

async fn response_bytes(response: Response) -> Result<Bytes> {
    let response = response.error_for_status()?;
    anyhow::ensure!(
        response.status().is_success(),
        "Spotify returned {}",
        response.status()
    );
    let gzip = response
        .headers()
        .get(header::CONTENT_ENCODING)
        .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"gzip"));
    let body = whole_body(response).await?;
    if gzip {
        let mut decoded = Vec::new();
        MultiGzDecoder::new(body.as_slice())
            .take(MAX_DECODED_BODY as u64 + 1)
            .read_to_end(&mut decoded)?;
        anyhow::ensure!(
            decoded.len() <= MAX_DECODED_BODY,
            "Decoded Spotify API response exceeds {MAX_DECODED_BODY} bytes"
        );
        return Ok(decoded.into());
    }
    Ok(body.into())
}

/// Reads an answer as it was sent, and fails once it passes [`MAX_API_BODY`].
pub(crate) async fn whole_body(mut response: Response) -> Result<Vec<u8>> {
    anyhow::ensure!(
        response
            .content_length()
            .is_none_or(|length| length <= MAX_API_BODY as u64),
        "Spotify API response exceeds {MAX_API_BODY} bytes"
    );
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        anyhow::ensure!(
            chunk.len() <= MAX_API_BODY - body.len(),
            "Spotify API response exceeds {MAX_API_BODY} bytes"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

fn api_client() -> reqwest::ClientBuilder {
    Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(API_TIMEOUT)
        .timeout(API_TIMEOUT)
        .http2_keep_alive_interval(PING_AFTER)
        .http2_keep_alive_timeout(PING_TIMEOUT)
}

pub(crate) async fn request(
    build: impl FnOnce(&Client) -> RequestBuilder,
) -> reqwest::Result<Response> {
    initialize_tls();
    let client = HTTP
        .get_or_try_init(|| async { api_client().build() })
        .await?;
    build(client).send().await
}

/// Whether Spotify's discovery service is reachable without account credentials.
pub async fn reachable() -> bool {
    discover().await.is_ok()
}

/// Shared client for signed CDN requests, with shorter stall timeouts than the API. It names no
/// referrer, since the signed address would reach the host a redirect leads to.
pub fn media_client() -> Result<&'static Client> {
    static MEDIA: OnceLock<std::result::Result<Client, reqwest::Error>> = OnceLock::new();
    initialize_tls();
    MEDIA
        .get_or_init(|| {
            Client::builder()
                .https_only(true)
                .referer(false)
                .connect_timeout(Duration::from_secs(5))
                .read_timeout(Duration::from_secs(8))
                .build()
        })
        .as_ref()
        .map_err(|error| anyhow::anyhow!("cannot build the Spotify media client: {error}"))
}

/// The TLS setup for a WebSocket. The system checks the certificates, as it does for the HTTP clients, since a
/// phone keeps no root certificates in files. It is made once because that can read the whole root store.
pub(crate) fn websocket_tls() -> Result<Arc<rustls::ClientConfig>> {
    static CONFIG: OnceLock<std::result::Result<Arc<rustls::ClientConfig>, rustls::Error>> =
        OnceLock::new();
    initialize_tls();
    CONFIG
        .get_or_init(|| {
            let config = rustls::ClientConfig::builder().with_platform_verifier()?;
            Ok(Arc::new(config.with_no_client_auth()))
        })
        .clone()
        .context("cannot set up TLS for a Spotify WebSocket")
}

fn initialize_tls() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use flate2::{Compression, write::GzEncoder};
    use tokio_tungstenite::tungstenite::http;

    use super::*;

    fn answer(status: u16, encoding: &str, body: Vec<u8>) -> Response {
        http::Response::builder()
            .status(status)
            .header("content-encoding", encoding)
            .body(body)
            .unwrap()
            .into()
    }

    #[test]
    fn only_bare_spotify_hosts_from_discovery_get_the_bearer() {
        for address in ["gew4-spclient.spotify.com:443", "dealer.spotify.com"] {
            assert!(regional_url("https", address).is_some(), "{address}");
        }
        for address in [
            "spotify.com.example.org",
            "evilspotify.com",
            "spclient.spotify.com@example.org",
            "user:password@spclient.spotify.com",
            "spclient.spotify.com/path",
            "spclient.spotify.com?query",
            "example.org#.spotify.com",
            "",
        ] {
            assert!(regional_url("https", address).is_none(), "{address}");
        }
    }

    #[tokio::test]
    async fn reads_move_on_only_after_a_transient_failure() {
        let hosts =
            ["https://a.spotify.com", "https://b.spotify.com"].map(|url| url.parse().unwrap());
        for (hosts, status, expected) in [
            (&hosts[..], 503, 2),
            (&hosts[..1], 503, 2),
            (&hosts[..], 401, 1),
            (&hosts[..], 404, 1),
            (&hosts[..], 429, 1),
            (&hosts[..], 200, 1),
        ] {
            let mut asked = Vec::new();
            let result = read_hosts(hosts, |host| {
                asked.push(host);
                async move { response_bytes(answer(status, "identity", Vec::new())).await }
            })
            .await;
            assert_eq!(result.is_ok(), status == 200);
            assert_eq!(asked.len(), expected, "{status} from {} hosts", hosts.len());
            assert_eq!(
                asked.last(),
                hosts.iter().take(expected).next_back().as_ref()
            );
        }
    }

    #[tokio::test]
    async fn bodies_are_unpacked_and_redirects_are_errors() {
        let mut gzip = GzEncoder::new(Vec::new(), Compression::fast());
        gzip.write_all(b"catalogue").unwrap();
        let packed = answer(200, "GZIP", gzip.finish().unwrap());
        assert_eq!(response_bytes(packed).await.unwrap(), "catalogue");
        assert!(
            response_bytes(answer(302, "identity", Vec::new()))
                .await
                .is_err()
        );
        assert!(
            response_bytes(answer(200, "gzip", b"not gzip".to_vec()))
                .await
                .is_err()
        );
    }
}
