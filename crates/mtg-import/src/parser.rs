use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;

use serde::Deserialize;

use mtg_types::ability::KeywordAbility;
use mtg_types::card::{Card, CardId, CardType, Supertype};
use mtg_types::color::{Color, ColorSet};
use mtg_types::format::Format;
use mtg_types::mana::ManaCost;
use mtg_types::metadata::{CardMetadata, Legality, Rarity};

// ---------------------------------------------------------------------------
// Serde structs for MTGJSON AllPrintings format
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct AllPrintings {
    data: HashMap<String, MtgjsonSet>,
}

#[derive(Deserialize)]
struct MtgjsonSet {
    name: String,
    cards: Vec<MtgjsonCard>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MtgjsonCard {
    name: String,
    #[serde(default)]
    mana_cost: Option<String>,
    #[serde(default)]
    types: Vec<String>,
    #[serde(default)]
    supertypes: Vec<String>,
    #[serde(default)]
    subtypes: Vec<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    power: Option<String>,
    #[serde(default)]
    toughness: Option<String>,
    #[serde(default)]
    loyalty: Option<String>,
    #[serde(default)]
    color_identity: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    set_code: String,
    #[serde(default)]
    rarity: Option<String>,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    flavor_text: Option<String>,
    #[serde(default)]
    number: Option<String>,
    #[serde(default)]
    legalities: HashMap<String, String>,
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

pub fn parse_all_printings(
    path: &Path,
) -> Result<(Vec<Card>, Vec<CardMetadata>), Box<dyn std::error::Error>> {
    let data = std::fs::read_to_string(path)?;
    let all: AllPrintings = serde_json::from_str(&data)?;

    let mut cards: Vec<Card> = Vec::new();
    let mut metadata: Vec<CardMetadata> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    for set in all.data.values() {
        for raw in &set.cards {
            // Skip cards with no types
            if raw.types.is_empty() {
                continue;
            }

            let card_id = name_to_id(&raw.name);

            // Deduplicate cards by name — keep first occurrence
            if seen_names.insert(raw.name.clone()) {
                let card = map_card(card_id, raw);
                cards.push(card);
            }

            // Every printing gets its own metadata entry
            let meta = map_metadata(card_id, raw, &set.name);
            metadata.push(meta);
        }
    }

    Ok((cards, metadata))
}

// ---------------------------------------------------------------------------
// Mapping helpers
// ---------------------------------------------------------------------------

fn name_to_id(name: &str) -> CardId {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut hasher);
    CardId(hasher.finish())
}

fn map_card(id: CardId, raw: &MtgjsonCard) -> Card {
    let mana_cost = raw
        .mana_cost
        .as_deref()
        .and_then(|s| ManaCost::parse(s).ok())
        .unwrap_or_default();

    let supertypes: Vec<Supertype> = raw
        .supertypes
        .iter()
        .filter_map(|s| map_supertype(s))
        .collect();

    let card_types: Vec<CardType> = raw.types.iter().filter_map(|s| map_card_type(s)).collect();

    let subtypes: Vec<String> = raw.subtypes.clone();

    let mut color_identity = ColorSet::new();
    for c in &raw.color_identity {
        if let Some(color) = map_color(c) {
            color_identity.insert(color);
        }
    }

    let keywords: Vec<KeywordAbility> =
        raw.keywords.iter().filter_map(|s| map_keyword(s)).collect();

    let oracle_text = raw.text.clone().unwrap_or_default();

    let mut abilities = build_intrinsic_abilities(&subtypes);
    let parsed =
        crate::oracle_parser::parse_oracle_to_abilities(&oracle_text, &card_types, &keywords);
    abilities.extend(parsed);

    Card {
        id,
        name: raw.name.clone(),
        mana_cost,
        supertypes,
        card_types,
        subtypes,
        oracle_text,
        power: raw.power.as_deref().and_then(parse_pt),
        toughness: raw.toughness.as_deref().and_then(parse_pt),
        loyalty: raw.loyalty.as_deref().and_then(parse_pt),
        color_identity,
        keywords,
        abilities,
    }
}

/// Basic lands have intrinsic mana abilities based on their land subtype (rule 305.6).
fn build_intrinsic_abilities(subtypes: &[String]) -> Vec<mtg_types::ability::AbilityDef> {
    let mut abilities = Vec::new();
    for subtype in subtypes {
        let color = match subtype.as_str() {
            "Forest" => Some(Color::Green),
            "Island" => Some(Color::Blue),
            "Mountain" => Some(Color::Red),
            "Plains" => Some(Color::White),
            "Swamp" => Some(Color::Black),
            _ => None,
        };
        if let Some(c) = color {
            let letter = match c {
                Color::White => 'W',
                Color::Blue => 'U',
                Color::Black => 'B',
                Color::Red => 'R',
                Color::Green => 'G',
            };
            abilities.push(mtg_types::ability::AbilityDef::Activated(
                mtg_types::ability::ActivatedAbility {
                    mana_cost: ManaCost::new(),
                    tap_cost: true,
                    additional_costs: vec![],
                    effect: mtg_types::effect::Effect::AddMana {
                        player: mtg_types::effect::PlayerRef::Controller,
                        mana: ManaCost::parse(&format!("{{{}}}", letter)).unwrap(),
                    },
                    target: None,
                },
            ));
        }
    }
    abilities
}

fn map_metadata(card_id: CardId, raw: &MtgjsonCard, set_name: &str) -> CardMetadata {
    let mut legalities = HashMap::new();
    for (fmt_str, leg_str) in &raw.legalities {
        if let Some(fmt) = map_format(fmt_str) {
            let leg = map_legality(leg_str);
            legalities.insert(fmt, leg);
        }
    }

    CardMetadata {
        card_id,
        set_code: raw.set_code.clone(),
        set_name: set_name.to_string(),
        rarity: raw
            .rarity
            .as_deref()
            .map(map_rarity)
            .unwrap_or(Rarity::Special),
        collector_number: raw.number.clone().unwrap_or_default(),
        artist: raw.artist.clone().unwrap_or_default(),
        flavor_text: raw.flavor_text.clone(),
        image_uri: None,
        legalities,
    }
}

// ---------------------------------------------------------------------------
// Individual field mappers
// ---------------------------------------------------------------------------

fn map_card_type(s: &str) -> Option<CardType> {
    match s {
        "Land" => Some(CardType::Land),
        "Creature" => Some(CardType::Creature),
        "Instant" => Some(CardType::Instant),
        "Sorcery" => Some(CardType::Sorcery),
        "Enchantment" => Some(CardType::Enchantment),
        "Artifact" => Some(CardType::Artifact),
        "Planeswalker" => Some(CardType::Planeswalker),
        "Battle" => Some(CardType::Battle),
        _ => None,
    }
}

fn map_supertype(s: &str) -> Option<Supertype> {
    match s {
        "Basic" => Some(Supertype::Basic),
        "Legendary" => Some(Supertype::Legendary),
        "Snow" => Some(Supertype::Snow),
        "World" => Some(Supertype::World),
        _ => None,
    }
}

fn map_color(s: &str) -> Option<Color> {
    match s {
        "W" => Some(Color::White),
        "U" => Some(Color::Blue),
        "B" => Some(Color::Black),
        "R" => Some(Color::Red),
        "G" => Some(Color::Green),
        _ => None,
    }
}

fn map_keyword(s: &str) -> Option<KeywordAbility> {
    match s {
        "Flying" => Some(KeywordAbility::Flying),
        "Trample" => Some(KeywordAbility::Trample),
        "Deathtouch" => Some(KeywordAbility::Deathtouch),
        "Lifelink" => Some(KeywordAbility::Lifelink),
        "Haste" => Some(KeywordAbility::Haste),
        "Vigilance" => Some(KeywordAbility::Vigilance),
        "First strike" => Some(KeywordAbility::FirstStrike),
        "Double strike" => Some(KeywordAbility::DoubleStrike),
        "Flash" => Some(KeywordAbility::Flash),
        "Hexproof" => Some(KeywordAbility::Hexproof),
        "Shroud" => Some(KeywordAbility::Shroud),
        "Menace" => Some(KeywordAbility::Menace),
        "Reach" => Some(KeywordAbility::Reach),
        "Ward" => Some(KeywordAbility::Ward),
        "Indestructible" => Some(KeywordAbility::Indestructible),
        "Defender" => Some(KeywordAbility::Defender),
        "Fear" => Some(KeywordAbility::Fear),
        "Intimidate" => Some(KeywordAbility::Intimidate),
        _ => None,
    }
}

fn map_rarity(s: &str) -> Rarity {
    match s.to_lowercase().as_str() {
        "common" => Rarity::Common,
        "uncommon" => Rarity::Uncommon,
        "rare" => Rarity::Rare,
        "mythic" => Rarity::Mythic,
        _ => Rarity::Special,
    }
}

fn map_legality(s: &str) -> Legality {
    match s {
        "Legal" => Legality::Legal,
        "Banned" => Legality::Banned,
        "Restricted" => Legality::Restricted,
        _ => Legality::NotLegal,
    }
}

fn map_format(s: &str) -> Option<Format> {
    match s.to_lowercase().as_str() {
        "standard" => Some(Format::Standard),
        "modern" => Some(Format::Modern),
        "pioneer" => Some(Format::Pioneer),
        "legacy" => Some(Format::Legacy),
        "vintage" => Some(Format::Vintage),
        "commander" => Some(Format::Commander),
        "pauper" => Some(Format::Pauper),
        _ => None,
    }
}

fn parse_pt(s: &str) -> Option<i32> {
    s.parse::<i32>().ok()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_card_type() {
        assert_eq!(map_card_type("Creature"), Some(CardType::Creature));
        assert_eq!(map_card_type("Land"), Some(CardType::Land));
        assert_eq!(map_card_type("Instant"), Some(CardType::Instant));
        assert_eq!(map_card_type("Sorcery"), Some(CardType::Sorcery));
        assert_eq!(map_card_type("Enchantment"), Some(CardType::Enchantment));
        assert_eq!(map_card_type("Artifact"), Some(CardType::Artifact));
        assert_eq!(map_card_type("Planeswalker"), Some(CardType::Planeswalker));
        assert_eq!(map_card_type("Battle"), Some(CardType::Battle));
        assert_eq!(map_card_type("Tribal"), None);
    }

    #[test]
    fn test_map_supertype() {
        assert_eq!(map_supertype("Basic"), Some(Supertype::Basic));
        assert_eq!(map_supertype("Legendary"), Some(Supertype::Legendary));
        assert_eq!(map_supertype("Snow"), Some(Supertype::Snow));
        assert_eq!(map_supertype("World"), Some(Supertype::World));
        assert_eq!(map_supertype("Token"), None);
    }

    #[test]
    fn test_map_color() {
        assert_eq!(map_color("W"), Some(Color::White));
        assert_eq!(map_color("U"), Some(Color::Blue));
        assert_eq!(map_color("B"), Some(Color::Black));
        assert_eq!(map_color("R"), Some(Color::Red));
        assert_eq!(map_color("G"), Some(Color::Green));
        assert_eq!(map_color("X"), None);
    }

    #[test]
    fn test_map_keyword() {
        assert_eq!(map_keyword("Flying"), Some(KeywordAbility::Flying));
        assert_eq!(map_keyword("Trample"), Some(KeywordAbility::Trample));
        assert_eq!(
            map_keyword("First strike"),
            Some(KeywordAbility::FirstStrike)
        );
        assert_eq!(
            map_keyword("Double strike"),
            Some(KeywordAbility::DoubleStrike)
        );
        assert_eq!(map_keyword("Prowess"), None);
    }

    #[test]
    fn test_map_rarity() {
        assert_eq!(map_rarity("common"), Rarity::Common);
        assert_eq!(map_rarity("uncommon"), Rarity::Uncommon);
        assert_eq!(map_rarity("rare"), Rarity::Rare);
        assert_eq!(map_rarity("mythic"), Rarity::Mythic);
        assert_eq!(map_rarity("special"), Rarity::Special);
        assert_eq!(map_rarity("bonus"), Rarity::Special);
    }

    #[test]
    fn test_map_legality() {
        assert_eq!(map_legality("Legal"), Legality::Legal);
        assert_eq!(map_legality("Banned"), Legality::Banned);
        assert_eq!(map_legality("Restricted"), Legality::Restricted);
        assert_eq!(map_legality("Not Legal"), Legality::NotLegal);
    }

    #[test]
    fn test_map_format() {
        assert_eq!(map_format("standard"), Some(Format::Standard));
        assert_eq!(map_format("modern"), Some(Format::Modern));
        assert_eq!(map_format("commander"), Some(Format::Commander));
        assert_eq!(map_format("alchemy"), None);
    }

    #[test]
    fn test_parse_pt() {
        assert_eq!(parse_pt("2"), Some(2));
        assert_eq!(parse_pt("0"), Some(0));
        assert_eq!(parse_pt("-1"), Some(-1));
        assert_eq!(parse_pt("*"), None);
        assert_eq!(parse_pt("1+*"), None);
        assert_eq!(parse_pt("X"), None);
    }

    #[test]
    fn test_name_to_id_deterministic() {
        let id1 = name_to_id("Lightning Bolt");
        let id2 = name_to_id("Lightning Bolt");
        assert_eq!(id1, id2);
    }

    #[test]
    fn test_name_to_id_different_names() {
        let id1 = name_to_id("Lightning Bolt");
        let id2 = name_to_id("Grizzly Bears");
        assert_ne!(id1, id2);
    }

    #[test]
    fn test_parse_small_fixture() {
        let json = r#"{
            "data": {
                "M21": {
                    "name": "Core Set 2021",
                    "cards": [
                        {
                            "name": "Grizzly Bears",
                            "manaCost": "{1}{G}",
                            "types": ["Creature"],
                            "supertypes": [],
                            "subtypes": ["Bear"],
                            "text": null,
                            "power": "2",
                            "toughness": "2",
                            "loyalty": null,
                            "colorIdentity": ["G"],
                            "keywords": [],
                            "setCode": "M21",
                            "rarity": "common",
                            "artist": "Jeff Miracola",
                            "flavorText": "Don't try to outrun one of Dominaria's grizzlies.",
                            "number": "7",
                            "legalities": {
                                "standard": "Not Legal",
                                "modern": "Legal",
                                "commander": "Legal"
                            }
                        },
                        {
                            "name": "Serra Angel",
                            "manaCost": "{3}{W}{W}",
                            "types": ["Creature"],
                            "supertypes": [],
                            "subtypes": ["Angel"],
                            "text": "Flying, vigilance",
                            "power": "4",
                            "toughness": "4",
                            "loyalty": null,
                            "colorIdentity": ["W"],
                            "keywords": ["Flying", "Vigilance"],
                            "setCode": "M21",
                            "rarity": "uncommon",
                            "artist": "Greg Staples",
                            "flavorText": null,
                            "number": "38",
                            "legalities": {
                                "standard": "Not Legal",
                                "modern": "Legal",
                                "vintage": "Legal"
                            }
                        }
                    ]
                },
                "10E": {
                    "name": "Tenth Edition",
                    "cards": [
                        {
                            "name": "Grizzly Bears",
                            "manaCost": "{1}{G}",
                            "types": ["Creature"],
                            "supertypes": [],
                            "subtypes": ["Bear"],
                            "text": null,
                            "power": "2",
                            "toughness": "2",
                            "loyalty": null,
                            "colorIdentity": ["G"],
                            "keywords": [],
                            "setCode": "10E",
                            "rarity": "common",
                            "artist": "Una Fricker",
                            "flavorText": null,
                            "number": "268",
                            "legalities": {
                                "modern": "Legal"
                            }
                        }
                    ]
                }
            }
        }"#;

        // Write to a temp file
        let dir = std::env::temp_dir().join("mtg_import_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_printings.json");
        std::fs::write(&path, json).unwrap();

        let (cards, metadata) = parse_all_printings(&path).unwrap();

        // Should deduplicate: 2 unique cards (Grizzly Bears + Serra Angel)
        assert_eq!(cards.len(), 2);
        // 3 total printings
        assert_eq!(metadata.len(), 3);

        // Find Grizzly Bears
        let bear = cards.iter().find(|c| c.name == "Grizzly Bears").unwrap();
        assert_eq!(bear.power, Some(2));
        assert_eq!(bear.toughness, Some(2));
        assert!(bear.color_identity.contains(Color::Green));
        assert!(bear.card_types.contains(&CardType::Creature));
        assert_eq!(bear.subtypes, vec!["Bear".to_string()]);

        // Find Serra Angel
        let angel = cards.iter().find(|c| c.name == "Serra Angel").unwrap();
        assert_eq!(angel.power, Some(4));
        assert!(angel.keywords.contains(&KeywordAbility::Flying));
        assert!(angel.keywords.contains(&KeywordAbility::Vigilance));
        assert!(angel.color_identity.contains(Color::White));

        // Check metadata legalities
        let angel_meta = metadata
            .iter()
            .find(|m| m.card_id == angel.id && m.set_code == "M21")
            .unwrap();
        assert_eq!(
            angel_meta.legalities.get(&Format::Modern),
            Some(&Legality::Legal)
        );
        assert_eq!(
            angel_meta.legalities.get(&Format::Vintage),
            Some(&Legality::Legal)
        );
        assert_eq!(angel_meta.rarity, Rarity::Uncommon);

        // Clean up
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_parse_land_no_mana_cost() {
        let json = r#"{
            "data": {
                "M21": {
                    "name": "Core Set 2021",
                    "cards": [
                        {
                            "name": "Forest",
                            "types": ["Land"],
                            "supertypes": ["Basic"],
                            "subtypes": ["Forest"],
                            "colorIdentity": ["G"],
                            "keywords": [],
                            "setCode": "M21",
                            "rarity": "common",
                            "number": "277",
                            "legalities": {}
                        }
                    ]
                }
            }
        }"#;

        let dir = std::env::temp_dir().join("mtg_import_test_land");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_land.json");
        std::fs::write(&path, json).unwrap();

        let (cards, _metadata) = parse_all_printings(&path).unwrap();
        assert_eq!(cards.len(), 1);
        let forest = &cards[0];
        assert_eq!(forest.name, "Forest");
        assert!(forest.card_types.contains(&CardType::Land));
        assert!(forest.supertypes.contains(&Supertype::Basic));
        assert!(forest.mana_cost.symbols.is_empty());
        assert_eq!(forest.power, None);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_parse_star_power_toughness() {
        let json = r#"{
            "data": {
                "M21": {
                    "name": "Core Set 2021",
                    "cards": [
                        {
                            "name": "Tarmogoyf",
                            "manaCost": "{1}{G}",
                            "types": ["Creature"],
                            "subtypes": ["Lhurgoyf"],
                            "power": "*",
                            "toughness": "1+*",
                            "colorIdentity": ["G"],
                            "keywords": [],
                            "setCode": "M21",
                            "rarity": "mythic",
                            "number": "1",
                            "legalities": {}
                        }
                    ]
                }
            }
        }"#;

        let dir = std::env::temp_dir().join("mtg_import_test_star");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_star.json");
        std::fs::write(&path, json).unwrap();

        let (cards, _) = parse_all_printings(&path).unwrap();
        let goyf = &cards[0];
        assert_eq!(goyf.power, None);
        assert_eq!(goyf.toughness, None);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_skip_empty_types() {
        let json = r#"{
            "data": {
                "M21": {
                    "name": "Core Set 2021",
                    "cards": [
                        {
                            "name": "Some Token",
                            "types": [],
                            "colorIdentity": [],
                            "keywords": [],
                            "setCode": "M21",
                            "rarity": "common",
                            "number": "T1",
                            "legalities": {}
                        }
                    ]
                }
            }
        }"#;

        let dir = std::env::temp_dir().join("mtg_import_test_empty");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test_empty.json");
        std::fs::write(&path, json).unwrap();

        let (cards, metadata) = parse_all_printings(&path).unwrap();
        assert_eq!(cards.len(), 0);
        assert_eq!(metadata.len(), 0);

        std::fs::remove_dir_all(&dir).ok();
    }
}
