//! Streams one image out of its package.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Take};
use std::path::Path;

use lz4_flex::frame::FrameDecoder;

use crate::{Compression, FirmwareError, Image, Job, limits};

/// Reads the bytes a device would receive: decompressed when the package
/// stores the image as LZ4, untouched otherwise.
#[derive(Debug)]
pub struct ImageReader {
    inner: Inner,
    name: String,
    expected: Option<u64>,
    produced: u64,
}

enum Inner {
    Plain(Take<File>),
    Lz4(Box<FrameDecoder<BufReader<Take<File>>>>),
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Plain(_) => "Plain",
            Self::Lz4(_) => "Lz4",
        })
    }
}

impl ImageReader {
    pub fn open(path: &Path, image: &Image) -> Result<Self, FirmwareError> {
        let mut file = File::open(path).map_err(FirmwareError::io(path))?;
        file.seek(SeekFrom::Start(image.offset))
            .map_err(FirmwareError::io(path))?;
        Ok(Self::from_section(file, image))
    }

    /// Uses a handle that is already open, so that the file read during a flash
    /// is the very one that was analyzed.
    pub fn from_file(file: &File, path: &Path, image: &Image) -> Result<Self, FirmwareError> {
        let mut file = file.try_clone().map_err(FirmwareError::io(path))?;
        file.seek(SeekFrom::Start(image.offset))
            .map_err(FirmwareError::io(path))?;
        Ok(Self::from_section(file, image))
    }

    fn from_section(file: File, image: &Image) -> Self {
        let section = file.take(image.stored_len);
        let inner = match image.compression {
            Compression::None => Inner::Plain(section),
            Compression::Lz4 => Inner::Lz4(Box::new(FrameDecoder::new(BufReader::with_capacity(
                256 * 1024,
                section,
            )))),
        };
        Self {
            inner,
            name: image.name.clone(),
            expected: image.image_len,
            produced: 0,
        }
    }

    /// Fills `buffer` completely unless the image ends first.
    pub fn read_block(&mut self, buffer: &mut [u8]) -> Result<usize, FirmwareError> {
        let mut filled = 0;
        while filled < buffer.len() {
            let read = self.read_some(&mut buffer[filled..])?;
            if read == 0 {
                self.check_end()?;
                break;
            }
            filled += read;
        }
        Ok(filled)
    }

    fn read_some(&mut self, buffer: &mut [u8]) -> Result<usize, FirmwareError> {
        let read = match &mut self.inner {
            Inner::Plain(section) => section.read(buffer).map_err(|e| self.unreadable(&e))?,
            Inner::Lz4(decoder) => {
                let first = decoder.read(buffer);
                // The decoder reports the end of each frame with an empty read.
                // Packages may concatenate frames, so try once more if the
                // section still has data.
                let result = match first {
                    Ok(0) if !buffer.is_empty() && section_left(decoder) > 0 => {
                        decoder.read(buffer)
                    }
                    other => other,
                };
                result.map_err(|e| self.unreadable(&e))?
            }
        };
        self.produced += read as u64;
        let limit = self.expected.unwrap_or(limits::MAX_IMAGE);
        if self.produced > limit {
            return Err(FirmwareError::Limit(format!(
                "{} expands beyond {limit} bytes",
                self.name
            )));
        }
        Ok(read)
    }

    fn check_end(&self) -> Result<(), FirmwareError> {
        match self.expected {
            Some(expected) if expected != self.produced => Err(FirmwareError::Short {
                image: self.name.clone(),
                expected,
                found: self.produced,
            }),
            _ => Ok(()),
        }
    }

    fn unreadable(&self, error: &io::Error) -> FirmwareError {
        match self.inner {
            Inner::Plain(_) => FirmwareError::Io {
                path: self.name.clone().into(),
                source: io::Error::new(error.kind(), error.to_string()),
            },
            Inner::Lz4(_) => FirmwareError::Lz4 {
                image: self.name.clone(),
                reason: error.to_string(),
            },
        }
    }

    #[must_use]
    pub const fn produced(&self) -> u64 {
        self.produced
    }

    /// Decodes the rest of the image, checking that it is intact.
    pub fn drain(&mut self, job: Job<'_>) -> Result<u64, FirmwareError> {
        let mut buffer = vec![0u8; limits::BLOCK];
        let total = self.expected.unwrap_or(0);
        while self.read_block(&mut buffer)? == buffer.len() {
            job.step(self.produced, total)?;
        }
        job.step(self.produced, total)?;
        Ok(self.produced)
    }
}

fn section_left(decoder: &FrameDecoder<BufReader<Take<File>>>) -> u64 {
    let buffered = decoder.get_ref();
    buffered.buffer().len() as u64 + buffered.get_ref().limit()
}

impl Read for ImageReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        self.read_some(buffer).map_err(io::Error::other)
    }
}

/// Decodes an image and applies the structural checks its format allows.
/// Returns the number of bytes a device would receive.
pub fn check_image(path: &Path, image: &Image, job: Job<'_>) -> Result<u64, FirmwareError> {
    check_open_image(&mut ImageReader::open(path, image)?, image, job)
}

/// Like [`check_image`], for a reader that is still at the beginning.
pub fn check_open_image(
    reader: &mut ImageReader,
    image: &Image,
    job: Job<'_>,
) -> Result<u64, FirmwareError> {
    if image.content == crate::Format::Sparse {
        crate::sparse::validate(reader).map_err(|reason| FirmwareError::Sparse {
            image: image.name.clone(),
            reason,
        })?;
    }
    let len = reader.drain(job)?;
    // The size of some LZ4 images is only known now.
    crate::package::ensure_whole(&image.name, image.promised_len, len)?;
    Ok(len)
}
