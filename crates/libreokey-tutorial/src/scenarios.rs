//! Hand-crafted, deterministic Basic (**Temel**) and Advanced (**İleri Seviye**) tutorial
//! scenarios and catalog metadata.
//!
//! Every scenario builds an exact 106-tile [`Deck`] and [`InitialDeal`] with zero duplicate
//! [`TileId`]s and executes strictly through the real [`libreokey_classic::ClassicOkey`] or
//! [`libreokey_101::Okey101`] rule engines.

use std::borrow::Cow;
use std::collections::HashSet;

use libreokey_101::{FoldingMode, LayOffPlacement, MeldId, Okey101Action, Okey101Config};
use libreokey_classic::{ClassicAction, ClassicConfig};
use libreokey_core::{
    Deck, HandSpec, Indicator, InitialDeal, PlayMode, STANDARD_DECK_SIZE, Seat, Tile, TileColor,
    TileFace, TileId, TileNumber, VariantId,
};

use crate::model::{
    ExpectedMove, ScriptedOpponentMove, SpotlightTarget, TutorialAction, TutorialDescriptor,
    TutorialId, TutorialStepSpec, TutorialTier,
};

const CTA_PRESS_NOW_KEY: &str = "tutorial.cta.press_now";
const CTA_PRESS_NOW_TR: &str = "Şimdi buna bas";
const CTA_PRESS_NOW_EN: &str = "Press this now";

/// Variant-specific deterministic board setup for a tutorial scenario.
#[derive(Debug, Clone)]
pub(crate) enum ScenarioSetup {
    /// Klasik (Düz) Okey deterministic deal + stock.
    Classic {
        config: ClassicConfig,
        deal: InitialDeal,
        stock: Deck,
    },
    /// 101 Okey deterministic deal + stock.
    Okey101 {
        config: Okey101Config,
        deal: InitialDeal,
        stock: Deck,
    },
}

/// Complete internal blueprint of a deterministic tutorial scenario.
#[derive(Debug, Clone)]
pub(crate) struct TutorialScenario {
    pub id: TutorialId,
    pub setup: ScenarioSetup,
    /// Optional rules-legal turns executed before Step 0 to place face-up discards or table melds.
    pub initial_setup_moves: Vec<ScriptedOpponentMove>,
    pub steps: Vec<TutorialStepSpec>,
    pub completion_summary_key: Cow<'static, str>,
    pub completion_summary_tr: Cow<'static, str>,
    pub completion_summary_en: Cow<'static, str>,
}

/// Canonical static descriptors for all 7 built-in tutorials (3 Basic + 4 Advanced).
static TUTORIAL_DESCRIPTORS: [TutorialDescriptor; 7] = [
    TutorialDescriptor {
        id: TutorialId::ClassicBasics,
        tier: TutorialTier::Basic,
        variant_id: Cow::Borrowed(VariantId::CLASSIC),
        play_mode: PlayMode::Solo,
        step_count: 4,
        title_key: Cow::Borrowed("tutorial.classic_basics.title"),
        summary_key: Cow::Borrowed("tutorial.classic_basics.summary"),
        title_tr: Cow::Borrowed("Klasik Okey Temelleri"),
        title_en: Cow::Borrowed("Classic Okey Basics"),
        summary_tr: Cow::Borrowed(
            "Gösterge bildirimi, gerçek Okey jokeri, yerden taş çekme, seri/per kurma ve eli bitirme.",
        ),
        summary_en: Cow::Borrowed(
            "Learn gösterge declaration, real Okey wildcards, drawing, forming sets/runs, and finishing a round.",
        ),
    },
    TutorialDescriptor {
        id: TutorialId::Okey101Basics,
        tier: TutorialTier::Basic,
        variant_id: Cow::Borrowed(VariantId::OKEY_101),
        play_mode: PlayMode::Solo,
        step_count: 4,
        title_key: Cow::Borrowed("tutorial.okey101_basics.title"),
        summary_key: Cow::Borrowed("tutorial.okey101_basics.summary"),
        title_tr: Cow::Borrowed("101 Okey Temelleri"),
        title_en: Cow::Borrowed("101 Okey Basics"),
        summary_tr: Cow::Borrowed(
            "101 açma barajı, masadaki perlere işleme ve +101 işler taş cezasından kaçınma.",
        ),
        summary_en: Cow::Borrowed(
            "Master the 101 opening threshold, laying off onto table melds, and avoiding +101 playable-tile penalties.",
        ),
    },
    TutorialDescriptor {
        id: TutorialId::PartnershipMode,
        tier: TutorialTier::Basic,
        variant_id: Cow::Borrowed(VariantId::CLASSIC),
        play_mode: PlayMode::Partnership,
        step_count: 4,
        title_key: Cow::Borrowed("tutorial.partnership_mode.title"),
        summary_key: Cow::Borrowed("tutorial.partnership_mode.summary"),
        title_tr: Cow::Borrowed("Ortili (2v2) Mod"),
        title_en: Cow::Borrowed("Partnership (2v2) Mode"),
        summary_tr: Cow::Borrowed(
            "Karşındaki Kuzey ortağıyla takım oyunu, ortak skorlama ve rakip takımı beslemeden bitme.",
        ),
        summary_en: Cow::Borrowed(
            "Play as a 2v2 team with your partner across the table at North, sharing team score and victory.",
        ),
    },
    TutorialDescriptor {
        id: TutorialId::TileCountingAndReading,
        tier: TutorialTier::Advanced,
        variant_id: Cow::Borrowed(VariantId::CLASSIC),
        play_mode: PlayMode::Solo,
        step_count: 4,
        title_key: Cow::Borrowed("tutorial.tile_counting_and_reading.title"),
        summary_key: Cow::Borrowed("tutorial.tile_counting_and_reading.summary"),
        title_tr: Cow::Borrowed("Taş Sayma & Rakip Okuma"),
        title_en: Cow::Borrowed("Tile Counting & Reading Opponents"),
        summary_tr: Cow::Borrowed(
            "Masadaki açık atıkları sayarak ölü ihtimalleri bırak, canlı taşlara oynayarak bit.",
        ),
        summary_en: Cow::Borrowed(
            "Count visible discards to spot dead outs, preserve live shapes, and avoid feeding the next seat.",
        ),
    },
    TutorialDescriptor {
        id: TutorialId::PairsAndOkeyHoarding,
        tier: TutorialTier::Advanced,
        variant_id: Cow::Borrowed(VariantId::CLASSIC),
        play_mode: PlayMode::Solo,
        step_count: 3,
        title_key: Cow::Borrowed("tutorial.pairs_and_okey_hoarding.title"),
        summary_key: Cow::Borrowed("tutorial.pairs_and_okey_hoarding.summary"),
        title_tr: Cow::Borrowed("Çifte Gitme & Okey Saklama"),
        title_en: Cow::Borrowed("Going for Pairs & Hoarding Okey"),
        summary_tr: Cow::Borrowed(
            "7 çift (Çifte) 2x bitişini ve gerçek Okey'i saklayıp 4x puanla bitme taktiğini öğren.",
        ),
        summary_en: Cow::Borrowed(
            "Combine a 7-pair Çifte finish (2x) with hoarding your real Okey to discard on the win for 4x!",
        ),
    },
    TutorialDescriptor {
        id: TutorialId::Okey101FoldingAndLayoff,
        tier: TutorialTier::Advanced,
        variant_id: Cow::Borrowed(VariantId::OKEY_101),
        play_mode: PlayMode::Solo,
        step_count: 5,
        title_key: Cow::Borrowed("tutorial.okey101_folding_and_layoff.title"),
        summary_key: Cow::Borrowed("tutorial.okey101_folding_and_layoff.summary"),
        title_tr: Cow::Borrowed("101 Katlamalı & İşleme Taktikleri"),
        title_en: Cow::Borrowed("101 Katlamalı & Lay-Off Tactics"),
        summary_tr: Cow::Borrowed(
            "Katlamalı modda önceki açışı geçme, masadan Okey çalma (SwapWildcard) ve seri uzatma.",
        ),
        summary_en: Cow::Borrowed(
            "Exceed the previous opener in Katlamalı mode, steal a table Okey via SwapWildcard, and extend runs.",
        ),
    },
    TutorialDescriptor {
        id: TutorialId::RiskAndPenaltyManagement,
        tier: TutorialTier::Advanced,
        variant_id: Cow::Borrowed(VariantId::OKEY_101),
        play_mode: PlayMode::Solo,
        step_count: 7,
        title_key: Cow::Borrowed("tutorial.risk_and_penalty_management.title"),
        summary_key: Cow::Borrowed("tutorial.risk_and_penalty_management.summary"),
        title_tr: Cow::Borrowed("Risk/Ceza Yönetimi"),
        title_en: Cow::Borrowed("Risk & Penalty Management"),
        summary_tr: Cow::Borrowed(
            "İşler taş ve bitmeyen Okey tuzaklarından (+101/+202) kaçın, son taşta Okey'le güvenle bit!",
        ),
        summary_en: Cow::Borrowed(
            "Avoid +101/+202 traps on playable tiles and non-winning Okeys, then finish safely with a winning Okey!",
        ),
    },
];

/// Read-only catalog of all built-in LibreOkey tutorials.
#[derive(Debug, Clone, Copy, Default)]
pub struct TutorialCatalog;

impl TutorialCatalog {
    /// Returns all 7 built-in tutorial descriptors in canonical curriculum order.
    pub fn all() -> &'static [TutorialDescriptor] {
        &TUTORIAL_DESCRIPTORS
    }

    /// Returns all tutorial descriptors belonging to `tier` (`Basic` or `Advanced`).
    pub fn by_tier(tier: TutorialTier) -> Vec<&'static TutorialDescriptor> {
        TUTORIAL_DESCRIPTORS
            .iter()
            .filter(|desc| desc.tier == tier)
            .collect()
    }

    /// Returns the static descriptor for a specific [`TutorialId`].
    pub fn get(id: TutorialId) -> &'static TutorialDescriptor {
        TUTORIAL_DESCRIPTORS
            .iter()
            .find(|desc| desc.id == id)
            .expect("every TutorialId variant exists in TUTORIAL_DESCRIPTORS")
    }
}

/// Builds the complete deterministic [`TutorialScenario`] for `id`.
pub(crate) fn build_scenario(id: TutorialId) -> TutorialScenario {
    match id {
        TutorialId::ClassicBasics => scenario_classic_basics(),
        TutorialId::Okey101Basics => scenario_okey101_basics(),
        TutorialId::PartnershipMode => scenario_partnership_mode(),
        TutorialId::TileCountingAndReading => scenario_tile_counting_and_reading(),
        TutorialId::PairsAndOkeyHoarding => scenario_pairs_and_okey_hoarding(),
        TutorialId::Okey101FoldingAndLayoff => scenario_okey101_folding_and_layoff(),
        TutorialId::RiskAndPenaltyManagement => scenario_risk_and_penalty_management(),
    }
}

/// Helper that allocates physical tiles from a canonical 106-tile deck without duplicates.
struct DeckBuilder {
    pool: Vec<Tile>,
}

impl DeckBuilder {
    fn new() -> Self {
        Self {
            pool: Deck::standard_106().tiles().to_vec(),
        }
    }

    fn take(&mut self, color: TileColor, number: u8) -> Tile {
        let face = TileFace::new(color, TileNumber::new(number).expect("valid 1..=13"));
        let pos = self
            .pool
            .iter()
            .position(|tile| tile.face() == Some(face))
            .unwrap_or_else(|| panic!("no remaining copy of {color} {number} in tutorial deck"));
        self.pool.remove(pos)
    }

    fn take_many(&mut self, specs: &[(TileColor, u8)]) -> Vec<Tile> {
        specs.iter().map(|&(c, n)| self.take(c, n)).collect()
    }

    fn finish_deal(
        mut self,
        hand_spec: HandSpec,
        starting_seat: Seat,
        indicator_tile: Tile,
        mut hands: [Vec<Tile>; 4],
        stock_draws: Vec<Tile>,
    ) -> (InitialDeal, Deck) {
        for seat in Seat::ALL {
            let required = hand_spec.tiles_for_seat(seat, starting_seat);
            let hand = &mut hands[seat.index()];
            assert!(
                hand.len() <= required,
                "seat {seat} exceeded hand size ({} > {required})",
                hand.len()
            );
            while hand.len() < required {
                let filler = self
                    .pool
                    .pop()
                    .expect("standard 106-tile deck has enough filler tiles");
                hand.push(filler);
            }
        }

        // Remaining pool goes to the bottom of the stock; scripted `stock_draws` go on top
        // in reverse order because `Deck::draw()` pops from the back.
        let mut stock_tiles = self.pool;
        for drawn in stock_draws.into_iter().rev() {
            stock_tiles.push(drawn);
        }

        let indicator =
            Indicator::new(indicator_tile).expect("tutorial indicator must be numbered");

        // Verify exact 106-tile conservation and uniqueness.
        let mut seen: HashSet<TileId> = HashSet::with_capacity(STANDARD_DECK_SIZE);
        assert!(seen.insert(indicator.tile().id()), "duplicate indicator id");
        for seat in Seat::ALL {
            for tile in &hands[seat.index()] {
                assert!(seen.insert(tile.id()), "duplicate tile id {}", tile.id());
            }
        }
        for tile in &stock_tiles {
            assert!(seen.insert(tile.id()), "duplicate stock id {}", tile.id());
        }
        assert_eq!(
            seen.len(),
            STANDARD_DECK_SIZE,
            "tutorial deal must account for all 106 unique tiles"
        );

        let deal = InitialDeal {
            indicator,
            starting_seat,
            hands,
        };
        let stock = Deck::from_tiles(stock_tiles).expect("all stock tile ids are unique");
        (deal, stock)
    }
}

fn ids(tiles: &[Tile]) -> Vec<TileId> {
    tiles.iter().map(Tile::id).collect()
}

fn classic_move(seat: Seat, action: ClassicAction) -> ScriptedOpponentMove {
    ScriptedOpponentMove {
        seat,
        action: TutorialAction::Classic(action),
    }
}

fn okey101_move(seat: Seat, action: Okey101Action) -> ScriptedOpponentMove {
    ScriptedOpponentMove {
        seat,
        action: TutorialAction::Okey101(action),
    }
}

/// Temel 1: Klasik Okey Temelleri
fn scenario_classic_basics() -> TutorialScenario {
    use TileColor::*;

    let mut deck = DeckBuilder::new();
    // Indicator: Red 6 -> Real Okey wildcard is Red 7.
    let indicator = deck.take(Red, 6);

    // South (15 tiles):
    // - Red 4, Red 5, Red 6 (matching indicator copy!)
    // - Yellow 10, Blue 10, Black 10 (3-tile set)
    // - Blue 1, Blue 2, Red 7 (Real Okey -> Blue 3), Blue 4 (4-tile run using wildcard)
    // - Black 5, Black 6, Black 7 (needs Black 8 from stock!)
    // - Yellow 2 (final finishing discard), Yellow 13 (Step 1 deadwood discard)
    let south_melds = deck.take_many(&[
        (Red, 4),
        (Red, 5),
        (Red, 6),
        (Yellow, 10),
        (Blue, 10),
        (Black, 10),
        (Blue, 1),
        (Blue, 2),
        (Red, 7),
        (Blue, 4),
        (Black, 5),
        (Black, 6),
        (Black, 7),
    ]);
    let yellow_2 = deck.take(Yellow, 2);
    let yellow_13 = deck.take(Yellow, 13);

    let mut south_hand = south_melds;
    south_hand.push(yellow_2);
    south_hand.push(yellow_13);

    let east_discard = deck.take(Yellow, 1);
    let north_discard = deck.take(Yellow, 3);
    let west_discard = deck.take(Black, 12);

    // Stock draws in chronological order: East, North, West, then South (Black 8!).
    let stock_draws = vec![
        deck.take(Red, 1),
        deck.take(Red, 2),
        deck.take(Red, 3),
        deck.take(Black, 8),
    ];

    let (deal, stock) = deck.finish_deal(
        HandSpec::classic(),
        Seat::South,
        indicator,
        [
            south_hand,
            vec![east_discard],
            vec![north_discard],
            vec![west_discard],
        ],
        stock_draws,
    );

    let steps = vec![
        TutorialStepSpec {
            step_index: 0,
            title_key: Cow::Borrowed("tutorial.classic_basics.step0.title"),
            instruction_key: Cow::Borrowed("tutorial.classic_basics.step0.instruction"),
            hint_key: Cow::Borrowed("tutorial.classic_basics.step0.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.classic_basics.step0.wrong"),
            title_tr: Cow::Borrowed("Gösterge Bildirimi"),
            title_en: Cow::Borrowed("Declare Gösterge"),
            instruction_tr: Cow::Borrowed(
                "Masadaki gösterge Kırmızı 6 (gerçek Okey Kırmızı 7). Elinde Kırmızı 6'nın eşi var! İlk taşını atmadan önce Gösterge bildirerek rakiplerden 1 puan düş.",
            ),
            instruction_en: Cow::Borrowed(
                "The indicator is Red 6 (making Red 7 the real Okey wildcard). You hold the matching Red 6! Declare gösterge before your first discard to deduct 1 point from opponents.",
            ),
            hint_tr: Cow::Borrowed("Gösterge düğmesine basarak elindeki Kırmızı 6'yı göster."),
            hint_en: Cow::Borrowed(
                "Press the Declare Gösterge button to reveal your matching Red 6.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "İlk taşını atmadan önce Gösterge fırsatını kaçırma — Gösterge düğmesine bas!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Don't miss your gösterge bonus before discarding — press Declare Gösterge first!",
            ),
            spotlight: SpotlightTarget::action_button("declare_indicator"),
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::DeclareIndicator,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::DeclareIndicator),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 1,
            title_key: Cow::Borrowed("tutorial.classic_basics.step1.title"),
            instruction_key: Cow::Borrowed("tutorial.classic_basics.step1.instruction"),
            hint_key: Cow::Borrowed("tutorial.classic_basics.step1.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.classic_basics.step1.wrong"),
            title_tr: Cow::Borrowed("Gereksiz Taşı At"),
            title_en: Cow::Borrowed("Discard Deadwood"),
            instruction_tr: Cow::Borrowed(
                "Elinde Kırmızı 4-5-6 serisi, 10'lar peri, gerçek Okey (Kırmızı 7) ile Mavi 1-2-Okey-4 ve Siyah 5-6-7 var. Hiçbir gruba uymayan Sarı 13'ü at.",
            ),
            instruction_en: Cow::Borrowed(
                "You already have Red 4-5-6, a set of 10s, Blue 1-2-Okey-4 (using Red 7 as wildcard), and Black 5-6-7. Discard the isolated Yellow 13.",
            ),
            hint_tr: Cow::Borrowed("Perlerini bozmadan yalnız duran Sarı 13 taşını at."),
            hint_en: Cow::Borrowed("Discard the isolated Yellow 13 without breaking your melds."),
            wrong_move_tr: Cow::Borrowed(
                "Elindeki perleri veya gerçek Okey'i koru — yalnızca Sarı 13 taşını at.",
            ),
            wrong_move_en: Cow::Borrowed(
                "Keep your melds and real Okey intact — discard Yellow 13.",
            ),
            spotlight: SpotlightTarget::RackTile {
                tile_id: yellow_13.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::Discard(yellow_13.id()),
            },
            canonical_action: TutorialAction::Classic(ClassicAction::Discard(yellow_13.id())),
            scripted_opponent_turns: vec![
                classic_move(Seat::East, ClassicAction::DrawFromStock),
                classic_move(Seat::East, ClassicAction::Discard(east_discard.id())),
                classic_move(Seat::North, ClassicAction::DrawFromStock),
                classic_move(Seat::North, ClassicAction::Discard(north_discard.id())),
                classic_move(Seat::West, ClassicAction::DrawFromStock),
                classic_move(Seat::West, ClassicAction::Discard(west_discard.id())),
            ],
        },
        TutorialStepSpec {
            step_index: 2,
            title_key: Cow::Borrowed("tutorial.classic_basics.step2.title"),
            instruction_key: Cow::Borrowed("tutorial.classic_basics.step2.instruction"),
            hint_key: Cow::Borrowed("tutorial.classic_basics.step2.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.classic_basics.step2.wrong"),
            title_tr: Cow::Borrowed("Yerden Taş Çek"),
            title_en: Cow::Borrowed("Draw from Center Stock"),
            instruction_tr: Cow::Borrowed(
                "Batı'nın attığı Siyah 12 işine yaramıyor. Ortadaki kapalı desteden yeni bir taş çek.",
            ),
            instruction_en: Cow::Borrowed(
                "West discarded Black 12, which does not help your hand. Draw a fresh tile from the center stock pile.",
            ),
            hint_tr: Cow::Borrowed("Ortadaki kapalı desteye basarak taş çek."),
            hint_en: Cow::Borrowed("Click the center stock pile to draw a tile."),
            wrong_move_tr: Cow::Borrowed(
                "Yandaki Siyah 12 elini tamamlamıyor — ortadaki desteden çek.",
            ),
            wrong_move_en: Cow::Borrowed(
                "West's Black 12 does not help — draw from the center stock pile instead.",
            ),
            spotlight: SpotlightTarget::StockPile,
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromStock,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::DrawFromStock),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 3,
            title_key: Cow::Borrowed("tutorial.classic_basics.step3.title"),
            instruction_key: Cow::Borrowed("tutorial.classic_basics.step3.instruction"),
            hint_key: Cow::Borrowed("tutorial.classic_basics.step3.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.classic_basics.step3.wrong"),
            title_tr: Cow::Borrowed("Eli Bitir"),
            title_en: Cow::Borrowed("Finish the Round"),
            instruction_tr: Cow::Borrowed(
                "Harika! Çektiğin Siyah 8 ile Siyah 5-6-7-8 tamamlandı. Kalan 14 taşın tümü geçerli per/serilerden oluşuyor — Sarı 2'yi atarak eli bitir!",
            ),
            instruction_en: Cow::Borrowed(
                "Awesome! Black 8 completes Black 5-6-7-8. All 14 remaining tiles form valid sets and runs — discard Yellow 2 to finish and win!",
            ),
            hint_tr: Cow::Borrowed("Sarı 2 taşını seçerek 'Eli Bitir' hamlesini yap."),
            hint_en: Cow::Borrowed("Finish the round by discarding Yellow 2."),
            wrong_move_tr: Cow::Borrowed(
                "Normal atış yerine Sarı 2 ile 'Eli Bitir' (FinishRound) hamlesini kullan!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Use Finish Round with Yellow 2 instead of a normal discard!",
            ),
            spotlight: SpotlightTarget::RackTile {
                tile_id: yellow_2.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ClassicFinish {
                require_okey_discard: false,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::FinishRound {
                discard_tile: yellow_2.id(),
            }),
            scripted_opponent_turns: Vec::new(),
        },
    ];

    TutorialScenario {
        id: TutorialId::ClassicBasics,
        setup: ScenarioSetup::Classic {
            config: ClassicConfig::solo(),
            deal,
            stock,
        },
        initial_setup_moves: Vec::new(),
        steps,
        completion_summary_key: Cow::Borrowed("tutorial.classic_basics.completed"),
        completion_summary_tr: Cow::Borrowed(
            "Tebrikler! Gösterge, gerçek Okey jokeri, taş çekme ve 14 taşla bitme temellerini tamamladın.",
        ),
        completion_summary_en: Cow::Borrowed(
            "Congratulations! You mastered gösterge, real Okey wildcards, drawing, and finishing a Classic Okey round.",
        ),
    }
}

/// Temel 2: 101 Okey Temelleri
fn scenario_okey101_basics() -> TutorialScenario {
    use TileColor::*;

    let mut deck = DeckBuilder::new();
    // Indicator: Blue 4 -> Real Okey is Blue 5.
    let indicator = deck.take(Blue, 4);

    // East's opening melds (106 pts >= 101) + safe discard:
    // MeldId(1): Yellow 11, 12, 13 (36 pts)
    // MeldId(2): Red 10, 11, 12, 13 (46 pts)
    // MeldId(3): Black 7, 8, 9 (24 pts)
    let east_m1 = deck.take_many(&[(Yellow, 11), (Yellow, 12), (Yellow, 13)]);
    let east_m2 = deck.take_many(&[(Red, 10), (Red, 11), (Red, 12), (Red, 13)]);
    let east_m3 = deck.take_many(&[(Black, 7), (Black, 8), (Black, 9)]);
    let east_discard = deck.take(Red, 2);

    let north_discard = deck.take(Yellow, 2);
    let west_discard = deck.take(Black, 2);

    // South (21 initial tiles; draws Blue 11 in Step 0 to open 102 pts):
    // Opening Meld A: Black 11, 12, 13 (36 pts)
    // Opening Meld B: Red 12, Yellow 12, Blue 12 (36 pts)
    // Opening Meld C: Blue 9, Blue 10 + drawn Blue 11 (30 pts) -> Total 102 >= 101!
    let south_m1 = deck.take_many(&[(Black, 11), (Black, 12), (Black, 13)]);
    let south_m2 = deck.take_many(&[(Red, 12), (Yellow, 12), (Blue, 12)]);
    let south_m3_initial = deck.take_many(&[(Blue, 9), (Blue, 10)]);
    let yellow_10 = deck.take(Yellow, 10); // Lay-off onto MeldId(1) ExtendRunLow!
    let black_6 = deck.take(Black, 6); // İşler taş on MeldId(3) (+101 if discarded!)
    let red_3 = deck.take(Red, 3); // Safe discard!
    let south_fillers = deck.take_many(&[
        (Red, 1),
        (Red, 4),
        (Red, 6),
        (Yellow, 1),
        (Yellow, 4),
        (Yellow, 6),
        (Blue, 1),
        (Blue, 3),
        (Black, 1),
        (Black, 3),
    ]);

    let mut east_hand = Vec::new();
    east_hand.extend_from_slice(&east_m1);
    east_hand.extend_from_slice(&east_m2);
    east_hand.extend_from_slice(&east_m3);
    east_hand.push(east_discard);

    let mut south_hand = Vec::new();
    south_hand.extend_from_slice(&south_m1);
    south_hand.extend_from_slice(&south_m2);
    south_hand.extend_from_slice(&south_m3_initial);
    south_hand.push(yellow_10);
    south_hand.push(black_6);
    south_hand.push(red_3);
    south_hand.extend_from_slice(&south_fillers);

    // Stock draws: North, West, then South (Blue 11!).
    let north_draw = deck.take(Red, 5);
    let west_draw = deck.take(Yellow, 5);
    let blue_11 = deck.take(Blue, 11);

    let (deal, stock) = deck.finish_deal(
        HandSpec::okey_101(),
        Seat::East,
        indicator,
        [
            south_hand,
            east_hand,
            vec![north_discard],
            vec![west_discard],
        ],
        vec![north_draw, west_draw, blue_11],
    );

    let south_open_m1 = ids(&south_m1);
    let south_open_m2 = ids(&south_m2);
    let south_open_m3 = vec![
        south_m3_initial[0].id(),
        south_m3_initial[1].id(),
        blue_11.id(),
    ];
    let mut all_open_ids = Vec::with_capacity(9);
    all_open_ids.extend_from_slice(&south_open_m1);
    all_open_ids.extend_from_slice(&south_open_m2);
    all_open_ids.extend_from_slice(&south_open_m3);

    let canonical_open = Okey101Action::OpenSeries {
        melds: vec![south_open_m1, south_open_m2, south_open_m3],
    };

    let initial_setup_moves = vec![
        okey101_move(
            Seat::East,
            Okey101Action::OpenSeries {
                melds: vec![ids(&east_m1), ids(&east_m2), ids(&east_m3)],
            },
        ),
        okey101_move(Seat::East, Okey101Action::Discard(east_discard.id())),
        okey101_move(Seat::North, Okey101Action::DrawFromStock),
        okey101_move(Seat::North, Okey101Action::Discard(north_discard.id())),
        okey101_move(Seat::West, Okey101Action::DrawFromStock),
        okey101_move(Seat::West, Okey101Action::Discard(west_discard.id())),
    ];

    let steps = vec![
        TutorialStepSpec {
            step_index: 0,
            title_key: Cow::Borrowed("tutorial.okey101_basics.step0.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_basics.step0.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_basics.step0.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_basics.step0.wrong"),
            title_tr: Cow::Borrowed("101'e Ulaşmak İçin Taş Çek"),
            title_en: Cow::Borrowed("Draw to Reach 101"),
            instruction_tr: Cow::Borrowed(
                "101 Okey'de elini açabilmek için per/serilerinin toplamı en az 101 puan olmalıdır. Ortadaki desteden taş çekerek üçüncü serini tamamla.",
            ),
            instruction_en: Cow::Borrowed(
                "In 101 Okey, your initial melds must total at least 101 points. Draw from the center stock to complete your third meld.",
            ),
            hint_tr: Cow::Borrowed("Yerden taş çekmek için ortadaki desteye bas."),
            hint_en: Cow::Borrowed("Click the center stock pile to draw a tile."),
            wrong_move_tr: Cow::Borrowed(
                "Yandaki taş elini açmana yardımcı olmuyor — ortadaki desteden çek.",
            ),
            wrong_move_en: Cow::Borrowed(
                "The discard tile does not help you open — draw from the center stock.",
            ),
            spotlight: SpotlightTarget::StockPile,
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactOkey101 {
                action: Okey101Action::DrawFromStock,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::DrawFromStock),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 1,
            title_key: Cow::Borrowed("tutorial.okey101_basics.step1.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_basics.step1.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_basics.step1.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_basics.step1.wrong"),
            title_tr: Cow::Borrowed("102 Puanla Elini Aç"),
            title_en: Cow::Borrowed("Open Your Hand (102 Points)"),
            instruction_tr: Cow::Borrowed(
                "Çektiğin Mavi 11 ile toplam 102 puana ulaştın: Siyah 11-12-13 (36), 12'ler peri (36) ve Mavi 9-10-11 (30). Bu üç perle elini aç!",
            ),
            instruction_en: Cow::Borrowed(
                "Blue 11 brings you to 102 points: Black 11-12-13 (36), a set of 12s (36), and Blue 9-10-11 (30). Open your hand onto the table!",
            ),
            hint_tr: Cow::Borrowed(
                "Vurgulanan 9 taşı 3 geçerli per halinde masaya indirerek 101 barajını geç.",
            ),
            hint_en: Cow::Borrowed(
                "Submit the 9 highlighted tiles as 3 valid melds totaling 102 points to open.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "Önce 102 puanlık serilerinle elini açmalısın; açmadan işleme yapamazsın.",
            ),
            wrong_move_en: Cow::Borrowed(
                "Open your 102-point series first — you cannot lay off before opening.",
            ),
            spotlight: SpotlightTarget::RackTiles {
                tile_ids: all_open_ids.clone(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101OpenSeries {
                min_points: 101,
                required_tiles: all_open_ids,
            },
            canonical_action: TutorialAction::Okey101(canonical_open),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 2,
            title_key: Cow::Borrowed("tutorial.okey101_basics.step2.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_basics.step2.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_basics.step2.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_basics.step2.wrong"),
            title_tr: Cow::Borrowed("Masadaki Pere İşleme Yap"),
            title_en: Cow::Borrowed("Lay Off onto a Table Meld"),
            instruction_tr: Cow::Borrowed(
                "Elini açtığına göre artık masadaki perlere işleme yapabilirsin! Elindeki Sarı 10'u Doğu'nun Sarı 11-12-13 serisinin başına işle.",
            ),
            instruction_en: Cow::Borrowed(
                "Now that you have opened, you can lay off tiles onto any table meld! Extend East's Yellow 11-12-13 run low with your Yellow 10.",
            ),
            hint_tr: Cow::Borrowed(
                "Sarı 10 taşını masadaki Sarı 11-12-13 serisinin başına (ExtendRunLow) ekle.",
            ),
            hint_en: Cow::Borrowed(
                "Lay off Yellow 10 onto the low end of East's Yellow 11-12-13 meld.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "Taş atmadan önce işler taşın olan Sarı 10'u masadaki Sarı 11-12-13 serisine işle!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Lay off your Yellow 10 onto the Yellow 11-12-13 table meld before discarding!",
            ),
            spotlight: SpotlightTarget::TableMeld { meld_id: MeldId(1) },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101LayOff {
                tile_id: yellow_10.id(),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunLow,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::LayOff {
                tile_id: yellow_10.id(),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunLow,
            }),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 3,
            title_key: Cow::Borrowed("tutorial.okey101_basics.step3.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_basics.step3.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_basics.step3.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_basics.step3.wrong"),
            title_tr: Cow::Borrowed("+101 İşler Taş Cezasından Kaçın"),
            title_en: Cow::Borrowed("Avoid the +101 Playable-Tile Penalty"),
            instruction_tr: Cow::Borrowed(
                "Dikkat! Elindeki Siyah 6, masadaki Siyah 7-8-9 serisine işler — onu atarsan +101 ceza yersin. Güvenli Kırmızı 3 taşını atarak turunu cezasız bitir!",
            ),
            instruction_en: Cow::Borrowed(
                "Watch out! Your Black 6 fits East's Black 7-8-9 run — discarding it triggers a +101 foul penalty. Discard safe Red 3 to end your turn cleanly!",
            ),
            hint_tr: Cow::Borrowed(
                "Siyah 6 işler taştır (+101 ceza). Masaya uymayan güvenli Kırmızı 3'ü at.",
            ),
            hint_en: Cow::Borrowed(
                "Black 6 is playable (+101 penalty). Discard safe Red 3 instead.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "Siyah 6 masadaki Siyah 7-8-9 serisine işlediği için +101 ceza getirir! Güvenli bir taş (ör. Kırmızı 3) at.",
            ),
            wrong_move_en: Cow::Borrowed(
                "Black 6 fits Black 7-8-9 and incurs a +101 penalty! Discard a safe tile such as Red 3.",
            ),
            spotlight: SpotlightTarget::RackTile {
                tile_id: red_3.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101SafeDiscard {
                allowed_tile_ids: Vec::new(),
                forbidden_tile_ids: vec![black_6.id()],
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::Discard(red_3.id())),
            scripted_opponent_turns: Vec::new(),
        },
    ];

    TutorialScenario {
        id: TutorialId::Okey101Basics,
        setup: ScenarioSetup::Okey101 {
            config: Okey101Config::solo(FoldingMode::NonFolding),
            deal,
            stock,
        },
        initial_setup_moves,
        steps,
        completion_summary_key: Cow::Borrowed("tutorial.okey101_basics.completed"),
        completion_summary_tr: Cow::Borrowed(
            "Harika! 101 açma barajını, masaya işlemeyi ve +101 işler taş cezasından korunmayı öğrendin.",
        ),
        completion_summary_en: Cow::Borrowed(
            "Well done! You learned the 101 opening threshold, laying off onto table melds, and avoiding +101 foul penalties.",
        ),
    }
}

/// Temel 3: Ortili (2v2) Mod
fn scenario_partnership_mode() -> TutorialScenario {
    use TileColor::*;

    let mut deck = DeckBuilder::new();
    // Indicator: Black 9 -> Real Okey is Black 10.
    let indicator = deck.take(Black, 9);

    // Partner North starts the round (15 tiles).
    let north_d1 = deck.take(Yellow, 8);
    let north_d2 = deck.take(Red, 13);
    let west_d1 = deck.take(Blue, 7); // Completes South's Blue 5-6-7!
    let west_d2 = deck.take(Blue, 8); // Completes South's Blue 5-6-7-8!
    let east_d1 = deck.take(Black, 12);

    // South (14 tiles):
    // Red 1-2-3 (3), Yellow 4-5-6 (3), Black 1-2-3-4 (4), Blue 5-6 (2), Red 11 (1), Yellow 13 (1)
    let mut south_hand = deck.take_many(&[
        (Red, 1),
        (Red, 2),
        (Red, 3),
        (Yellow, 4),
        (Yellow, 5),
        (Yellow, 6),
        (Black, 1),
        (Black, 2),
        (Black, 3),
        (Black, 4),
        (Blue, 5),
        (Blue, 6),
    ]);
    let red_11 = deck.take(Red, 11);
    let yellow_13 = deck.take(Yellow, 13);
    south_hand.push(red_11);
    south_hand.push(yellow_13);

    // Stock draws: West (setup), East, North (partner), West.
    let stock_draws = vec![
        deck.take(Red, 9),
        deck.take(Yellow, 9),
        deck.take(Blue, 1),
        deck.take(Black, 6),
    ];

    let (deal, stock) = deck.finish_deal(
        HandSpec::classic(),
        Seat::North,
        indicator,
        [
            south_hand,
            vec![east_d1],
            vec![north_d1, north_d2],
            vec![west_d1, west_d2],
        ],
        stock_draws,
    );

    let initial_setup_moves = vec![
        classic_move(Seat::North, ClassicAction::Discard(north_d1.id())),
        classic_move(Seat::West, ClassicAction::DrawFromStock),
        classic_move(Seat::West, ClassicAction::Discard(west_d1.id())),
    ];

    let steps = vec![
        TutorialStepSpec {
            step_index: 0,
            title_key: Cow::Borrowed("tutorial.partnership_mode.step0.title"),
            instruction_key: Cow::Borrowed("tutorial.partnership_mode.step0.instruction"),
            hint_key: Cow::Borrowed("tutorial.partnership_mode.step0.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.partnership_mode.step0.wrong"),
            title_tr: Cow::Borrowed("Rakibin Atığını Değerlendir"),
            title_en: Cow::Borrowed("Seize the Opponent's Discard"),
            instruction_tr: Cow::Borrowed(
                "2v2 Ortili modda karşındaki Kuzey senin ortağın (Takım A); Doğu ve Batı rakip (Takım B). Batı'nın attığı Mavi 7, Mavi 5-6-7 serini tamamlıyor — yandan çek!",
            ),
            instruction_en: Cow::Borrowed(
                "In 2v2 Partnership (Ortili), North across the table is your partner (Team A) against East & West (Team B). West discarded Blue 7, completing Blue 5-6-7 — take it!",
            ),
            hint_tr: Cow::Borrowed("Batı'nın açık atık yığınından Mavi 7 taşını al."),
            hint_en: Cow::Borrowed("Draw Blue 7 from West's discard pile."),
            wrong_move_tr: Cow::Borrowed(
                "Batı'nın attığı Mavi 7 serini doğrudan tamamlıyor — yandan çek!",
            ),
            wrong_move_en: Cow::Borrowed(
                "West's Blue 7 completes your run right away — draw from the discard pile!",
            ),
            spotlight: SpotlightTarget::DiscardPile { seat: Seat::West },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromDiscard,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::DrawFromDiscard),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 1,
            title_key: Cow::Borrowed("tutorial.partnership_mode.step1.title"),
            instruction_key: Cow::Borrowed("tutorial.partnership_mode.step1.instruction"),
            hint_key: Cow::Borrowed("tutorial.partnership_mode.step1.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.partnership_mode.step1.wrong"),
            title_tr: Cow::Borrowed("Ortağınla Takım Skorunu Koru"),
            title_en: Cow::Borrowed("Protect Your Team's Lead"),
            instruction_tr: Cow::Borrowed(
                "Kuzey ortağınla aynı takım puanını paylaşıyorsun; herhangi birinizin bitmesi Takım B'den puan düşer. Doğu'ya risk vermemek için gereksiz Sarı 13'ü at.",
            ),
            instruction_en: Cow::Borrowed(
                "You and partner North share one team score — if either of you wins, only Team B loses points. Discard deadwood Yellow 13 safely.",
            ),
            hint_tr: Cow::Borrowed(
                "Kuzey rozetine dikkat et (ortağın!) ve elindeki gereksiz Sarı 13'ü at.",
            ),
            hint_en: Cow::Borrowed(
                "Remember North is your Team A partner — discard deadwood Yellow 13.",
            ),
            wrong_move_tr: Cow::Borrowed("Perlerini bozma — gereksiz Sarı 13 taşını at."),
            wrong_move_en: Cow::Borrowed("Keep your melds intact — discard Yellow 13."),
            spotlight: SpotlightTarget::PartnerBadge { seat: Seat::North },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::Discard(yellow_13.id()),
            },
            canonical_action: TutorialAction::Classic(ClassicAction::Discard(yellow_13.id())),
            scripted_opponent_turns: vec![
                classic_move(Seat::East, ClassicAction::DrawFromStock),
                classic_move(Seat::East, ClassicAction::Discard(east_d1.id())),
                classic_move(Seat::North, ClassicAction::DrawFromStock),
                classic_move(Seat::North, ClassicAction::Discard(north_d2.id())),
                classic_move(Seat::West, ClassicAction::DrawFromStock),
                classic_move(Seat::West, ClassicAction::Discard(west_d2.id())),
            ],
        },
        TutorialStepSpec {
            step_index: 2,
            title_key: Cow::Borrowed("tutorial.partnership_mode.step2.title"),
            instruction_key: Cow::Borrowed("tutorial.partnership_mode.step2.instruction"),
            hint_key: Cow::Borrowed("tutorial.partnership_mode.step2.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.partnership_mode.step2.wrong"),
            title_tr: Cow::Borrowed("14. Taşı Tamamla"),
            title_en: Cow::Borrowed("Complete the 14th Tile"),
            instruction_tr: Cow::Borrowed(
                "Ortağın Kuzey güvenli oynadı ve Batı Mavi 8 attı! Mavi 8, Mavi 5-6-7-8 serini 4'e çıkarıp elini bitiriyor — yandan çek!",
            ),
            instruction_en: Cow::Borrowed(
                "Partner North played safely and West discarded Blue 8! Taking Blue 8 extends Blue 5-6-7-8 to 4 tiles and gives you a winning hand!",
            ),
            hint_tr: Cow::Borrowed("Batı'nın attığı Mavi 8 taşını yandan çek."),
            hint_en: Cow::Borrowed("Take Blue 8 from West's discard pile."),
            wrong_move_tr: Cow::Borrowed(
                "Batı'nın attığı Mavi 8 ile hemen kazanıyorsun — yandan çek!",
            ),
            wrong_move_en: Cow::Borrowed(
                "West's Blue 8 wins immediately — draw from the discard pile!",
            ),
            spotlight: SpotlightTarget::DiscardPile { seat: Seat::West },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromDiscard,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::DrawFromDiscard),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 3,
            title_key: Cow::Borrowed("tutorial.partnership_mode.step3.title"),
            instruction_key: Cow::Borrowed("tutorial.partnership_mode.step3.instruction"),
            hint_key: Cow::Borrowed("tutorial.partnership_mode.step3.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.partnership_mode.step3.wrong"),
            title_tr: Cow::Borrowed("Takım A İçin Eli Bitir"),
            title_en: Cow::Borrowed("Win for Team A"),
            instruction_tr: Cow::Borrowed(
                "Kırmızı 11'i atarak eli bitir! Ortili skorlamada yalnızca rakip Takım B (Doğu & Batı) puan kaybeder; sen ve Kuzey birlikte kazanırsınız.",
            ),
            instruction_en: Cow::Borrowed(
                "Finish the round by discarding Red 11! In Ortili team scoring, only opposing Team B (East & West) loses points while you and North win together.",
            ),
            hint_tr: Cow::Borrowed("Kırmızı 11 ile 'Eli Bitir' düğmesine bas."),
            hint_en: Cow::Borrowed("Press Finish Round discarding Red 11."),
            wrong_move_tr: Cow::Borrowed(
                "Takım A'yı galip ilan etmek için Kırmızı 11 ile 'Eli Bitir' hamlesini yap!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Use Finish Round with Red 11 to seal the victory for Team A!",
            ),
            spotlight: SpotlightTarget::action_button("finish_round"),
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ClassicFinish {
                require_okey_discard: false,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::FinishRound {
                discard_tile: red_11.id(),
            }),
            scripted_opponent_turns: Vec::new(),
        },
    ];

    TutorialScenario {
        id: TutorialId::PartnershipMode,
        setup: ScenarioSetup::Classic {
            config: ClassicConfig::partnership(),
            deal,
            stock,
        },
        initial_setup_moves,
        steps,
        completion_summary_key: Cow::Borrowed("tutorial.partnership_mode.completed"),
        completion_summary_tr: Cow::Borrowed(
            "Tebrikler! Takım A (Güney & Kuzey) kazandı. 2v2 Ortili iş birliği ve takım skorlamasını tamamladın.",
        ),
        completion_summary_en: Cow::Borrowed(
            "Victory for Team A (South & North)! You mastered 2v2 Partnership (Ortili) teamwork and team scoring.",
        ),
    }
}

/// İleri 1: Taş Sayma & Rakip Okuma
fn scenario_tile_counting_and_reading() -> TutorialScenario {
    use TileColor::*;

    let mut deck = DeckBuilder::new();
    // Indicator: Yellow 2 -> Real Okey is Yellow 3.
    let indicator = deck.take(Yellow, 2);

    // Both copies of Red 8 are visibly discarded by East and North!
    let red_8_a = deck.take(Red, 8);
    let red_8_b = deck.take(Red, 8);
    let east_d2 = deck.take(Red, 1);
    let north_d2 = deck.take(Black, 2);
    let west_d1 = deck.take(Blue, 11);
    let west_d2 = deck.take(Yellow, 13); // Live out completing South's Yellow 11-12-13!

    // South (14 tiles):
    // - Yellow 5, 6, 7 (3)
    // - Blue 1, 2, 3, 4 (4)
    // - Black 9, 10, 11, 12 (4)
    // - Red 7, Red 9 (DEAD gutshot — 0/2 copies of Red 8 remain!)
    // - Yellow 11 (draws Yellow 12 in Step 0 -> 4 live outs on Yellow 10/13!)
    let mut south_hand = deck.take_many(&[
        (Yellow, 5),
        (Yellow, 6),
        (Yellow, 7),
        (Blue, 1),
        (Blue, 2),
        (Blue, 3),
        (Blue, 4),
        (Black, 9),
        (Black, 10),
        (Black, 11),
        (Black, 12),
    ]);
    let red_7 = deck.take(Red, 7);
    let red_9 = deck.take(Red, 9);
    let yellow_11 = deck.take(Yellow, 11);
    south_hand.push(red_7);
    south_hand.push(red_9);
    south_hand.push(yellow_11);

    // Stock draws: North (init), West (init), South (Yellow 12!), East, North, West.
    let stock_draws = vec![
        deck.take(Red, 2),
        deck.take(Red, 3),
        deck.take(Yellow, 12),
        deck.take(Blue, 5),
        deck.take(Blue, 6),
        deck.take(Blue, 7),
    ];

    let (deal, stock) = deck.finish_deal(
        HandSpec::classic(),
        Seat::East,
        indicator,
        [
            south_hand,
            vec![red_8_a, east_d2],
            vec![red_8_b, north_d2],
            vec![west_d1, west_d2],
        ],
        stock_draws,
    );

    let initial_setup_moves = vec![
        classic_move(Seat::East, ClassicAction::Discard(red_8_a.id())),
        classic_move(Seat::North, ClassicAction::DrawFromStock),
        classic_move(Seat::North, ClassicAction::Discard(red_8_b.id())),
        classic_move(Seat::West, ClassicAction::DrawFromStock),
        classic_move(Seat::West, ClassicAction::Discard(west_d1.id())),
    ];

    let steps = vec![
        TutorialStepSpec {
            step_index: 0,
            title_key: Cow::Borrowed("tutorial.tile_counting.step0.title"),
            instruction_key: Cow::Borrowed("tutorial.tile_counting.step0.instruction"),
            hint_key: Cow::Borrowed("tutorial.tile_counting.step0.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.tile_counting.step0.wrong"),
            title_tr: Cow::Borrowed("Açık Atıkları İncele ve Çek"),
            title_en: Cow::Borrowed("Scan Visible Discards & Draw"),
            instruction_tr: Cow::Borrowed(
                "Masaya bak: Doğu ve Kuzey Kırmızı 8'in İKİ kopyasını da atmış! Batı'nın Mavi 11'i işine yaramıyor, ortadaki desteden taş çek.",
            ),
            instruction_en: Cow::Borrowed(
                "Scan the table: East and North have already discarded BOTH copies of Red 8! West's Blue 11 doesn't help — draw from the center stock.",
            ),
            hint_tr: Cow::Borrowed("Ortadaki desteden yeni bir taş çek."),
            hint_en: Cow::Borrowed("Draw a tile from the center stock pile."),
            wrong_move_tr: Cow::Borrowed("Batı'nın Mavi 11'i gereksiz — yerden çek."),
            wrong_move_en: Cow::Borrowed("West's Blue 11 does not help — draw from stock."),
            spotlight: SpotlightTarget::StockPile,
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromStock,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::DrawFromStock),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 1,
            title_key: Cow::Borrowed("tutorial.tile_counting.step1.title"),
            instruction_key: Cow::Borrowed("tutorial.tile_counting.step1.instruction"),
            hint_key: Cow::Borrowed("tutorial.tile_counting.step1.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.tile_counting.step1.wrong"),
            title_tr: Cow::Borrowed("Ölü İhtimali Bırak, Canlı Seriyi Tut"),
            title_en: Cow::Borrowed("Drop the Dead Out, Keep the Live Shape"),
            instruction_tr: Cow::Borrowed(
                "Çektiğin Sarı 12 ile Sarı 11-12 açık ucu oluştu (Sarı 10 ve Sarı 13'ten 4 canlı taş!). Kırmızı 7-9 ise Kırmızı 8'in ikisi de çıktığı için ÖLÜ. Kırmızı 9'u (veya Kırmızı 7'yi) at!",
            ),
            instruction_en: Cow::Borrowed(
                "Yellow 12 gives you an open-ended Yellow 11-12 (4 live outs: Yellow 10 & 13!). Meanwhile Red 7-9 is DEAD because 0/2 copies of Red 8 remain. Discard Red 9 (or Red 7)!",
            ),
            hint_tr: Cow::Borrowed(
                "Doğu ve Kuzey'deki iki Kırmızı 8'i say: Kırmızı 7-9 artık tamamlanamaz. Kırmızı 9'u at.",
            ),
            hint_en: Cow::Borrowed(
                "Both Red 8s are visible in East & North's discards — Red 7-9 is dead. Discard Red 9.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "Canlı Sarı 11-12 serini veya tamamlanmış perlerini bozma! Ölü Kırmızı 7-9 ikilisinden birini at.",
            ),
            wrong_move_en: Cow::Borrowed(
                "Do not break your live Yellow 11-12 or finished melds! Break the dead Red 7-9 gutshot.",
            ),
            spotlight: SpotlightTarget::DiscardPile { seat: Seat::North },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ClassicDiscardOneOf {
                allowed_tile_ids: vec![red_7.id(), red_9.id()],
            },
            canonical_action: TutorialAction::Classic(ClassicAction::Discard(red_9.id())),
            scripted_opponent_turns: vec![
                classic_move(Seat::East, ClassicAction::DrawFromStock),
                classic_move(Seat::East, ClassicAction::Discard(east_d2.id())),
                classic_move(Seat::North, ClassicAction::DrawFromStock),
                classic_move(Seat::North, ClassicAction::Discard(north_d2.id())),
                classic_move(Seat::West, ClassicAction::DrawFromStock),
                classic_move(Seat::West, ClassicAction::Discard(west_d2.id())),
            ],
        },
        TutorialStepSpec {
            step_index: 2,
            title_key: Cow::Borrowed("tutorial.tile_counting.step2.title"),
            instruction_key: Cow::Borrowed("tutorial.tile_counting.step2.instruction"),
            hint_key: Cow::Borrowed("tutorial.tile_counting.step2.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.tile_counting.step2.wrong"),
            title_tr: Cow::Borrowed("Canlı Taş Geldi!"),
            title_en: Cow::Borrowed("Your Live Out Arrived!"),
            instruction_tr: Cow::Borrowed(
                "Taş sayma işe yaradı! Batı, beklediğin canlı taşlardan Sarı 13'ü attı. Hemen yandan çek!",
            ),
            instruction_en: Cow::Borrowed(
                "Tile counting paid off! West just discarded Yellow 13, one of your 4 live outs. Draw it from West's discard pile!",
            ),
            hint_tr: Cow::Borrowed("Batı'nın attığı Sarı 13'ü yandan çek."),
            hint_en: Cow::Borrowed("Take Yellow 13 from West's discard pile."),
            wrong_move_tr: Cow::Borrowed(
                "Batı'nın attığı Sarı 13 elini anında bitiriyor — yandan çek!",
            ),
            wrong_move_en: Cow::Borrowed(
                "West's Yellow 13 completes your winning hand — take it from the discard pile!",
            ),
            spotlight: SpotlightTarget::DiscardPile { seat: Seat::West },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromDiscard,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::DrawFromDiscard),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 3,
            title_key: Cow::Borrowed("tutorial.tile_counting.step3.title"),
            instruction_key: Cow::Borrowed("tutorial.tile_counting.step3.instruction"),
            hint_key: Cow::Borrowed("tutorial.tile_counting.step3.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.tile_counting.step3.wrong"),
            title_tr: Cow::Borrowed("Eli Bitir"),
            title_en: Cow::Borrowed("Finish the Round"),
            instruction_tr: Cow::Borrowed(
                "Sarı 11-12-13 tamamlandı! Kalan ölü Kırmızı taşı atarak eli kazan.",
            ),
            instruction_en: Cow::Borrowed(
                "Yellow 11-12-13 is complete! Discard your remaining dead Red tile to win the round.",
            ),
            hint_tr: Cow::Borrowed("Kalan ölü Kırmızı taşla 'Eli Bitir' hamlesini yap."),
            hint_en: Cow::Borrowed("Finish the round by discarding your remaining dead Red tile."),
            wrong_move_tr: Cow::Borrowed(
                "Kalan tek ölü Kırmızı taşla 'Eli Bitir' (FinishRound) hamlesini yap!",
            ),
            wrong_move_en: Cow::Borrowed("Use Finish Round with your remaining dead Red tile!"),
            spotlight: SpotlightTarget::action_button("finish_round"),
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ClassicFinish {
                require_okey_discard: false,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::FinishRound {
                discard_tile: red_7.id(),
            }),
            scripted_opponent_turns: Vec::new(),
        },
    ];

    TutorialScenario {
        id: TutorialId::TileCountingAndReading,
        setup: ScenarioSetup::Classic {
            config: ClassicConfig::solo(),
            deal,
            stock,
        },
        initial_setup_moves,
        steps,
        completion_summary_key: Cow::Borrowed("tutorial.tile_counting.completed"),
        completion_summary_tr: Cow::Borrowed(
            "Müthiş! Açık atıkları sayarak ölü ihtimali zamanında bıraktın ve canlı taşla eli kazandın.",
        ),
        completion_summary_en: Cow::Borrowed(
            "Excellent! By counting visible discards you dropped a dead gutshot in time and won on a live out.",
        ),
    }
}

/// İleri 2: Çifte Gitme & Okey Saklama
fn scenario_pairs_and_okey_hoarding() -> TutorialScenario {
    use TileColor::*;

    let mut deck = DeckBuilder::new();
    // Indicator: Blue 12 -> Real Okey is Blue 13.
    let indicator = deck.take(Blue, 12);

    // South (15 tiles):
    // 6 natural pairs + Black 11 (copy 0) + Real Okey Blue 13 + deadwood Red 10
    let mut south_hand = deck.take_many(&[
        (Red, 1),
        (Red, 1),
        (Red, 5),
        (Red, 5),
        (Yellow, 3),
        (Yellow, 3),
        (Yellow, 9),
        (Yellow, 9),
        (Blue, 4),
        (Blue, 4),
        (Black, 7),
        (Black, 7),
        (Black, 11),
    ]);
    let real_okey_blue_13 = deck.take(Blue, 13);
    let red_10 = deck.take(Red, 10);
    south_hand.push(real_okey_blue_13);
    south_hand.push(red_10);

    let east_d1 = deck.take(Yellow, 6);
    let north_d1 = deck.take(Red, 8);
    let west_black_11 = deck.take(Black, 11); // Completes South's 7th natural pair!

    let stock_draws = vec![deck.take(Red, 2), deck.take(Red, 3), deck.take(Red, 4)];

    let (deal, stock) = deck.finish_deal(
        HandSpec::classic(),
        Seat::South,
        indicator,
        [
            south_hand,
            vec![east_d1],
            vec![north_d1],
            vec![west_black_11],
        ],
        stock_draws,
    );

    let steps = vec![
        TutorialStepSpec {
            step_index: 0,
            title_key: Cow::Borrowed("tutorial.pairs_okey.step0.title"),
            instruction_key: Cow::Borrowed("tutorial.pairs_okey.step0.instruction"),
            hint_key: Cow::Borrowed("tutorial.pairs_okey.step0.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.pairs_okey.step0.wrong"),
            title_tr: Cow::Borrowed("Okey'i Sakla — 4x İçin Sabret"),
            title_en: Cow::Borrowed("Hoard Your Real Okey for 4x"),
            instruction_tr: Cow::Borrowed(
                "Elinde 6 doğal çift, bir Siyah 11 ve gerçek Okey (Mavi 13) var! Şimdi bitersen yalnızca 2x (Çifte) alırsın; ama Kırmızı 10'u normal atıp Okey'i saklarsan 7. doğal çifti bulup Okey atarak 4x (-8 puan) kazanabilirsin!",
            ),
            instruction_en: Cow::Borrowed(
                "You hold 6 natural pairs, Black 11, and the real Okey (Blue 13)! Finishing now only pays 2x (Çifte); discard Red 10 normally to hoard your Okey and hunt the 7th natural pair for a 4x (-8) finish!",
            ),
            hint_tr: Cow::Borrowed(
                "Henüz bitirme — Kırmızı 10 taşını normal olarak at ve gerçek Okey Mavi 13'ü elinde tut.",
            ),
            hint_en: Cow::Borrowed(
                "Do not finish yet — discard Red 10 normally while hoarding real Okey Blue 13.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "Çiftlerini bozma ve henüz bitirme! 4x Okey bitişi için Kırmızı 10'u normal at.",
            ),
            wrong_move_en: Cow::Borrowed(
                "Keep your pairs and hold off on finishing! Discard Red 10 normally to set up the 4x Okey win.",
            ),
            spotlight: SpotlightTarget::RackTile {
                tile_id: red_10.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::Discard(red_10.id()),
            },
            canonical_action: TutorialAction::Classic(ClassicAction::Discard(red_10.id())),
            scripted_opponent_turns: vec![
                classic_move(Seat::East, ClassicAction::DrawFromStock),
                classic_move(Seat::East, ClassicAction::Discard(east_d1.id())),
                classic_move(Seat::North, ClassicAction::DrawFromStock),
                classic_move(Seat::North, ClassicAction::Discard(north_d1.id())),
                classic_move(Seat::West, ClassicAction::DrawFromStock),
                classic_move(Seat::West, ClassicAction::Discard(west_black_11.id())),
            ],
        },
        TutorialStepSpec {
            step_index: 1,
            title_key: Cow::Borrowed("tutorial.pairs_okey.step1.title"),
            instruction_key: Cow::Borrowed("tutorial.pairs_okey.step1.instruction"),
            hint_key: Cow::Borrowed("tutorial.pairs_okey.step1.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.pairs_okey.step1.wrong"),
            title_tr: Cow::Borrowed("7. Doğal Çifti Tamamla"),
            title_en: Cow::Borrowed("Complete the 7th Natural Pair"),
            instruction_tr: Cow::Borrowed(
                "Batı ikinci Siyah 11'i attı! Bu taşla 7 doğal çiftin tamamlanıyor ve gerçek Okey Mavi 13 tamamen boşa çıkıyor — yandan çek!",
            ),
            instruction_en: Cow::Borrowed(
                "West discarded the second Black 11! Taking it completes 7 pure natural pairs, freeing your real Okey Blue 13 to be discarded for 4x!",
            ),
            hint_tr: Cow::Borrowed("Batı'nın attığı Siyah 11 taşını yandan al."),
            hint_en: Cow::Borrowed("Draw Black 11 from West's discard pile."),
            wrong_move_tr: Cow::Borrowed(
                "Batı'nın Siyah 11'i 7. doğal çiftini tamamlıyor — yandan çek!",
            ),
            wrong_move_en: Cow::Borrowed(
                "West's Black 11 completes your 7th natural pair — draw from discard!",
            ),
            spotlight: SpotlightTarget::DiscardPile { seat: Seat::West },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromDiscard,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::DrawFromDiscard),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 2,
            title_key: Cow::Borrowed("tutorial.pairs_okey.step2.title"),
            instruction_key: Cow::Borrowed("tutorial.pairs_okey.step2.instruction"),
            hint_key: Cow::Borrowed("tutorial.pairs_okey.step2.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.pairs_okey.step2.wrong"),
            title_tr: Cow::Borrowed("Çifte + Okey Atarak 4x Bit!"),
            title_en: Cow::Borrowed("Finish with Çifte + Okey Discard (4x)!"),
            instruction_tr: Cow::Borrowed(
                "Elinde 7 doğal çift ve fazladan gerçek Okey (Mavi 13) var! Mavi 13'ü atarak eli bitir — Çifte (2x) × Okey Atma (2x) = 4x (-8 puan)!",
            ),
            instruction_en: Cow::Borrowed(
                "You hold 7 natural pairs plus your spare real Okey (Blue 13)! Finish by discarding Blue 13 for Çifte (2x) × Okey Discard (2x) = 4x (-8 points)!",
            ),
            hint_tr: Cow::Borrowed("Gerçek Okey olan Mavi 13 ile 'Eli Bitir' hamlesini yap."),
            hint_en: Cow::Borrowed("Finish the round by discarding real Okey Blue 13."),
            wrong_move_tr: Cow::Borrowed(
                "4x çarpanı için gerçek Okey olan Mavi 13'ü atarak eli bitirmelisin!",
            ),
            wrong_move_en: Cow::Borrowed(
                "To score the 4x multiplier, finish by discarding your real Okey (Blue 13)!",
            ),
            spotlight: SpotlightTarget::RackTile {
                tile_id: real_okey_blue_13.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ClassicFinish {
                require_okey_discard: true,
            },
            canonical_action: TutorialAction::Classic(ClassicAction::FinishRound {
                discard_tile: real_okey_blue_13.id(),
            }),
            scripted_opponent_turns: Vec::new(),
        },
    ];

    TutorialScenario {
        id: TutorialId::PairsAndOkeyHoarding,
        setup: ScenarioSetup::Classic {
            config: ClassicConfig::solo(),
            deal,
            stock,
        },
        initial_setup_moves: Vec::new(),
        steps,
        completion_summary_key: Cow::Borrowed("tutorial.pairs_okey.completed"),
        completion_summary_tr: Cow::Borrowed(
            "Efsane! Çifte + Okey atarak 4x (-8 puan) galibiyet aldın. Okey saklamanın gücünü gördün!",
        ),
        completion_summary_en: Cow::Borrowed(
            "Masterful! You scored a 4x (-8) Çifte + Okey-discard victory by patiently hoarding your wildcard!",
        ),
    }
}

/// İleri 3: 101 Katlamalı & İşleme Taktikleri
fn scenario_okey101_folding_and_layoff() -> TutorialScenario {
    use TileColor::*;

    let mut deck = DeckBuilder::new();
    // Indicator: Red 3 -> Real Okey is Red 4.
    let indicator = deck.take(Red, 3);

    // East opens in Katlamalı mode with 109 points (raising threshold to 110!):
    // MeldId(1): Blue 10, Red 4 (Okey = Blue 11), Blue 12, Blue 13 (46 pts)
    // MeldId(2): Yellow 9, 10, 11 (30 pts)
    // MeldId(3): Black 10, 11, 12 (33 pts) -> Total 109 pts!
    let east_m1 = deck.take_many(&[(Blue, 10), (Red, 4), (Blue, 12), (Blue, 13)]);
    let east_m2 = deck.take_many(&[(Yellow, 9), (Yellow, 10), (Yellow, 11)]);
    let east_m3 = deck.take_many(&[(Black, 10), (Black, 11), (Black, 12)]);
    let east_discard = deck.take(Yellow, 1);

    let north_discard = deck.take(Red, 1);
    let west_discard = deck.take(Black, 1);

    // South (21 initial tiles; draws Red 13 in Step 0 to open 115 pts >= 110!):
    // Meld A: Red 11, Red 12 + Red 13 (36 pts)
    // Meld B: Red 10, Yellow 10, Blue 10, Black 10 (40 pts)
    // Meld C: Yellow 13, Blue 13, Black 13 (39 pts) -> Total 115 >= 110!
    let south_m1_init = deck.take_many(&[(Red, 11), (Red, 12)]);
    let south_m2 = deck.take_many(&[(Red, 10), (Yellow, 10), (Blue, 10), (Black, 10)]);
    let south_m3 = deck.take_many(&[(Yellow, 13), (Blue, 13), (Black, 13)]);
    let blue_11 = deck.take(Blue, 11); // SwapWildcard on MeldId(1) -> steals Red 4!
    let yellow_12 = deck.take(Yellow, 12); // ExtendRunHigh on MeldId(2)!
    let red_6 = deck.take(Red, 6); // Safe discard!
    let south_fillers = deck.take_many(&[
        (Red, 2),
        (Red, 5),
        (Red, 7),
        (Yellow, 2),
        (Yellow, 4),
        (Yellow, 5),
        (Blue, 2),
        (Blue, 5),
        (Black, 2),
    ]);

    let mut east_hand = Vec::new();
    east_hand.extend_from_slice(&east_m1);
    east_hand.extend_from_slice(&east_m2);
    east_hand.extend_from_slice(&east_m3);
    east_hand.push(east_discard);

    let mut south_hand = Vec::new();
    south_hand.extend_from_slice(&south_m1_init);
    south_hand.extend_from_slice(&south_m2);
    south_hand.extend_from_slice(&south_m3);
    south_hand.push(blue_11);
    south_hand.push(yellow_12);
    south_hand.push(red_6);
    south_hand.extend_from_slice(&south_fillers);

    let north_draw = deck.take(Blue, 1);
    let west_draw = deck.take(Blue, 3);
    let red_13 = deck.take(Red, 13);

    let (deal, stock) = deck.finish_deal(
        HandSpec::okey_101(),
        Seat::East,
        indicator,
        [
            south_hand,
            east_hand,
            vec![north_discard],
            vec![west_discard],
        ],
        vec![north_draw, west_draw, red_13],
    );

    let south_open_m1 = vec![south_m1_init[0].id(), south_m1_init[1].id(), red_13.id()];
    let south_open_m2 = ids(&south_m2);
    let south_open_m3 = ids(&south_m3);
    let mut all_open_ids = Vec::with_capacity(10);
    all_open_ids.extend_from_slice(&south_open_m1);
    all_open_ids.extend_from_slice(&south_open_m2);
    all_open_ids.extend_from_slice(&south_open_m3);

    let canonical_open = Okey101Action::OpenSeries {
        melds: vec![south_open_m1, south_open_m2, south_open_m3],
    };

    let initial_setup_moves = vec![
        okey101_move(
            Seat::East,
            Okey101Action::OpenSeries {
                melds: vec![ids(&east_m1), ids(&east_m2), ids(&east_m3)],
            },
        ),
        okey101_move(Seat::East, Okey101Action::Discard(east_discard.id())),
        okey101_move(Seat::North, Okey101Action::DrawFromStock),
        okey101_move(Seat::North, Okey101Action::Discard(north_discard.id())),
        okey101_move(Seat::West, Okey101Action::DrawFromStock),
        okey101_move(Seat::West, Okey101Action::Discard(west_discard.id())),
    ];

    let steps = vec![
        TutorialStepSpec {
            step_index: 0,
            title_key: Cow::Borrowed("tutorial.okey101_folding.step0.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_folding.step0.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_folding.step0.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_folding.step0.wrong"),
            title_tr: Cow::Borrowed("Katlamalı Barajını Geçmek İçin Çek"),
            title_en: Cow::Borrowed("Draw to Beat the Katlamalı Bar"),
            instruction_tr: Cow::Borrowed(
                "Katlamalı moddayız! Doğu 109 puanla açtığı için senin en az 110 puanla açman gerekiyor. Ortadaki desteden taş çek.",
            ),
            instruction_en: Cow::Borrowed(
                "We are in Katlamalı (Folding) mode! East opened with 109 points, raising your required threshold to 110. Draw from the center stock.",
            ),
            hint_tr: Cow::Borrowed("Ortadaki desteden taş çekerek Kırmızı 11-12-13'ü tamamla."),
            hint_en: Cow::Borrowed("Draw from stock to complete Red 11-12-13."),
            wrong_move_tr: Cow::Borrowed("Önce ortadaki desteden taş çekmelisin."),
            wrong_move_en: Cow::Borrowed("Draw from the center stock pile first."),
            spotlight: SpotlightTarget::StockPile,
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactOkey101 {
                action: Okey101Action::DrawFromStock,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::DrawFromStock),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 1,
            title_key: Cow::Borrowed("tutorial.okey101_folding.step1.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_folding.step1.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_folding.step1.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_folding.step1.wrong"),
            title_tr: Cow::Borrowed("115 Puanla Katlamalı Aç"),
            title_en: Cow::Borrowed("Open 115 Points in Katlamalı"),
            instruction_tr: Cow::Borrowed(
                "Çektiğin Kırmızı 13 ile 115 puana ulaştın (Kırmızı 11-12-13: 36, dört 10'lu: 40, üç 13'lü: 39) — 110 barajını geçip elini aç!",
            ),
            instruction_en: Cow::Borrowed(
                "Red 13 brings you to 115 points (Red 11-12-13: 36, four 10s: 40, three 13s: 39), beating the 110 Katlamalı threshold! Open your hand.",
            ),
            hint_tr: Cow::Borrowed("Vurgulanan 10 taşla toplam 115 puanlık 3 per aç."),
            hint_en: Cow::Borrowed(
                "Open all 3 highlighted melds (10 tiles, 115 points) to beat East's 109.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "Katlamalı modda 110+ puanla açmalısın! Vurgulanan 3 perle 115 puan aç.",
            ),
            wrong_move_en: Cow::Borrowed(
                "In Katlamalı mode you must reach at least 110 points — open all 3 highlighted melds (115 pts).",
            ),
            spotlight: SpotlightTarget::RackTiles {
                tile_ids: all_open_ids.clone(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101OpenSeries {
                min_points: 110,
                required_tiles: all_open_ids,
            },
            canonical_action: TutorialAction::Okey101(canonical_open),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 2,
            title_key: Cow::Borrowed("tutorial.okey101_folding.step2.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_folding.step2.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_folding.step2.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_folding.step2.wrong"),
            title_tr: Cow::Borrowed("Okey Çalma (SwapWildcard)"),
            title_en: Cow::Borrowed("Steal the Table Okey (SwapWildcard)"),
            instruction_tr: Cow::Borrowed(
                "Doğu'nun Mavi 10-[Okey]-12-13 serisinde gerçek Okey (Kırmızı 4), Mavi 11 yerine duruyor! Elindeki Mavi 11'i SwapWildcard ile yerleştirip gerçek Okey'i ıstakana al!",
            ),
            instruction_en: Cow::Borrowed(
                "East's Blue 10-[Okey]-12-13 run uses the real Okey (Red 4) as Blue 11! Swap your concrete Blue 11 into that meld via SwapWildcard to claim the real Okey!",
            ),
            hint_tr: Cow::Borrowed(
                "Mavi 11 taşını 1 numaralı masa perine 'SwapWildcard' ile işle ve Okey'i al.",
            ),
            hint_en: Cow::Borrowed(
                "Lay off Blue 11 onto table meld #1 using SwapWildcard to retrieve the real Okey.",
            ),
            wrong_move_tr: Cow::Borrowed(
                "Harika fırsatı kaçırma! Mavi 11 ile 1 numaralı perdeki Okey'i takas et (SwapWildcard).",
            ),
            wrong_move_en: Cow::Borrowed(
                "Don't miss the Okey steal! Use SwapWildcard with Blue 11 on table meld #1.",
            ),
            spotlight: SpotlightTarget::TableMeld { meld_id: MeldId(1) },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101LayOff {
                tile_id: blue_11.id(),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::SwapWildcard,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::LayOff {
                tile_id: blue_11.id(),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::SwapWildcard,
            }),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 3,
            title_key: Cow::Borrowed("tutorial.okey101_folding.step3.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_folding.step3.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_folding.step3.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_folding.step3.wrong"),
            title_tr: Cow::Borrowed("Seriyi Uzatarak Puan Erit"),
            title_en: Cow::Borrowed("Extend a Table Run to Shed Points"),
            instruction_tr: Cow::Borrowed(
                "Gerçek Okey artık elinde! Şimdi 12 puanlık Sarı 12'yi Doğu'nun Sarı 9-10-11 serisinin sonuna işleyerek elindeki puanı azalt.",
            ),
            instruction_en: Cow::Borrowed(
                "The real Okey is now on your rack! Next, lay off Yellow 12 onto the high end of East's Yellow 9-10-11 run to shed 12 points.",
            ),
            hint_tr: Cow::Borrowed(
                "Sarı 12'yi 2 numaralı masa perinin sonuna (ExtendRunHigh) işle.",
            ),
            hint_en: Cow::Borrowed("Lay off Yellow 12 onto table meld #2 with ExtendRunHigh."),
            wrong_move_tr: Cow::Borrowed(
                "Sarı 12 hem yüksek puanlı hem de işler taş — onu 2 numaralı pere işle!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Yellow 12 is both high-value and playable — lay it off onto table meld #2!",
            ),
            spotlight: SpotlightTarget::TableMeld { meld_id: MeldId(2) },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101LayOff {
                tile_id: yellow_12.id(),
                target_meld_id: MeldId(2),
                placement: LayOffPlacement::ExtendRunHigh,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::LayOff {
                tile_id: yellow_12.id(),
                target_meld_id: MeldId(2),
                placement: LayOffPlacement::ExtendRunHigh,
            }),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 4,
            title_key: Cow::Borrowed("tutorial.okey101_folding.step4.title"),
            instruction_key: Cow::Borrowed("tutorial.okey101_folding.step4.instruction"),
            hint_key: Cow::Borrowed("tutorial.okey101_folding.step4.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.okey101_folding.step4.wrong"),
            title_tr: Cow::Borrowed("Çaldığın Okey'i Koru ve Güvenle At"),
            title_en: Cow::Borrowed("Protect Your Stolen Okey & Discard Safely"),
            instruction_tr: Cow::Borrowed(
                "Çaldığın gerçek Okey (Kırmızı 4) hâlâ ıstakanda — onu atmak +101 ceza getirir! Güvenli Kırmızı 6'yı atarak turunu tamamla.",
            ),
            instruction_en: Cow::Borrowed(
                "Your stolen real Okey (Red 4) is on your rack — discarding it would cost +101! Discard safe Red 6 to finish your turn.",
            ),
            hint_tr: Cow::Borrowed("Gerçek Okey'i koru ve güvenli Kırmızı 6'yı at."),
            hint_en: Cow::Borrowed("Keep your real Okey and discard safe Red 6."),
            wrong_move_tr: Cow::Borrowed(
                "Gerçek Okey'i veya işler bir taşı atamazsın! Güvenli Kırmızı 6'yı at.",
            ),
            wrong_move_en: Cow::Borrowed(
                "Do not discard the real Okey or a playable tile! Discard safe Red 6.",
            ),
            spotlight: SpotlightTarget::RackTile {
                tile_id: red_6.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101SafeDiscard {
                allowed_tile_ids: Vec::new(),
                forbidden_tile_ids: Vec::new(),
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::Discard(red_6.id())),
            scripted_opponent_turns: Vec::new(),
        },
    ];

    TutorialScenario {
        id: TutorialId::Okey101FoldingAndLayoff,
        setup: ScenarioSetup::Okey101 {
            config: Okey101Config::solo(FoldingMode::Folding),
            deal,
            stock,
        },
        initial_setup_moves,
        steps,
        completion_summary_key: Cow::Borrowed("tutorial.okey101_folding.completed"),
        completion_summary_tr: Cow::Borrowed(
            "Ustaca! Katlamalı 110 barajını geçtin, masadan gerçek Okey çaldın ve işleme ile elindeki puanı erittin.",
        ),
        completion_summary_en: Cow::Borrowed(
            "Brilliant! You beat the 110 Katlamalı bar, stole a real Okey with SwapWildcard, and shed points via lay-off.",
        ),
    }
}

/// İleri 4: Risk/Ceza Yönetimi
fn scenario_risk_and_penalty_management() -> TutorialScenario {
    use TileColor::*;

    let mut deck = DeckBuilder::new();
    // Indicator: Black 7 -> Real Okey is Black 8.
    let indicator = deck.take(Black, 7);

    // East opens 102 points:
    // MeldId(1): Red 10, 11, 12 (33 pts)
    // MeldId(2): Yellow 11, 12, 13 (36 pts)
    // MeldId(3): Blue 10, 11, 12 (33 pts)
    let east_m1 = deck.take_many(&[(Red, 10), (Red, 11), (Red, 12)]);
    let east_m2 = deck.take_many(&[(Yellow, 11), (Yellow, 12), (Yellow, 13)]);
    let east_m3 = deck.take_many(&[(Blue, 10), (Blue, 11), (Blue, 12)]);
    let east_d1 = deck.take(Black, 1);
    let east_d2 = deck.take(Red, 1);

    let north_d1 = deck.take(Red, 2);
    let north_d2 = deck.take(Blue, 1);
    let west_d1 = deck.take(Yellow, 2);
    let west_d2 = deck.take(Black, 2);

    // South (21 initial tiles; draws Black 12 in Step 0 -> opens 19 tiles = 117 pts):
    // Leaves 3 tiles on rack: Red 13 (işler taş!), Black 8 (Real Okey!), Yellow 1 (safe!).
    let south_m1 = deck.take_many(&[(Red, 4), (Red, 5), (Red, 6), (Red, 7)]);
    let south_m2 = deck.take_many(&[(Yellow, 4), (Yellow, 5), (Yellow, 6), (Yellow, 7)]);
    let south_m3 = deck.take_many(&[(Blue, 4), (Blue, 5), (Blue, 6), (Blue, 7)]);
    let south_m4_init = deck.take_many(&[(Black, 9), (Black, 10), (Black, 11)]);
    let south_m5 = deck.take_many(&[(Red, 3), (Yellow, 3), (Blue, 3)]);
    let red_13 = deck.take(Red, 13); // İşler taş on MeldId(1)
    let real_okey_black_8 = deck.take(Black, 8); // Real Okey!
    let yellow_1 = deck.take(Yellow, 1); // Safe discard!

    let mut east_hand = Vec::new();
    east_hand.extend_from_slice(&east_m1);
    east_hand.extend_from_slice(&east_m2);
    east_hand.extend_from_slice(&east_m3);
    east_hand.push(east_d1);
    east_hand.push(east_d2);

    let mut south_hand = Vec::new();
    south_hand.extend_from_slice(&south_m1);
    south_hand.extend_from_slice(&south_m2);
    south_hand.extend_from_slice(&south_m3);
    south_hand.extend_from_slice(&south_m4_init);
    south_hand.extend_from_slice(&south_m5);
    south_hand.push(red_13);
    south_hand.push(real_okey_black_8);
    south_hand.push(yellow_1);

    // Stock draws in chronological order:
    // 1. North (setup), 2. West (setup), 3. South (Black 12!),
    // 4. East (turn 2), 5. North (turn 2), 6. West (turn 2), 7. South (Blue 13!).
    let north_draw1 = deck.take(Black, 4);
    let west_draw1 = deck.take(Black, 5);
    let black_12 = deck.take(Black, 12);
    let east_draw2 = deck.take(Black, 6);
    let north_draw2 = deck.take(Yellow, 9);
    let west_draw2 = deck.take(Blue, 2);
    let blue_13 = deck.take(Blue, 13);

    let (deal, stock) = deck.finish_deal(
        HandSpec::okey_101(),
        Seat::East,
        indicator,
        [
            south_hand,
            east_hand,
            vec![north_d1, north_d2],
            vec![west_d1, west_d2],
        ],
        vec![
            north_draw1,
            west_draw1,
            black_12,
            east_draw2,
            north_draw2,
            west_draw2,
            blue_13,
        ],
    );

    let open_m1 = ids(&south_m1);
    let open_m2 = ids(&south_m2);
    let open_m3 = ids(&south_m3);
    let open_m4 = vec![
        south_m4_init[0].id(),
        south_m4_init[1].id(),
        south_m4_init[2].id(),
        black_12.id(),
    ];
    let open_m5 = ids(&south_m5);
    let mut all_open_ids = Vec::with_capacity(19);
    all_open_ids.extend_from_slice(&open_m1);
    all_open_ids.extend_from_slice(&open_m2);
    all_open_ids.extend_from_slice(&open_m3);
    all_open_ids.extend_from_slice(&open_m4);
    all_open_ids.extend_from_slice(&open_m5);

    let canonical_open = Okey101Action::OpenSeries {
        melds: vec![open_m1, open_m2, open_m3, open_m4, open_m5],
    };

    let initial_setup_moves = vec![
        okey101_move(
            Seat::East,
            Okey101Action::OpenSeries {
                melds: vec![ids(&east_m1), ids(&east_m2), ids(&east_m3)],
            },
        ),
        okey101_move(Seat::East, Okey101Action::Discard(east_d1.id())),
        okey101_move(Seat::North, Okey101Action::DrawFromStock),
        okey101_move(Seat::North, Okey101Action::Discard(north_d1.id())),
        okey101_move(Seat::West, Okey101Action::DrawFromStock),
        okey101_move(Seat::West, Okey101Action::Discard(west_d1.id())),
    ];

    let steps = vec![
        TutorialStepSpec {
            step_index: 0,
            title_key: Cow::Borrowed("tutorial.risk_penalty.step0.title"),
            instruction_key: Cow::Borrowed("tutorial.risk_penalty.step0.instruction"),
            hint_key: Cow::Borrowed("tutorial.risk_penalty.step0.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.risk_penalty.step0.wrong"),
            title_tr: Cow::Borrowed("+202 Açmama Cezasından Kurtulmak İçin Çek"),
            title_en: Cow::Borrowed("Draw to Escape the +202 Unopened Penalty"),
            instruction_tr: Cow::Borrowed(
                "Doğu elini açtı — eğer elini açmadan bir rakip biterse +202 ceza yersin (elde kalan Okey de ekstra +101!). Desteden taş çek.",
            ),
            instruction_en: Cow::Borrowed(
                "East has opened — getting caught unopened costs +202 penalty (plus +101 per leftover real Okey!). Draw from the center stock.",
            ),
            hint_tr: Cow::Borrowed("Ortadaki desteden taş çek."),
            hint_en: Cow::Borrowed("Draw a tile from the center stock pile."),
            wrong_move_tr: Cow::Borrowed("Önce ortadaki desteden taş çek."),
            wrong_move_en: Cow::Borrowed("Draw from the center stock pile first."),
            spotlight: SpotlightTarget::StockPile,
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactOkey101 {
                action: Okey101Action::DrawFromStock,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::DrawFromStock),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 1,
            title_key: Cow::Borrowed("tutorial.risk_penalty.step1.title"),
            instruction_key: Cow::Borrowed("tutorial.risk_penalty.step1.instruction"),
            hint_key: Cow::Borrowed("tutorial.risk_penalty.step1.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.risk_penalty.step1.wrong"),
            title_tr: Cow::Borrowed("117 Puanla Elini Aç ve Riski Azalt"),
            title_en: Cow::Borrowed("Open 117 Points to Shed Risk"),
            instruction_tr: Cow::Borrowed(
                "Çektiğin Siyah 12 ile 5 per halinde 117 puan açabiliyorsun! Tümünü indirerek +202 açmama cezasından tamamen kurtul.",
            ),
            instruction_en: Cow::Borrowed(
                "Black 12 completes 5 melds totaling 117 points! Open all 19 tiles now to escape the +202 unopened penalty.",
            ),
            hint_tr: Cow::Borrowed("Vurgulanan 19 taşı 5 per halinde masaya indir."),
            hint_en: Cow::Borrowed("Open the 19 highlighted tiles as 5 valid melds."),
            wrong_move_tr: Cow::Borrowed(
                "Önce 5 perle (117 puan) elini açarak +202 riskini ortadan kaldır!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Open all 5 melds (117 points) first to eliminate the +202 unopened risk!",
            ),
            spotlight: SpotlightTarget::RackTiles {
                tile_ids: all_open_ids.clone(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101OpenSeries {
                min_points: 101,
                required_tiles: all_open_ids,
            },
            canonical_action: TutorialAction::Okey101(canonical_open),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 2,
            title_key: Cow::Borrowed("tutorial.risk_penalty.step2.title"),
            instruction_key: Cow::Borrowed("tutorial.risk_penalty.step2.instruction"),
            hint_key: Cow::Borrowed("tutorial.risk_penalty.step2.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.risk_penalty.step2.wrong"),
            title_tr: Cow::Borrowed("İşler Taş Tuzağını İşleyerek Çöz"),
            title_en: Cow::Borrowed("Defuse the Playable-Tile Trap"),
            instruction_tr: Cow::Borrowed(
                "Elinde 3 taş kaldı: Kırmızı 13 (masadaki Kırmızı 10-11-12'ye İŞLER → atarsan +101!), Siyah 8 (gerçek Okey → bitmezsen +101!) ve güvenli Sarı 1. Önce Kırmızı 13'ü masaya işle!",
            ),
            instruction_en: Cow::Borrowed(
                "3 tiles remain: Red 13 (playable on Red 10-11-12 → +101 if discarded!), Black 8 (real Okey → +101 if non-winning!), and safe Yellow 1. Lay off Red 13 onto meld #1!",
            ),
            hint_tr: Cow::Borrowed(
                "Kırmızı 13'ü 1 numaralı masa perinin sonuna (ExtendRunHigh) işle.",
            ),
            hint_en: Cow::Borrowed("Lay off Red 13 onto the high end of table meld #1."),
            wrong_move_tr: Cow::Borrowed(
                "Kırmızı 13'ü veya Okey'i atarsan +101 ceza yersin! Kırmızı 13'ü 1 numaralı pere işle.",
            ),
            wrong_move_en: Cow::Borrowed(
                "Discarding Red 13 or the real Okey triggers a +101 penalty! Lay off Red 13 onto meld #1.",
            ),
            spotlight: SpotlightTarget::TableMeld { meld_id: MeldId(1) },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101LayOff {
                tile_id: red_13.id(),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunHigh,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::LayOff {
                tile_id: red_13.id(),
                target_meld_id: MeldId(1),
                placement: LayOffPlacement::ExtendRunHigh,
            }),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 3,
            title_key: Cow::Borrowed("tutorial.risk_penalty.step3.title"),
            instruction_key: Cow::Borrowed("tutorial.risk_penalty.step3.instruction"),
            hint_key: Cow::Borrowed("tutorial.risk_penalty.step3.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.risk_penalty.step3.wrong"),
            title_tr: Cow::Borrowed("Bitmeyen Okey Tuzağından Kaçın"),
            title_en: Cow::Borrowed("Avoid the Non-Winning Okey Trap"),
            instruction_tr: Cow::Borrowed(
                "Elinde 2 taş kaldı: Siyah 8 (gerçek Okey) ve Sarı 1. Siyah 8'i şimdi atarsan elin bitmediği için +101 ceza yersin! Güvenli Sarı 1'i at ve Okey'i bitişe sakla.",
            ),
            instruction_en: Cow::Borrowed(
                "2 tiles remain: Black 8 (real Okey) and Yellow 1. Discarding Black 8 now does NOT empty your rack and costs +101! Discard safe Yellow 1 and keep the Okey for the win.",
            ),
            hint_tr: Cow::Borrowed("Güvenli Sarı 1 taşını at; gerçek Okey Siyah 8 elinde kalsın."),
            hint_en: Cow::Borrowed("Discard safe Yellow 1 so real Okey Black 8 stays protected."),
            wrong_move_tr: Cow::Borrowed(
                "Uyarı! Siyah 8 gerçek Okey'dir ve şu an atılırsa +101 ceza getirir — güvenli Sarı 1'i at!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Warning! Discarding real Okey Black 8 before your final tile costs +101 — discard safe Yellow 1!",
            ),
            spotlight: SpotlightTarget::RackTile {
                tile_id: yellow_1.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101SafeDiscard {
                allowed_tile_ids: vec![yellow_1.id()],
                forbidden_tile_ids: vec![real_okey_black_8.id()],
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::Discard(yellow_1.id())),
            scripted_opponent_turns: vec![
                okey101_move(Seat::East, Okey101Action::DrawFromStock),
                okey101_move(Seat::East, Okey101Action::Discard(east_d2.id())),
                okey101_move(Seat::North, Okey101Action::DrawFromStock),
                okey101_move(Seat::North, Okey101Action::Discard(north_d2.id())),
                okey101_move(Seat::West, Okey101Action::DrawFromStock),
                okey101_move(Seat::West, Okey101Action::Discard(west_d2.id())),
            ],
        },
        TutorialStepSpec {
            step_index: 4,
            title_key: Cow::Borrowed("tutorial.risk_penalty.step4.title"),
            instruction_key: Cow::Borrowed("tutorial.risk_penalty.step4.instruction"),
            hint_key: Cow::Borrowed("tutorial.risk_penalty.step4.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.risk_penalty.step4.wrong"),
            title_tr: Cow::Borrowed("Bitiş Fırsatı İçin Taş Çek"),
            title_en: Cow::Borrowed("Draw for the Winning Finish"),
            instruction_tr: Cow::Borrowed(
                "Istakanda yalnızca gerçek Okey (Siyah 8) kaldı! Ortadaki desteden bir taş çek.",
            ),
            instruction_en: Cow::Borrowed(
                "Only your real Okey (Black 8) remains on your rack! Draw from the center stock.",
            ),
            hint_tr: Cow::Borrowed("Ortadaki desteden taş çek."),
            hint_en: Cow::Borrowed("Draw a tile from the center stock pile."),
            wrong_move_tr: Cow::Borrowed("Ortadaki desteden taş çekmelisin."),
            wrong_move_en: Cow::Borrowed("Draw from the center stock pile."),
            spotlight: SpotlightTarget::StockPile,
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::ExactOkey101 {
                action: Okey101Action::DrawFromStock,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::DrawFromStock),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 5,
            title_key: Cow::Borrowed("tutorial.risk_penalty.step5.title"),
            instruction_key: Cow::Borrowed("tutorial.risk_penalty.step5.instruction"),
            hint_key: Cow::Borrowed("tutorial.risk_penalty.step5.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.risk_penalty.step5.wrong"),
            title_tr: Cow::Borrowed("Çektiğin İşler Taşı Masaya İşle"),
            title_en: Cow::Borrowed("Lay Off the Drawn Playable Tile"),
            instruction_tr: Cow::Borrowed(
                "Mavi 13 geldi! Onu Doğu'nun Mavi 10-11-12 serisine (3 numaralı per) işleyerek ıstakanda yalnızca gerçek Okey'i bırak!",
            ),
            instruction_en: Cow::Borrowed(
                "You drew Blue 13! Lay it off onto East's Blue 10-11-12 run (meld #3), leaving only your real Okey on the rack!",
            ),
            hint_tr: Cow::Borrowed(
                "Mavi 13'ü 3 numaralı masa perinin sonuna (ExtendRunHigh) işle.",
            ),
            hint_en: Cow::Borrowed("Lay off Blue 13 onto the high end of table meld #3."),
            wrong_move_tr: Cow::Borrowed(
                "Mavi 13 işler taş — onu 3 numaralı pere işleyerek Okey bitişini hazırla!",
            ),
            wrong_move_en: Cow::Borrowed(
                "Blue 13 is playable — lay it off onto meld #3 to set up your winning Okey discard!",
            ),
            spotlight: SpotlightTarget::TableMeld { meld_id: MeldId(3) },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101LayOff {
                tile_id: blue_13.id(),
                target_meld_id: MeldId(3),
                placement: LayOffPlacement::ExtendRunHigh,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::LayOff {
                tile_id: blue_13.id(),
                target_meld_id: MeldId(3),
                placement: LayOffPlacement::ExtendRunHigh,
            }),
            scripted_opponent_turns: Vec::new(),
        },
        TutorialStepSpec {
            step_index: 6,
            title_key: Cow::Borrowed("tutorial.risk_penalty.step6.title"),
            instruction_key: Cow::Borrowed("tutorial.risk_penalty.step6.instruction"),
            hint_key: Cow::Borrowed("tutorial.risk_penalty.step6.hint"),
            wrong_move_key: Cow::Borrowed("tutorial.risk_penalty.step6.wrong"),
            title_tr: Cow::Borrowed("Son Taşta Okey At — 0 Ceza, -202 Bonus!"),
            title_en: Cow::Borrowed("Discard Winning Okey — 0 Penalty, -202 Bonus!"),
            instruction_tr: Cow::Borrowed(
                "İşte kritik kural: gerçek Okey son taşın olduğunda onu atmak CEZA GETİRMEZ, aksine 2x (-202) galibiyet bonusu verir! Siyah 8'i at ve eli kazan!",
            ),
            instruction_en: Cow::Borrowed(
                "Key rule: when the real Okey is your final winning tile, discarding it incurs ZERO penalty and awards a 2x (-202) win bonus! Discard Black 8 to win!",
            ),
            hint_tr: Cow::Borrowed("Son taşın olan gerçek Okey Siyah 8'i atarak eli kazan."),
            hint_en: Cow::Borrowed("Discard your final tile, real Okey Black 8, to win."),
            wrong_move_tr: Cow::Borrowed("Siyah 8'i atarak eli 2x Okey bonusuyla bitir!"),
            wrong_move_en: Cow::Borrowed("Discard Black 8 to win with the 2x Okey finish bonus!"),
            spotlight: SpotlightTarget::RackTile {
                tile_id: real_okey_black_8.id(),
            },
            prompt_cta_key: Cow::Borrowed(CTA_PRESS_NOW_KEY),
            prompt_cta_tr: Cow::Borrowed(CTA_PRESS_NOW_TR),
            prompt_cta_en: Cow::Borrowed(CTA_PRESS_NOW_EN),
            expected: ExpectedMove::Okey101FinishDiscard {
                tile_id: real_okey_black_8.id(),
                require_okey_discard: true,
            },
            canonical_action: TutorialAction::Okey101(Okey101Action::Discard(
                real_okey_black_8.id(),
            )),
            scripted_opponent_turns: Vec::new(),
        },
    ];

    TutorialScenario {
        id: TutorialId::RiskAndPenaltyManagement,
        setup: ScenarioSetup::Okey101 {
            config: Okey101Config::solo(FoldingMode::NonFolding),
            deal,
            stock,
        },
        initial_setup_moves,
        steps,
        completion_summary_key: Cow::Borrowed("tutorial.risk_penalty.completed"),
        completion_summary_tr: Cow::Borrowed(
            "Kusursuz risk yönetimi! +101 ve +202 cezalarının tamamından kaçınıp son taşta Okey atarak -202 puanla kazandın.",
        ),
        completion_summary_en: Cow::Borrowed(
            "Flawless risk management! You dodged every +101 and +202 trap and finished with a zero-foul -202 Okey win.",
        ),
    }
}
