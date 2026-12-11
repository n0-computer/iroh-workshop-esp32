//! Set the color of an RGB LED, and ask what it is. Step 6.

use irpc::{channel::oneshot, rpc_requests};
use serde::{Deserialize, Serialize};

pub use crate::v1::Get;

/// Not a light switch any more, so a protocol name of its own.
pub const ALPN: &[u8] = b"iroh-esp32-workshop/rgb/1";

#[rpc_requests(message = RgbMessage)]
#[derive(Debug, Serialize, Deserialize)]
pub enum RgbProtocol {
    /// Set the color. Answers with the new color. Black is off.
    #[rpc(tx = oneshot::Sender<Color>)]
    Set(Color),
    /// What color is the LED?
    #[rpc(tx = oneshot::Sender<Color>)]
    Get(Get),
}

/// A color, 0 (off) to 255 (full) per channel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
