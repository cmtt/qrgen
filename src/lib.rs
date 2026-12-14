//! The encoder behind the `qrgen` command, as a library.
//!
//! [`encode`] makes the same symbol the CLI prints: the lowest-penalty mask, and error correction
//! raised as far as it goes without growing the symbol. [`QrMatrix`] hands the modules to callers
//! that draw them themselves.

pub use qrcodegen::{self, QrCode};
use qrcodegen::{QrCodeEcc, QrSegment, Version};

/// Encode `input` as one QR symbol: UTF-8 text in the densest mode that fits, anything else as
/// bytes. Picks the lowest-penalty mask and raises error correction as far as the version allows.
/// `Err` carries a message that says how far the input is over the limit.
pub fn encode(input: &[u8]) -> Result<QrCode, String> {
    let segs = match std::str::from_utf8(input) {
        Ok(text) => QrSegment::make_segments(text),
        Err(_) => vec![QrSegment::make_bytes(input)],
    };
    // Mask None picks the lowest-penalty mask; boost_ecl raises the error
    // correction level as far as it goes without growing the symbol.
    QrCode::encode_segments_advanced(
        &segs,
        QrCodeEcc::Low,
        Version::MIN,
        Version::MAX,
        None,
        true,
    )
    .map_err(|_| format!("input is too long for a QR code: {}", capacity_hint(input)))
}

/// Describes the input size against the version 40, ECC L limit for the
/// encoding mode `make_segments` picks for it.
fn capacity_hint(input: &[u8]) -> String {
    match std::str::from_utf8(input) {
        Ok(text) if QrSegment::is_numeric(text) => {
            format!("{} digits (max 7089)", text.len())
        }
        Ok(text) if QrSegment::is_alphanumeric(text) => format!(
            "{} characters (max 4296 using only 0-9, A-Z, space and $%*+-./:)",
            text.len()
        ),
        _ => format!("{} bytes (max 2953)", input.len()),
    }
}

/// A square module matrix without the quiet zone: `true` is a dark module.
///
/// ```
/// let matrix = qrgen::QrMatrix::encode("https://example.com").expect("fits a QR code");
/// for y in 0..matrix.width() {
///     let row: String = (0..matrix.width())
///         .map(|x| if matrix.is_dark(x, y) { '#' } else { ' ' })
///         .collect();
///     println!("{row}");
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrMatrix {
    width: usize,
    dark: Vec<bool>,
}

impl QrMatrix {
    /// Encode `text` as [`encode`] does. `Err` when it fits no QR version.
    pub fn encode(text: &str) -> Result<Self, String> {
        let code = encode(text.as_bytes())?;
        let size = code.size();
        let dark = (0..size)
            .flat_map(|y| (0..size).map(move |x| (x, y)))
            .map(|(x, y)| code.get_module(x, y))
            .collect();
        Ok(Self {
            width: size as usize,
            dark,
        })
    }

    /// Modules per side.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Whether the module at column `x`, row `y` is dark; `false` outside the symbol.
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.width && self.dark[y * self.width + x]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matrix_is_square_and_has_the_finder_pattern() {
        let m = QrMatrix::encode("https://example.com").unwrap();
        assert_eq!(m.dark.len(), m.width * m.width);
        assert!(m.is_dark(0, 0) && m.is_dark(6, 0) && m.is_dark(0, 6));
        assert!(!m.is_dark(m.width, 0));
    }

    #[test]
    fn test_too_long_input_is_an_error() {
        assert!(QrMatrix::encode(&"a".repeat(8000)).is_err());
    }
}
