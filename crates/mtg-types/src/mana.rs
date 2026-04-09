use serde::{Deserialize, Serialize};

use crate::color::Color;

/// A single mana symbol in a mana cost, e.g., {W}, {2}, {X}, {U/B}.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManaSymbol {
    Colored(Color),
    Generic(u32),
    Colorless(u32),
    X,
}

/// A complete mana cost like {2}{U}{G}.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct ManaCost {
    pub symbols: Vec<ManaSymbol>,
}

impl ManaCost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn parse(s: &str) -> Result<Self, ManaParseError> {
        let mut symbols = Vec::new();
        let mut chars = s.chars().peekable();

        while let Some(&ch) = chars.peek() {
            if ch == '{' {
                chars.next();
                let mut content = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) => content.push(c),
                        None => return Err(ManaParseError::UnclosedBrace),
                    }
                }
                let symbol = Self::parse_symbol(&content)?;
                symbols.push(symbol);
            } else {
                return Err(ManaParseError::UnexpectedChar(ch));
            }
        }

        Ok(ManaCost { symbols })
    }

    fn parse_symbol(s: &str) -> Result<ManaSymbol, ManaParseError> {
        match s {
            "W" => Ok(ManaSymbol::Colored(Color::White)),
            "U" => Ok(ManaSymbol::Colored(Color::Blue)),
            "B" => Ok(ManaSymbol::Colored(Color::Black)),
            "R" => Ok(ManaSymbol::Colored(Color::Red)),
            "G" => Ok(ManaSymbol::Colored(Color::Green)),
            "C" => Ok(ManaSymbol::Colorless(1)),
            "X" => Ok(ManaSymbol::X),
            n => {
                let num: u32 = n
                    .parse()
                    .map_err(|_| ManaParseError::InvalidSymbol(s.to_string()))?;
                Ok(ManaSymbol::Generic(num))
            }
        }
    }

    pub fn cmc(&self) -> u32 {
        self.symbols
            .iter()
            .map(|s| match s {
                ManaSymbol::Colored(_) => 1,
                ManaSymbol::Generic(n) | ManaSymbol::Colorless(n) => *n,
                ManaSymbol::X => 0,
            })
            .sum()
    }

    pub fn color_identity(&self) -> crate::color::ColorSet {
        let mut set = crate::color::ColorSet::new();
        for sym in &self.symbols {
            if let ManaSymbol::Colored(c) = sym {
                set.insert(*c);
            }
        }
        set
    }
}

/// A player's available mana.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ManaPool {
    pub white: u32,
    pub blue: u32,
    pub black: u32,
    pub red: u32,
    pub green: u32,
    pub colorless: u32,
}

impl ManaPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, color: Color, amount: u32) {
        match color {
            Color::White => self.white += amount,
            Color::Blue => self.blue += amount,
            Color::Black => self.black += amount,
            Color::Red => self.red += amount,
            Color::Green => self.green += amount,
        }
    }

    pub fn add_colorless(&mut self, amount: u32) {
        self.colorless += amount;
    }

    pub fn total(&self) -> u32 {
        self.white + self.blue + self.black + self.red + self.green + self.colorless
    }

    pub fn can_pay(&self, cost: &ManaCost) -> bool {
        let mut pool = self.clone();
        for sym in &cost.symbols {
            match sym {
                ManaSymbol::Colored(c) => {
                    let available = match c {
                        Color::White => &mut pool.white,
                        Color::Blue => &mut pool.blue,
                        Color::Black => &mut pool.black,
                        Color::Red => &mut pool.red,
                        Color::Green => &mut pool.green,
                    };
                    if *available == 0 {
                        return false;
                    }
                    *available -= 1;
                }
                ManaSymbol::Colorless(n) => {
                    if pool.colorless < *n {
                        return false;
                    }
                    pool.colorless -= n;
                }
                ManaSymbol::Generic(_) | ManaSymbol::X => {}
            }
        }
        let generic_needed: u32 = cost
            .symbols
            .iter()
            .filter_map(|s| match s {
                ManaSymbol::Generic(n) => Some(*n),
                _ => None,
            })
            .sum();
        pool.total() >= generic_needed
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManaParseError {
    #[error("unclosed brace in mana cost")]
    UnclosedBrace,
    #[error("unexpected character: {0}")]
    UnexpectedChar(char),
    #[error("invalid mana symbol: {0}")]
    InvalidSymbol(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_cost() {
        let cost = ManaCost::parse("{2}{U}{G}").unwrap();
        assert_eq!(cost.cmc(), 4);
        assert_eq!(cost.symbols.len(), 3);
    }

    #[test]
    fn test_parse_mono_colored() {
        let cost = ManaCost::parse("{W}{W}{W}").unwrap();
        assert_eq!(cost.cmc(), 3);
    }

    #[test]
    fn test_parse_colorless() {
        let cost = ManaCost::parse("{5}").unwrap();
        assert_eq!(cost.cmc(), 5);
    }

    #[test]
    fn test_parse_x_cost() {
        let cost = ManaCost::parse("{X}{R}{R}").unwrap();
        assert_eq!(cost.cmc(), 2);
    }

    #[test]
    fn test_parse_empty() {
        let cost = ManaCost::parse("").unwrap();
        assert_eq!(cost.cmc(), 0);
        assert!(cost.symbols.is_empty());
    }

    #[test]
    fn test_parse_error_unclosed() {
        assert!(ManaCost::parse("{2").is_err());
    }

    #[test]
    fn test_color_identity_from_cost() {
        let cost = ManaCost::parse("{1}{U}{B}").unwrap();
        let ci = cost.color_identity();
        assert!(ci.contains(Color::Blue));
        assert!(ci.contains(Color::Black));
        assert!(!ci.contains(Color::White));
    }

    #[test]
    fn test_mana_pool_can_pay() {
        let mut pool = ManaPool::new();
        pool.blue = 2;
        pool.green = 1;
        pool.colorless = 3;

        let cost = ManaCost::parse("{2}{U}{G}").unwrap();
        assert!(pool.can_pay(&cost));

        let expensive = ManaCost::parse("{5}{U}{U}{G}").unwrap();
        assert!(!pool.can_pay(&expensive));
    }

    #[test]
    fn test_mana_pool_generic_uses_any_color() {
        let mut pool = ManaPool::new();
        pool.red = 3;
        let cost = ManaCost::parse("{3}").unwrap();
        assert!(pool.can_pay(&cost));
    }

    #[test]
    fn test_serde_roundtrip() {
        let cost = ManaCost::parse("{2}{U}{G}").unwrap();
        let json = serde_json::to_string(&cost).unwrap();
        let back: ManaCost = serde_json::from_str(&json).unwrap();
        assert_eq!(cost, back);
    }
}
