//! Web console gateway.
//!
//! The gateway never touches the world. It pairs browsers with an account
//! (`mw-console-auth`), rate-limits them (`mw-console`), and relays read-only
//! views obtained through the [`ViewSource`] trait. Commands go through the
//! optional [`CommandSink`] (`POST /api/command`); see `docs/design/web/architecture-api.md`.
//!
//! Embedding (single player): build a [`Gateway`], hand it a [`ViewSource`]
//! backed by the running simulation and call [`serve`] on a loopback listener.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod assets;
mod camera;
mod camera_alerts;
mod camera_board;
mod camera_push;
mod camera_ws;
mod command;
mod command_http;
mod demo;
mod demo_camera;
mod gateway;
mod http;
mod map;
mod map_http;
mod orders;
mod receipts;
mod server;
mod source;
mod subscribe;
mod ws;

pub use camera::{AlertKind, CameraAlert, CameraHub, CameraInfo, CameraProvider, LostCamera};
pub use camera_board::{CameraBoard, CameraSample};
pub use command::{fingerprint, CommandSink, Refusal};
pub use demo::DemoMap;
pub use demo_camera::DemoCamera;
pub use gateway::{Gateway, GatewayError, Paired};
pub use map::{MapProvider, MapService, Served, TileUpdate};
pub use mw_console::{ConsoleCommand, Envelope, RiskCtx, Role, Scope};
pub use orders::OrderBoard;
pub use server::{serve, serve_until, serve_with, ServeConfig, Services};
pub use source::{FileSource, ViewSource};
