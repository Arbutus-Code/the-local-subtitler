mod blocks;
mod model;
mod serialize;
mod srt;
mod text;
mod timestamps;
mod vtt;

pub use srt::convert_srt_to_vtt as convert;
pub use vtt::convert_vtt_to_srt;

#[cfg(test)]
mod tests;
