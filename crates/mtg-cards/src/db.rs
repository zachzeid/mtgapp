use std::collections::HashMap;

use mtg_types::ability::{
    AbilityDef, ActivatedAbility, ControllerFilter, KeywordAbility, StaticAbility, TargetSpec,
};
use mtg_types::card::{Card, CardId, CardType, Supertype};
use mtg_types::color::{Color, ColorSet};
use mtg_types::effect::{DamageAmount, Duration, Effect, PlayerRef, TargetRef};
use mtg_types::mana::ManaCost;

pub struct CardDatabase {
    cards: HashMap<CardId, Card>,
    next_id: u64,
}

impl Default for CardDatabase {
    fn default() -> Self {
        Self {
            cards: HashMap::new(),
            next_id: 1,
        }
    }
}

impl CardDatabase {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, card: Card) {
        self.cards.insert(card.id, card);
    }

    pub fn get(&self, id: CardId) -> Option<&Card> {
        self.cards.get(&id)
    }

    pub fn find_by_name(&self, name: &str) -> Option<&Card> {
        self.cards.values().find(|c| c.name == name)
    }

    pub fn all_cards(&self) -> &HashMap<CardId, Card> {
        &self.cards
    }

    pub fn into_registry(self) -> HashMap<CardId, Card> {
        self.cards
    }

    pub fn with_test_cards() -> Self {
        let mut db = Self::new();

        // Basic Lands
        db.insert(basic_land(1, "Forest", "Forest", Color::Green));
        db.insert(basic_land(2, "Island", "Island", Color::Blue));
        db.insert(basic_land(3, "Mountain", "Mountain", Color::Red));
        db.insert(basic_land(4, "Plains", "Plains", Color::White));
        db.insert(basic_land(5, "Swamp", "Swamp", Color::Black));

        // Creatures
        db.insert(simple_creature(
            10,
            "Grizzly Bears",
            "{1}{G}",
            2,
            2,
            &[Color::Green],
            vec![],
        ));
        db.insert(simple_creature(
            11,
            "Llanowar Elves",
            "{G}",
            1,
            1,
            &[Color::Green],
            vec![],
        ));
        db.insert(simple_creature(
            12,
            "Serra Angel",
            "{3}{W}{W}",
            4,
            4,
            &[Color::White],
            vec![KeywordAbility::Flying, KeywordAbility::Vigilance],
        ));
        db.insert(simple_creature(
            13,
            "Shivan Dragon",
            "{4}{R}{R}",
            5,
            5,
            &[Color::Red],
            vec![KeywordAbility::Flying],
        ));
        db.insert(simple_creature(
            14,
            "Phantom Warrior",
            "{1}{U}{U}",
            2,
            2,
            &[Color::Blue],
            vec![],
        ));
        db.insert(simple_creature(
            15,
            "Drudge Skeletons",
            "{1}{B}",
            1,
            1,
            &[Color::Black],
            vec![],
        ));
        db.insert(simple_creature(
            16,
            "Goblin Guide",
            "{R}",
            2,
            2,
            &[Color::Red],
            vec![KeywordAbility::Haste],
        ));
        db.insert(simple_creature(
            17,
            "Wall of Omens",
            "{1}{W}",
            0,
            4,
            &[Color::White],
            vec![KeywordAbility::Defender],
        ));
        db.insert(simple_creature(
            18,
            "Baneslayer Angel",
            "{3}{W}{W}",
            5,
            5,
            &[Color::White],
            vec![
                KeywordAbility::Flying,
                KeywordAbility::FirstStrike,
                KeywordAbility::Lifelink,
            ],
        ));
        db.insert(simple_creature(
            19,
            "Vampire Nighthawk",
            "{1}{B}{B}",
            2,
            3,
            &[Color::Black],
            vec![
                KeywordAbility::Flying,
                KeywordAbility::Deathtouch,
                KeywordAbility::Lifelink,
            ],
        ));
        db.insert(simple_creature(
            20,
            "Giant Spider",
            "{3}{G}",
            2,
            4,
            &[Color::Green],
            vec![KeywordAbility::Reach],
        ));
        db.insert(simple_creature(
            21,
            "Charging Badger",
            "{G}",
            1,
            1,
            &[Color::Green],
            vec![KeywordAbility::Trample],
        ));
        db.insert(simple_creature(
            22,
            "Goblin War Drums",
            "{2}{R}",
            2,
            2,
            &[Color::Red],
            vec![KeywordAbility::Menace],
        ));
        db.insert(simple_creature(
            23,
            "Hexproof Fox",
            "{1}{G}",
            2,
            2,
            &[Color::Green],
            vec![KeywordAbility::Hexproof],
        ));
        db.insert(simple_creature(
            24,
            "Carnage Tyrant",
            "{4}{G}{G}",
            7,
            6,
            &[Color::Green],
            vec![KeywordAbility::Trample, KeywordAbility::Hexproof],
        ));

        // Instants
        db.insert(Card {
            id: CardId(30),
            name: "Lightning Bolt".to_string(),
            mana_cost: ManaCost::parse("{R}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: "Lightning Bolt deals 3 damage to any target.".to_string(),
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
        });

        db.insert(Card {
            id: CardId(31),
            name: "Giant Growth".to_string(),
            mana_cost: ManaCost::parse("{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: "Target creature gets +3/+3 until end of turn.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Green]),
            keywords: vec![],
            abilities: vec![AbilityDef::Activated(ActivatedAbility {
                mana_cost: ManaCost::new(),
                tap_cost: false,
                additional_costs: vec![],
                effect: Effect::Pump {
                    target: TargetRef::Chosen(0),
                    power: 3,
                    toughness: 3,
                    duration: Duration::EndOfTurn,
                },
                target: Some(TargetSpec::Creature),
            })],
        });

        db.insert(Card {
            id: CardId(32),
            name: "Counterspell".to_string(),
            mana_cost: ManaCost::parse("{U}{U}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: "Counter target spell.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Blue]),
            keywords: vec![],
            abilities: vec![AbilityDef::Activated(ActivatedAbility {
                mana_cost: ManaCost::new(),
                tap_cost: false,
                additional_costs: vec![],
                effect: Effect::Counter {
                    target: TargetRef::Chosen(0),
                },
                target: Some(TargetSpec::Spell),
            })],
        });

        // Sorceries
        db.insert(Card {
            id: CardId(40),
            name: "Divination".to_string(),
            mana_cost: ManaCost::parse("{2}{U}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Sorcery],
            subtypes: vec![],
            oracle_text: "Draw two cards.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Blue]),
            keywords: vec![],
            abilities: vec![AbilityDef::Activated(ActivatedAbility {
                mana_cost: ManaCost::new(),
                tap_cost: false,
                additional_costs: vec![],
                effect: Effect::DrawCards {
                    player: PlayerRef::Controller,
                    count: 2,
                },
                target: None,
            })],
        });

        // === Creatures with Triggered Abilities ===
        db.insert(Card {
            id: CardId(50),
            name: "Elvish Visionary".to_string(),
            mana_cost: ManaCost::parse("{1}{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec!["Elf".to_string(), "Shaman".to_string()],
            oracle_text: "When Elvish Visionary enters the battlefield, draw a card.".to_string(),
            power: Some(1),
            toughness: Some(1),
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Green]),
            keywords: vec![],
            abilities: vec![AbilityDef::Triggered(
                mtg_types::ability::TriggeredAbility {
                    trigger: mtg_types::ability::TriggerCondition::EntersBattlefield(
                        mtg_types::ability::CardFilter {
                            card_type: None,
                            color: None,
                            controller: None,
                            min_power: None,
                            max_cmc: None,
                        },
                    ),
                    effect: Effect::DrawCards {
                        player: PlayerRef::Controller,
                        count: 1,
                    },
                    target: None,
                },
            )],
        });

        db.insert(Card {
            id: CardId(51),
            name: "Doomed Traveler".to_string(),
            mana_cost: ManaCost::parse("{W}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec!["Human".to_string(), "Soldier".to_string()],
            oracle_text:
                "When Doomed Traveler dies, create a 1/1 white Spirit creature token with flying."
                    .to_string(),
            power: Some(1),
            toughness: Some(1),
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::White]),
            keywords: vec![],
            abilities: vec![AbilityDef::Triggered(
                mtg_types::ability::TriggeredAbility {
                    trigger: mtg_types::ability::TriggerCondition::Dies(
                        mtg_types::ability::CardFilter {
                            card_type: None,
                            color: None,
                            controller: None,
                            min_power: None,
                            max_cmc: None,
                        },
                    ),
                    effect: Effect::NoEffect, // CreateToken not yet implemented
                    target: None,
                },
            )],
        });

        // === Continuous Effect Test Cards ===

        // Glorious Anthem (CardId 60) — "Creatures you control get +1/+1."
        db.insert(Card {
            id: CardId(60),
            name: "Glorious Anthem".to_string(),
            mana_cost: ManaCost::parse("{1}{W}{W}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Enchantment],
            subtypes: vec![],
            oracle_text: "Creatures you control get +1/+1.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::White]),
            keywords: vec![],
            abilities: vec![AbilityDef::Static(StaticAbility {
                effect: Effect::Pump {
                    target: TargetRef::Each(mtg_types::ability::CardFilter {
                        card_type: Some(CardType::Creature),
                        color: None,
                        controller: Some(ControllerFilter::You),
                        min_power: None,
                        max_cmc: None,
                    }),
                    power: 1,
                    toughness: 1,
                    duration: Duration::Permanent,
                },
                condition: None,
            })],
        });

        // Humility (CardId 61) — "All creatures lose all abilities and are 0/1."
        db.insert(Card {
            id: CardId(61),
            name: "Humility".to_string(),
            mana_cost: ManaCost::parse("{2}{W}{W}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Enchantment],
            subtypes: vec![],
            oracle_text: "All creatures lose all abilities and are 0/1.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::White]),
            keywords: vec![],
            abilities: vec![],
        });

        // Battlegrowth (CardId 62) — "Put a +1/+1 counter on target creature."
        db.insert(Card {
            id: CardId(62),
            name: "Battlegrowth".to_string(),
            mana_cost: ManaCost::parse("{G}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            oracle_text: "Put a +1/+1 counter on target creature.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Green]),
            keywords: vec![],
            abilities: vec![AbilityDef::Activated(ActivatedAbility {
                mana_cost: ManaCost::new(),
                tap_cost: false,
                additional_costs: vec![],
                effect: Effect::PutCounters {
                    target: TargetRef::Chosen(0),
                    counter_type: mtg_types::object::CounterType::PlusOnePlusOne,
                    count: 1,
                },
                target: Some(TargetSpec::Creature),
            })],
        });

        // Archetype of Courage (CardId 63)
        db.insert(simple_creature(
            63,
            "Archetype of Courage",
            "{1}{W}{W}",
            2,
            2,
            &[Color::White],
            vec![KeywordAbility::FirstStrike],
        ));

        // Control Magic (CardId 64) — Enchantment Aura
        db.insert(Card {
            id: CardId(64),
            name: "Control Magic".to_string(),
            mana_cost: ManaCost::parse("{2}{U}{U}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Enchantment],
            subtypes: vec!["Aura".to_string()],
            oracle_text: "Enchant creature. You control enchanted creature.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::from_colors(&[Color::Blue]),
            keywords: vec![],
            abilities: vec![],
        });

        // === Replacement Effect Test Cards ===

        // Bojuka Bog (CardId 70) — Land, enters tapped
        db.insert(Card {
            id: CardId(70),
            name: "Bojuka Bog".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![],
            card_types: vec![CardType::Land],
            subtypes: vec![],
            oracle_text: "Bojuka Bog enters the battlefield tapped.".to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![AbilityDef::Static(StaticAbility {
                effect: Effect::Tap {
                    target: TargetRef::Source,
                },
                condition: None,
            })],
        });

        // Graypelt Refuge (CardId 71) — Land, enters tapped + ETB gain 1 life
        db.insert(Card {
            id: CardId(71),
            name: "Graypelt Refuge".to_string(),
            mana_cost: ManaCost::new(),
            supertypes: vec![],
            card_types: vec![CardType::Land],
            subtypes: vec![],
            oracle_text:
                "Graypelt Refuge enters the battlefield tapped. When Graypelt Refuge enters the battlefield, you gain 1 life."
                    .to_string(),
            power: None,
            toughness: None,
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![
                AbilityDef::Static(StaticAbility {
                    effect: Effect::Tap {
                        target: TargetRef::Source,
                    },
                    condition: None,
                }),
                AbilityDef::Triggered(mtg_types::ability::TriggeredAbility {
                    trigger: mtg_types::ability::TriggerCondition::EntersBattlefield(
                        mtg_types::ability::CardFilter {
                            card_type: None,
                            color: None,
                            controller: None,
                            min_power: None,
                            max_cmc: None,
                        },
                    ),
                    effect: Effect::GainLife {
                        player: PlayerRef::Controller,
                        amount: mtg_types::effect::LifeAmount::Fixed(1),
                    },
                    target: None,
                }),
            ],
        });

        // Clockwork Beast (CardId 72) — Creature, enters with 4 +1/+1 counters
        db.insert(Card {
            id: CardId(72),
            name: "Clockwork Beast".to_string(),
            mana_cost: ManaCost::parse("{4}").unwrap(),
            supertypes: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec!["Beast".to_string()],
            oracle_text: "Clockwork Beast enters the battlefield with four +1/+1 counters on it."
                .to_string(),
            power: Some(0),
            toughness: Some(0),
            loyalty: None,
            color_identity: ColorSet::new(),
            keywords: vec![],
            abilities: vec![AbilityDef::Static(StaticAbility {
                effect: Effect::PutCounters {
                    target: TargetRef::Source,
                    counter_type: mtg_types::object::CounterType::PlusOnePlusOne,
                    count: 4,
                },
                condition: None,
            })],
        });

        db.next_id = 100;
        db
    }
}

fn basic_land(id: u64, name: &str, subtype: &str, produces: Color) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        mana_cost: ManaCost::new(),
        supertypes: vec![Supertype::Basic],
        card_types: vec![CardType::Land],
        subtypes: vec![subtype.to_string()],
        oracle_text: format!("{{T}}: Add {{{}}}.", color_letter(produces)),
        power: None,
        toughness: None,
        loyalty: None,
        color_identity: ColorSet::from_colors(&[produces]),
        keywords: vec![],
        abilities: vec![AbilityDef::Activated(ActivatedAbility {
            mana_cost: ManaCost::new(),
            tap_cost: true,
            additional_costs: vec![],
            effect: Effect::AddMana {
                player: PlayerRef::Controller,
                mana: ManaCost::parse(&format!("{{{}}}", color_letter(produces))).unwrap(),
            },
            target: None,
        })],
    }
}

fn simple_creature(
    id: u64,
    name: &str,
    cost: &str,
    power: i32,
    toughness: i32,
    colors: &[Color],
    keywords: Vec<KeywordAbility>,
) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        mana_cost: ManaCost::parse(cost).unwrap(),
        supertypes: vec![],
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        oracle_text: String::new(),
        power: Some(power),
        toughness: Some(toughness),
        loyalty: None,
        color_identity: ColorSet::from_colors(colors),
        keywords,
        abilities: vec![],
    }
}

fn color_letter(c: Color) -> char {
    match c {
        Color::White => 'W',
        Color::Blue => 'U',
        Color::Black => 'B',
        Color::Red => 'R',
        Color::Green => 'G',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_test_cards() {
        let db = CardDatabase::with_test_cards();
        assert!(db.get(CardId(1)).is_some());
        assert!(db.get(CardId(10)).is_some());
        assert!(db.get(CardId(30)).is_some());
    }

    #[test]
    fn test_find_by_name() {
        let db = CardDatabase::with_test_cards();
        let bolt = db.find_by_name("Lightning Bolt").unwrap();
        assert!(bolt.is_instant());
        assert_eq!(bolt.mana_cost.cmc(), 1);
    }

    #[test]
    fn test_creature_keywords() {
        let db = CardDatabase::with_test_cards();
        let serra = db.find_by_name("Serra Angel").unwrap();
        assert!(serra.keywords.contains(&KeywordAbility::Flying));
        assert!(serra.keywords.contains(&KeywordAbility::Vigilance));
    }
}
