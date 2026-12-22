use std::slice;

use crate::audio_dsp::{detect_beats_ms, waveform_peaks};
use crate::importer::{extract_alight_share_path, sanitize_zip_entry};
use crate::xml::parse_xml;

#[repr(C)]
pub struct AmRustBuf {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl AmRustBuf {
    fn empty() -> Self {
        Self {
            ptr: std::ptr::null_mut(),
            len: 0,
            cap: 0,
        }
    }

    fn from_vec(mut v: Vec<u8>) -> Self {
        let len = v.len();
        let cap = v.capacity();
        let ptr = v.as_mut_ptr();
        std::mem::forget(v);
        Self { ptr, len, cap }
    }
}

unsafe fn bytes_to_str<'a>(data: *const u8, len: usize) -> Option<&'a str> {
    if data.is_null() || len == 0 {
        return None;
    }
    std::str::from_utf8(slice::from_raw_parts(data, len)).ok()
}

#[no_mangle]
pub unsafe extern "C" fn amrust_parse_xml_bin(
    data: *const u8,
    len: usize,
    max_nodes: usize,
    out_err: *mut AmRustBuf,
) -> AmRustBuf {
    let Some(xml) = bytes_to_str(data, len) else {
        if !out_err.is_null() {
            *out_err = AmRustBuf::from_vec(b"invalid utf-8 xml".to_vec());
        }
        return AmRustBuf::empty();
    };
    let budget = if max_nodes == 0 { usize::MAX } else { max_nodes };
    match parse_xml(xml, budget) {
        Ok(node) => AmRustBuf::from_vec(node.encode_binary()),
        Err(msg) => {
            if !out_err.is_null() {
                *out_err = AmRustBuf::from_vec(msg.into_bytes());
            }
            AmRustBuf::empty()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn amrust_sanitize_zip_entry(data: *const u8, len: usize) -> AmRustBuf {
    let Some(raw) = bytes_to_str(data, len) else {
        return AmRustBuf::empty();
    };
    match sanitize_zip_entry(raw) {
        Some(safe) => AmRustBuf::from_vec(safe.into_bytes()),
        None => AmRustBuf::empty(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn amrust_extract_share_path(data: *const u8, len: usize) -> AmRustBuf {
    let Some(raw) = bytes_to_str(data, len) else {
        return AmRustBuf::empty();
    };
    match extract_alight_share_path(raw) {
        Some(path) => AmRustBuf::from_vec(path.into_bytes()),
        None => AmRustBuf::empty(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn amrust_waveform_peaks(
    samples: *const i16,
    count: usize,
    channels: usize,
    buckets: usize,
) -> AmRustBuf {
    if samples.is_null() || count == 0 || buckets == 0 {
        return AmRustBuf::empty();
    }
    let slice = slice::from_raw_parts(samples, count);
    let peaks = waveform_peaks(slice, channels, buckets);
    let mut bytes = Vec::with_capacity(peaks.len() * 4);
    for p in peaks {
        bytes.extend_from_slice(&p.to_le_bytes());
    }
    AmRustBuf::from_vec(bytes)
}

#[no_mangle]
pub unsafe extern "C" fn amrust_detect_beats_ms(
    samples: *const i16,
    count: usize,
    sample_rate: u32,
    channels: usize,
) -> AmRustBuf {
    if samples.is_null() || count == 0 || sample_rate == 0 {
        return AmRustBuf::empty();
    }
    let slice = slice::from_raw_parts(samples, count);
    let beats = detect_beats_ms(slice, sample_rate, channels);
    let mut bytes = Vec::with_capacity(beats.len() * 4);
    for b in beats {
        bytes.extend_from_slice(&b.to_le_bytes());
    }
    AmRustBuf::from_vec(bytes)
}

#[no_mangle]
pub unsafe extern "C" fn amrust_free_buf(buf: AmRustBuf) {
    if !buf.ptr.is_null() && buf.cap > 0 {
        drop(Vec::from_raw_parts(buf.ptr, buf.len, buf.cap));
    }
}
