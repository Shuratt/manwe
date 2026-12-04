use crate::tts::PcmAudio;
use crate::Result;
use std::path::Path;

/// Encodes mono `f32` PCM audio into a standard 16-bit PCM WAV byte buffer.
pub fn encode_wav_bytes(audio: &PcmAudio) -> Vec<u8> {
    let num_samples = audio.samples.len() as u32;
    let data_bytes = num_samples * 2;
    let riff_size = 36 + data_bytes;

    let mut buf = Vec::with_capacity((44 + data_bytes) as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");

    // fmt chunk
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Linear PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // Mono
    buf.extend_from_slice(&audio.sample_rate.to_le_bytes());
    buf.extend_from_slice(&(audio.sample_rate * 2).to_le_bytes()); // byte rate
    buf.extend_from_slice(&2u16.to_le_bytes()); // block align
    buf.extend_from_slice(&16u16.to_le_bytes()); // bits per sample

    // data chunk
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &sample in &audio.samples {
        let clamped = sample.clamp(-1.0, 1.0);
        let pcm_i16 = (clamped * i16::MAX as f32) as i16;
        buf.extend_from_slice(&pcm_i16.to_le_bytes());
    }

    buf
}

/// Writes a `PcmAudio` buffer to a `.wav` file on disk.
pub fn write_wav_file(path: &Path, audio: &PcmAudio) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = encode_wav_bytes(audio);
    std::fs::write(path, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_wav_header_and_payload() {
        let pcm = PcmAudio {
            sample_rate: 24_000,
            samples: vec![0.0, 0.5, -0.5, 1.0],
        };
        let wav = encode_wav_bytes(&pcm);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + 8);
    }
}
