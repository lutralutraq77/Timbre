//! Opus with more than two channels, which symphonia's Opus decoder doesn't know.

use opusic_sys as ffi;

/// The longest packet, 120 ms
const LONGEST: usize = 5760;

pub struct Surround {
    decoder: *mut ffi::OpusMSDecoder,
    channels: usize,
    samples: Vec<f32>,
}

// SAFETY: a decoder belongs to one owner at a time, and libopus ties it to no thread
unsafe impl Send for Surround {}
// SAFETY: a shared reference gives no way to the decoder
unsafe impl Sync for Surround {}

impl Drop for Surround {
    fn drop(&mut self) {
        // SAFETY: made by opus_multistream_decoder_create, and destroyed only here
        unsafe { ffi::opus_multistream_decoder_destroy(self.decoder) }
    }
}

impl Surround {
    /// Takes the head of an Opus file. None if this isn't one with three to eight channels.
    pub fn new(head: &[u8]) -> Option<Result<Surround, String>> {
        let channels = *head.get(9).filter(|_| head.starts_with(b"OpusHead"))? as usize;
        // Where left, right, centre, deep and the others are among the channels of an Opus file
        let order: &[usize] = match channels {
            3 => &[0, 2, 1],
            4 => &[0, 1, 2, 3],
            5 => &[0, 2, 1, 3, 4],
            6 => &[0, 2, 1, 5, 3, 4],
            7 => &[0, 2, 1, 6, 3, 4, 5],
            8 => &[0, 2, 1, 7, 5, 6, 3, 4],
            _ => return None,
        };
        let (kind, streams, pairs, places) = (*head.get(18)?, *head.get(19)?, *head.get(20)?, head.get(21..21 + channels)?);
        if kind != 1 {
            return Some(Err("this kind of surround sound isn't known".into()));
        }
        let places: Vec<u8> = order.iter().map(|channel| places[*channel]).collect();
        let mut code = 0;
        // SAFETY: `places` has one entry for each channel, and libopus checks the numbers
        let decoder = unsafe { ffi::opus_multistream_decoder_create(48000, channels as i32, streams as i32, pairs as i32, places.as_ptr(), &mut code) };
        if decoder.is_null() || code != ffi::OPUS_OK {
            return Some(Err("the file is damaged".into()));
        }
        Some(Ok(Surround { decoder, channels, samples: vec![0.0; LONGEST * channels] }))
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn reset(&mut self) {
        // SAFETY: this request takes no value
        unsafe { ffi::opus_multistream_decoder_ctl(self.decoder, ffi::OPUS_RESET_STATE) };
    }

    /// One frame after the other. Nothing if the packet is damaged.
    pub fn decode(&mut self, packet: &[u8]) -> &[f32] {
        // SAFETY: `samples` has room for LONGEST frames of all channels
        let frames = unsafe { ffi::opus_multistream_decode_float(self.decoder, packet.as_ptr(), packet.len() as i32, self.samples.as_mut_ptr(), LONGEST as i32, 0) };
        &self.samples[..frames.max(0) as usize * self.channels]
    }
}
