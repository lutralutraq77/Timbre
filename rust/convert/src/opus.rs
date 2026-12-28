//! Writes Opus in an Ogg file.

use crate::Frame;
use opusic_sys as ffi;
use std::ffi::CStr;
use std::io::Write;

/// Opus always counts like this
pub const RATE: u32 = 48000;
/// 20 ms
const PACKET: usize = 960;
/// As long as libopus says a packet can get
const LONGEST: usize = 4000;

struct Encoder(*mut ffi::OpusEncoder);

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: made by opus_encoder_create, and destroyed only here
        unsafe { ffi::opus_encoder_destroy(self.0) }
    }
}

fn told(code: i32) -> String {
    // SAFETY: libopus has a fixed text for every code
    unsafe { CStr::from_ptr(ffi::opus_strerror(code)) }.to_string_lossy().into_owned()
}

pub struct Opus<W: Write> {
    encoder: Encoder,
    channels: usize,
    /// Frames of silence that the encoder puts before the sound
    before: u64,
    taken: u64,
    packets: u64,
    samples: Vec<f32>,
    ogg: Ogg<W>,
}

impl<W: Write> Opus<W> {
    /// `rate` is what the sound had before, which the file only mentions
    pub fn new(out: W, channels: usize, rate: u32, bits: i32, tags: &[(&str, String)]) -> Result<Opus<W>, String> {
        let mut code = 0;
        // SAFETY: the encoder is only used after the code says that it was made
        let encoder = Encoder(unsafe { ffi::opus_encoder_create(RATE as i32, channels as i32, ffi::OPUS_APPLICATION_AUDIO, &mut code) });
        if code != ffi::OPUS_OK || encoder.0.is_null() {
            return Err(told(code));
        }
        let mut before = 0i32;
        // SAFETY: each request gets the kind of value that libopus wants for it
        let codes = unsafe {
            [
                ffi::opus_encoder_ctl(encoder.0, ffi::OPUS_SET_BITRATE_REQUEST, bits),
                ffi::opus_encoder_ctl(encoder.0, ffi::OPUS_SET_COMPLEXITY_REQUEST, 10i32),
                ffi::opus_encoder_ctl(encoder.0, ffi::OPUS_GET_LOOKAHEAD_REQUEST, &mut before as *mut i32),
            ]
        };
        if let Some(code) = codes.into_iter().find(|code| *code != ffi::OPUS_OK) {
            return Err(told(code));
        }

        let mut ogg = Ogg::new(out);
        let mut head = b"OpusHead\x01".to_vec();
        head.push(channels as u8);
        head.extend((before as u16).to_le_bytes());
        head.extend(rate.to_le_bytes());
        head.extend([0, 0, 0]);
        ogg.packet(&head, 0)?;
        ogg.page(false)?;
        // SAFETY: libopus has a fixed text for this
        let maker = unsafe { CStr::from_ptr(ffi::opus_get_version_string()) };
        let mut comments = b"OpusTags".to_vec();
        let mut text = |text: &[u8]| {
            comments.extend((text.len() as u32).to_le_bytes());
            comments.extend(text);
        };
        text(maker.to_bytes());
        comments.extend((tags.len() as u32).to_le_bytes());
        for (name, value) in tags {
            let tag = format!("{name}={value}");
            comments.extend((tag.len() as u32).to_le_bytes());
            comments.extend(tag.as_bytes());
        }
        ogg.packet(&comments, 0)?;
        ogg.page(false)?;
        Ok(Opus { encoder, channels, before: before as u64, taken: 0, packets: 0, samples: Vec::new(), ogg })
    }

    pub fn push(&mut self, frames: &[Frame]) -> Result<(), String> {
        self.taken += frames.len() as u64;
        self.samples.extend(frames.iter().flat_map(|frame| &frame[..self.channels]));
        let mut done = 0;
        while self.samples.len() - done >= PACKET * self.channels {
            self.encode(done, u64::MAX)?;
            done += PACKET * self.channels;
        }
        self.samples.drain(..done);
        Ok(())
    }

    fn encode(&mut self, start: usize, end: u64) -> Result<(), String> {
        let samples = &self.samples[start..start + PACKET * self.channels];
        let mut packet = [0; LONGEST];
        // SAFETY: `samples` holds PACKET frames of all channels, and the packet's length is passed along
        let length = unsafe { ffi::opus_encode_float(self.encoder.0, samples.as_ptr(), PACKET as i32, packet.as_mut_ptr(), LONGEST as i32) };
        if length < 0 {
            return Err(told(length));
        }
        self.packets += 1;
        // The last packet says where the sound really ends
        self.ogg.packet(&packet[..length as usize], (self.packets * PACKET as u64).min(end))
    }

    pub fn finish(mut self) -> Result<W, String> {
        let end = self.before + self.taken;
        while self.packets * (PACKET as u64) < end {
            self.samples.resize(PACKET * self.channels, 0.0);
            self.encode(0, end)?;
            self.samples.clear();
        }
        self.ogg.page(true)?;
        Ok(self.ogg.out)
    }
}

/// Puts packets into the pages of an Ogg file.
struct Ogg<W: Write> {
    out: W,
    pages: u32,
    /// Lengths of the pieces on this page
    pieces: Vec<u8>,
    content: Vec<u8>,
    /// Frames up to the end of the last packet that ends on this page
    until: Option<u64>,
    /// The page starts in the middle of a packet
    goes_on: bool,
}

impl<W: Write> Ogg<W> {
    fn new(out: W) -> Ogg<W> {
        Ogg { out, pages: 0, pieces: Vec::new(), content: Vec::new(), until: None, goes_on: false }
    }

    fn packet(&mut self, packet: &[u8], until: u64) -> Result<(), String> {
        // About a second on each page, and always something left for the last one
        if self.pages > 1 && self.pieces.len() + packet.len() / 255 + 1 > 120 {
            self.page(false)?;
        }
        // A packet ends with a piece shorter than 255, even if that is empty
        for start in (0..=packet.len()).step_by(255) {
            if self.pieces.len() == 255 {
                self.page(false)?;
                self.goes_on = true;
            }
            let piece = &packet[start..packet.len().min(start + 255)];
            self.pieces.push(piece.len() as u8);
            self.content.extend(piece);
        }
        self.until = Some(until);
        Ok(())
    }

    fn page(&mut self, last: bool) -> Result<(), String> {
        let kind = self.goes_on as u8 | ((self.pages == 0) as u8) << 1 | (last as u8) << 2;
        let mut page = b"OggS\0".to_vec();
        page.push(kind);
        page.extend(self.until.unwrap_or(u64::MAX).to_le_bytes());
        page.extend(1u32.to_le_bytes());
        page.extend(self.pages.to_le_bytes());
        page.extend([0; 4]);
        page.push(self.pieces.len() as u8);
        page.append(&mut self.pieces);
        page.append(&mut self.content);
        let sum = checksum(&page);
        page[22..26].copy_from_slice(&sum.to_le_bytes());
        self.pages += 1;
        self.until = None;
        self.goes_on = false;
        self.out.write_all(&page).map_err(|e| e.to_string())
    }
}

/// The checksum of an Ogg page, which isn't the one that ZIP uses
fn checksum(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut n = 0;
        while n < 256 {
            let mut sum = (n as u32) << 24;
            let mut bit = 0;
            while bit < 8 {
                sum = if sum >> 31 == 1 { sum << 1 ^ 0x04c1_1db7 } else { sum << 1 };
                bit += 1;
            }
            table[n] = sum;
            n += 1;
        }
        table
    };
    bytes.iter().fold(0, |sum, byte| sum << 8 ^ TABLE[(sum >> 24) as usize ^ *byte as usize])
}
