use mtg_types::color::Color;
use mtg_types::error::GameError;
use mtg_types::mana::{ManaCost, ManaPool, ManaSymbol};
use mtg_types::player::PlayerId;

use crate::game::GameState;

pub fn pay_mana_cost(
    state: &mut GameState,
    player_id: PlayerId,
    cost: &ManaCost,
) -> Result<(), GameError> {
    let pool = &state.players[player_id.0 as usize].mana_pool;
    if !pool.can_pay(cost) {
        return Err(GameError::InsufficientMana);
    }

    let pool = &mut state.players[player_id.0 as usize].mana_pool;

    for sym in &cost.symbols {
        match sym {
            ManaSymbol::Colored(c) => {
                let available = color_pool_mut(pool, *c);
                *available -= 1;
            }
            ManaSymbol::Colorless(n) => {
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

    let mut remaining = generic_needed;
    let from_colorless = remaining.min(pool.colorless);
    pool.colorless -= from_colorless;
    remaining -= from_colorless;

    while remaining > 0 {
        let color = most_abundant_color(pool);
        match color {
            Some(c) => {
                let available = color_pool_mut(pool, c);
                let pay = remaining.min(*available);
                *available -= pay;
                remaining -= pay;
            }
            None => return Err(GameError::InsufficientMana),
        }
    }

    Ok(())
}

fn color_pool_mut(pool: &mut ManaPool, color: Color) -> &mut u32 {
    match color {
        Color::White => &mut pool.white,
        Color::Blue => &mut pool.blue,
        Color::Black => &mut pool.black,
        Color::Red => &mut pool.red,
        Color::Green => &mut pool.green,
    }
}

fn most_abundant_color(pool: &ManaPool) -> Option<Color> {
    let pairs = [
        (pool.white, Color::White),
        (pool.blue, Color::Blue),
        (pool.black, Color::Black),
        (pool.red, Color::Red),
        (pool.green, Color::Green),
    ];
    pairs
        .iter()
        .filter(|(count, _)| *count > 0)
        .max_by_key(|(count, _)| *count)
        .map(|(_, color)| *color)
}

pub fn add_mana(state: &mut GameState, player_id: PlayerId, color: Color, amount: u32) {
    state.players[player_id.0 as usize]
        .mana_pool
        .add(color, amount);
}

pub fn add_colorless_mana(state: &mut GameState, player_id: PlayerId, amount: u32) {
    state.players[player_id.0 as usize]
        .mana_pool
        .add_colorless(amount);
}

pub fn empty_mana_pool(state: &mut GameState, player_id: PlayerId) {
    state.players[player_id.0 as usize].mana_pool = ManaPool::new();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use std::collections::HashMap;

    fn test_game() -> GameState {
        let forest = Card {
            id: CardId(1),
            name: "Forest".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![Supertype::Basic],
            card_types: vec![CardType::Land],
            subtypes: vec![],
            oracle_text: String::new(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };
        let mut registry = HashMap::new();
        registry.insert(CardId(1), forest);

        let deck = vec![CardId(1); 10];
        let config = GameConfig {
            format_rules: FormatRules::standard(),
            players: vec![
                ("Alice".to_string(), deck.clone()),
                ("Bob".to_string(), deck),
            ],
            commanders: vec![None, None],
            seed: 42,
        };
        new_game(config, registry)
    }

    #[test]
    fn test_pay_colored_cost() {
        let mut state = test_game();
        add_mana(&mut state, PlayerId(0), Color::Green, 3);
        let cost = ManaCost::parse("{1}{G}").unwrap();
        assert!(pay_mana_cost(&mut state, PlayerId(0), &cost).is_ok());
        assert_eq!(state.players[0].mana_pool.green, 1);
    }

    #[test]
    fn test_pay_insufficient_mana() {
        let mut state = test_game();
        add_mana(&mut state, PlayerId(0), Color::Green, 1);
        let cost = ManaCost::parse("{2}{G}").unwrap();
        assert!(pay_mana_cost(&mut state, PlayerId(0), &cost).is_err());
    }

    #[test]
    fn test_pay_multi_color() {
        let mut state = test_game();
        add_mana(&mut state, PlayerId(0), Color::Blue, 1);
        add_mana(&mut state, PlayerId(0), Color::Green, 1);
        add_colorless_mana(&mut state, PlayerId(0), 2);
        let cost = ManaCost::parse("{2}{U}{G}").unwrap();
        assert!(pay_mana_cost(&mut state, PlayerId(0), &cost).is_ok());
        assert_eq!(state.players[0].mana_pool.total(), 0);
    }

    #[test]
    fn test_empty_mana_pool() {
        let mut state = test_game();
        add_mana(&mut state, PlayerId(0), Color::Red, 5);
        assert_eq!(state.players[0].mana_pool.total(), 5);
        empty_mana_pool(&mut state, PlayerId(0));
        assert_eq!(state.players[0].mana_pool.total(), 0);
    }
}
