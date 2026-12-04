//! Rendering backends for text CAPTCHAs (raster RGB, pure-Rust SVG, and PCM WAV audio).

#[cfg(feature = "audio")]
pub(crate) mod audio;
pub(crate) mod raster;
#[cfg(feature = "svg")]
pub(crate) mod svg;
