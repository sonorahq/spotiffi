pub mod access_point;
pub mod auth;
pub mod dealer;
mod http;
pub mod id;
mod image_upload;
pub mod player_command;
pub mod proto;
mod session;

pub use http::{media_client, reachable, status as http_status, transient as transient_http};
pub use session::Session;

/// The name and version Spotify is told when a request has to say who asks.
const IDENTITY: &str = concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION"));
