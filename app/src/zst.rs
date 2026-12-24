//! Codex now keeps its session logs compressed (`.jsonl.zst`): one or many
//! Zstandard frames, one after another in the file.
use ruzstd::decoding::StreamingDecoder;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;

const MAGIC: [u8; 4] = [0x28, 0xb5, 0x2f, 0xfd];

pub(crate) fn is(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "zst")
}

/// The text of a compressed file, frame after frame. One still being written
/// ends where it can no longer be read.
pub(crate) struct Text<R: BufRead> {
    source: Option<R>,
    frame: Option<Box<StreamingDecoder<R, ruzstd::decoding::FrameDecoder>>>,
}

impl<R: BufRead> Text<R> {
    pub(crate) fn new(source: R) -> Self {
        Text {
            source: Some(source),
            frame: None,
        }
    }
}

impl<R: BufRead> Read for Text<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        loop {
            if let Some(frame) = self.frame.as_mut() {
                match frame.read(out) {
                    Ok(0) => {
                        self.source = self.frame.take().map(|frame| frame.into_inner());
                    }
                    Ok(read) => return Ok(read),
                    Err(_) => {
                        self.frame = None;
                        self.source = None;
                    }
                }
            }
            let Some(mut source) = self.source.take() else {
                return Ok(0);
            };
            if source.fill_buf().map_or(true, <[u8]>::is_empty) {
                return Ok(0);
            }
            match StreamingDecoder::new(source) {
                Ok(frame) => self.frame = Some(Box::new(frame)),
                Err(_) => return Ok(0),
            }
        }
    }
}

/// The whole frames at the start of `bytes`: their text, and where they end.
pub(crate) fn frames(bytes: &[u8]) -> (Vec<u8>, usize) {
    let mut text = Vec::new();
    let mut end = 0;
    while bytes[end..].starts_with(&MAGIC) {
        let mut rest = &bytes[end..];
        let mut frame = Vec::new();
        let whole = StreamingDecoder::new(&mut rest)
            .is_ok_and(|mut decoder| decoder.read_to_end(&mut frame).is_ok());
        if !whole {
            break;
        }
        text.append(&mut frame);
        end = bytes.len() - rest.len();
    }
    (text, end)
}

/// The last `keep` bytes of the file's text.
pub(crate) fn tail(path: &Path, keep: usize) -> Vec<u8> {
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut text = Text::new(BufReader::new(file));
    let mut kept = Vec::new();
    let mut block = vec![0; 64 * 1024];
    while let Ok(read @ 1..) = text.read(&mut block) {
        kept.extend_from_slice(&block[..read]);
        if kept.len() > keep * 4 {
            kept.drain(..kept.len() - keep);
        }
    }
    kept.drain(..kept.len().saturating_sub(keep));
    kept
}

#[cfg(test)]
pub(crate) fn pack(text: &str) -> Vec<u8> {
    ruzstd::encoding::compress_to_vec(text.as_bytes(), ruzstd::encoding::CompressionLevel::Fastest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_read_one_after_another_and_a_half_one_waits() {
        let (one, two) = (pack("first\nsecond\n"), pack(&"third\n".repeat(5_000)));
        let mut file = one.clone();
        file.extend(&two);
        let mut text = String::new();
        Text::new(&file[..]).read_to_string(&mut text).unwrap();
        assert!(text.starts_with("first\nsecond\nthird\n"));
        assert_eq!(text.lines().count(), 5_002);
        assert_eq!(frames(&file).1, file.len());
        // The second is still being written.
        let half = &file[..one.len() + two.len() / 2];
        assert_eq!(frames(half), (b"first\nsecond\n".to_vec(), one.len()));
        assert!(frames(b"plain text").0.is_empty());

        let path = std::env::temp_dir().join(format!("booki-zst-{}.jsonl.zst", std::process::id()));
        std::fs::write(&path, &file).unwrap();
        assert!(is(&path));
        assert_eq!(tail(&path, 12), b"third\nthird\n");
        std::fs::remove_file(path).unwrap();
    }
}
