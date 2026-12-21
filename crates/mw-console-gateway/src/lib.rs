//! Web console gateway.
//!
//! The gateway never touches the world. It pairs browsers with an account
//! (`mw-console-auth`), rate-limits them (`mw-console`), and relays read-only
//! views obtained through the [`ViewSource`] trait. Commands are not accepted
//! in this first version; see `docs/design/web/architecture-api.md`.
//!
//! Embedding (single player): build a [`Gateway`], hand it a [`ViewSource`]
//! backed by the running simulation and call [`serve`] on a loopback listener.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod assets;
mod demo;
mod gateway;
mod http;
mod map;
mod map_http;
mod server;
mod source;
mod ws;

pub use demo::DemoMap;
pub use gateway::{Gateway, GatewayError, Paired};
pub use map::{MapProvider, MapService, Served, TileUpdate};
pub use server::{serve, serve_until, serve_with, ServeConfig, Services};
pub use source::{FileSource, ViewSource};
