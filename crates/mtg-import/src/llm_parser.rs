use aws_sdk_bedrockruntime::types::{
    ContentBlock, ConversationRole, Message, SystemContentBlock,
};
use std::path::Path;

pub struct LlmParser {
    client: aws_sdk_bedrockruntime::Client,
    model_id: String,
}

impl LlmParser {
    pub async fn new(region: &str, model_id: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_sdk_bedrockruntime::config::Region::new(
                region.to_string(),
            ))
            .load()
            .await;
        let client = aws_sdk_bedrockruntime::Client::new(&config);
        Ok(Self {
            client,
            model_id: model_id.to_string(),
        })
    }

    /// Parse a single card's oracle text into an Effect JSON string.
    pub async fn parse_oracle_text(
        &self,
        card_name: &str,
        oracle_text: &str,
        card_types: &str,
    ) -> Result<String, Box<dyn std::error::Error>> {
        let system_prompt = SYSTEM_PROMPT;

        let user_message = format!(
            "Card: {}\nType: {}\nOracle Text: {}\n\nParse into Effect JSON:",
            card_name, card_types, oracle_text
        );

        let system = SystemContentBlock::Text(system_prompt.to_string());
        let user_msg = Message::builder()
            .role(ConversationRole::User)
            .content(ContentBlock::Text(user_message))
            .build()
            .map_err(|e| format!("Failed to build message: {}", e))?;

        let response = self
            .client
            .converse()
            .model_id(&self.model_id)
            .system(system)
            .messages(user_msg)
            .send()
            .await?;

        // Extract text from response
        if let Some(output) = response.output() {
            if let aws_sdk_bedrockruntime::types::ConverseOutput::Message(msg) = output {
                for content in msg.content() {
                    if let ContentBlock::Text(text) = content {
                        return Ok(text.clone());
                    }
                }
            }
        }

        Err("No text response from LLM".into())
    }
}

/// Run the LLM batch parser on cards that need parsing.
pub async fn run_llm_batch_parse(
    cache_path: &Path,
    model_id: &str,
    region: &str,
    limit: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    // Load existing cache
    let data = crate::cache::read_cache(cache_path)?;
    let mut cards = data.cards;
    let metadata = data.metadata;

    println!("Loaded {} cards from cache", cards.len());

    let parser = LlmParser::new(region, model_id).await?;

    // Find cards that need parsing: have oracle text but no parsed abilities
    // (excluding basic lands which have intrinsic mana abilities)
    let basic_lands = ["Forest", "Island", "Mountain", "Plains", "Swamp"];
    let needs_parsing: Vec<usize> = cards
        .iter()
        .enumerate()
        .filter(|(_, card)| {
            if basic_lands.contains(&card.name.as_str()) {
                return false;
            }
            if card.oracle_text.is_empty() {
                return false;
            }
            // Skip Alchemy rebalanced cards
            if card.name.starts_with("A-") {
                return false;
            }
            // Has oracle text but abilities are empty or only mana abilities
            card.abilities.is_empty()
                || card.abilities.iter().all(|a| {
                    matches!(
                        a,
                        mtg_types::ability::AbilityDef::Activated(act)
                            if matches!(act.effect, mtg_types::effect::Effect::AddMana { .. })
                    )
                })
        })
        .map(|(i, _)| i)
        .take(limit)
        .collect();

    println!(
        "Found {} cards needing LLM parsing (processing {})",
        needs_parsing.len(),
        needs_parsing.len().min(limit)
    );

    let mut parsed = 0;
    let mut failed = 0;

    for &idx in &needs_parsing {
        let card = &cards[idx];
        let card_types_str = card
            .card_types
            .iter()
            .map(|t| format!("{:?}", t))
            .collect::<Vec<_>>()
            .join(", ");

        print!("  Parsing: {} ... ", card.name);

        match parser
            .parse_oracle_text(&card.name, &card.oracle_text, &card_types_str)
            .await
        {
            Ok(json_response) => match parse_llm_response(&json_response, &card.card_types) {
                Some(abilities) if !abilities.is_empty() => {
                    let existing = cards[idx].abilities.clone();
                    let mut combined = existing;
                    combined.extend(abilities);
                    let count = combined.len();
                    cards[idx].abilities = combined;
                    println!("ok ({} abilities)", count);
                    parsed += 1;
                }
                _ => {
                    println!("skip (no parseable effects)");
                }
            },
            Err(e) => {
                println!("error ({})", e);
                failed += 1;
            }
        }

        // Rate limiting: small delay between calls
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }

    println!("\nLLM parsing complete: {} parsed, {} failed", parsed, failed);

    // Rewrite cache
    println!("Rewriting binary cache...");
    crate::cache::write_cache(cache_path, &cards, &metadata)?;
    println!("Cache updated.");

    Ok(())
}

fn parse_llm_response(
    json_str: &str,
    _card_types: &[mtg_types::card::CardType],
) -> Option<Vec<mtg_types::ability::AbilityDef>> {
    // Try to parse the JSON
    let value: serde_json::Value = serde_json::from_str(json_str.trim()).ok()?;

    let mut abilities = Vec::new();

    // Handle array of abilities
    let items = if value.is_array() {
        value.as_array()?.clone()
    } else {
        vec![value]
    };

    for item in items {
        if item == "NoEffect" || item.as_str() == Some("NoEffect") {
            continue;
        }

        // Spell effect (for instants/sorceries)
        if let Some(spell_effect) = item.get("spell_effect") {
            if let Some(effect) = parse_effect_json(spell_effect) {
                let target_spec = item.get("target_spec").and_then(parse_target_spec);
                abilities.push(mtg_types::ability::AbilityDef::Activated(
                    mtg_types::ability::ActivatedAbility {
                        mana_cost: mtg_types::mana::ManaCost::new(),
                        tap_cost: false,
                        additional_costs: vec![],
                        effect,
                        target: target_spec,
                    },
                ));
            }
        }

        // Triggered ability
        if let Some(trigger_str) = item.get("trigger") {
            if let (Some(trigger), Some(effect)) = (
                parse_trigger_condition(trigger_str),
                item.get("effect").and_then(parse_effect_json),
            ) {
                let target_spec = item.get("target_spec").and_then(parse_target_spec);
                abilities.push(mtg_types::ability::AbilityDef::Triggered(
                    mtg_types::ability::TriggeredAbility {
                        trigger,
                        effect,
                        target: target_spec,
                    },
                ));
            }
        }

        // Activated ability
        if let Some(activated) = item.get("activated") {
            if let Some(effect) = activated.get("effect").and_then(parse_effect_json) {
                let tap_cost = activated
                    .get("cost_tap")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let target_spec = activated.get("target_spec").and_then(parse_target_spec);
                abilities.push(mtg_types::ability::AbilityDef::Activated(
                    mtg_types::ability::ActivatedAbility {
                        mana_cost: mtg_types::mana::ManaCost::new(),
                        tap_cost,
                        additional_costs: vec![],
                        effect,
                        target: target_spec,
                    },
                ));
            }
        }

        // Static ability
        if let Some(static_effect) = item.get("static_effect") {
            if let Some(effect) = parse_effect_json(static_effect) {
                abilities.push(mtg_types::ability::AbilityDef::Static(
                    mtg_types::ability::StaticAbility {
                        effect,
                        condition: None,
                    },
                ));
            }
        }
    }

    Some(abilities)
}

fn parse_effect_json(value: &serde_json::Value) -> Option<mtg_types::effect::Effect> {
    // Try direct deserialization first (if LLM outputs exact format)
    if let Ok(effect) = serde_json::from_value::<mtg_types::effect::Effect>(value.clone()) {
        return Some(effect);
    }

    // Handle string "NoEffect"
    if value.as_str() == Some("NoEffect") {
        return Some(mtg_types::effect::Effect::NoEffect);
    }

    None
}

fn parse_target_spec(value: &serde_json::Value) -> Option<mtg_types::ability::TargetSpec> {
    if value.is_null() {
        return None;
    }
    match value.as_str()? {
        "AnyTarget" => Some(mtg_types::ability::TargetSpec::AnyTarget),
        "Creature" => Some(mtg_types::ability::TargetSpec::Creature),
        "Player" => Some(mtg_types::ability::TargetSpec::Player),
        "CreatureOrPlaneswalker" => Some(mtg_types::ability::TargetSpec::CreatureOrPlaneswalker),
        "Permanent" => Some(mtg_types::ability::TargetSpec::Permanent),
        "Spell" => Some(mtg_types::ability::TargetSpec::Spell),
        _ => None,
    }
}

fn parse_trigger_condition(
    value: &serde_json::Value,
) -> Option<mtg_types::ability::TriggerCondition> {
    let empty_filter = mtg_types::ability::CardFilter {
        card_type: None,
        color: None,
        controller: None,
        min_power: None,
        max_cmc: None,
    };
    match value.as_str()? {
        "EntersBattlefield" => Some(mtg_types::ability::TriggerCondition::EntersBattlefield(
            empty_filter,
        )),
        "Dies" => Some(mtg_types::ability::TriggerCondition::Dies(empty_filter)),
        "DealsCombatDamage" => Some(mtg_types::ability::TriggerCondition::DealsCombatDamage),
        "DealsDamageToPlayer" => Some(mtg_types::ability::TriggerCondition::DealsDamageToPlayer),
        "DrawCard" => Some(mtg_types::ability::TriggerCondition::DrawCard),
        "GainLife" => Some(mtg_types::ability::TriggerCondition::GainLife),
        "LoseLife" => Some(mtg_types::ability::TriggerCondition::LoseLife),
        "Attacks" => Some(mtg_types::ability::TriggerCondition::Attacks),
        "AttacksAlone" => Some(mtg_types::ability::TriggerCondition::AttacksAlone),
        "BlockedBy" => Some(mtg_types::ability::TriggerCondition::BlockedBy),
        "BeginningOfUpkeep" => Some(mtg_types::ability::TriggerCondition::BeginningOfUpkeep),
        "BeginningOfEndStep" => Some(mtg_types::ability::TriggerCondition::BeginningOfEndStep),
        "LeavesBattlefield" => Some(mtg_types::ability::TriggerCondition::LeavesBattlefield(
            empty_filter,
        )),
        _ => None,
    }
}

const SYSTEM_PROMPT: &str = r#"You are a Magic: The Gathering oracle text parser. Given a card's name, type, and oracle text, output a JSON object representing the card's abilities.

Available Effect types:
- {"Damage": {"amount": {"Fixed": N}, "target": {"Chosen": 0}}} — deals N damage
- {"Destroy": {"target": {"Chosen": 0}}} — destroys target
- {"Exile": {"target": {"Chosen": 0}}} — exiles target
- {"ReturnToHand": {"target": {"Chosen": 0}}} — bounces target
- {"DrawCards": {"player": "Controller", "count": N}} — draw N cards
- {"Discard": {"player": "Controller", "count": N}} — discard N cards
- {"GainLife": {"player": "Controller", "amount": {"Fixed": N}}} — gain N life
- {"LoseLife": {"player": "EachOpponent", "amount": {"Fixed": N}}} — opponents lose N life
- {"Pump": {"target": {"Chosen": 0}, "power": P, "toughness": T, "duration": "EndOfTurn"}} — +P/+T
- {"Counter": {"target": {"Chosen": 0}}} — counter target spell
- {"PutCounters": {"target": {"Chosen": 0}, "counter_type": "PlusOnePlusOne", "count": N}}
- {"Tap": {"target": {"Chosen": 0}}} — tap target
- {"Untap": {"target": {"Chosen": 0}}} — untap target
- {"AddMana": {"player": "Controller", "mana": {"symbols": [{"Colored": "Green"}]}}} — add mana
- {"Sequence": [effect1, effect2]} — multiple effects in order
- "NoEffect" — for abilities too complex to represent

Target refs: {"Chosen": 0} (first target), "Source" (self), "Controller" (you)
Player refs: "Controller", {"TargetPlayer": 0}, "EachOpponent", "EachPlayer"

For abilities:
- Spell effects (instants/sorceries): output {"spell_effect": EFFECT, "target_spec": "AnyTarget"|"Creature"|"Player"|"Spell"|"Permanent"|null}
- Triggered abilities: output {"trigger": "EntersBattlefield"|"Dies"|"DealsCombatDamage"|"DrawCard"|"GainLife", "effect": EFFECT, "target_spec": ...|null}
- Static abilities: output {"static_effect": EFFECT} or "NoEffect" for complex statics
- Activated abilities: output {"activated": {"cost_tap": true|false, "effect": EFFECT, "target_spec": ...|null}}

If the oracle text is too complex to represent with these Effect types, output "NoEffect" for that part.
If there are multiple abilities (separated by newlines), output an array.

Output ONLY valid JSON. No markdown, no explanation, no code blocks."#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_spell_effect() {
        let json = r#"{"spell_effect": {"Damage": {"amount": {"Fixed": 3}, "target": {"Chosen": 0}}}, "target_spec": "AnyTarget"}"#;
        let types = vec![mtg_types::card::CardType::Instant];
        let abilities = parse_llm_response(json, &types).unwrap();
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            mtg_types::ability::AbilityDef::Activated(act) => {
                assert_eq!(
                    act.effect,
                    mtg_types::effect::Effect::Damage {
                        amount: mtg_types::effect::DamageAmount::Fixed(3),
                        target: mtg_types::effect::TargetRef::Chosen(0),
                    }
                );
                assert_eq!(act.target, Some(mtg_types::ability::TargetSpec::AnyTarget));
            }
            _ => panic!("Expected Activated ability"),
        }
    }

    #[test]
    fn test_parse_triggered_ability() {
        let json = r#"{"trigger": "EntersBattlefield", "effect": {"DrawCards": {"player": "Controller", "count": 1}}, "target_spec": null}"#;
        let types = vec![mtg_types::card::CardType::Creature];
        let abilities = parse_llm_response(json, &types).unwrap();
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            mtg_types::ability::AbilityDef::Triggered(trig) => {
                assert!(matches!(
                    trig.trigger,
                    mtg_types::ability::TriggerCondition::EntersBattlefield(_)
                ));
                assert_eq!(
                    trig.effect,
                    mtg_types::effect::Effect::DrawCards {
                        player: mtg_types::effect::PlayerRef::Controller,
                        count: 1,
                    }
                );
                assert_eq!(trig.target, None);
            }
            _ => panic!("Expected Triggered ability"),
        }
    }

    #[test]
    fn test_parse_activated_ability() {
        let json = r#"{"activated": {"cost_tap": true, "effect": {"AddMana": {"player": "Controller", "mana": {"symbols": []}}}, "target_spec": null}}"#;
        let types = vec![mtg_types::card::CardType::Artifact];
        let abilities = parse_llm_response(json, &types).unwrap();
        assert_eq!(abilities.len(), 1);
        match &abilities[0] {
            mtg_types::ability::AbilityDef::Activated(act) => {
                assert!(act.tap_cost);
            }
            _ => panic!("Expected Activated ability"),
        }
    }

    #[test]
    fn test_parse_no_effect() {
        let json = r#""NoEffect""#;
        let types = vec![mtg_types::card::CardType::Enchantment];
        let abilities = parse_llm_response(json, &types).unwrap();
        assert!(abilities.is_empty());
    }

    #[test]
    fn test_parse_multiple_abilities() {
        let json = r#"[
            {"trigger": "EntersBattlefield", "effect": {"GainLife": {"player": "Controller", "amount": {"Fixed": 2}}}, "target_spec": null},
            {"activated": {"cost_tap": true, "effect": {"Damage": {"amount": {"Fixed": 1}, "target": {"Chosen": 0}}}, "target_spec": "Creature"}}
        ]"#;
        let types = vec![mtg_types::card::CardType::Creature];
        let abilities = parse_llm_response(json, &types).unwrap();
        assert_eq!(abilities.len(), 2);
    }
}
