use std::collections::HashMap;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use mtg_types::card::{Card, CardId};
use mtg_types::format::FormatRules;
use mtg_types::object::{GameObject, GameObjectId};
use mtg_types::player::{Player, PlayerId};

use crate::turn::TurnPhase;

#[derive(Debug, Clone)]
pub struct GameConfig {
    pub format_rules: FormatRules,
    pub players: Vec<(String, Vec<CardId>)>,
    pub commanders: Vec<Option<CardId>>,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriorityState {
    pub holder: PlayerId,
    pub consecutive_passes: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    #[serde(skip)]
    pub card_registry: HashMap<CardId, Card>,
    pub objects: HashMap<GameObjectId, GameObject>,
    pub players: Vec<Player>,
    pub turn_order: Vec<PlayerId>,
    pub active_player_index: usize,
    pub turn_phase: TurnPhase,
    pub turn_number: u32,
    pub priority: Option<PriorityState>,
    pub stack: Vec<mtg_types::stack::StackItem>,
    pub pending_events: Vec<mtg_types::event::GameEvent>,
    pub prompt: Option<mtg_types::prompt::EnginePrompt>,
    pub next_stack_item_id: u64,
    pub continuous_effects: Vec<mtg_types::continuous::ContinuousEffect>,
    pub next_timestamp: u64,
    pub replacement_effects: Vec<mtg_types::replacement::ReplacementEffect>,
    pub battlefield: Vec<GameObjectId>,
    pub exile: Vec<GameObjectId>,
    pub command_zone: Vec<GameObjectId>,
    pub next_object_id: u64,
    #[serde(skip, default = "default_rng")]
    pub rng: ChaCha8Rng,
    pub rng_seed: u64,
    pub rng_ops: u64,
    pub game_over: bool,
    pub winner: Option<PlayerId>,
    pub format_rules: FormatRules,
    pub combat_state: Option<crate::combat::CombatState>,
}

impl GameState {
    pub fn active_player(&self) -> &Player {
        let id = self.turn_order[self.active_player_index];
        &self.players[id.0 as usize]
    }

    pub fn priority_holder(&self) -> Option<PlayerId> {
        self.priority.as_ref().map(|p| p.holder)
    }

    pub fn card(&self, id: CardId) -> Option<&Card> {
        self.card_registry.get(&id)
    }

    pub fn object(&self, id: GameObjectId) -> Option<&GameObject> {
        self.objects.get(&id)
    }

    pub fn object_mut(&mut self, id: GameObjectId) -> Option<&mut GameObject> {
        self.objects.get_mut(&id)
    }

    pub fn player(&self, id: PlayerId) -> &Player {
        &self.players[id.0 as usize]
    }

    pub fn player_mut(&mut self, id: PlayerId) -> &mut Player {
        &mut self.players[id.0 as usize]
    }

    pub fn new_object_id(&mut self) -> GameObjectId {
        let id = GameObjectId(self.next_object_id);
        self.next_object_id += 1;
        id
    }

    pub fn next_timestamp(&mut self) -> u64 {
        let ts = self.next_timestamp;
        self.next_timestamp += 1;
        ts
    }

    pub fn new_stack_item_id(&mut self) -> mtg_types::stack::StackItemId {
        let id = mtg_types::stack::StackItemId(self.next_stack_item_id);
        self.next_stack_item_id += 1;
        id
    }

    pub fn has_prompt(&self) -> bool {
        self.prompt.is_some()
    }

    pub fn alive_players(&self) -> Vec<PlayerId> {
        self.turn_order
            .iter()
            .copied()
            .filter(|&id| !self.players[id.0 as usize].has_lost)
            .collect()
    }

    pub fn next_player_after(&self, player: PlayerId) -> Option<PlayerId> {
        let alive = self.alive_players();
        if alive.len() <= 1 {
            return None;
        }
        let pos = alive.iter().position(|&p| p == player)?;
        let next_pos = (pos + 1) % alive.len();
        Some(alive[next_pos])
    }
}

fn default_rng() -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(0)
}

pub fn new_game(config: GameConfig, card_registry: HashMap<CardId, Card>) -> GameState {
    let mut rng = ChaCha8Rng::seed_from_u64(config.seed);
    let mut next_object_id: u64 = 1;
    let mut players = Vec::new();
    let mut objects = HashMap::new();
    let mut turn_order = Vec::new();
    let mut command_zone = Vec::new();

    for (i, (name, deck)) in config.players.iter().enumerate() {
        let player_id = PlayerId(i as u8);
        let mut player = Player::new(player_id, name.clone(), config.format_rules.starting_life);
        turn_order.push(player_id);

        if let Some(Some(commander_id)) = config.commanders.get(i) {
            player.commander = Some(*commander_id);
        }

        for &card_id in deck {
            let obj_id = GameObjectId(next_object_id);
            next_object_id += 1;

            let is_commander = player.commander == Some(card_id);
            let zone = if is_commander {
                mtg_types::zone::Zone::Command
            } else {
                mtg_types::zone::Zone::Library
            };

            let obj = GameObject::new(obj_id, card_id, player_id, zone);

            if is_commander {
                command_zone.push(obj_id);
            } else {
                player.library.push(obj_id);
            }

            objects.insert(obj_id, obj);
        }

        use rand::seq::SliceRandom;
        player.library.shuffle(&mut rng);
        players.push(player);
    }

    GameState {
        card_registry,
        objects,
        players,
        turn_order,
        active_player_index: 0,
        turn_phase: TurnPhase::beginning_of_turn(),
        turn_number: 1,
        priority: None,
        stack: vec![],
        pending_events: vec![],
        prompt: None,
        next_stack_item_id: 1,
        continuous_effects: vec![],
        next_timestamp: 1,
        replacement_effects: vec![],
        battlefield: vec![],
        exile: vec![],
        command_zone,
        next_object_id,
        rng,
        rng_seed: config.seed,
        rng_ops: 0,
        game_over: false,
        winner: None,
        format_rules: config.format_rules,
        combat_state: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;

    fn make_basic_land(id: u64, name: &str) -> Card {
        Card {
            id: CardId(id),
            name: name.to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![Supertype::Basic],
            card_types: vec![CardType::Land],
            subtypes: vec!["Forest".to_string()],
            oracle_text: String::new(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        }
    }

    fn simple_game_config() -> (GameConfig, HashMap<CardId, Card>) {
        let forest = make_basic_land(1, "Forest");
        let mut registry = HashMap::new();
        registry.insert(CardId(1), forest);

        let deck: Vec<CardId> = vec![CardId(1); 10];
        let config = GameConfig {
            format_rules: FormatRules::standard(),
            players: vec![
                ("Alice".to_string(), deck.clone()),
                ("Bob".to_string(), deck),
            ],
            commanders: vec![None, None],
            seed: 42,
        };
        (config, registry)
    }

    #[test]
    fn test_new_game_creates_players() {
        let (config, registry) = simple_game_config();
        let state = new_game(config, registry);
        assert_eq!(state.players.len(), 2);
        assert_eq!(state.players[0].name, "Alice");
        assert_eq!(state.players[0].life, 20);
    }

    #[test]
    fn test_new_game_shuffles_libraries() {
        let (config, registry) = simple_game_config();
        let state = new_game(config, registry);
        assert_eq!(state.players[0].library.len(), 10);
        assert_eq!(state.players[1].library.len(), 10);
    }

    #[test]
    fn test_new_game_deterministic() {
        let (config1, registry1) = simple_game_config();
        let (config2, registry2) = simple_game_config();
        let state1 = new_game(config1, registry1);
        let state2 = new_game(config2, registry2);
        assert_eq!(state1.players[0].library, state2.players[0].library);
    }

    #[test]
    fn test_active_player() {
        let (config, registry) = simple_game_config();
        let state = new_game(config, registry);
        assert_eq!(state.active_player().id, PlayerId(0));
    }

    #[test]
    fn test_alive_players() {
        let (config, registry) = simple_game_config();
        let mut state = new_game(config, registry);
        assert_eq!(state.alive_players().len(), 2);
        state.players[1].has_lost = true;
        assert_eq!(state.alive_players().len(), 1);
    }

    #[test]
    fn test_next_player() {
        let (config, registry) = simple_game_config();
        let state = new_game(config, registry);
        assert_eq!(state.next_player_after(PlayerId(0)), Some(PlayerId(1)));
        assert_eq!(state.next_player_after(PlayerId(1)), Some(PlayerId(0)));
    }
}
