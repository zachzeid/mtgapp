use mtg_types::action::{Action, Choice};
use mtg_types::error::GameError;
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;
use mtg_types::zone::Zone;

use crate::game::GameState;
use crate::priority;
use crate::sba;
use crate::stack;
use crate::zones;

pub fn apply_action(
    state: &GameState,
    player_id: PlayerId,
    action: &Action,
) -> Result<GameState, GameError> {
    if state.game_over {
        return Err(GameError::GameOver);
    }
    if state.players[player_id.0 as usize].has_lost {
        return Err(GameError::PlayerAlreadyLost(player_id));
    }

    let mut new_state = state.clone();

    // If there's a prompt, only MakeChoice and Concede are allowed
    if new_state.has_prompt() {
        match action {
            Action::MakeChoice(choice) => {
                handle_make_choice(&mut new_state, player_id, choice)?;
            }
            Action::Concede => {
                handle_concede(&mut new_state, player_id)?;
            }
            _ => {
                let prompt = new_state.prompt.as_ref().unwrap();
                return Err(GameError::ChoiceRequired(
                    prompt.player,
                    format!("must respond to prompt: {:?}", prompt.kind),
                ));
            }
        }
    } else {
        match action {
            Action::PassPriority => handle_pass_priority(&mut new_state, player_id)?,
            Action::PlayLand(obj_id) => handle_play_land(&mut new_state, player_id, *obj_id)?,
            Action::CastSpell(obj_id, targets) => {
                stack::cast_spell(&mut new_state, player_id, *obj_id, targets.clone())?;
            }
            Action::ActivateAbility(obj_id, ability_index, targets) => {
                stack::activate_ability(
                    &mut new_state,
                    player_id,
                    *obj_id,
                    *ability_index,
                    targets.clone(),
                )?;
            }
            Action::MakeChoice(choice) => {
                handle_make_choice(&mut new_state, player_id, choice)?;
            }
            Action::Concede => handle_concede(&mut new_state, player_id)?,
            Action::DeclareAttackers(attackers) => {
                handle_declare_attackers(&mut new_state, player_id, attackers)?;
            }
            Action::DeclareBlockers(blockers) => {
                handle_declare_blockers(&mut new_state, player_id, blockers)?;
            }
            _ => return Err(GameError::IllegalAction(action.clone())),
        }
    }

    // Check and apply state-based actions
    loop {
        let sbas = sba::check_state_based_actions(&new_state);
        if sbas.is_empty() {
            break;
        }
        apply_state_based_actions(&mut new_state, &sbas);
    }

    let alive = new_state.alive_players();
    if alive.len() <= 1 {
        new_state.game_over = true;
        if alive.len() == 1 {
            new_state.winner = Some(alive[0]);
        }
    }

    Ok(new_state)
}

fn handle_pass_priority(state: &mut GameState, player_id: PlayerId) -> Result<(), GameError> {
    let holder = state
        .priority_holder()
        .ok_or(GameError::NoPriority(player_id))?;
    if holder != player_id {
        return Err(GameError::NoPriority(player_id));
    }

    let all_passed = priority::pass_priority(state);

    if all_passed {
        // Check if we need to resolve combat damage
        if (state.turn_phase.step == crate::turn::Step::CombatDamage
            || state.turn_phase.step == crate::turn::Step::FirstStrikeDamage)
            && state.stack.is_empty()
        {
            resolve_combat_damage(state)?;
            // After damage, run SBAs and triggers
            loop {
                let sbas = sba::check_state_based_actions(state);
                if sbas.is_empty() {
                    break;
                }
                apply_state_based_actions(state, &sbas);
            }
            crate::triggers::post_resolution_trigger_loop(state);
            // Advance to next step
            let turn_over = priority::advance_step(state);
            if turn_over {
                start_new_turn(state);
            }
            return Ok(());
        }

        if state.stack.is_empty() {
            let turn_over = priority::advance_step(state);
            if turn_over {
                start_new_turn(state);
            }
        } else {
            // Resolve top of stack
            stack::resolve_top_of_stack(state)?;

            // Post-resolution SBA loop
            loop {
                let sbas = sba::check_state_based_actions(state);
                if sbas.is_empty() {
                    break;
                }
                apply_state_based_actions(state, &sbas);
            }

            // Check for triggered abilities
            crate::triggers::post_resolution_trigger_loop(state);

            // Give active player priority after resolution
            priority::give_priority_to_active_player(state);
        }
    }

    Ok(())
}

fn handle_play_land(
    state: &mut GameState,
    player_id: PlayerId,
    obj_id: GameObjectId,
) -> Result<(), GameError> {
    let holder = state
        .priority_holder()
        .ok_or(GameError::NoPriority(player_id))?;
    if holder != player_id {
        return Err(GameError::NoPriority(player_id));
    }
    if !state.turn_phase.step.allows_sorcery_speed() {
        return Err(GameError::SorcerySpeedOnly);
    }
    let active = state.turn_order[state.active_player_index];
    if player_id != active {
        return Err(GameError::NotYourTurn(player_id));
    }
    if !state.stack.is_empty() {
        return Err(GameError::SorcerySpeedOnly);
    }

    let player = &state.players[player_id.0 as usize];
    if !player.can_play_land() {
        return Err(GameError::NoLandPlaysRemaining);
    }

    let obj = state
        .objects
        .get(&obj_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;
    if obj.zone != Zone::Hand {
        return Err(GameError::WrongZone(obj_id, Zone::Hand));
    }
    let card = state
        .card_registry
        .get(&obj.card_id)
        .ok_or(GameError::ObjectNotFound(obj_id))?;
    if !card.is_land() {
        return Err(GameError::IllegalAction(Action::PlayLand(obj_id)));
    }

    let new_id = zones::move_object(state, obj_id, Zone::Battlefield)?;
    state.players[player_id.0 as usize].lands_played_this_turn += 1;
    crate::effects::register_static_effects(state, new_id);
    crate::replacement::apply_etb_modifications(state, new_id);

    // Emit ETB event for the land
    state
        .pending_events
        .push(mtg_types::event::GameEvent::ObjectEnteredBattlefield {
            object_id: new_id,
            controller: player_id,
        });

    priority::reset_passes(state);

    Ok(())
}

/// Start a new turn: advance the active player, execute untap, advance to upkeep.
fn start_new_turn(state: &mut GameState) {
    priority::start_next_turn(state);
    if state.game_over {
        return;
    }
    // start_next_turn sets phase to Untap — execute it directly
    crate::turn_actions::execute_untap_step(state);
    // Advance from Untap to Upkeep (which has priority)
    priority::advance_step(state);
}

fn handle_concede(state: &mut GameState, player_id: PlayerId) -> Result<(), GameError> {
    state.players[player_id.0 as usize].has_lost = true;
    Ok(())
}

fn handle_make_choice(
    state: &mut GameState,
    player_id: PlayerId,
    choice: &Choice,
) -> Result<(), GameError> {
    let prompt = state
        .prompt
        .as_ref()
        .ok_or(GameError::IllegalAction(Action::MakeChoice(choice.clone())))?;

    if prompt.player != player_id {
        return Err(GameError::ChoiceRequired(
            prompt.player,
            "wrong player for this choice".to_string(),
        ));
    }

    match &prompt.kind {
        mtg_types::prompt::PromptKind::LegendaryChoice { options, .. } => {
            if let Choice::ChooseCards(kept) = choice {
                if kept.len() != 1 || !options.contains(&kept[0]) {
                    return Err(GameError::InvalidTarget(
                        "must choose exactly one legendary to keep".to_string(),
                    ));
                }
                let keep = kept[0];
                let others: Vec<GameObjectId> =
                    options.iter().copied().filter(|&id| id != keep).collect();
                state.prompt = None;
                for obj_id in others {
                    let _ = zones::move_object(state, obj_id, Zone::Graveyard);
                }
                Ok(())
            } else {
                Err(GameError::InvalidTarget(
                    "expected ChooseCards for legendary choice".to_string(),
                ))
            }
        }
        mtg_types::prompt::PromptKind::OrderTriggers(_) => {
            // Will be fully implemented with trigger system
            state.prompt = None;
            Ok(())
        }
        mtg_types::prompt::PromptKind::ChooseTargets { .. } => {
            // Will be fully implemented with trigger system
            state.prompt = None;
            Ok(())
        }
        mtg_types::prompt::PromptKind::CommanderZoneChoice {
            commander_obj_id,
            original_destination,
            ..
        } => {
            let obj_id = *commander_obj_id;
            let orig_dest = *original_destination;
            state.prompt = None;
            // ChooseYesNo(true) = go to command zone; ChooseYesNo(false) = proceed normally
            match choice {
                Choice::ChooseYesNo(true) => {
                    // Commander goes to command zone instead
                    let _ = zones::move_object(state, obj_id, mtg_types::zone::Zone::Command);
                }
                _ => {
                    // Proceed with original destination
                    let _ = zones::move_object(state, obj_id, orig_dest);
                }
            }
            Ok(())
        }
    }
}

fn handle_declare_attackers(
    state: &mut GameState,
    player_id: PlayerId,
    attackers: &[(GameObjectId, mtg_types::action::AttackTarget)],
) -> Result<(), GameError> {
    // Must have priority
    let holder = state
        .priority_holder()
        .ok_or(GameError::NoPriority(player_id))?;
    if holder != player_id {
        return Err(GameError::NoPriority(player_id));
    }
    // Must be DeclareAttackers step
    if state.turn_phase.step != crate::turn::Step::DeclareAttackers {
        return Err(GameError::IllegalAction(
            mtg_types::action::Action::DeclareAttackers(attackers.to_vec()),
        ));
    }
    // Must be active player
    let active = state.turn_order[state.active_player_index];
    if player_id != active {
        return Err(GameError::NotYourTurn(player_id));
    }

    // Validate each attacker
    for &(obj_id, _) in attackers {
        crate::combat::can_attack(state, obj_id)?;
        // Verify the attacker is controlled by this player
        if let Some(obj) = state.objects.get(&obj_id) {
            let stats = crate::effects::calculate_effective_stats(state, obj_id);
            let controller = stats.map(|s| s.controller).unwrap_or(obj.controller);
            if controller != player_id {
                return Err(GameError::IllegalAction(
                    mtg_types::action::Action::DeclareAttackers(attackers.to_vec()),
                ));
            }
        }
    }

    // Create combat state and tap attackers
    let combat = crate::combat::CombatState {
        attackers: attackers.to_vec(),
        blockers: vec![],
        blocker_order: std::collections::HashMap::new(),
        blockers_declared: false,
    };
    crate::combat::tap_attackers(state, &combat);
    state.combat_state = Some(combat);

    priority::reset_passes(state);
    Ok(())
}

fn handle_declare_blockers(
    state: &mut GameState,
    player_id: PlayerId,
    blockers: &[(GameObjectId, GameObjectId)],
) -> Result<(), GameError> {
    // Must have priority
    let holder = state
        .priority_holder()
        .ok_or(GameError::NoPriority(player_id))?;
    if holder != player_id {
        return Err(GameError::NoPriority(player_id));
    }
    // Must be DeclareBlockers step
    if state.turn_phase.step != crate::turn::Step::DeclareBlockers {
        return Err(GameError::IllegalAction(
            mtg_types::action::Action::DeclareBlockers(blockers.to_vec()),
        ));
    }
    // Must NOT be the active player (defending player blocks)
    let active = state.turn_order[state.active_player_index];
    if player_id == active {
        return Err(GameError::IllegalAction(
            mtg_types::action::Action::DeclareBlockers(blockers.to_vec()),
        ));
    }

    // Validate each blocker
    for &(blocker_id, attacker_id) in blockers {
        crate::combat::can_block(state, blocker_id, attacker_id)?;
        // Verify blocker is controlled by this player
        if let Some(obj) = state.objects.get(&blocker_id) {
            let stats = crate::effects::calculate_effective_stats(state, blocker_id);
            let controller = stats.map(|s| s.controller).unwrap_or(obj.controller);
            if controller != player_id {
                return Err(GameError::InvalidBlocker(
                    "blocker not controlled by declaring player".to_string(),
                ));
            }
        }
    }

    // Store blockers on combat state
    if state.combat_state.is_none() {
        return Err(GameError::IllegalAction(
            mtg_types::action::Action::DeclareBlockers(blockers.to_vec()),
        ));
    }

    {
        let combat = state.combat_state.as_mut().unwrap();
        combat.blockers = blockers.to_vec();
        combat.blockers_declared = true;

        // Auto-order blockers for attackers with 2+ blockers
        let mut blocker_counts: std::collections::HashMap<GameObjectId, Vec<GameObjectId>> =
            std::collections::HashMap::new();
        for &(blocker_id, attacker_id) in blockers {
            blocker_counts
                .entry(attacker_id)
                .or_default()
                .push(blocker_id);
        }
        for (attacker_id, blocker_list) in blocker_counts {
            if blocker_list.len() >= 2 {
                combat.blocker_order.insert(attacker_id, blocker_list);
            }
        }
    }

    // Validate menace — clone combat to satisfy borrow checker
    let combat_snapshot = state.combat_state.as_ref().unwrap().clone();
    crate::combat::validate_menace(state, &combat_snapshot)?;

    priority::reset_passes(state);
    Ok(())
}

fn resolve_combat_damage(state: &mut GameState) -> Result<(), GameError> {
    let combat = match &state.combat_state {
        Some(c) => c.clone(),
        None => return Ok(()), // no combat happening
    };

    let is_first_strike_step = state.turn_phase.step == crate::turn::Step::FirstStrikeDamage;

    let mut assignments = crate::combat::calculate_combat_damage(state, &combat);

    if is_first_strike_step {
        // Only creatures with first strike or double strike deal damage
        assignments.retain(|a| {
            let stats = crate::effects::calculate_effective_stats(state, a.source);
            stats.is_some_and(|s| {
                s.keywords
                    .contains(&mtg_types::ability::KeywordAbility::FirstStrike)
                    || s.keywords
                        .contains(&mtg_types::ability::KeywordAbility::DoubleStrike)
            })
        });
    } else {
        // Regular damage step: check if there was a first strike step
        let had_first_strike = combat.attackers.iter().any(|&(id, _)| {
            crate::effects::calculate_effective_stats(state, id).is_some_and(|s| {
                s.keywords
                    .contains(&mtg_types::ability::KeywordAbility::FirstStrike)
                    || s.keywords
                        .contains(&mtg_types::ability::KeywordAbility::DoubleStrike)
            })
        }) || combat.blockers.iter().any(|&(id, _)| {
            crate::effects::calculate_effective_stats(state, id).is_some_and(|s| {
                s.keywords
                    .contains(&mtg_types::ability::KeywordAbility::FirstStrike)
                    || s.keywords
                        .contains(&mtg_types::ability::KeywordAbility::DoubleStrike)
            })
        });

        if had_first_strike {
            // Filter out creatures with ONLY first strike (they already dealt damage)
            // Keep: no first/double strike (haven't dealt yet), double strike (deal again)
            assignments.retain(|a| {
                let stats = crate::effects::calculate_effective_stats(state, a.source);
                stats.is_none_or(|s| {
                    let has_first = s
                        .keywords
                        .contains(&mtg_types::ability::KeywordAbility::FirstStrike);
                    let has_double = s
                        .keywords
                        .contains(&mtg_types::ability::KeywordAbility::DoubleStrike);
                    !has_first || has_double // keep if no first strike, or has double strike
                })
            });
        }
    }

    crate::combat::apply_combat_damage(state, &assignments);
    Ok(())
}

fn apply_state_based_actions(state: &mut GameState, sbas: &[sba::StateBasedAction]) {
    for sba_action in sbas {
        match sba_action {
            sba::StateBasedAction::PlayerLoses(pid, _) => {
                state.players[pid.0 as usize].has_lost = true;
            }
            sba::StateBasedAction::CreatureDies(obj_id, _) => {
                if let Some(obj) = state.objects.get(obj_id) {
                    let card_id = obj.card_id;
                    let owner = obj.owner;
                    state
                        .pending_events
                        .push(mtg_types::event::GameEvent::ObjectDied {
                            object_id: *obj_id,
                            card_id,
                            owner,
                        });
                }
                let _ = zones::move_object(state, *obj_id, Zone::Graveyard);
            }
            sba::StateBasedAction::CountersCancelOut(obj_id) => {
                sba::cancel_counters(state, *obj_id);
            }
            sba::StateBasedAction::TokenCeasesToExist(obj_id) => {
                state.objects.remove(obj_id);
            }
            sba::StateBasedAction::LegendaryRule(controller, name, options) => {
                state.prompt = Some(mtg_types::prompt::EnginePrompt {
                    player: *controller,
                    kind: mtg_types::prompt::PromptKind::LegendaryChoice {
                        name: name.clone(),
                        options: options.clone(),
                    },
                });
            }
            sba::StateBasedAction::AuraFallsOff(obj_id) => {
                let _ = zones::move_object(state, *obj_id, Zone::Graveyard);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{new_game, GameConfig};
    use crate::turn::{Phase, Step, TurnPhase};
    use crate::zones::draw_opening_hands;
    use mtg_types::card::{Card, CardId, CardType, Supertype};
    use mtg_types::color::ColorSet;
    use mtg_types::format::FormatRules;
    use mtg_types::mana::ManaCost;
    use std::collections::HashMap;

    use crate::mana;
    use mtg_types::ability::{AbilityDef, ActivatedAbility, TargetSpec};
    use mtg_types::action::Target;
    use mtg_types::color::Color;
    use mtg_types::effect::{DamageAmount, Effect, TargetRef};

    fn setup_game() -> GameState {
        let forest = Card {
            id: CardId(1),
            name: "Forest".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![Supertype::Basic],
            card_types: vec![CardType::Land],
            subtypes: vec!["Forest".to_string()],
            oracle_text: "{T}: Add {G}".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![],
        };
        let mut registry = HashMap::new();
        registry.insert(CardId(1), forest);

        let deck = vec![CardId(1); 20];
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
        draw_opening_hands(&mut state, 7).unwrap();

        state.turn_phase = TurnPhase {
            phase: Phase::PreCombatMain,
            step: Step::Main,
        };
        priority::give_priority_to_active_player(&mut state);
        state
    }

    fn setup_game_with_spells() -> GameState {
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
        let bolt = Card {
            id: CardId(3),
            name: "Lightning Bolt".to_string(),
            mana_cost: ManaCost::parse("{R}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: String::new(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Red]),
            keywords: vec![],
            abilities: vec![AbilityDef::Activated(ActivatedAbility {
                mana_cost: ManaCost::new(),
                tap_cost: false,
                additional_costs: vec![],
                effect: Effect::Damage {
                    amount: DamageAmount::Fixed(3),
                    target: TargetRef::Chosen(0),
                },
                target: Some(TargetSpec::AnyTarget),
            })],
        };

        let mut registry = HashMap::new();
        registry.insert(CardId(1), forest);
        registry.insert(CardId(3), bolt);

        let deck: Vec<CardId> = std::iter::repeat_n(CardId(1), 15)
            .chain(std::iter::repeat_n(CardId(3), 5))
            .collect();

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
        draw_opening_hands(&mut state, 7).unwrap();
        state.turn_phase = TurnPhase {
            phase: Phase::PreCombatMain,
            step: Step::Main,
        };
        priority::give_priority_to_active_player(&mut state);
        mana::add_mana(&mut state, PlayerId(0), Color::Red, 5);
        state
    }

    fn find_in_hand(state: &GameState, player: PlayerId, card_id: CardId) -> Option<GameObjectId> {
        state.players[player.0 as usize]
            .hand
            .iter()
            .find(|&&obj_id| state.objects.get(&obj_id).map(|o| o.card_id) == Some(card_id))
            .copied()
    }

    #[test]
    fn test_play_land() {
        let state = setup_game();
        let land_id = state.players[0].hand[0];
        let new_state = apply_action(&state, PlayerId(0), &Action::PlayLand(land_id)).unwrap();
        assert!(new_state.players[0].hand.len() < state.players[0].hand.len());
        assert_eq!(new_state.players[0].lands_played_this_turn, 1);
        assert!(new_state.battlefield.len() > state.battlefield.len());
    }

    #[test]
    fn test_cannot_play_two_lands() {
        let state = setup_game();
        let land1 = state.players[0].hand[0];
        let state = apply_action(&state, PlayerId(0), &Action::PlayLand(land1)).unwrap();
        let land2 = state.players[0].hand[0];
        let result = apply_action(&state, PlayerId(0), &Action::PlayLand(land2));
        assert!(matches!(result, Err(GameError::NoLandPlaysRemaining)));
    }

    #[test]
    fn test_pass_priority() {
        let state = setup_game();
        let state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
        assert_eq!(state.priority_holder(), Some(PlayerId(1)));
        let state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
        assert_eq!(state.turn_phase.step, Step::BeginCombat);
    }

    #[test]
    fn test_concede() {
        let state = setup_game();
        let new_state = apply_action(&state, PlayerId(1), &Action::Concede).unwrap();
        assert!(new_state.players[1].has_lost);
        assert!(new_state.game_over);
        assert_eq!(new_state.winner, Some(PlayerId(0)));
    }

    #[test]
    fn test_wrong_player_no_priority() {
        let state = setup_game();
        let result = apply_action(&state, PlayerId(1), &Action::PassPriority);
        assert!(matches!(result, Err(GameError::NoPriority(_))));
    }

    #[test]
    fn test_game_over_rejects_actions() {
        let mut state = setup_game();
        state.game_over = true;
        let result = apply_action(&state, PlayerId(0), &Action::PassPriority);
        assert!(matches!(result, Err(GameError::GameOver)));
    }

    #[test]
    fn test_cast_spell_via_action() {
        let state = setup_game_with_spells();
        let bolt_id = find_in_hand(&state, PlayerId(0), CardId(3)).unwrap();
        let new_state = apply_action(
            &state,
            PlayerId(0),
            &Action::CastSpell(bolt_id, vec![Target::Player(PlayerId(1))]),
        )
        .unwrap();
        assert_eq!(new_state.stack.len(), 1);
    }

    #[test]
    fn test_cast_and_resolve_bolt() {
        let state = setup_game_with_spells();
        let bolt_id = find_in_hand(&state, PlayerId(0), CardId(3)).unwrap();

        // Cast bolt targeting Bob
        let state = apply_action(
            &state,
            PlayerId(0),
            &Action::CastSpell(bolt_id, vec![Target::Player(PlayerId(1))]),
        )
        .unwrap();

        // Both pass — bolt resolves
        let state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();
        let state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();

        assert_eq!(state.players[1].life, 17);
        assert!(state.stack.is_empty());
    }

    #[test]
    fn test_respond_to_spell() {
        let mut state = setup_game_with_spells();
        mana::add_mana(&mut state, PlayerId(1), Color::Red, 3);

        let bolt_id = find_in_hand(&state, PlayerId(0), CardId(3)).unwrap();

        // Alice casts bolt targeting Bob
        let state = apply_action(
            &state,
            PlayerId(0),
            &Action::CastSpell(bolt_id, vec![Target::Player(PlayerId(1))]),
        )
        .unwrap();

        // Alice passes
        let state = apply_action(&state, PlayerId(0), &Action::PassPriority).unwrap();

        // Bob has priority — could respond
        assert_eq!(state.priority_holder(), Some(PlayerId(1)));
        assert_eq!(state.stack.len(), 1);

        // Bob passes too — bolt resolves
        let state = apply_action(&state, PlayerId(1), &Action::PassPriority).unwrap();
        assert_eq!(state.players[1].life, 17);
    }
}
