//! Audio utilities: PCM-to-WAV for instant chapter preview, pure-Rust AAC-LC encoding,
//! and pure-Rust ISO-BMFF (`.m4b`) muxing with `chpl` chapter atoms.

pub mod m4b;
pub mod wav;

pub use m4b::{export_m4b, M4bChapterInput};
pub use wav::{encode_wav_bytes, write_wav_file};
