//! AAC sound saved on its own as an `.aac` file (ADTS): each access unit behind its own 7-byte header, as ffmpeg's
//! `-c copy -f adts` writes it. Nothing is re-encoded. A sound ADTS can't describe (an object type past AAC LTP, a
//! channel layout given by a program config element, a rate with no index) is refused, and the caller keeps it in MP4.

use super::JoinError;
use super::{Spool, Track};
use std::io::Write;
use std::path::Path;

/// What every ADTS header of a sound says: its profile (the object type less one), rate index and channel layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    profile: u8,
    rate: u8,
    channels: u8,
}

/// The 13 bits a frame's length has, header included.
const MOST: usize = (1 << 13) - 1;

/// The rates ADTS has an index for (ISO 14496-3, 1.6.3.4), in index order.
const RATES: [u32; 13] = [96_000, 88_200, 64_000, 48_000, 44_100, 32_000, 24_000, 22_050, 16_000, 12_000, 11_025, 8_000, 7_350];

/// Reads bits from the front of an AudioSpecificConfig.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: usize) -> Option<u32> {
        let mut v = 0u32;
        for _ in 0..n {
            let byte = *self.data.get(self.at / 8)?;
            v = (v << 1) | u32::from((byte >> (7 - self.at % 8)) & 1);
            self.at += 1;
        }
        Some(v)
    }

    /// An object type: five bits, or 31 and six more (32 and up).
    fn object(&mut self) -> Option<u32> {
        match self.take(5)? {
            31 => Some(32 + self.take(6)?),
            o => Some(o),
        }
    }

    /// A rate index, or a rate given in full (index 15) turned back into its index.
    fn rate(&mut self) -> Option<u8> {
        match self.take(4)? {
            15 => {
                let rate = self.take(24)?;
                RATES.iter().position(|&r| r == rate).map(|i| i as u8)
            }
            i if (i as usize) < RATES.len() => Some(i as u8),
            _ => None,
        }
    }
}

impl Header {
    /// From an AudioSpecificConfig. HE-AAC (v1 and v2) signalled in it (object type 5 or 29) is written as its core
    /// AAC at the core's rate, the extension left for the decoder to find in the sound, as ffmpeg does. `None` when
    /// ADTS can't say what the config does.
    pub fn from_config(config: &[u8]) -> Option<Header> {
        let mut bits = Bits { data: config, at: 0 };
        let mut object = bits.object()?;
        let rate = bits.rate()?;
        let channels = bits.take(4)? as u8;
        if object == 5 || object == 29 {
            bits.rate()?;
            object = bits.object()?;
        }
        // AAC Main, LC, SSR and LTP: the four a 2-bit profile can name. Channel layout 0 needs a program config
        // element, which these headers don't carry; 8 and up aren't defined for ADTS.
        if !(1..=4).contains(&object) || !(1..=7).contains(&channels) {
            return None;
        }
        Some(Header { profile: (object - 1) as u8, rate, channels })
    }

    /// The 7 bytes in front of an access unit of `size` bytes: no CRC, the buffer fullness left open (0x7FF).
    pub fn bytes(&self, size: usize) -> Option<[u8; 7]> {
        let len = size.checked_add(7).filter(|&l| l <= MOST)?;
        Some([
            0xFF,
            0xF1, // MPEG-4, layer 0, no CRC
            (self.profile << 6) | (self.rate << 2) | (self.channels >> 2),
            ((self.channels & 3) << 6) | (len >> 11) as u8,
            (len >> 3) as u8,
            ((len & 7) << 5) as u8 | 0x1F,
            0xFC,
        ])
    }
}

/// The AudioSpecificConfig of a track whose sound is AAC, `None` for any other.
pub fn config(track: &Track) -> Option<Vec<u8>> {
    super::mkv::aac_config(&track.entry)
}

/// Writes `track`'s AAC sound to `path` as ADTS. `Err(Unsupported)` when ADTS can't hold it; nothing is left at
/// `path` then, so the caller can write it as MP4 instead.
pub fn write(path: &Path, track: &Track, spool: &mut Spool) -> Result<(), JoinError> {
    let unsupported = || JoinError::Unsupported("ADTS can't describe this sound".into());
    let header = config(track).as_deref().and_then(Header::from_config).ok_or_else(unsupported)?;
    if track.samples.iter().any(|s| header.bytes(s.size as usize).is_none()) {
        return Err(unsupported());
    }
    let written = (|| -> Result<(), JoinError> {
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut buf = Vec::new();
        for sample in &track.samples {
            buf.clear();
            spool.read(sample.offset, sample.size, &mut buf)?;
            out.write_all(&header.bytes(buf.len()).ok_or_else(unsupported)?)?;
            out.write_all(&buf)?;
        }
        out.flush()?;
        Ok(())
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(path);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aac_lc_at_44_1_khz_in_stereo() {
        // 0x12 0x10: object type 2 (LC), rate index 4 (44.1 kHz), two channels.
        let h = Header::from_config(&[0x12, 0x10]).unwrap();
        assert_eq!(h, Header { profile: 1, rate: 4, channels: 2 });
        // ffmpeg's header for a 371-byte unit of that sound (378 with the header).
        assert_eq!(h.bytes(371).unwrap(), [0xFF, 0xF1, 0x50, 0x80, 0x2F, 0x5F, 0xFC]);
    }

    #[test]
    fn a_long_frames_length_spans_three_bytes() {
        // 3000 bytes and the header: 3007 = 0b1_0111_0111_111, its top bits in the fourth byte, its last three in the sixth.
        let h = Header::from_config(&[0x12, 0x10]).unwrap();
        assert_eq!(h.bytes(3000).unwrap(), [0xFF, 0xF1, 0x50, 0x81, 0x77, 0xFF, 0xFC]);
    }

    #[test]
    fn he_aac_is_written_as_its_core_aac() {
        // Object type 5 (SBR) at 24 kHz, stereo; the extension at 48 kHz; the core object type 2 (LC).
        let h = Header::from_config(&[0x2B, 0x11, 0x88, 0x00]).unwrap();
        assert_eq!(h, Header { profile: 1, rate: 6, channels: 2 }, "LC at the core's 24 kHz");
        // HE-AAC v2 (object type 29, PS) the same way.
        let h = Header::from_config(&[0xEB, 0x09, 0x88, 0x00]).unwrap();
        assert_eq!(h, Header { profile: 1, rate: 6, channels: 1 });
    }

    #[test]
    fn a_rate_given_in_full_is_found_by_its_index() {
        // Object type 2, index 15, then 48000 in 24 bits, then mono.
        let bits: u64 = (2 << 35) | (15 << 31) | (48_000 << 7) | (1 << 3);
        let config = &bits.to_be_bytes()[3..];
        assert_eq!(Header::from_config(config), Some(Header { profile: 1, rate: 3, channels: 1 }));
        // A rate ADTS has no index for.
        let bits: u64 = (2 << 35) | (15 << 31) | (44_000 << 7) | (1 << 3);
        assert_eq!(Header::from_config(&bits.to_be_bytes()[3..]), None);
    }

    #[test]
    fn what_adts_cant_say_is_refused() {
        assert_eq!(Header::from_config(&[0x12, 0x00]), None, "channel layout 0: a program config element");
        assert_eq!(Header::from_config(&[0x2A, 0x10]), None, "object type 5 with nothing after it");
        assert_eq!(Header::from_config(&[0x3A, 0x10]), None, "object type 7 (TwinVQ)");
        assert_eq!(Header::from_config(&[0xF8, 0xE0, 0x80]), None, "object type 39 (ER AAC ELD)");
        assert_eq!(Header::from_config(&[0x16, 0x90]), None, "rate index 13 has no rate");
        assert_eq!(Header::from_config(&[]), None);
        let h = Header::from_config(&[0x12, 0x10]).unwrap();
        assert!(h.bytes(8184).is_some() && h.bytes(8185).is_none(), "a frame past 8191 bytes, its length's 13 bits");
    }
}
