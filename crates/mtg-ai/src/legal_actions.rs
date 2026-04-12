//! Enumerate legal actions and convert to tool definitions.

use mtg_engine::game::GameState;
use mtg_types::ability::AbilityDef;
use mtg_types::action::{Action, AttackTarget, Target};
use mtg_types::color::Color;
use mtg_types::effect::Effect;
use mtg_types::mana::{ManaCost, ManaSymbol};
use mtg_types::object::GameObjectId;
use mtg_types::player::PlayerId;

/// A legal action with a description for the LLM.
#[derive(Debug, Clone)]
pub struct LegalAction {
    pub action: Action,
    pub tool_name: String,
    pub description: String,
}

/// Enumerate all legal actions for a player in the current game state.
pub fn enumerate_legal_actions(state: &GameState, player_id: PlayerId) -> Vec<LegalAction> {
    let mut actions = Vec::new();
    let player = state.player(player_id);

    // Always can pass priority
    actions.push(LegalAction {
        action: Action::PassPriority,
        tool_name: "pass_priority".to_string(),
        description: "Pass priority to the next player".to_string(),
    });

    // Check if it's a prompt -- if so, only MakeChoice actions
    if let Some(prompt) = &state.prompt {
        if prompt.player == player_id {
            // Handle prompts -- for now just return pass
            return actions;
        }
    }

    let is_active = state.turn_order[state.active_player_index] == player_id;
    let is_main = state.turn_phase.step.allows_sorcery_speed();
    let stack_empty = state.stack.is_empty();

    // Tap lands for mana (mana abilities -- always available if untapped)
    for &obj_id in &state.battlefield {
        if let Some(obj) = state.object(obj_id) {
            let stats = mtg_engine::effects::calculate_effective_stats(state, obj_id);
            let controller = stats
                .as_ref()
                .map(|s| s.controller)
                .unwrap_or(obj.controller);
            if controller != player_id || obj.tapped {
                continue;
            }
            if let Some(card) = state.card(obj.card_id) {
                for (i, ability) in card.abilities.iter().enumerate() {
                    if let AbilityDef::Activated(act) = ability {
                        if act.tap_cost {
                            if let Effect::AddMana { .. } = &act.effect {
                                let clean_name = card
                                    .name
                                    .to_lowercase()
                                    .replace(' ', "_")
                                    .replace(['-', '\'', ','], "");
                                actions.push(LegalAction {
                                    action: Action::ActivateAbility(obj_id, i, vec![]),
                                    tool_name: format!("tap_{}_for_mana_{}", clean_name, obj_id.0),
                                    description: format!(
                                        "Tap {} [{}] for mana",
                                        card.name, obj_id.0
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // Play lands (main phase, active player, stack empty, land plays remaining)
    if is_active && is_main && stack_empty && player.can_play_land() {
        for &obj_id in &player.hand {
            if let Some(obj) = state.object(obj_id) {
                if let Some(card) = state.card(obj.card_id) {
                    if card.is_land() {
                        let clean_name = card
                            .name
                            .to_lowercase()
                            .replace(' ', "_")
                            .replace(['-', '\'', ','], "");
                        actions.push(LegalAction {
                            action: Action::PlayLand(obj_id),
                            tool_name: format!("play_land_{}_{}", clean_name, obj_id.0),
                            description: format!("Play {} [{}] from hand", card.name, obj_id.0),
                        });
                    }
                }
            }
        }
    }

    // Cast spells (check mana availability)
    for &obj_id in &player.hand {
        if let Some(obj) = state.object(obj_id) {
            if let Some(card) = state.card(obj.card_id) {
                if card.is_land() {
                    continue;
                }
                if !player.mana_pool.can_pay(&card.mana_cost) {
                    continue;
                }

                // Check timing: instants/flash anytime, sorcery-speed only main phase
                let can_cast = card.has_flash() || (is_active && is_main && stack_empty);
                if !can_cast {
                    continue;
                }

                let clean_name = card
                    .name
                    .to_lowercase()
                    .replace(' ', "_")
                    .replace(['-', '\'', ','], "");

                // For targeted spells, enumerate targets
                let needs_target = card.abilities.iter().any(|a| match a {
                    AbilityDef::Activated(act) => act.target.is_some(),
                    _ => false,
                });

                if needs_target {
                    // Target each opponent
                    for &opp_id in &state.turn_order {
                        if opp_id == player_id {
                            continue;
                        }
                        if state.player(opp_id).has_lost {
                            continue;
                        }
                        actions.push(LegalAction {
                            action: Action::CastSpell(obj_id, vec![Target::Player(opp_id)]),
                            tool_name: format!(
                                "cast_{}_at_player_{}_{}",
                                clean_name,
                                opp_id.0 + 1,
                                obj_id.0
                            ),
                            description: format!(
                                "Cast {} [{}] targeting Player {}",
                                card.name,
                                obj_id.0,
                                opp_id.0 + 1
                            ),
                        });
                    }
                    // Target each creature on the battlefield
                    for &target_id in &state.battlefield {
                        if let Some(target_obj) = state.object(target_id) {
                            if let Some(target_card) = state.card(target_obj.card_id) {
                                if target_card.is_creature() {
                                    actions.push(LegalAction {
                                        action: Action::CastSpell(
                                            obj_id,
                                            vec![Target::Object(target_id)],
                                        ),
                                        tool_name: format!(
                                            "cast_{}_at_{}_{}",
                                            clean_name, target_id.0, obj_id.0
                                        ),
                                        description: format!(
                                            "Cast {} [{}] targeting {} [{}]",
                                            card.name, obj_id.0, target_card.name, target_id.0
                                        ),
                                    });
                                }
                            }
                        }
                    }
                } else {
                    actions.push(LegalAction {
                        action: Action::CastSpell(obj_id, vec![]),
                        tool_name: format!("cast_{}_{}", clean_name, obj_id.0),
                        description: format!(
                            "Cast {} [{}] (costs {})",
                            card.name,
                            obj_id.0,
                            format_cost(&card.mana_cost)
                        ),
                    });
                }
            }
        }
    }

    // Declare Attackers
    if state.turn_phase.step == mtg_engine::turn::Step::DeclareAttackers
        && is_active
        && state.combat_state.is_none()
    {
        // Enumerate eligible attackers
        let mut eligible: Vec<(GameObjectId, String)> = vec![];
        for &obj_id in &state.battlefield {
            if let Some(obj) = state.object(obj_id) {
                let stats = mtg_engine::effects::calculate_effective_stats(state, obj_id);
                let controller = stats
                    .as_ref()
                    .map(|s| s.controller)
                    .unwrap_or(obj.controller);
                if controller != player_id {
                    continue;
                }
                if mtg_engine::combat::can_attack(state, obj_id).is_ok() {
                    let name = state
                        .card(obj.card_id)
                        .map(|c| c.name.clone())
                        .unwrap_or_default();
                    eligible.push((obj_id, name));
                }
            }
        }

        // Option: attack with no creatures
        actions.push(LegalAction {
            action: Action::DeclareAttackers(vec![]),
            tool_name: "declare_no_attackers".to_string(),
            description: "Don't attack this turn".to_string(),
        });

        // Option: attack with each individual creature
        for &(obj_id, ref name) in &eligible {
            // Attack the first alive opponent
            for &opp_id in &state.turn_order {
                if opp_id == player_id || state.player(opp_id).has_lost {
                    continue;
                }
                actions.push(LegalAction {
                    action: Action::DeclareAttackers(vec![(obj_id, AttackTarget::Player(opp_id))]),
                    tool_name: format!("attack_with_{}_{}", obj_id.0, opp_id.0),
                    description: format!(
                        "Attack Player {} with {} [{}]",
                        opp_id.0 + 1,
                        name,
                        obj_id.0
                    ),
                });
                break;
            }
        }

        // Option: attack with all eligible creatures
        if eligible.len() > 1 {
            let all_attackers: Vec<(GameObjectId, AttackTarget)> = eligible
                .iter()
                .filter_map(|&(id, _)| {
                    state
                        .turn_order
                        .iter()
                        .find(|&&opp| opp != player_id && !state.player(opp).has_lost)
                        .map(|&opp| (id, AttackTarget::Player(opp)))
                })
                .collect();
            if !all_attackers.is_empty() {
                let names: Vec<String> = eligible.iter().map(|(_, n)| n.clone()).collect();
                actions.push(LegalAction {
                    action: Action::DeclareAttackers(all_attackers),
                    tool_name: "attack_with_all".to_string(),
                    description: format!("Attack with all creatures: {}", names.join(", ")),
                });
            }
        }
    }

    // Declare Blockers
    if state.turn_phase.step == mtg_engine::turn::Step::DeclareBlockers
        && !is_active
        && state
            .combat_state
            .as_ref()
            .is_some_and(|c| !c.blockers_declared && !c.attackers.is_empty())
    {
        let combat = state.combat_state.as_ref().unwrap();

        // Option: no blockers
        actions.push(LegalAction {
            action: Action::DeclareBlockers(vec![]),
            tool_name: "declare_no_blockers".to_string(),
            description: "Don't block any attackers".to_string(),
        });

        // For each attacker, offer each eligible blocker
        for &(atk_id, _) in &combat.attackers {
            let atk_name = state
                .object(atk_id)
                .and_then(|o| state.card(o.card_id))
                .map(|c| c.name.clone())
                .unwrap_or_default();

            for &obj_id in &state.battlefield {
                if let Some(obj) = state.object(obj_id) {
                    let stats = mtg_engine::effects::calculate_effective_stats(state, obj_id);
                    let controller = stats
                        .as_ref()
                        .map(|s| s.controller)
                        .unwrap_or(obj.controller);
                    if controller != player_id {
                        continue;
                    }
                    if mtg_engine::combat::can_block(state, obj_id, atk_id).is_ok() {
                        let blk_name = state
                            .card(obj.card_id)
                            .map(|c| c.name.clone())
                            .unwrap_or_default();
                        actions.push(LegalAction {
                            action: Action::DeclareBlockers(vec![(obj_id, atk_id)]),
                            tool_name: format!("block_{}_with_{}_{}", atk_id.0, obj_id.0, atk_id.0),
                            description: format!(
                                "Block {} [{}] with {} [{}]",
                                atk_name, atk_id.0, blk_name, obj_id.0
                            ),
                        });
                    }
                }
            }
        }
    }

    actions
}

fn format_cost(cost: &ManaCost) -> String {
    if cost.symbols.is_empty() {
        return "free".to_string();
    }
    cost.symbols
        .iter()
        .map(|s| match s {
            ManaSymbol::Colored(c) => match c {
                Color::White => "{W}",
                Color::Blue => "{U}",
                Color::Black => "{B}",
                Color::Red => "{R}",
                Color::Green => "{G}",
            }
            .to_string(),
            ManaSymbol::Generic(n) => format!("{{{}}}", n),
            ManaSymbol::Colorless(n) => format!("{{C{}}}", n),
            ManaSymbol::X => "{X}".to_string(),
        })
        .collect::<Vec<_>>()
        .join("")
}
