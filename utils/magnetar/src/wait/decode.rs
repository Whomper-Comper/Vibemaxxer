//! Turns bytes that arrive in pieces into text.

/// Reads UTF-8 and, as Windows PowerShell 5.1 writes it with `>`, UTF-16.
#[derive(Default)]
pub struct Decoder {
    encoding: Option<Encoding>,
    /// Bytes at the end that are not a whole character yet.
    rest: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq)]
enum Encoding {
    Utf8,
    Utf16Little,
    Utf16Big,
}

impl Decoder {
    pub fn decode(&mut self, bytes: &[u8]) -> String {
        self.rest.extend_from_slice(bytes);
        let encoding = match self.encoding {
            Some(encoding) => encoding,
            None => {
                let Some((encoding, mark)) = detect(&self.rest) else {
                    return String::new();
                };
                self.rest.drain(..mark);
                *self.encoding.insert(encoding)
            }
        };
        let whole = self.rest.len()
            - match encoding {
                Encoding::Utf8 => unfinished_utf8(&self.rest),
                _ => unfinished_utf16(&self.rest, encoding),
            };
        let text = match encoding {
            Encoding::Utf8 => String::from_utf8_lossy(&self.rest[..whole]).into_owned(),
            _ => char::decode_utf16(units(&self.rest[..whole], encoding))
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect(),
        };
        self.rest.drain(..whole);
        // `>>` in PowerShell 5.1 adds UTF-16 to a file that began as plain text. Without its
        // zero bytes that is readable, too.
        text.replace('\0', "")
    }
}

/// The encoding and the length of the byte order mark. `None` if more bytes are needed to tell.
fn detect(bytes: &[u8]) -> Option<(Encoding, usize)> {
    const MARKS: [(&[u8], Encoding); 3] = [
        (b"\xEF\xBB\xBF", Encoding::Utf8),
        (b"\xFF\xFE", Encoding::Utf16Little),
        (b"\xFE\xFF", Encoding::Utf16Big),
    ];
    for (mark, encoding) in MARKS {
        if bytes.starts_with(mark) {
            return Some((encoding, mark.len()));
        }
        if mark.starts_with(bytes) {
            return None;
        }
    }
    Some((Encoding::Utf8, 0))
}

fn units(bytes: &[u8], encoding: Encoding) -> impl Iterator<Item = u16> {
    let pairs = bytes.as_chunks().0.iter().copied();
    pairs.map(match encoding {
        Encoding::Utf16Big => u16::from_be_bytes,
        _ => u16::from_le_bytes,
    })
}

/// How many bytes at the end belong to a character that is still being written.
fn unfinished_utf8(bytes: &[u8]) -> usize {
    for (i, byte) in bytes.iter().rev().take(3).enumerate() {
        let length = match byte {
            0x80..=0xBF => continue,
            0xC2..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF4 => 4,
            _ => 1,
        };
        return if length > i + 1 { i + 1 } else { 0 };
    }
    0
}

fn unfinished_utf16(bytes: &[u8], encoding: Encoding) -> usize {
    let odd = bytes.len() % 2;
    let end = bytes.len() - odd;
    let last = units(&bytes[end.saturating_sub(2)..end], encoding).next();
    // The first half of a pair, such as an emoji, waits for the second.
    let half = matches!(last, Some(0xD800..=0xDBFF));
    odd + if half { 2 } else { 0 }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn utf16(text: &str, big: bool) -> Vec<u8> {
        let to_bytes = if big {
            u16::to_be_bytes
        } else {
            u16::to_le_bytes
        };
        std::iter::once(0xFEFF)
            .chain(text.encode_utf16())
            .flat_map(to_bytes)
            .collect()
    }

    fn in_pieces(bytes: &[u8], size: usize) -> String {
        let mut decoder = Decoder::default();
        bytes
            .chunks(size)
            .map(|part| decoder.decode(part))
            .collect()
    }

    #[test]
    fn text_survives_any_split_in_every_encoding() {
        let text = "Servidor à espera — pronto 🚀 em 4 s\r\n";
        let with_mark = [b"\xEF\xBB\xBF", text.as_bytes()].concat();
        for bytes in [
            text.as_bytes().to_vec(),
            with_mark,
            utf16(text, false),
            utf16(text, true),
        ] {
            for size in 1..=bytes.len() {
                assert_eq!(in_pieces(&bytes, size), text, "pieces of {size}");
            }
        }
    }

    #[test]
    fn other_encodings_and_mixed_files_stay_readable() {
        // Windows-1252, as older programs write it.
        assert_eq!(
            in_pieces(b"conclu\xEDdo: ready\n", 4),
            "conclu\u{FFFD}do: ready\n"
        );
        // Plain text, then `>>` from PowerShell 5.1, which adds no mark of its own.
        let mut mixed = b"step 1\r\n".to_vec();
        mixed.extend("step 2 done\r\n".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(in_pieces(&mixed, 5), "step 1\r\nstep 2 done\r\n");
    }
}
