use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Color {
    White,
    Blue,
    Black,
    Red,
    Green,
}

impl Color {
    pub const ALL: [Color; 5] = [
        Color::White,
        Color::Blue,
        Color::Black,
        Color::Red,
        Color::Green,
    ];
}

/// A set of colors, used for color identity, color indicators, etc.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct ColorSet {
    pub white: bool,
    pub blue: bool,
    pub black: bool,
    pub red: bool,
    pub green: bool,
}

impl ColorSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_colors(colors: &[Color]) -> Self {
        let mut set = Self::new();
        for &c in colors {
            set.insert(c);
        }
        set
    }

    pub fn insert(&mut self, color: Color) {
        match color {
            Color::White => self.white = true,
            Color::Blue => self.blue = true,
            Color::Black => self.black = true,
            Color::Red => self.red = true,
            Color::Green => self.green = true,
        }
    }

    pub fn contains(&self, color: Color) -> bool {
        match color {
            Color::White => self.white,
            Color::Blue => self.blue,
            Color::Black => self.black,
            Color::Red => self.red,
            Color::Green => self.green,
        }
    }

    /// Returns true if self is a subset of other (for commander color identity checks).
    pub fn is_subset_of(&self, other: &ColorSet) -> bool {
        (!self.white || other.white)
            && (!self.blue || other.blue)
            && (!self.black || other.black)
            && (!self.red || other.red)
            && (!self.green || other.green)
    }

    pub fn is_empty(&self) -> bool {
        !self.white && !self.blue && !self.black && !self.red && !self.green
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_serde_roundtrip() {
        for color in Color::ALL {
            let json = serde_json::to_string(&color).unwrap();
            let back: Color = serde_json::from_str(&json).unwrap();
            assert_eq!(color, back);
        }
    }

    #[test]
    fn test_color_set_subset() {
        let simic = ColorSet::from_colors(&[Color::Blue, Color::Green]);
        let sultai = ColorSet::from_colors(&[Color::Blue, Color::Black, Color::Green]);
        let boros = ColorSet::from_colors(&[Color::Red, Color::White]);

        assert!(simic.is_subset_of(&sultai));
        assert!(!sultai.is_subset_of(&simic));
        assert!(!boros.is_subset_of(&simic));
    }

    #[test]
    fn test_color_set_empty() {
        let empty = ColorSet::new();
        assert!(empty.is_empty());
        assert!(empty.is_subset_of(&ColorSet::from_colors(&[Color::White])));
    }
}
