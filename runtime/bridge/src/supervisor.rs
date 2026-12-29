//! Starts the app's Java side and its ARM64 side, and carries what they say to each other.
use std::{env, path::Path};

mod asset_pipes;
mod audio_transport;
mod relay;
mod side;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// JAVA ... -- APP ... -- SOUND
fn main() -> Result<()> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let mut parts = arguments.split(|argument| argument == "--");
    let (Some(java), Some(app), Some([sound]), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Err("Usage: supervisor JAVA ... -- APP ... -- SOUND".into());
    };
    relay::run(java, app, asset_pipes::take_inherited()?, Path::new(sound))
}
