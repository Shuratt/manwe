//! Pure-Rust AAC-LC encoder (`soundkit-aac`, MIT) + ISO-BMFF (`.m4b`) muxer with `chpl` chapters.

use crate::tts::PcmAudio;
use crate::{ManweError, Result};
use soundkit_aac::{AacLcEncoder, AacLcEncoderConfig};
use std::path::Path;

/// Input chapter for `.m4b` audiobook packaging.
#[derive(Debug, Clone)]
pub struct M4bChapterInput {
    pub title: String,
    pub audio: PcmAudio,
}

/// Exports chapters as a single navigable `.m4b` audiobook with AAC-LC audio and `chpl` chapter atoms.
pub fn export_m4b(
    output_path: &Path,
    book_title: &str,
    author: Option<&str>,
    chapters: &[M4bChapterInput],
) -> Result<()> {
    if chapters.is_empty() {
        return Err(ManweError::AudioError(
            "Cannot export .m4b with zero chapters".to_string(),
        ));
    }

    let sample_rate = chapters[0].audio.sample_rate;
    let config = AacLcEncoderConfig::new(sample_rate, 1, 96_000)
        .map_err(|e| ManweError::AudioError(format!("AAC config error: {e}")))?;
    let mut encoder = AacLcEncoder::new(config)
        .map_err(|e| ManweError::AudioError(format!("AAC encoder init error: {e}")))?;

    let mut raw_frames: Vec<Vec<u8>> = Vec::new();
    let mut chapter_timestamps_100ns: Vec<(u64, String)> = Vec::with_capacity(chapters.len());
    let mut total_samples: u64 = 0;

    for ch in chapters {
        if ch.audio.sample_rate != sample_rate {
            return Err(ManweError::AudioError(format!(
                "Mismatched chapter sample rate: expected {sample_rate}, got {}",
                ch.audio.sample_rate
            )));
        }
        let start_100ns = (total_samples * 10_000_000) / sample_rate as u64;
        chapter_timestamps_100ns.push((start_100ns, ch.title.clone()));

        let mut i16_buf: Vec<i16> = ch
            .audio
            .samples
            .iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
            .collect();

        total_samples += i16_buf.len() as u64;

        // Pad chapter tail to 1024-sample AAC frame boundary
        let rem = i16_buf.len() % 1024;
        if rem != 0 {
            i16_buf.resize(i16_buf.len() + (1024 - rem), 0);
        }

        for chunk in i16_buf.chunks_exact(1024) {
            if let Some(frame) = encoder
                .push_frame_i16_raw(chunk)
                .map_err(|e| ManweError::AudioError(format!("AAC encode error: {e}")))?
            {
                raw_frames.push(frame);
            }
        }
    }

    let flushed = encoder
        .flush_raw()
        .map_err(|e| ManweError::AudioError(format!("AAC flush error: {e}")))?;
    raw_frames.extend(flushed);

    if raw_frames.is_empty() {
        return Err(ManweError::AudioError(
            "AAC encoder produced zero frames".to_string(),
        ));
    }

    let m4b_bytes = build_m4b_container(
        sample_rate,
        total_samples,
        book_title,
        author,
        &chapter_timestamps_100ns,
        &raw_frames,
    )?;

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(output_path, m4b_bytes)?;
    Ok(())
}

fn build_m4b_container(
    sample_rate: u32,
    total_samples: u64,
    title: &str,
    author: Option<&str>,
    chapters: &[(u64, String)],
    frames: &[Vec<u8>],
) -> Result<Vec<u8>> {
    let ftyp = make_ftyp();
    let mdat_payload_len: usize = frames.iter().map(|f| f.len()).sum();

    // Build moov with placeholder stco=0 first to measure exact moov size
    let moov_placeholder = make_moov(
        sample_rate,
        total_samples,
        title,
        author,
        chapters,
        frames,
        0,
    );
    let mdat_data_offset = (ftyp.len() + moov_placeholder.len() + 8) as u32;

    let moov = make_moov(
        sample_rate,
        total_samples,
        title,
        author,
        chapters,
        frames,
        mdat_data_offset,
    );

    let mut out = Vec::with_capacity(ftyp.len() + moov.len() + 8 + mdat_payload_len);
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&moov);
    write_box_header(&mut out, b"mdat", (8 + mdat_payload_len) as u32);
    for frame in frames {
        out.extend_from_slice(frame);
    }
    Ok(out)
}

fn wrap_box(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + payload.len());
    write_box_header(&mut b, tag, (8 + payload.len()) as u32);
    b.extend_from_slice(payload);
    b
}

fn write_box_header(buf: &mut Vec<u8>, tag: &[u8; 4], size: u32) {
    buf.extend_from_slice(&size.to_be_bytes());
    buf.extend_from_slice(tag);
}

fn make_ftyp() -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(b"M4B "); // major brand
    p.extend_from_slice(&0u32.to_be_bytes()); // minor version
    p.extend_from_slice(b"M4B ");
    p.extend_from_slice(b"mp42");
    p.extend_from_slice(b"isom");
    wrap_box(b"ftyp", &p)
}

fn make_moov(
    sample_rate: u32,
    total_samples: u64,
    title: &str,
    author: Option<&str>,
    chapters: &[(u64, String)],
    frames: &[Vec<u8>],
    mdat_data_offset: u32,
) -> Vec<u8> {
    let duration_units = total_samples as u32;
    let mvhd = make_mvhd(sample_rate, duration_units);
    let trak = make_trak(sample_rate, duration_units, frames, mdat_data_offset);
    let udta = make_udta(title, author, chapters);

    let mut p = Vec::new();
    p.extend_from_slice(&mvhd);
    p.extend_from_slice(&trak);
    p.extend_from_slice(&udta);
    wrap_box(b"moov", &p)
}

fn make_mvhd(timescale: u32, duration: u32) -> Vec<u8> {
    let mut p = Vec::with_capacity(100);
    p.extend_from_slice(&[0u8; 4]); // version 0, flags 0
    p.extend_from_slice(&0u32.to_be_bytes()); // creation_time
    p.extend_from_slice(&0u32.to_be_bytes()); // modification_time
    p.extend_from_slice(&timescale.to_be_bytes());
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&0x0001_0000u32.to_be_bytes()); // rate 1.0
    p.extend_from_slice(&0x0100u16.to_be_bytes()); // volume 1.0
    p.extend_from_slice(&[0u8; 10]); // reserved
    // Unity matrix (9 * u32)
    for v in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
        p.extend_from_slice(&v.to_be_bytes());
    }
    p.extend_from_slice(&[0u8; 24]); // pre_defined
    p.extend_from_slice(&2u32.to_be_bytes()); // next_track_ID
    wrap_box(b"mvhd", &p)
}

fn make_trak(
    sample_rate: u32,
    duration: u32,
    frames: &[Vec<u8>],
    mdat_data_offset: u32,
) -> Vec<u8> {
    let tkhd = make_tkhd(duration);
    let mdia = make_mdia(sample_rate, duration, frames, mdat_data_offset);
    let mut p = Vec::new();
    p.extend_from_slice(&tkhd);
    p.extend_from_slice(&mdia);
    wrap_box(b"trak", &p)
}

fn make_tkhd(duration: u32) -> Vec<u8> {
    let mut p = Vec::with_capacity(84);
    p.extend_from_slice(&[0, 0, 0, 1]); // version 0, flags=1 (track enabled)
    p.extend_from_slice(&0u32.to_be_bytes());
    p.extend_from_slice(&0u32.to_be_bytes());
    p.extend_from_slice(&1u32.to_be_bytes()); // track_ID
    p.extend_from_slice(&0u32.to_be_bytes());
    p.extend_from_slice(&duration.to_be_bytes());
    p.extend_from_slice(&[0u8; 8]);
    p.extend_from_slice(&0u16.to_be_bytes()); // layer
    p.extend_from_slice(&0u16.to_be_bytes()); // alternate_group
    p.extend_from_slice(&0x0100u16.to_be_bytes()); // volume 1.0
    p.extend_from_slice(&0u16.to_be_bytes());
    for v in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
        p.extend_from_slice(&v.to_be_bytes());
    }
    p.extend_from_slice(&0u32.to_be_bytes()); // width
    p.extend_from_slice(&0u32.to_be_bytes()); // height
    wrap_box(b"tkhd", &p)
}

fn make_mdia(
    sample_rate: u32,
    duration: u32,
    frames: &[Vec<u8>],
    mdat_data_offset: u32,
) -> Vec<u8> {
    let mut mdhd_p = Vec::new();
    mdhd_p.extend_from_slice(&[0u8; 4]);
    mdhd_p.extend_from_slice(&0u32.to_be_bytes());
    mdhd_p.extend_from_slice(&0u32.to_be_bytes());
    mdhd_p.extend_from_slice(&sample_rate.to_be_bytes());
    mdhd_p.extend_from_slice(&duration.to_be_bytes());
    mdhd_p.extend_from_slice(&0x55C4u16.to_be_bytes()); // lang 'und'
    mdhd_p.extend_from_slice(&0u16.to_be_bytes());
    let mdhd = wrap_box(b"mdhd", &mdhd_p);

    let mut hdlr_p = Vec::new();
    hdlr_p.extend_from_slice(&[0u8; 8]);
    hdlr_p.extend_from_slice(b"soun");
    hdlr_p.extend_from_slice(&[0u8; 12]);
    hdlr_p.extend_from_slice(b"SoundHandler\0");
    let hdlr = wrap_box(b"hdlr", &hdlr_p);

    let minf = make_minf(sample_rate, frames, mdat_data_offset);

    let mut p = Vec::new();
    p.extend_from_slice(&mdhd);
    p.extend_from_slice(&hdlr);
    p.extend_from_slice(&minf);
    wrap_box(b"mdia", &p)
}

fn make_minf(sample_rate: u32, frames: &[Vec<u8>], mdat_data_offset: u32) -> Vec<u8> {
    let smhd = wrap_box(b"smhd", &[0u8; 8]);

    let mut url_p = Vec::new();
    url_p.extend_from_slice(&[0, 0, 0, 1]); // self-contained
    let url = wrap_box(b"url ", &url_p);
    let mut dref_p = Vec::new();
    dref_p.extend_from_slice(&[0u8; 4]);
    dref_p.extend_from_slice(&1u32.to_be_bytes());
    dref_p.extend_from_slice(&url);
    let dref = wrap_box(b"dref", &dref_p);
    let dinf = wrap_box(b"dinf", &dref);

    let stbl = make_stbl(sample_rate, frames, mdat_data_offset);

    let mut p = Vec::new();
    p.extend_from_slice(&smhd);
    p.extend_from_slice(&dinf);
    p.extend_from_slice(&stbl);
    wrap_box(b"minf", &p)
}

fn make_stbl(sample_rate: u32, frames: &[Vec<u8>], mdat_data_offset: u32) -> Vec<u8> {
    let asc = audio_specific_config(sample_rate, 1);
    let esds = make_esds(&asc);

    let mut mp4a_p = Vec::new();
    mp4a_p.extend_from_slice(&[0u8; 6]); // reserved
    mp4a_p.extend_from_slice(&1u16.to_be_bytes()); // data_reference_index
    mp4a_p.extend_from_slice(&[0u8; 8]); // reserved
    mp4a_p.extend_from_slice(&1u16.to_be_bytes()); // channelcount = 1
    mp4a_p.extend_from_slice(&16u16.to_be_bytes()); // samplesize = 16
    mp4a_p.extend_from_slice(&[0u8; 4]); // pre_defined + reserved
    mp4a_p.extend_from_slice(&(sample_rate << 16).to_be_bytes()); // 16.16 fixed-point
    mp4a_p.extend_from_slice(&esds);
    let mp4a = wrap_box(b"mp4a", &mp4a_p);

    let mut stsd_p = Vec::new();
    stsd_p.extend_from_slice(&[0u8; 4]);
    stsd_p.extend_from_slice(&1u32.to_be_bytes());
    stsd_p.extend_from_slice(&mp4a);
    let stsd = wrap_box(b"stsd", &stsd_p);

    // stts: all frames have 1024 samples
    let mut stts_p = Vec::new();
    stts_p.extend_from_slice(&[0u8; 4]);
    stts_p.extend_from_slice(&1u32.to_be_bytes());
    stts_p.extend_from_slice(&(frames.len() as u32).to_be_bytes());
    stts_p.extend_from_slice(&1024u32.to_be_bytes());
    let stts = wrap_box(b"stts", &stts_p);

    // stsc: 1 chunk containing all frames
    let mut stsc_p = Vec::new();
    stsc_p.extend_from_slice(&[0u8; 4]);
    stsc_p.extend_from_slice(&1u32.to_be_bytes());
    stsc_p.extend_from_slice(&1u32.to_be_bytes()); // first_chunk
    stsc_p.extend_from_slice(&(frames.len() as u32).to_be_bytes()); // samples_per_chunk
    stsc_p.extend_from_slice(&1u32.to_be_bytes()); // sample_description_index
    let stsc = wrap_box(b"stsc", &stsc_p);

    // stsz: exact byte size per frame
    let mut stsz_p = Vec::new();
    stsz_p.extend_from_slice(&[0u8; 4]);
    stsz_p.extend_from_slice(&0u32.to_be_bytes()); // variable sample size
    stsz_p.extend_from_slice(&(frames.len() as u32).to_be_bytes());
    for frame in frames {
        stsz_p.extend_from_slice(&(frame.len() as u32).to_be_bytes());
    }
    let stsz = wrap_box(b"stsz", &stsz_p);

    // stco: 1 chunk offset pointing to mdat payload
    let mut stco_p = Vec::new();
    stco_p.extend_from_slice(&[0u8; 4]);
    stco_p.extend_from_slice(&1u32.to_be_bytes());
    stco_p.extend_from_slice(&mdat_data_offset.to_be_bytes());
    let stco = wrap_box(b"stco", &stco_p);

    let mut p = Vec::new();
    p.extend_from_slice(&stsd);
    p.extend_from_slice(&stts);
    p.extend_from_slice(&stsc);
    p.extend_from_slice(&stsz);
    p.extend_from_slice(&stco);
    wrap_box(b"stbl", &p)
}

fn audio_specific_config(sample_rate: u32, channels: u8) -> [u8; 2] {
    let freq_idx: u8 = match sample_rate {
        96_000 => 0,
        88_200 => 1,
        64_000 => 2,
        48_000 => 3,
        44_100 => 4,
        32_000 => 5,
        24_000 => 6,
        22_050 => 7,
        16_000 => 8,
        12_000 => 9,
        11_025 => 10,
        8_000 => 11,
        _ => 6, // 24000 Hz default for Kokoro-82M
    };
    let object_type: u8 = 2; // AAC-LC
    let b0 = (object_type << 3) | (freq_idx >> 1);
    let b1 = ((freq_idx & 1) << 7) | ((channels & 0x0F) << 3);
    [b0, b1]
}

fn make_esds(asc: &[u8; 2]) -> Vec<u8> {
    let mut p = Vec::new();
    p.extend_from_slice(&[0u8; 4]); // version/flags
    // ES_Descriptor (tag 0x03)
    p.push(0x03);
    p.push(23 + asc.len() as u8);
    p.extend_from_slice(&1u16.to_be_bytes()); // ES_ID
    p.push(0x00); // flags
    // DecoderConfigDescriptor (tag 0x04)
    p.push(0x04);
    p.push(15 + asc.len() as u8);
    p.push(0x40); // Audio ISO/IEC 14496-3
    p.push(0x15); // AudioStream
    p.extend_from_slice(&[0u8; 3]); // bufferSizeDB
    p.extend_from_slice(&96_000u32.to_be_bytes()); // maxBitrate
    p.extend_from_slice(&96_000u32.to_be_bytes()); // avgBitrate
    // DecoderSpecificInfo (tag 0x05)
    p.push(0x05);
    p.push(asc.len() as u8);
    p.extend_from_slice(asc);
    // SLConfigDescriptor (tag 0x06)
    p.push(0x06);
    p.push(1);
    p.push(0x02);
    wrap_box(b"esds", &p)
}

fn make_udta(title: &str, author: Option<&str>, chapters: &[(u64, String)]) -> Vec<u8> {
    let mut chpl_p = Vec::new();
    chpl_p.extend_from_slice(&[1, 0, 0, 0]); // version=1, flags=0
    chpl_p.push(0); // reserved
    chpl_p.extend_from_slice(&(chapters.len() as u32).to_be_bytes());
    for (ts_100ns, ch_title) in chapters {
        chpl_p.extend_from_slice(&ts_100ns.to_be_bytes());
        let title_bytes = ch_title.as_bytes();
        let len = title_bytes.len().min(255);
        chpl_p.push(len as u8);
        chpl_p.extend_from_slice(&title_bytes[..len]);
    }
    let chpl = wrap_box(b"chpl", &chpl_p);

    // Minimal iTunes meta/ilst with title & author
    let mut ilst_p = Vec::new();
    ilst_p.extend_from_slice(&make_itunes_tag(b"\xa9nam", title));
    if let Some(auth) = author {
        ilst_p.extend_from_slice(&make_itunes_tag(b"\xa9ART", auth));
    }
    let ilst = wrap_box(b"ilst", &ilst_p);

    let mut meta_hdlr_p = Vec::new();
    meta_hdlr_p.extend_from_slice(&[0u8; 8]);
    meta_hdlr_p.extend_from_slice(b"mdir");
    meta_hdlr_p.extend_from_slice(b"appl");
    meta_hdlr_p.extend_from_slice(&[0u8; 9]);
    let meta_hdlr = wrap_box(b"hdlr", &meta_hdlr_p);

    let mut meta_p = Vec::new();
    meta_p.extend_from_slice(&[0u8; 4]);
    meta_p.extend_from_slice(&meta_hdlr);
    meta_p.extend_from_slice(&ilst);
    let meta = wrap_box(b"meta", &meta_p);

    let mut udta_p = Vec::new();
    udta_p.extend_from_slice(&meta);
    udta_p.extend_from_slice(&chpl);
    wrap_box(b"udta", &udta_p)
}

fn make_itunes_tag(tag: &[u8; 4], value: &str) -> Vec<u8> {
    let mut data_p = Vec::new();
    data_p.extend_from_slice(&1u32.to_be_bytes()); // UTF-8
    data_p.extend_from_slice(&0u32.to_be_bytes());
    data_p.extend_from_slice(value.as_bytes());
    let data = wrap_box(b"data", &data_p);
    wrap_box(tag, &data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find_top_level_boxes(bytes: &[u8]) -> Vec<[u8; 4]> {
        let mut boxes = Vec::new();
        let mut pos = 0usize;
        while pos + 8 <= bytes.len() {
            let size = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
            let tag: [u8; 4] = bytes[pos + 4..pos + 8].try_into().unwrap();
            boxes.push(tag);
            if size < 8 {
                break;
            }
            pos += size;
        }
        boxes
    }

    #[test]
    fn exports_valid_multi_chapter_m4b_with_chpl() {
        let sr = 24_000;
        let tone = |freq: f32, secs: f32| -> PcmAudio {
            let n = (sr as f32 * secs) as usize;
            let samples = (0..n)
                .map(|i| 0.2 * (2.0 * std::f32::consts::PI * freq * (i as f32 / sr as f32)).sin())
                .collect();
            PcmAudio {
                sample_rate: sr,
                samples,
            }
        };

        let chapters = vec![
            M4bChapterInput {
                title: "Capitolo 1".to_string(),
                audio: tone(220.0, 0.5),
            },
            M4bChapterInput {
                title: "Capitolo 2".to_string(),
                audio: tone(440.0, 0.5),
            },
        ];

        let out_path = std::env::temp_dir().join("manwe_test_book.m4b");
        export_m4b(&out_path, "Libro Test", Some("Autore"), &chapters).unwrap();

        let bytes = std::fs::read(&out_path).unwrap();
        let _ = std::fs::remove_file(&out_path);

        let top_boxes = find_top_level_boxes(&bytes);
        assert_eq!(top_boxes, vec![*b"ftyp", *b"moov", *b"mdat"]);
        assert!(bytes.windows(4).any(|w| w == b"M4B "));
        assert!(bytes.windows(4).any(|w| w == b"chpl"));
        assert!(bytes.windows(b"Capitolo 1".len()).any(|w| w == b"Capitolo 1"));
        assert!(bytes.windows(b"Capitolo 2".len()).any(|w| w == b"Capitolo 2"));
    }
}
