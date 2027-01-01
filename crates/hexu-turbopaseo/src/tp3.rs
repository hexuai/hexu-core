//! Local TurboPaseo stream headers, independent of socket I/O.
use std::io::{Error, ErrorKind, Result};

pub const MAX_FRAME_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Text = 1,
    Binary = 2,
    RawBinary = 3,
    Close = 4,
}

pub fn encode(kind: Kind, len: usize) -> Result<[u8; 5]> {
    if len > MAX_FRAME_BYTES {
        return Err(Error::new(ErrorKind::InvalidInput, "oversized TP3 frame"));
    }
    let [a, b, c, d] = (len as u32).to_le_bytes();
    Ok([kind as u8, a, b, c, d])
}

/// Validate before allocating the payload buffer.
pub fn decode([tag, a, b, c, d]: [u8; 5]) -> Result<(Kind, usize)> {
    let kind = match tag {
        1 => Kind::Text,
        2 => Kind::Binary,
        3 => Kind::RawBinary,
        4 => Kind::Close,
        _ => return Err(Error::new(ErrorKind::InvalidData, "unknown TP3 frame kind")),
    };
    let len = u32::from_le_bytes([a, b, c, d]) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(Error::new(ErrorKind::InvalidData, "oversized TP3 frame"));
    }
    Ok((kind, len))
}
