use mtg_types::ability::KeywordAbility;
use mtg_types::action::AttackTarget;
use mtg_types::card::CardId;
use mtg_types::error::GameError;
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

use crate::game::GameState;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CombatState {
    pub attackers: Vec<(GameObjectId, AttackTarget)>,
    pub blockers: Vec<(GameObjectId, GameObjectId)>,
    pub blocker_order: std::collections::HashMap<GameObjectId, Vec<GameObjectId>>,
    /// Whether blockers have been declared (even if empty — choosing not to block is a declaration).
    pub blockers_declared: bool,
}

pub fn can_attack(state: &GameState, obj_id: GameObjectId) -> Result<(), GameError> {
    let obj = state
        .objects
        .get(&obj_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;
    let card = state
        .card_registry
        .get(&obj.card_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;

    if obj.zone != Zone::Battlefield {
        return Err(GameError::WrongZone(obj_id, Zone::Battlefield));
    }
    if !card.is_creature() {
        return Err(GameError::IllegalAction(
            mtg_types::action::Action::PassPriority,
        ));
    }
    if obj.tapped {
        return Err(GameError::AlreadyTapped);
    }

    let stats = crate::effects::calculate_effective_stats(state, obj_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;

    if obj.summoning_sick && !stats.keywords.contains(&KeywordAbility::Haste) {
        return Err(GameError::SummoningSickness);
    }
    if stats.keywords.contains(&KeywordAbility::Defender) {
        return Err(GameError::IllegalAction(
            mtg_types::action::Action::PassPriority,
        ));
    }
    Ok(())
}

pub fn can_block(
    state: &GameState,
    blocker_id: GameObjectId,
    attacker_id: GameObjectId,
) -> Result<(), GameError> {
    let blocker = state
        .objects
        .get(&blocker_id)
        .ok_or(GameError::ObjectNotFound(blocker_id))?;
    let blocker_card = state
        .card_registry
        .get(&blocker.card_id)
        .ok_or(GameError::ObjectNotFound(blocker_id))?;

    if blocker.zone != Zone::Battlefield {
        return Err(GameError::WrongZone(blocker_id, Zone::Battlefield));
    }
    if blocker.tapped {
        return Err(GameError::AlreadyTapped);
    }
    if !blocker_card.is_creature() {
        return Err(GameError::InvalidBlocker("not a creature".to_string()));
    }

    let attacker_stats = crate::effects::calculate_effective_stats(state, attacker_id)
        .ok_or(GameError::ObjectNotFound(attacker_id))?;
    let blocker_stats = crate::effects::calculate_effective_stats(state, blocker_id)
        .ok_or(GameError::ObjectNotFound(blocker_id))?;

    if attacker_stats.keywords.contains(&KeywordAbility::Flying) {
        let can_block_flyer = blocker_stats.keywords.contains(&KeywordAbility::Flying)
            || blocker_stats.keywords.contains(&KeywordAbility::Reach);
        if !can_block_flyer {
            return Err(GameError::InvalidBlocker(
                "attacker has flying, blocker has neither flying nor reach".to_string(),
            ));
        }
    }
    Ok(())
}

pub fn validate_menace(state: &GameState, combat: &CombatState) -> Result<(), GameError> {
    for &(attacker_id, _) in &combat.attackers {
        if let Some(stats) = crate::effects::calculate_effective_stats(state, attacker_id) {
            if stats.keywords.contains(&KeywordAbility::Menace) {
                let blocker_count = combat
                    .blockers
                    .iter()
                    .filter(|&&(_, atk)| atk == attacker_id)
                    .count();
                if blocker_count == 1 {
                    return Err(GameError::InvalidBlocker(
                        "menace requires 2+ blockers".to_string(),
                    ));
                }
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct DamageAssignment {
    pub source: GameObjectId,
    pub source_card: CardId,
    pub target: DamageTarget,
    pub amount: u32,
}

#[derive(Debug, Clone)]
pub enum DamageTarget {
    Creature(GameObjectId),
    Player(PlayerId),
}

pub fn calculate_combat_damage(state: &GameState, combat: &CombatState) -> Vec<DamageAssignment> {
    let mut assignments = Vec::new();

    for &(attacker_id, ref attack_target) in &combat.attackers {
        let Some(attacker) = state.objects.get(&attacker_id) else {
            continue;
        };
        let Some(attacker_stats) = crate::effects::calculate_effective_stats(state, attacker_id)
        else {
            continue;
        };

        let power = attacker_stats.power.max(0) as u32;
        if power == 0 {
            continue;
        }

        let blocker_ids: Vec<GameObjectId> = combat
            .blockers
            .iter()
            .filter(|&&(_, atk)| atk == attacker_id)
            .map(|&(blk, _)| blk)
            .collect();

        if blocker_ids.is_empty() {
            let target = match attack_target {
                AttackTarget::Player(pid) => DamageTarget::Player(*pid),
                AttackTarget::Planeswalker(obj_id) => DamageTarget::Creature(*obj_id),
            };
            assignments.push(DamageAssignment {
                source: attacker_id,
                source_card: attacker.card_id,
                target,
                amount: power,
            });
        } else {
            let has_trample = attacker_stats.keywords.contains(&KeywordAbility::Trample);
            let has_deathtouch = attacker_stats
                .keywords
                .contains(&KeywordAbility::Deathtouch);

            let ordered = combat
                .blocker_order
                .get(&attacker_id)
                .cloned()
                .unwrap_or(blocker_ids);
            let mut remaining_power = power;

            for &blocker_id in &ordered {
                if remaining_power == 0 {
                    break;
                }
                let Some(blocker) = state.objects.get(&blocker_id) else {
                    continue;
                };
                let Some(blocker_stats) =
                    crate::effects::calculate_effective_stats(state, blocker_id)
                else {
                    continue;
                };

                let blocker_toughness = blocker_stats.toughness.max(0) as u32;
                let lethal = if has_deathtouch {
                    1u32.saturating_sub(blocker.damage_marked)
                } else {
                    blocker_toughness.saturating_sub(blocker.damage_marked)
                };
                let assign = remaining_power.min(lethal);

                if assign > 0 {
                    assignments.push(DamageAssignment {
                        source: attacker_id,
                        source_card: attacker.card_id,
                        target: DamageTarget::Creature(blocker_id),
                        amount: assign,
                    });
                    remaining_power -= assign;
                }
            }

            if has_trample && remaining_power > 0 {
                if let AttackTarget::Player(pid) = attack_target {
                    assignments.push(DamageAssignment {
                        source: attacker_id,
                        source_card: attacker.card_id,
                        target: DamageTarget::Player(*pid),
                        amount: remaining_power,
                    });
                }
            }
        }
    }

    // Blocker damage to attackers
    for &(blocker_id, attacker_id) in &combat.blockers {
        let Some(blocker) = state.objects.get(&blocker_id) else {
            continue;
        };
        let Some(blocker_stats) = crate::effects::calculate_effective_stats(state, blocker_id)
        else {
            continue;
        };

        let power = blocker_stats.power.max(0) as u32;
        if power > 0 {
            assignments.push(DamageAssignment {
                source: blocker_id,
                source_card: blocker.card_id,
                target: DamageTarget::Creature(attacker_id),
                amount: power,
            });
        }
    }

    assignments
}

pub fn apply_combat_damage(state: &mut GameState, assignments: &[DamageAssignment]) {
    let source_ids: Vec<GameObjectId> = assignments.iter().map(|a| a.source).collect();
    let lifelink_map: std::collections::HashMap<GameObjectId, bool> = source_ids
        .iter()
        .map(|&src| {
            let has_ll = crate::effects::calculate_effective_stats(state, src)
                .map(|s| s.keywords.contains(&KeywordAbility::Lifelink))
                .unwrap_or(false);
            (src, has_ll)
        })
        .collect();

    for assignment in assignments {
        let has_lifelink = lifelink_map
            .get(&assignment.source)
            .copied()
            .unwrap_or(false);

        match assignment.target {
            DamageTarget::Creature(obj_id) => {
                if let Some(obj) = state.objects.get_mut(&obj_id) {
                    obj.damage_marked += assignment.amount;
                }
            }
            DamageTarget::Player(pid) => {
                state.players[pid.0 as usize].life -= assignment.amount as i32;

                // Track commander damage
                if let Some(source_obj) = state.objects.get(&assignment.source) {
                    let source_card_id = source_obj.card_id;
                    let is_commander = state
                        .players
                        .iter()
                        .any(|p| p.commander == Some(source_card_id));
                    if is_commander {
                        *state.players[pid.0 as usize]
                            .commander_damage_received
                            .entry(source_card_id)
                            .or_insert(0) += assignment.amount;
                    }
                }
            }
        }

        if has_lifelink {
            if let Some(source) = state.objects.get(&assignment.source) {
                state.players[source.controller.0 as usize].life += assignment.amount as i32;
            }
        }
    }
}

pub fn tap_attackers(state: &mut GameState, combat: &CombatState) {
    let attackers_snapshot: Vec<GameObjectId> =
        combat.attackers.iter().map(|&(id, _)| id).collect();
    for attacker_id in attackers_snapshot {
        let has_vigilance = crate::effects::calculate_effective_stats(state, attacker_id)
            .map(|s| s.keywords.contains(&KeywordAbility::Vigilance))
            .unwrap_or(false);

        if !has_vigilance {
            if let Some(obj) = state.objects.get_mut(&attacker_id) {
                obj.tapped = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use mtg_types::card::{Card, CardType};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use mtg_types::object::GameObject;
    use std::collections::HashMap;

    fn make_creature_card(
        id: u64,
        name: &str,
        power: i32,
        toughness: i32,
        keywords: Vec<KeywordAbility>,
    ) -> Card {
        Card {
            id: CardId(id),
            name: name.to_string(),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            oracle_text: String::new(),
            power: Some(power),
            toughness: Some(toughness),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords,
            abilities: vec![],
        }
    }

    fn game_with_creatures(cards: Vec<Card>) -> GameState {
        let mut registry = HashMap::new();
        let mut card_ids = vec![];
        for card in &cards {
            registry.insert(card.id, card.clone());
            card_ids.push(card.id);
        }
        let filler = Card {
            id: CardId(999),
            name: "Filler".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![],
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
        registry.insert(CardId(999), filler);
        let deck = vec![CardId(999); 10];

        let config = GameConfig {
            format_rules: FormatRules::standard(),
            players: vec![
                ("Alice".to_string(), deck.clone()),
                ("Bob".to_string(), deck),
            ],
            commanders: vec![None, None],
            seed: 42,
        };
        let mut state = new_game(config, registry);

        for card_id in card_ids {
            let obj_id = state.new_object_id();
            let mut obj = GameObject::new(obj_id, card_id, PlayerId(0), Zone::Battlefield);
            obj.summoning_sick = false;
            state.objects.insert(obj_id, obj);
            state.battlefield.push(obj_id);
        }
        state
    }

    #[test]
    fn test_can_attack_basic() {
        let bear = make_creature_card(1, "Bear", 2, 2, vec![]);
        let state = game_with_creatures(vec![bear]);
        let obj_id = *state.battlefield.last().unwrap();
        assert!(can_attack(&state, obj_id).is_ok());
    }

    #[test]
    fn test_cant_attack_summoning_sick() {
        let bear = make_creature_card(1, "Bear", 2, 2, vec![]);
        let mut state = game_with_creatures(vec![bear]);
        let obj_id = *state.battlefield.last().unwrap();
        state.objects.get_mut(&obj_id).unwrap().summoning_sick = true;
        assert!(matches!(
            can_attack(&state, obj_id),
            Err(GameError::SummoningSickness)
        ));
    }

    #[test]
    fn test_haste_ignores_summoning_sickness() {
        let hasty = make_creature_card(1, "Hasty", 2, 2, vec![KeywordAbility::Haste]);
        let mut state = game_with_creatures(vec![hasty]);
        let obj_id = *state.battlefield.last().unwrap();
        state.objects.get_mut(&obj_id).unwrap().summoning_sick = true;
        assert!(can_attack(&state, obj_id).is_ok());
    }

    #[test]
    fn test_flying_blocker_check() {
        let flyer = make_creature_card(1, "Bird", 1, 1, vec![KeywordAbility::Flying]);
        let ground = make_creature_card(2, "Bear", 2, 2, vec![]);
        let reacher = make_creature_card(3, "Spider", 1, 3, vec![KeywordAbility::Reach]);
        let state = game_with_creatures(vec![flyer, ground, reacher]);

        let flyer_id = state
            .battlefield
            .iter()
            .find(|&&id| state.objects[&id].card_id == CardId(1))
            .copied()
            .unwrap();
        let ground_id = state
            .battlefield
            .iter()
            .find(|&&id| state.objects[&id].card_id == CardId(2))
            .copied()
            .unwrap();
        let reacher_id = state
            .battlefield
            .iter()
            .find(|&&id| state.objects[&id].card_id == CardId(3))
            .copied()
            .unwrap();

        assert!(can_block(&state, ground_id, flyer_id).is_err());
        assert!(can_block(&state, reacher_id, flyer_id).is_ok());
    }

    #[test]
    fn test_unblocked_damage() {
        let bear = make_creature_card(1, "Bear", 2, 2, vec![]);
        let state = game_with_creatures(vec![bear]);
        let attacker_id = *state.battlefield.last().unwrap();

        let combat = CombatState {
            attackers: vec![(attacker_id, AttackTarget::Player(PlayerId(1)))],
            blockers: vec![],
            blocker_order: Default::default(),
            blockers_declared: false,
        };

        let assignments = calculate_combat_damage(&state, &combat);
        assert_eq!(assignments.len(), 1);
        assert_eq!(assignments[0].amount, 2);
        assert!(matches!(
            assignments[0].target,
            DamageTarget::Player(PlayerId(1))
        ));
    }

    #[test]
    fn test_trample_excess_damage() {
        let trampler = make_creature_card(1, "Trampler", 5, 5, vec![KeywordAbility::Trample]);
        let blocker_card = make_creature_card(2, "Wall", 0, 2, vec![]);
        let mut state = game_with_creatures(vec![trampler]);

        let blocker_id = state.new_object_id();
        let blocker = GameObject::new(blocker_id, CardId(2), PlayerId(1), Zone::Battlefield);
        state.objects.insert(blocker_id, blocker);
        state.battlefield.push(blocker_id);
        state.card_registry.insert(CardId(2), blocker_card);

        let attacker_id = state
            .battlefield
            .iter()
            .find(|&&id| state.objects[&id].card_id == CardId(1))
            .copied()
            .unwrap();

        let combat = CombatState {
            attackers: vec![(attacker_id, AttackTarget::Player(PlayerId(1)))],
            blockers: vec![(blocker_id, attacker_id)],
            blocker_order: Default::default(),
            blockers_declared: false,
        };

        let assignments = calculate_combat_damage(&state, &combat);
        let player_damage: u32 = assignments
            .iter()
            .filter(|a| matches!(a.target, DamageTarget::Player(_)))
            .map(|a| a.amount)
            .sum();
        assert_eq!(player_damage, 3); // 5 - 2 toughness = 3 trample
    }

    #[test]
    fn test_deathtouch_plus_trample() {
        let dt_trampler = make_creature_card(
            1,
            "DT",
            5,
            5,
            vec![KeywordAbility::Deathtouch, KeywordAbility::Trample],
        );
        let blocker_card = make_creature_card(2, "Wall", 0, 10, vec![]);
        let mut state = game_with_creatures(vec![dt_trampler]);

        let blocker_id = state.new_object_id();
        let blocker = GameObject::new(blocker_id, CardId(2), PlayerId(1), Zone::Battlefield);
        state.objects.insert(blocker_id, blocker);
        state.battlefield.push(blocker_id);
        state.card_registry.insert(CardId(2), blocker_card);

        let attacker_id = state
            .battlefield
            .iter()
            .find(|&&id| state.objects[&id].card_id == CardId(1))
            .copied()
            .unwrap();

        let combat = CombatState {
            attackers: vec![(attacker_id, AttackTarget::Player(PlayerId(1)))],
            blockers: vec![(blocker_id, attacker_id)],
            blocker_order: Default::default(),
            blockers_declared: false,
        };

        let assignments = calculate_combat_damage(&state, &combat);
        let player_damage: u32 = assignments
            .iter()
            .filter(|a| matches!(a.target, DamageTarget::Player(_)))
            .map(|a| a.amount)
            .sum();
        assert_eq!(player_damage, 4); // deathtouch: 1 to blocker, 4 tramples
    }

    #[test]
    fn test_lifelink() {
        let lifelinker = make_creature_card(1, "Healer", 3, 3, vec![KeywordAbility::Lifelink]);
        let mut state = game_with_creatures(vec![lifelinker]);
        let attacker_id = *state.battlefield.last().unwrap();

        let combat = CombatState {
            attackers: vec![(attacker_id, AttackTarget::Player(PlayerId(1)))],
            blockers: vec![],
            blocker_order: Default::default(),
            blockers_declared: false,
        };

        let assignments = calculate_combat_damage(&state, &combat);
        let initial_life = state.players[0].life;
        apply_combat_damage(&mut state, &assignments);
        assert_eq!(state.players[0].life, initial_life + 3);
        assert_eq!(state.players[1].life, 17);
    }

    #[test]
    fn test_vigilance_no_tap() {
        let vigilant = make_creature_card(1, "Vigilant", 2, 2, vec![KeywordAbility::Vigilance]);
        let mut state = game_with_creatures(vec![vigilant]);
        let attacker_id = *state.battlefield.last().unwrap();

        let combat = CombatState {
            attackers: vec![(attacker_id, AttackTarget::Player(PlayerId(1)))],
            blockers: vec![],
            blocker_order: Default::default(),
            blockers_declared: false,
        };

        tap_attackers(&mut state, &combat);
        assert!(!state.objects[&attacker_id].tapped);
    }
}
