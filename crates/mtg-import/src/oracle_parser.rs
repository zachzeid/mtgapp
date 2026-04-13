use regex::Regex;

use mtg_types::ability::{
    AbilityDef, ActivatedAbility, CardFilter, KeywordAbility, TargetSpec, TriggerCondition,
    TriggeredAbility,
};
use mtg_types::card::CardType;
use mtg_types::effect::{DamageAmount, Duration, Effect, LifeAmount, PlayerRef, TargetRef};
use mtg_types::mana::ManaCost;
use mtg_types::object::CounterType;

/// Parse oracle text into a list of `AbilityDef` structs.
///
/// For instants/sorceries the whole text is treated as a spell effect.
/// For creatures we look for ETB / dies triggers.
pub fn parse_oracle_to_abilities(
    oracle_text: &str,
    card_types: &[CardType],
    _keywords: &[KeywordAbility],
) -> Vec<AbilityDef> {
    let text = oracle_text.trim();
    if text.is_empty() {
        return Vec::new();
    }

    // Instants and sorceries: parse the whole oracle text as a spell effect
    if card_types.contains(&CardType::Instant) || card_types.contains(&CardType::Sorcery) {
        return parse_spell_abilities(text);
    }

    // Creatures (and other permanents): look for triggered abilities
    let mut abilities = Vec::new();
    if let Some(triggered) = parse_triggered_ability(text) {
        abilities.push(triggered);
    }
    abilities
}

// ---------------------------------------------------------------------------
// Spell effect parsing (instants / sorceries)
// ---------------------------------------------------------------------------

/// Parse the full oracle text of an instant or sorcery into abilities.
fn parse_spell_abilities(text: &str) -> Vec<AbilityDef> {
    // Try to parse as a sequence of multiple effects first (e.g. Lightning Helix).
    // We split on sentence boundaries.
    let sentences: Vec<&str> = text
        .split('.')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut effects: Vec<(Effect, Option<TargetSpec>)> = Vec::new();
    for sentence in &sentences {
        if let Some(pair) = parse_single_effect(sentence) {
            effects.push(pair);
        }
    }

    if effects.is_empty() {
        return Vec::new();
    }

    // If there is exactly one effect, wrap it directly.
    if effects.len() == 1 {
        let (effect, target) = effects.remove(0);
        return vec![wrap_spell_effect(effect, target)];
    }

    // Multiple effects → Sequence. Use the target from the first effect that has one.
    let target = effects.iter().find_map(|(_, t)| t.clone());
    let effect = Effect::Sequence(effects.into_iter().map(|(e, _)| e).collect());
    vec![wrap_spell_effect(effect, target)]
}

fn wrap_spell_effect(effect: Effect, target: Option<TargetSpec>) -> AbilityDef {
    AbilityDef::Activated(ActivatedAbility {
        mana_cost: ManaCost::new(),
        tap_cost: false,
        additional_costs: vec![],
        effect,
        target,
    })
}

/// Try each pattern against a single sentence of oracle text.
fn parse_single_effect(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    None.or_else(|| parse_damage(text))
        .or_else(|| parse_destroy(text))
        .or_else(|| parse_exile(text))
        .or_else(|| parse_return_to_hand(text))
        .or_else(|| parse_counter(text))
        .or_else(|| parse_pump(text))
        .or_else(|| parse_draw(text))
        .or_else(|| parse_gain_life(text))
        .or_else(|| parse_lose_life(text))
        .or_else(|| parse_put_counters(text))
        .or_else(|| parse_discard(text))
}

// ---------------------------------------------------------------------------
// Individual pattern parsers
// ---------------------------------------------------------------------------

/// "CARDNAME deals N damage to any target" / "to target creature or player" etc.
fn parse_damage(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)deals\s+(\d+)\s+damage\s+to\s+(.+)").unwrap();
    let caps = re.captures(text)?;
    let amount: u32 = caps[1].parse().ok()?;
    let target_text = caps[2].to_lowercase();

    let target_spec = if target_text.contains("any target") {
        TargetSpec::AnyTarget
    } else if target_text.contains("creature or planeswalker") {
        TargetSpec::CreatureOrPlaneswalker
    } else if target_text.contains("creature or player") {
        TargetSpec::AnyTarget
    } else if target_text.contains("creature") {
        TargetSpec::Creature
    } else if target_text.contains("player") {
        TargetSpec::Player
    } else {
        TargetSpec::AnyTarget
    };

    Some((
        Effect::Damage {
            amount: DamageAmount::Fixed(amount),
            target: TargetRef::Chosen(0),
        },
        Some(target_spec),
    ))
}

/// "Destroy target creature" / "Destroy target artifact or enchantment"
fn parse_destroy(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)destroy\s+target\s+(.+)").unwrap();
    let caps = re.captures(text)?;
    let target_text = caps[1].to_lowercase();

    let target_spec = determine_permanent_target(&target_text);

    Some((
        Effect::Destroy {
            target: TargetRef::Chosen(0),
        },
        Some(target_spec),
    ))
}

/// "Exile target creature" / "Exile target permanent"
fn parse_exile(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)exile\s+target\s+(.+)").unwrap();
    let caps = re.captures(text)?;
    let target_text = caps[1].to_lowercase();

    let target_spec = determine_permanent_target(&target_text);

    Some((
        Effect::Exile {
            target: TargetRef::Chosen(0),
        },
        Some(target_spec),
    ))
}

/// "Return target creature to its owner's hand"
fn parse_return_to_hand(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)return\s+target\s+(\S+).*to\s+its\s+owner'?s?\s+hand").unwrap();
    let caps = re.captures(text)?;
    let target_text = caps[1].to_lowercase();

    let target_spec = determine_permanent_target(&target_text);

    Some((
        Effect::ReturnToHand {
            target: TargetRef::Chosen(0),
        },
        Some(target_spec),
    ))
}

/// "Counter target spell"
fn parse_counter(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)counter\s+target\s+spell").unwrap();
    re.find(text)?;
    Some((
        Effect::Counter {
            target: TargetRef::Chosen(0),
        },
        Some(TargetSpec::Spell),
    ))
}

/// "Target creature gets +N/+M until end of turn"
fn parse_pump(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re =
        Regex::new(r"(?i)target\s+creature\s+gets\s+\+(\d+)/\+(\d+)\s+until\s+end\s+of\s+turn")
            .unwrap();
    let caps = re.captures(text)?;
    let power: i32 = caps[1].parse().ok()?;
    let toughness: i32 = caps[2].parse().ok()?;

    Some((
        Effect::Pump {
            target: TargetRef::Chosen(0),
            power,
            toughness,
            duration: Duration::EndOfTurn,
        },
        Some(TargetSpec::Creature),
    ))
}

/// "Draw N cards" / "Draw a card"
fn parse_draw(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)draw\s+(a|\w+)\s+cards?").unwrap();
    let caps = re.captures(text)?;
    let count = parse_number_word(&caps[1])?;

    Some((
        Effect::DrawCards {
            player: PlayerRef::Controller,
            count,
        },
        None,
    ))
}

/// "You gain N life" / "Gain N life" / "Target player gains N life"
fn parse_gain_life(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)(?:you\s+)?gain\s+(\d+|a|\w+)\s+life").unwrap();
    let caps = re.captures(text)?;
    let amount = parse_number_word(&caps[1])?;

    Some((
        Effect::GainLife {
            player: PlayerRef::Controller,
            amount: LifeAmount::Fixed(amount),
        },
        None,
    ))
}

/// "Each opponent loses N life" / "Target opponent loses N life"
fn parse_lose_life(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re =
        Regex::new(r"(?i)(each opponent|target opponent|target player)\s+loses\s+(\d+|\w+)\s+life")
            .unwrap();
    let caps = re.captures(text)?;
    let who = caps[1].to_lowercase();
    let amount = parse_number_word(&caps[2])?;

    let player = if who.contains("each") {
        PlayerRef::EachOpponent
    } else {
        PlayerRef::TargetPlayer(0)
    };

    let target = if matches!(player, PlayerRef::TargetPlayer(_)) {
        Some(TargetSpec::Player)
    } else {
        None
    };

    Some((
        Effect::LoseLife {
            player,
            amount: LifeAmount::Fixed(amount),
        },
        target,
    ))
}

/// "Put N +1/+1 counter(s) on target creature"
fn parse_put_counters(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    let re = Regex::new(r"(?i)put\s+(a|\w+)\s+\+1/\+1\s+counters?\s+on\s+target\s+(\w+)").unwrap();
    let caps = re.captures(text)?;
    let count = parse_number_word(&caps[1])?;
    let target_text = caps[2].to_lowercase();

    let target_spec = determine_permanent_target(&target_text);

    Some((
        Effect::PutCounters {
            target: TargetRef::Chosen(0),
            counter_type: CounterType::PlusOnePlusOne,
            count,
        },
        Some(target_spec),
    ))
}

/// "Target player discards N cards" / "Discard a card"
fn parse_discard(text: &str) -> Option<(Effect, Option<TargetSpec>)> {
    // "Target player discards N cards"
    let re_target = Regex::new(r"(?i)target\s+player\s+discards\s+(a|\w+)\s+cards?").unwrap();
    if let Some(caps) = re_target.captures(text) {
        let count = parse_number_word(&caps[1])?;
        return Some((
            Effect::Discard {
                player: PlayerRef::TargetPlayer(0),
                count,
            },
            Some(TargetSpec::Player),
        ));
    }

    // "Discard a/N card(s)"
    let re_self = Regex::new(r"(?i)discard\s+(a|\w+)\s+cards?").unwrap();
    if let Some(caps) = re_self.captures(text) {
        let count = parse_number_word(&caps[1])?;
        return Some((
            Effect::Discard {
                player: PlayerRef::Controller,
                count,
            },
            None,
        ));
    }

    None
}

// ---------------------------------------------------------------------------
// Triggered ability parsing (ETB / dies)
// ---------------------------------------------------------------------------

fn parse_triggered_ability(text: &str) -> Option<AbilityDef> {
    // ETB: "When CARDNAME enters the battlefield, EFFECT"
    let etb_re = Regex::new(r"(?i)when\s+.+\s+enters\s+the\s+battlefield,\s*(.+)").unwrap();
    if let Some(caps) = etb_re.captures(text) {
        let effect_text = caps[1].trim().trim_end_matches('.');
        let (effect, target) = parse_single_effect(effect_text).unwrap_or((Effect::NoEffect, None));

        let filter = CardFilter {
            card_type: None,
            color: None,
            controller: None,
            min_power: None,
            max_cmc: None,
        };

        return Some(AbilityDef::Triggered(TriggeredAbility {
            trigger: TriggerCondition::EntersBattlefield(filter),
            effect,
            target,
        }));
    }

    // Dies: "When CARDNAME dies, EFFECT"
    let dies_re = Regex::new(r"(?i)when\s+.+\s+dies,\s*(.+)").unwrap();
    if let Some(caps) = dies_re.captures(text) {
        let effect_text = caps[1].trim().trim_end_matches('.');
        let (effect, target) = parse_single_effect(effect_text).unwrap_or((Effect::NoEffect, None));

        let filter = CardFilter {
            card_type: None,
            color: None,
            controller: None,
            min_power: None,
            max_cmc: None,
        };

        return Some(AbilityDef::Triggered(TriggeredAbility {
            trigger: TriggerCondition::Dies(filter),
            effect,
            target,
        }));
    }

    None
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn determine_permanent_target(text: &str) -> TargetSpec {
    if text.contains("artifact or enchantment")
        || text.contains("nonland permanent")
        || text.contains("permanent")
    {
        TargetSpec::Permanent
    } else if text.contains("creature or planeswalker") {
        TargetSpec::CreatureOrPlaneswalker
    } else if text.contains("creature") {
        TargetSpec::Creature
    } else if text.contains("artifact") {
        TargetSpec::Filtered(CardFilter {
            card_type: Some(CardType::Artifact),
            color: None,
            controller: None,
            min_power: None,
            max_cmc: None,
        })
    } else if text.contains("enchantment") {
        TargetSpec::Filtered(CardFilter {
            card_type: Some(CardType::Enchantment),
            color: None,
            controller: None,
            min_power: None,
            max_cmc: None,
        })
    } else if text.contains("planeswalker") {
        TargetSpec::Filtered(CardFilter {
            card_type: Some(CardType::Planeswalker),
            color: None,
            controller: None,
            min_power: None,
            max_cmc: None,
        })
    } else {
        TargetSpec::Permanent
    }
}

fn parse_number_word(s: &str) -> Option<u32> {
    match s.to_lowercase().as_str() {
        "a" | "an" | "one" | "1" => Some(1),
        "two" | "2" => Some(2),
        "three" | "3" => Some(3),
        "four" | "4" => Some(4),
        "five" | "5" => Some(5),
        "six" | "6" => Some(6),
        "seven" | "7" => Some(7),
        "eight" | "8" => Some(8),
        "nine" | "9" => Some(9),
        "ten" | "10" => Some(10),
        _ => s.parse().ok(),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lightning_bolt() {
        let abilities = parse_oracle_to_abilities(
            "Lightning Bolt deals 3 damage to any target.",
            &[CardType::Instant],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Damage {
                        amount: DamageAmount::Fixed(3),
                        target: TargetRef::Chosen(0),
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::AnyTarget));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_shock() {
        let abilities = parse_oracle_to_abilities(
            "Shock deals 2 damage to any target.",
            &[CardType::Instant],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Damage {
                        amount: DamageAmount::Fixed(2),
                        target: TargetRef::Chosen(0),
                    }
                );
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_giant_growth() {
        let abilities = parse_oracle_to_abilities(
            "Target creature gets +3/+3 until end of turn.",
            &[CardType::Instant],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Pump {
                        target: TargetRef::Chosen(0),
                        power: 3,
                        toughness: 3,
                        duration: Duration::EndOfTurn,
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Creature));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_divination() {
        let abilities = parse_oracle_to_abilities("Draw two cards.", &[CardType::Sorcery], &[]);
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::DrawCards {
                        player: PlayerRef::Controller,
                        count: 2,
                    }
                );
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_counterspell() {
        let abilities =
            parse_oracle_to_abilities("Counter target spell.", &[CardType::Instant], &[]);
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Counter {
                        target: TargetRef::Chosen(0),
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Spell));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_naturalize() {
        let abilities = parse_oracle_to_abilities(
            "Destroy target artifact or enchantment.",
            &[CardType::Instant],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Destroy {
                        target: TargetRef::Chosen(0),
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Permanent));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_murder() {
        let abilities =
            parse_oracle_to_abilities("Destroy target creature.", &[CardType::Instant], &[]);
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Destroy {
                        target: TargetRef::Chosen(0),
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Creature));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_exile_creature() {
        let abilities =
            parse_oracle_to_abilities("Exile target creature.", &[CardType::Instant], &[]);
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Exile {
                        target: TargetRef::Chosen(0),
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Creature));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_unsummon() {
        let abilities = parse_oracle_to_abilities(
            "Return target creature to its owner's hand.",
            &[CardType::Instant],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::ReturnToHand {
                        target: TargetRef::Chosen(0),
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Creature));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_gain_life() {
        let abilities = parse_oracle_to_abilities("You gain 3 life.", &[CardType::Instant], &[]);
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::GainLife {
                        player: PlayerRef::Controller,
                        amount: LifeAmount::Fixed(3),
                    }
                );
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_lose_life() {
        let abilities =
            parse_oracle_to_abilities("Each opponent loses 2 life.", &[CardType::Sorcery], &[]);
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::LoseLife {
                        player: PlayerRef::EachOpponent,
                        amount: LifeAmount::Fixed(2),
                    }
                );
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_put_counters() {
        let abilities = parse_oracle_to_abilities(
            "Put a +1/+1 counter on target creature.",
            &[CardType::Instant],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::PutCounters {
                        target: TargetRef::Chosen(0),
                        counter_type: CounterType::PlusOnePlusOne,
                        count: 1,
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Creature));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_put_three_counters() {
        let abilities = parse_oracle_to_abilities(
            "Put three +1/+1 counters on target creature.",
            &[CardType::Sorcery],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::PutCounters {
                        target: TargetRef::Chosen(0),
                        counter_type: CounterType::PlusOnePlusOne,
                        count: 3,
                    }
                );
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_discard() {
        let abilities = parse_oracle_to_abilities(
            "Target player discards two cards.",
            &[CardType::Sorcery],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::Discard {
                        player: PlayerRef::TargetPlayer(0),
                        count: 2,
                    }
                );
                assert_eq!(a.target, Some(TargetSpec::Player));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_vanilla_creature() {
        let abilities =
            parse_oracle_to_abilities("", &[CardType::Creature], &[KeywordAbility::Trample]);
        assert_eq!(abilities.len(), 0);
    }

    #[test]
    fn test_etb_draw() {
        let abilities = parse_oracle_to_abilities(
            "When Elvish Visionary enters the battlefield, draw a card.",
            &[CardType::Creature],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Triggered(t) => {
                assert!(matches!(t.trigger, TriggerCondition::EntersBattlefield(_)));
                assert_eq!(
                    t.effect,
                    Effect::DrawCards {
                        player: PlayerRef::Controller,
                        count: 1,
                    }
                );
            }
            other => panic!("Expected Triggered, got {:?}", other),
        }
    }

    #[test]
    fn test_dies_trigger() {
        let abilities = parse_oracle_to_abilities(
            "When Doomed Traveler dies, create a 1/1 white Spirit creature token with flying.",
            &[CardType::Creature],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Triggered(t) => {
                assert!(matches!(t.trigger, TriggerCondition::Dies(_)));
                // Effect text isn't parseable, so it becomes NoEffect
                assert_eq!(t.effect, Effect::NoEffect);
            }
            other => panic!("Expected Triggered, got {:?}", other),
        }
    }

    #[test]
    fn test_lightning_helix_sequence() {
        let abilities = parse_oracle_to_abilities(
            "Lightning Helix deals 3 damage to any target. You gain 3 life.",
            &[CardType::Instant],
            &[],
        );
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                match &a.effect {
                    Effect::Sequence(effects) => {
                        assert_eq!(effects.len(), 2);
                        assert_eq!(
                            effects[0],
                            Effect::Damage {
                                amount: DamageAmount::Fixed(3),
                                target: TargetRef::Chosen(0),
                            }
                        );
                        assert_eq!(
                            effects[1],
                            Effect::GainLife {
                                player: PlayerRef::Controller,
                                amount: LifeAmount::Fixed(3),
                            }
                        );
                    }
                    other => panic!("Expected Sequence, got {:?}", other),
                }
                assert_eq!(a.target, Some(TargetSpec::AnyTarget));
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }

    #[test]
    fn test_draw_a_card() {
        let abilities = parse_oracle_to_abilities("Draw a card.", &[CardType::Instant], &[]);
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            AbilityDef::Activated(a) => {
                assert_eq!(
                    a.effect,
                    Effect::DrawCards {
                        player: PlayerRef::Controller,
                        count: 1,
                    }
                );
            }
            other => panic!("Expected Activated, got {:?}", other),
        }
    }
}
