//! Pictures of a report: a PNG's size from its header, and its pixels within limits.

use std::io::{self, Cursor};
use std::{error, fmt};

use png::{BitDepth, ColorType, Decoder, DecodingError, Limits, Transformations};

use crate::limits::{PNG_BYTES_MAX, PNG_PIXELS_MAX};

/// The signature of a PNG file, then the length and name of its first chunk, always `IHDR`.
const START: [u8; 16] = *b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR";

/// Bytes of the signature alone.
const SIGNATURE_BYTES: usize = 8;

/// Bytes of a chunk's checksum, after its data.
const CHECKSUM_BYTES: usize = 4;

/// The last chunk, which has no data.
const END: [u8; 4] = *b"IEND";

/// The chunks that make the pixels; [`END`] follows them.
const PIXEL_CHUNKS: [[u8; 4]; 4] = [*b"IHDR", *b"PLTE", *b"tRNS", *b"IDAT"];

/// Most bytes the decoder may take for itself: a few rows of the widest picture at 16 bits a channel.
const DECODER_BYTES_MAX: usize = 64 << 20;

/// A picture's size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Pixels across.
    pub width: u32,
    /// Pixels down.
    pub height: u32,
}

/// A picture's pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    /// Its size.
    pub size: Size,
    /// Red, green, blue and alpha of each pixel, row by row, alpha not multiplied in.
    pub pixels: Vec<u8>,
}

/// Why a picture is refused.
#[derive(Debug)]
pub enum PngError {
    /// The file is longer than [`PNG_BYTES_MAX`].
    Bytes {
        /// Its bytes.
        bytes: usize,
    },
    /// The file does not start as a PNG does.
    NotPng,
    /// The picture has no pixel, or more than [`PNG_PIXELS_MAX`].
    Pixels(Size),
    /// The file has a chunk that is no part of the pixels, as a text or a place. Only when a report is written.
    Chunk {
        /// The chunk's name.
        name: [u8; 4],
    },
    /// The file goes on after its end. Only when a report is written.
    AfterEnd {
        /// The bytes there.
        bytes: usize,
    },
    /// The file is broken.
    Broken(DecodingError),
}

/// The size of the PNG in `bytes`, from its first 24 bytes, if both limits hold. Decodes nothing.
pub fn size(bytes: &[u8]) -> Result<Size, PngError> {
    if bytes.len() > PNG_BYTES_MAX {
        return Err(PngError::Bytes { bytes: bytes.len() });
    }
    let side = |rest: &[u8]| rest.first_chunk().copied().map(u32::from_be_bytes);
    let sides = bytes
        .strip_prefix(&START)
        .and_then(|rest| Some((side(rest)?, side(rest.get(4..)?)?)));
    let Some((width, height)) = sides else {
        return Err(PngError::NotPng);
    };
    let size = Size { width, height };
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > PNG_PIXELS_MAX {
        return Err(PngError::Pixels(size));
    }
    Ok(size)
}

/// Refuses a PNG with anything in it that no window shows: other chunks than the pixels', bytes after the end.
///
/// For the writer, after [`size`]. A chunk that is cut off is refused too.
pub(crate) fn only_pixels(bytes: &[u8]) -> Result<(), PngError> {
    let cut = || PngError::Broken(DecodingError::IoError(io::ErrorKind::UnexpectedEof.into()));
    let mut rest = bytes.get(SIGNATURE_BYTES..).ok_or_else(cut)?;
    loop {
        let (&len, after) = rest.split_first_chunk().ok_or_else(cut)?;
        let (&name, after) = after.split_first_chunk().ok_or_else(cut)?;
        if name == END {
            // its data, if it claims any, counts as after the end
            let bytes = after.len().checked_sub(CHECKSUM_BYTES).ok_or_else(cut)?;
            return if bytes == 0 {
                Ok(())
            } else {
                Err(PngError::AfterEnd { bytes })
            };
        }
        if !PIXEL_CHUNKS.contains(&name) {
            return Err(PngError::Chunk { name });
        }
        rest = usize::try_from(u32::from_be_bytes(len))
            .ok()
            .and_then(|len| len.checked_add(CHECKSUM_BYTES))
            .and_then(|len| after.get(len..))
            .ok_or_else(cut)?;
    }
}

/// The pixels of the PNG in `bytes`, the first image of an animation. Checks [`size`] first.
pub fn rgba(bytes: &[u8]) -> Result<Rgba, PngError> {
    let size = size(bytes)?;
    let mut decoder = Decoder::new_with_limits(
        Cursor::new(bytes),
        Limits {
            bytes: DECODER_BYTES_MAX,
        },
    );
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(PngError::Broken)?;
    let (color, depth) = reader.output_color_type();
    let channels = color.samples();
    let pixels = usize::try_from(u64::from(size.width) * u64::from(size.height))
        .expect("a picture within the limit fits the memory");
    let bytes = pixels * channels;
    if depth != BitDepth::Eight || reader.output_buffer_size() != Some(bytes) {
        return Err(PngError::Broken(DecodingError::LimitsExceeded));
    }
    let mut decoded = vec![0; bytes];
    reader.next_frame(&mut decoded).map_err(PngError::Broken)?;
    let pixels = match color {
        ColorType::Rgba => decoded,
        ColorType::GrayscaleAlpha => decoded
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[gray, alpha]| [gray, gray, gray, alpha])
            .collect(),
        ColorType::Rgb | ColorType::Grayscale | ColorType::Indexed => {
            return Err(PngError::Broken(DecodingError::LimitsExceeded));
        }
    };
    Ok(Rgba { size, pixels })
}

impl fmt::Display for PngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bytes { bytes } => {
                write!(f, "its picture has {bytes} bytes, at most {PNG_BYTES_MAX}")
            }
            Self::NotPng => f.write_str("its picture is not a PNG file"),
            Self::Pixels(Size { width, height }) => write!(
                f,
                "its picture is {width} x {height}, at most {PNG_PIXELS_MAX} pixels"
            ),
            Self::Chunk { name } => write!(
                f,
                "its picture has a chunk {}, which is not part of its pixels",
                name.escape_ascii()
            ),
            Self::AfterEnd { bytes } => {
                write!(f, "its picture has {bytes} bytes after its end")
            }
            Self::Broken(e) => write!(f, "its picture is broken: {e}"),
        }
    }
}

impl error::Error for PngError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Broken(e) => Some(e),
            Self::Bytes { .. }
            | Self::NotPng
            | Self::Pixels(_)
            | Self::Chunk { .. }
            | Self::AfterEnd { .. } => None,
        }
    }
}
