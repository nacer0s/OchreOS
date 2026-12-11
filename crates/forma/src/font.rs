//! Compact built-in glyph set for Forma UI text.
//!
//! Glyphs are authored for OchreOS as 5x7 bitmaps. No third-party font files
//! are bundled, which keeps the runtime Rust-only and license-auditable.
//! Uppercase and lowercase are mapped to the same uppercase shapes; the shell
//! uses the compact set for labels, clocks, and terminal output.

/// Glyph width in pixels before scaling.
pub const GLYPH_WIDTH: u32 = 5;
/// Glyph height in pixels before scaling.
pub const GLYPH_HEIGHT: u32 = 7;
/// One blank column between glyphs before scaling.
pub const GLYPH_ADVANCE: u32 = 6;

/// One glyph row; only the low five bits are used, most significant first.
pub type Glyph = [u8; 7];

/// Returns the bitmap for an ASCII glyph, or `None` when unsupported.
pub fn glyph(character: char) -> Option<&'static Glyph> {
    let index = match character {
        'A'..='Z' => character as usize - 'A' as usize,
        'a'..='z' => character as usize - 'a' as usize,
        '0'..='9' => 26 + character as usize - '0' as usize,
        ' ' => 36,
        '.' => 37,
        ',' => 38,
        ':' => 39,
        ';' => 40,
        '!' => 41,
        '?' => 42,
        '-' => 43,
        '+' => 44,
        '/' => 45,
        '\\' => 46,
        '(' => 47,
        ')' => 48,
        '[' => 49,
        ']' => 50,
        '<' => 51,
        '>' => 52,
        '=' => 53,
        '_' => 54,
        '\'' => 55,
        '"' => 56,
        '#' => 57,
        '%' => 58,
        '&' => 59,
        '*' => 60,
        '@' => 61,
        '^' => 62,
        '|' => 63,
        '~' => 64,
        '$' => 65,
        _ => return None,
    };
    Some(&GLYPHS[index])
}

/// Returns the rendered width of a string at the given integer scale.
pub fn text_width(text: &str, scale: u32) -> u32 {
    let columns = text.chars().count() as u32;
    if columns == 0 {
        0
    } else {
        (columns * GLYPH_ADVANCE - 1) * scale
    }
}

pub const GLYPHS: [Glyph; 66] = [
    // A
    [
        0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
    ],
    // B
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
    ],
    // C
    [
        0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
    ],
    // D
    [
        0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
    ],
    // E
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
    ],
    // F
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
    ],
    // G
    [
        0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110,
    ],
    // H
    [
        0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
    ],
    // I
    [
        0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    // J
    [
        0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
    ],
    // K
    [
        0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
    ],
    // L
    [
        0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
    ],
    // M
    [
        0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
    ],
    // N
    [
        0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
    ],
    // O
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ],
    // P
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
    ],
    // Q
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
    ],
    // R
    [
        0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
    ],
    // S
    [
        0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
    ],
    // T
    [
        0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
    ],
    // U
    [
        0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ],
    // V
    [
        0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
    ],
    // W
    [
        0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
    ],
    // X
    [
        0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
    ],
    // Y
    [
        0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
    ],
    // Z
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
    ],
    // 0
    [
        0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
    ],
    // 1
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    // 2
    [
        0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
    ],
    // 3
    [
        0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
    ],
    // 4
    [
        0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
    ],
    // 5
    [
        0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
    ],
    // 6
    [
        0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ],
    // 7
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
    ],
    // 8
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    // 9
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
    ],
    // space
    [0, 0, 0, 0, 0, 0, 0],
    // .
    [0, 0, 0, 0, 0, 0b00110, 0b00110],
    // ,
    [0, 0, 0, 0, 0b00110, 0b00100, 0b01000],
    // :
    [0, 0b00110, 0b00110, 0, 0b00110, 0b00110, 0],
    // ;
    [0, 0b00110, 0b00110, 0, 0b00110, 0b00100, 0b01000],
    // !
    [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
    // ?
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0, 0b00100],
    // -
    [0, 0, 0, 0b11111, 0, 0, 0],
    // +
    [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
    // /
    [
        0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000,
    ],
    // backslash
    [
        0b10000, 0b01000, 0b01000, 0b00100, 0b00010, 0b00010, 0b00001,
    ],
    // (
    [
        0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010,
    ],
    // )
    [
        0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000,
    ],
    // [
    [
        0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110,
    ],
    // ]
    [
        0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110,
    ],
    // <
    [
        0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010,
    ],
    // >
    [
        0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000,
    ],
    // =
    [0, 0, 0b11111, 0, 0b11111, 0, 0],
    // _
    [0, 0, 0, 0, 0, 0, 0b11111],
    // '
    [0b00100, 0b00100, 0, 0, 0, 0, 0],
    // "
    [0b01010, 0b01010, 0, 0, 0, 0, 0],
    // #
    [0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0],
    // %
    [
        0b11001, 0b11010, 0b00100, 0b00100, 0b01000, 0b01011, 0b10011,
    ],
    // &
    [
        0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101,
    ],
    // *
    [0, 0b00100, 0b10101, 0b01110, 0b10101, 0b00100, 0],
    // @
    [
        0b01110, 0b10001, 0b10111, 0b10101, 0b10111, 0b10000, 0b01110,
    ],
    // ^
    [0b00100, 0b01010, 0b10001, 0, 0, 0, 0],
    // |
    [
        0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
    ],
    // ~
    [0, 0, 0b01000, 0b10101, 0b00010, 0, 0],
    // $
    [
        0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100,
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_printable_ascii_subset() {
        for character in 'A'..='Z' {
            assert!(glyph(character).is_some());
            assert!(glyph(character.to_ascii_lowercase()).is_some());
        }
        for character in '0'..='9' {
            assert!(glyph(character).is_some());
        }
        for character in " .,:;!?-+/\\()[]<>=_'\"#%&*@^|~$".chars() {
            assert!(glyph(character).is_some(), "missing {character:?}");
        }
        assert!(glyph('\u{1f600}').is_none());
    }

    #[test]
    fn text_width_matches_advance() {
        assert_eq!(text_width("", 2), 0);
        assert_eq!(text_width("A", 2), (GLYPH_ADVANCE - 1) * 2);
        assert_eq!(text_width("AB", 1), GLYPH_ADVANCE * 2 - 1);
    }

    #[test]
    fn glyph_rows_fit_five_bits() {
        for glyph in GLYPHS {
            for row in glyph {
                assert!(row <= 0b11111);
            }
        }
    }
}
