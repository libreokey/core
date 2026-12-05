//! Comprehensive integration tests verifying all 7 deterministic tutorial scenarios end-to-end
//! against the real `ClassicOkey` and `Okey101` rule engines, determinism, catalog integrity,
//! zero-information-leakage event redaction, and serde roundtrips.

use std::collections::HashSet;
use std::str::FromStr;

use libreokey_101::{
    FinishKind as Okey101FinishKind, FoldingMode, MeldId, Okey101Action,
    RoundOutcome as Okey101RoundOutcome,
};
use libreokey_classic::{
    ClassicAction, FinishKind as ClassicFinishKind, RoundOutcome as ClassicRoundOutcome,
};
use libreokey_core::{PlayMode, Seat, Team, TileColor, TileFace, TileId, TileNumber};
use libreokey_tutorial::{
    ExpectedMove, LEARNER_SEAT, SpotlightTarget, StepOutcome, TutorialAction, TutorialCatalog,
    TutorialDescriptor, TutorialError, TutorialHint, TutorialId, TutorialProgress, TutorialSession,
    TutorialTier,
};
use libreokey_view::{ClassicPlayerEvent, Okey101PlayerEvent, PlayerEvent, PlayerView};

fn assert_zero_leakage_events(events: &[PlayerEvent]) {
    for event in events {
        match event {
            PlayerEvent::Classic(ClassicPlayerEvent::TileDrawnFromStock { seat, tile, .. }) => {
                if *seat != LEARNER_SEAT {
                    assert!(
                        tile.is_none(),
                        "opponent {seat} stock draw leaked tile {tile:?}"
                    );
                } else {
                    assert!(tile.is_some(), "learner stock draw must be visible");
                }
            }
            PlayerEvent::Okey101(Okey101PlayerEvent::TileDrawnFromStock {
                seat, tile_id, ..
            }) => {
                if *seat != LEARNER_SEAT {
                    assert!(
                        tile_id.is_none(),
                        "opponent {seat} 101 stock draw leaked tile {tile_id:?}"
                    );
                } else {
                    assert!(tile_id.is_some(), "learner 101 stock draw must be visible");
                }
            }
            _ => {}
        }
    }
}

fn make_wrong_move(session: &TutorialSession) -> TutorialAction {
    let step = session.current_step().expect("active step");
    match session.player_view() {
        PlayerView::Classic(view) => match &step.expected {
            ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromStock,
            } => TutorialAction::Classic(ClassicAction::DrawFromDiscard),
            ExpectedMove::ExactClassic {
                action: ClassicAction::DrawFromDiscard,
            } => TutorialAction::Classic(ClassicAction::DrawFromStock),
            ExpectedMove::ExactClassic {
                action: ClassicAction::DeclareIndicator,
            } => {
                let first = view.my_rack.tiles().next().expect("rack non-empty");
                TutorialAction::Classic(ClassicAction::Discard(first.id()))
            }
            ExpectedMove::ExactClassic {
                action: ClassicAction::Discard(canonical_tile),
            } => {
                let other = view
                    .my_rack
                    .tiles()
                    .find(|t| t.id() != *canonical_tile)
                    .expect("at least 2 tiles");
                TutorialAction::Classic(ClassicAction::Discard(other.id()))
            }
            ExpectedMove::ClassicDiscardOneOf { allowed_tile_ids } => {
                let disallowed = view
                    .my_rack
                    .tiles()
                    .find(|t| !allowed_tile_ids.contains(&t.id()))
                    .expect("disallowed tile exists");
                TutorialAction::Classic(ClassicAction::Discard(disallowed.id()))
            }
            ExpectedMove::ClassicFinish { .. } => {
                let first = view.my_rack.tiles().next().expect("rack non-empty");
                TutorialAction::Classic(ClassicAction::Discard(first.id()))
            }
            _ => TutorialAction::Classic(ClassicAction::DrawFromStock),
        },
        PlayerView::Okey101(view) => match &step.expected {
            ExpectedMove::ExactOkey101 {
                action: Okey101Action::DrawFromStock,
            } => TutorialAction::Okey101(Okey101Action::DrawFromDiscard),
            ExpectedMove::ExactOkey101 {
                action: Okey101Action::DrawFromDiscard,
            } => TutorialAction::Okey101(Okey101Action::DrawFromStock),
            ExpectedMove::Okey101SafeDiscard {
                forbidden_tile_ids, ..
            } => {
                if let Some(&forbidden) = forbidden_tile_ids.first() {
                    TutorialAction::Okey101(Okey101Action::Discard(forbidden))
                } else if let Some(risky) = view
                    .my_rack
                    .tiles()
                    .find(|t| view.check_discard_risk(t.id()).is_ok_and(|r| !r.is_safe))
                {
                    TutorialAction::Okey101(Okey101Action::Discard(risky.id()))
                } else {
                    TutorialAction::Okey101(Okey101Action::DrawFromStock)
                }
            }
            ExpectedMove::Okey101FinishDiscard { .. } => {
                TutorialAction::Okey101(Okey101Action::DrawFromStock)
            }
            _ => TutorialAction::Okey101(Okey101Action::OpenSeries { melds: Vec::new() }),
        },
    }
}

#[test]
fn catalog_contains_all_7_scenarios_with_complete_bilingual_metadata() {
    let all = TutorialCatalog::all();
    assert_eq!(all.len(), 7);

    let basic = TutorialCatalog::by_tier(TutorialTier::Basic);
    let advanced = TutorialCatalog::by_tier(TutorialTier::Advanced);
    assert_eq!(basic.len(), 3);
    assert_eq!(advanced.len(), 4);

    let mut seen_ids = HashSet::new();
    let mut seen_slugs = HashSet::new();

    for desc in all {
        assert!(
            seen_ids.insert(desc.id),
            "duplicate TutorialId {:?}",
            desc.id
        );
        assert!(
            seen_slugs.insert(desc.id.as_str()),
            "duplicate slug {}",
            desc.id.as_str()
        );
        assert_eq!(TutorialCatalog::get(desc.id), desc);
        assert_eq!(TutorialId::from_str(desc.id.as_str()), Ok(desc.id));
        assert_eq!(desc.id.to_string(), desc.id.as_str());
        assert_eq!(desc.tier, desc.id.tier());
        assert_eq!(desc.variant_id.as_ref(), desc.id.variant_id());
        assert_eq!(desc.play_mode, desc.id.play_mode());

        assert!(!desc.title_key.is_empty());
        assert!(!desc.summary_key.is_empty());
        assert!(!desc.title_tr.is_empty());
        assert!(!desc.title_en.is_empty());
        assert!(!desc.summary_tr.is_empty());
        assert!(!desc.summary_en.is_empty());
        assert!(
            desc.step_count >= 3,
            "scenario {} should be multi-step",
            desc.id
        );

        let session = TutorialSession::start(desc.id).expect("scenario initializes cleanly");
        assert_eq!(session.steps().len(), desc.step_count);
        for (idx, step) in session.steps().iter().enumerate() {
            assert_eq!(step.step_index, idx);
            assert!(!step.title_key.is_empty());
            assert!(!step.instruction_key.is_empty());
            assert!(!step.hint_key.is_empty());
            assert!(!step.wrong_move_key.is_empty());
            assert!(!step.title_tr.is_empty());
            assert!(!step.title_en.is_empty());
            assert!(!step.instruction_tr.is_empty());
            assert!(!step.instruction_en.is_empty());
            assert!(!step.hint_tr.is_empty());
            assert!(!step.hint_en.is_empty());
            assert!(!step.wrong_move_tr.is_empty());
            assert!(!step.wrong_move_en.is_empty());
            assert!(!step.prompt_cta_key.is_empty());
            assert!(!step.prompt_cta_tr.is_empty());
            assert!(!step.prompt_cta_en.is_empty());
        }
    }

    assert_eq!(seen_ids.len(), TutorialId::ALL.len());
    assert!(matches!(
        TutorialId::from_str("nonexistent"),
        Err(TutorialError::UnknownTutorialId(_))
    ));
}

#[test]
fn end_to_end_walkthrough_of_all_7_scenarios_with_wrong_moves_hints_and_reset() {
    for id in TutorialId::ALL {
        let mut session =
            TutorialSession::start(id).unwrap_or_else(|err| panic!("failed to start {id}: {err}"));
        assert_zero_leakage_events(session.initial_events());
        let initial_view = session.player_view();
        assert_eq!(session.learner_seat(), LEARNER_SEAT);
        assert_eq!(initial_view.viewer(), Seat::South);
        assert!(initial_view.is_my_turn());
        assert!(!session.is_completed());

        let total_steps = session.steps().len();
        for expected_step_idx in 0..total_steps {
            let step = session
                .current_step()
                .unwrap_or_else(|| panic!("{id}: missing step {expected_step_idx}"))
                .clone();
            assert_eq!(step.step_index, expected_step_idx);

            // 1. Submit a wrong move and verify state is NOT mutated!
            let view_before_wrong = session.player_view();
            let wrong_action = make_wrong_move(&session);
            let wrong_outcome = session.submit_action(wrong_action).unwrap_or_else(|err| {
                panic!("{id} step {expected_step_idx} wrong move error: {err}")
            });
            assert!(
                matches!(wrong_outcome, StepOutcome::WrongMove { .. }),
                "{id} step {expected_step_idx}: expected WrongMove, got {wrong_outcome:?}"
            );
            assert_eq!(
                session.player_view(),
                view_before_wrong,
                "{id} step {expected_step_idx}: wrong move must not mutate state"
            );
            assert_eq!(session.progress().step_index, expected_step_idx);
            assert_eq!(
                session.progress().mistakes_made,
                (expected_step_idx + 1) as u32
            );

            // 2. Request a hint and verify both curated hint + live AI hint!
            let hint = session.request_hint();
            assert_eq!(hint.step_index, expected_step_idx);
            assert_eq!(hint.hint_key, step.hint_key);
            assert_eq!(hint.spotlight, step.spotlight);
            assert_eq!(
                hint.suggested_tutorial_action,
                Some(step.canonical_action.clone())
            );
            assert!(
                hint.ai_hint.is_some(),
                "{id} step {expected_step_idx}: expected live AI hint from PlayerView"
            );
            assert_eq!(
                session.progress().hints_used,
                (expected_step_idx + 1) as u32
            );

            // 3. Submit the canonical expected move through the real rule engine!
            let outcome = session
                .submit_action(step.canonical_action.clone())
                .unwrap_or_else(|err| {
                    panic!("{id} step {expected_step_idx} canonical failed: {err}")
                });

            if expected_step_idx + 1 < total_steps {
                match outcome {
                    StepOutcome::Advanced {
                        next_step_index,
                        events,
                        opponent_events,
                    } => {
                        assert_eq!(next_step_index, expected_step_idx + 1);
                        assert!(!events.is_empty());
                        assert_zero_leakage_events(&events);
                        assert_zero_leakage_events(&opponent_events);
                    }
                    other => {
                        panic!("{id} step {expected_step_idx}: expected Advanced, got {other:?}")
                    }
                }
            } else {
                match outcome {
                    StepOutcome::Completed {
                        total_steps: done_steps,
                        mistakes_made,
                        hints_used,
                        events,
                        opponent_events,
                        ..
                    } => {
                        assert_eq!(done_steps, total_steps);
                        assert_eq!(mistakes_made, total_steps as u32);
                        assert_eq!(hints_used, total_steps as u32);
                        assert!(!events.is_empty());
                        assert_zero_leakage_events(&events);
                        assert_zero_leakage_events(&opponent_events);
                    }
                    other => panic!("{id} final step: expected Completed, got {other:?}"),
                }
            }
        }

        // Verify post-completion invariants.
        assert!(session.is_completed());
        assert!(session.current_step().is_none());
        let progress = session.progress();
        assert!(progress.completed);
        assert_eq!(progress.step_index, total_steps);

        let extra_err = session
            .submit_action(session.steps()[0].canonical_action.clone())
            .expect_err("completed session must reject further moves");
        assert_eq!(extra_err, TutorialError::AlreadyCompleted(id));

        // Reset restores exact initial state cleanly.
        session.reset();
        assert!(!session.is_completed());
        assert_eq!(session.progress().step_index, 0);
        assert_eq!(session.progress().mistakes_made, 0);
        assert_eq!(session.progress().hints_used, 0);
        assert_eq!(session.player_view(), initial_view);
    }
}

#[test]
fn scenarios_verify_specific_domain_rules_and_tactics() {
    // 1. ClassicBasics: gösterge declared & Standard win
    {
        let mut s = TutorialSession::start(TutorialId::ClassicBasics).unwrap();
        let steps = s.steps().to_vec();
        s.submit_action(steps[0].canonical_action.clone()).unwrap();
        let v = s.player_view();
        assert_eq!(
            v.as_classic().unwrap().indicator_declared_by,
            Some(Seat::South)
        );
        for step in &steps[1..] {
            s.submit_action(step.canonical_action.clone()).unwrap();
        }
        let summary = s
            .player_view()
            .as_classic()
            .unwrap()
            .summary
            .clone()
            .unwrap();
        assert!(matches!(
            summary.outcome,
            ClassicRoundOutcome::Won {
                winner: Seat::South,
                finish_kind: ClassicFinishKind::Standard,
                discarded_okey: false,
                ..
            }
        ));
    }

    // 2. Okey101Basics: order-insensitive OpenSeries & +101 işler taş rejection
    {
        let mut s = TutorialSession::start(TutorialId::Okey101Basics).unwrap();
        let steps = s.steps().to_vec();
        s.submit_action(steps[0].canonical_action.clone()).unwrap();

        // Submit OpenSeries with reversed meld group order — still accepted!
        let TutorialAction::Okey101(Okey101Action::OpenSeries { mut melds }) =
            steps[1].canonical_action.clone()
        else {
            panic!("expected OpenSeries");
        };
        melds.reverse();
        assert!(matches!(
            s.submit_action(Okey101Action::OpenSeries { melds })
                .unwrap(),
            StepOutcome::Advanced {
                next_step_index: 2,
                ..
            }
        ));

        // Lay off Yellow 10 onto MeldId(1)
        s.submit_action(steps[2].canonical_action.clone()).unwrap();

        // Attempting to discard Black 6 (işler taş on MeldId(3)) is rejected with WrongMove!
        let view = s.player_view();
        let black_6 = view
            .my_rack()
            .tiles()
            .find(|t| {
                t.face() == Some(TileFace::new(TileColor::Black, TileNumber::new(6).unwrap()))
            })
            .expect("Black 6 on rack");
        assert!(matches!(
            s.submit_action(Okey101Action::Discard(black_6.id()))
                .unwrap(),
            StepOutcome::WrongMove { .. }
        ));
        assert!(
            s.player_view().as_okey101().unwrap().penalties[Seat::South.index()].is_empty(),
            "rejected risky discard must not incur a +101 penalty"
        );

        // Complete cleanly with safe Red 3
        assert!(matches!(
            s.submit_action(steps[3].canonical_action.clone()).unwrap(),
            StepOutcome::Completed { .. }
        ));
        assert!(s.player_view().as_okey101().unwrap().penalties[Seat::South.index()].is_empty());
    }

    // 3. PartnershipMode: PlayMode::Partnership & TeamA victory
    {
        let mut s = TutorialSession::start(TutorialId::PartnershipMode).unwrap();
        assert_eq!(
            s.player_view().as_classic().unwrap().config.play_mode,
            PlayMode::Partnership
        );
        assert_eq!(
            s.steps()[1].spotlight,
            SpotlightTarget::PartnerBadge { seat: Seat::North }
        );
        for step in s.steps().to_vec() {
            s.submit_action(step.canonical_action).unwrap();
        }
        let summary = s
            .player_view()
            .as_classic()
            .unwrap()
            .summary
            .clone()
            .unwrap();
        assert!(matches!(
            summary.outcome,
            ClassicRoundOutcome::Won {
                winner: Seat::South,
                winning_team: Team::TeamA,
                ..
            }
        ));
    }

    // 4. TileCountingAndReading: both Red 8s visible in discards; BOTH Red 7 and Red 9 accepted!
    {
        let mut s = TutorialSession::start(TutorialId::TileCountingAndReading).unwrap();
        let view = s.player_view();
        let red_8_face = TileFace::new(TileColor::Red, TileNumber::new(8).unwrap());
        let visible_red_8s: usize = Seat::ALL
            .iter()
            .flat_map(|&seat| view.discard_pile(seat))
            .filter(|t| t.face() == Some(red_8_face))
            .count();
        assert_eq!(
            visible_red_8s, 2,
            "both copies of Red 8 must be publicly visible"
        );

        let steps = s.steps().to_vec();
        s.submit_action(steps[0].canonical_action.clone()).unwrap();

        // Discard Red 7 (alternate allowed tile instead of canonical Red 9!)
        let red_7 = s
            .player_view()
            .my_rack()
            .tiles()
            .find(|t| t.face() == Some(TileFace::new(TileColor::Red, TileNumber::new(7).unwrap())))
            .unwrap();
        let red_9 = s
            .player_view()
            .my_rack()
            .tiles()
            .find(|t| t.face() == Some(TileFace::new(TileColor::Red, TileNumber::new(9).unwrap())))
            .unwrap();
        assert!(matches!(
            s.submit_action(ClassicAction::Discard(red_7.id())).unwrap(),
            StepOutcome::Advanced {
                next_step_index: 2,
                ..
            }
        ));
        s.submit_action(steps[2].canonical_action.clone()).unwrap();
        // Now finish by discarding remaining Red 9!
        assert!(matches!(
            s.submit_action(ClassicAction::FinishRound {
                discard_tile: red_9.id(),
            })
            .unwrap(),
            StepOutcome::Completed { .. }
        ));
    }

    // 5. PairsAndOkeyHoarding: 4x (-8) Çifte + Okey discard win!
    {
        let mut s = TutorialSession::start(TutorialId::PairsAndOkeyHoarding).unwrap();
        let steps = s.steps().to_vec();
        // Attempting to finish prematurely at Step 0 for only 2x is rejected!
        let TutorialAction::Classic(ClassicAction::Discard(red_10_id)) = steps[0].canonical_action
        else {
            panic!("expected Discard");
        };
        assert!(matches!(
            s.submit_action(ClassicAction::FinishRound {
                discard_tile: red_10_id,
            })
            .unwrap(),
            StepOutcome::WrongMove { .. }
        ));
        for step in steps {
            s.submit_action(step.canonical_action).unwrap();
        }
        let summary = s
            .player_view()
            .as_classic()
            .unwrap()
            .summary
            .clone()
            .unwrap();
        assert!(matches!(
            summary.outcome,
            ClassicRoundOutcome::Won {
                winner: Seat::South,
                finish_kind: ClassicFinishKind::Pairs,
                discarded_okey: true,
                win_penalty: 8,
                ..
            }
        ));
    }

    // 6. Okey101FoldingAndLayoff: Katlamalı threshold > 109 & SwapWildcard steals real Okey!
    {
        let mut s = TutorialSession::start(TutorialId::Okey101FoldingAndLayoff).unwrap();
        let view0 = s.player_view();
        let v101 = view0.as_okey101().unwrap();
        assert_eq!(v101.config.folding, FoldingMode::Folding);
        assert_eq!(v101.highest_series_open, Some(109));

        let steps = s.steps().to_vec();
        s.submit_action(steps[0].canonical_action.clone()).unwrap();

        // Trying to open only 2 of the 3 melds (< 110 pts) fails engine Katlamalı validation!
        let TutorialAction::Okey101(Okey101Action::OpenSeries { melds }) =
            steps[1].canonical_action.clone()
        else {
            panic!("expected OpenSeries");
        };
        let under_threshold = s
            .submit_action(Okey101Action::OpenSeries {
                melds: melds[..2].to_vec(),
            })
            .unwrap();
        assert!(matches!(
            under_threshold,
            StepOutcome::WrongMove {
                rule_error: Some(_),
                ..
            }
        ));

        s.submit_action(steps[1].canonical_action.clone()).unwrap();
        // Step 2: SwapWildcard steals Red 4 (Real Okey) onto South's rack!
        let indicator = s.player_view().indicator();
        assert!(
            !s.player_view()
                .my_rack()
                .tiles()
                .any(|t| indicator.is_real_okey(&t))
        );
        s.submit_action(steps[2].canonical_action.clone()).unwrap();
        let stolen_okey = s
            .player_view()
            .my_rack()
            .tiles()
            .find(|t| indicator.is_real_okey(t))
            .expect("SwapWildcard must place real Okey onto South's rack");

        s.submit_action(steps[3].canonical_action.clone()).unwrap();
        // Trying to discard stolen real Okey at Step 4 is rejected!
        assert!(matches!(
            s.submit_action(Okey101Action::Discard(stolen_okey.id()))
                .unwrap(),
            StepOutcome::WrongMove { .. }
        ));
        assert!(matches!(
            s.submit_action(steps[4].canonical_action.clone()).unwrap(),
            StepOutcome::Completed { .. }
        ));
    }

    // 7. RiskAndPenaltyManagement: blocks işler taş + non-winning Okey traps, wins with -202 Okey!
    {
        let mut s = TutorialSession::start(TutorialId::RiskAndPenaltyManagement).unwrap();
        let steps = s.steps().to_vec();
        s.submit_action(steps[0].canonical_action.clone()).unwrap();
        s.submit_action(steps[1].canonical_action.clone()).unwrap();

        // At Step 2, both Red 13 (işler taş) and Black 8 (non-winning real Okey) are rejected!
        let red_13 = s
            .player_view()
            .my_rack()
            .tiles()
            .find(|t| t.face() == Some(TileFace::new(TileColor::Red, TileNumber::new(13).unwrap())))
            .unwrap();
        let black_8 = s
            .player_view()
            .my_rack()
            .tiles()
            .find(|t| {
                t.face() == Some(TileFace::new(TileColor::Black, TileNumber::new(8).unwrap()))
            })
            .unwrap();
        assert!(matches!(
            s.submit_action(Okey101Action::Discard(red_13.id()))
                .unwrap(),
            StepOutcome::WrongMove { .. }
        ));
        assert!(matches!(
            s.submit_action(Okey101Action::Discard(black_8.id()))
                .unwrap(),
            StepOutcome::WrongMove { .. }
        ));

        s.submit_action(steps[2].canonical_action.clone()).unwrap();

        // At Step 3 (2 tiles left), discarding non-winning real Okey Black 8 is STILL rejected!
        assert!(matches!(
            s.submit_action(Okey101Action::Discard(black_8.id()))
                .unwrap(),
            StepOutcome::WrongMove { .. }
        ));

        for step in &steps[3..] {
            s.submit_action(step.canonical_action.clone()).unwrap();
        }

        let final_view = s.player_view();
        let v101 = final_view.as_okey101().unwrap();
        assert!(v101.penalties[Seat::South.index()].is_empty());
        let summary = v101.summary.as_ref().expect("round finished");
        assert!(matches!(
            summary.outcome,
            Okey101RoundOutcome::Win {
                winner: Seat::South,
                finish_kind: Okey101FinishKind::OkeyDiscard,
                ..
            }
        ));
        assert_eq!(summary.deltas.for_seat(Seat::South), -202);
    }

    // 8. VariantMismatch error check
    {
        let mut classic = TutorialSession::start(TutorialId::ClassicBasics).unwrap();
        assert!(matches!(
            classic.submit_action(Okey101Action::DrawFromStock),
            Err(TutorialError::VariantMismatch {
                expected: "classic",
                actual: "okey101"
            })
        ));
    }
}

#[test]
fn all_scenarios_are_strictly_deterministic_across_runs() {
    for id in TutorialId::ALL {
        let mut run_a = TutorialSession::start(id).unwrap();
        let mut run_b = TutorialSession::start(id).unwrap();

        assert_eq!(run_a.initial_events(), run_b.initial_events());
        assert_eq!(run_a.player_view(), run_b.player_view());

        let steps = run_a.steps().to_vec();
        for step in steps {
            let hint_a = run_a.request_hint();
            let hint_b = run_b.request_hint();
            assert_eq!(hint_a, hint_b, "{id}: hints must be deterministic");

            let out_a = run_a.submit_action(step.canonical_action.clone()).unwrap();
            let out_b = run_b.submit_action(step.canonical_action).unwrap();
            assert_eq!(out_a, out_b, "{id}: step outcomes must be deterministic");
            assert_eq!(
                run_a.player_view(),
                run_b.player_view(),
                "{id}: PlayerViews must be deterministic"
            );
        }
    }
}

#[test]
fn serde_json_roundtrip_for_public_tutorial_models() {
    // 1. TutorialDescriptor
    for desc in TutorialCatalog::all() {
        let json = serde_json::to_string(desc).unwrap();
        let decoded: TutorialDescriptor = serde_json::from_str(&json).unwrap();
        assert_eq!(&decoded, desc);
    }

    // 2. SpotlightTarget (all 8 variants)
    let spotlights = vec![
        SpotlightTarget::RackTile { tile_id: TileId(7) },
        SpotlightTarget::RackTiles {
            tile_ids: vec![TileId(1), TileId(2), TileId(3)],
        },
        SpotlightTarget::StockPile,
        SpotlightTarget::DiscardPile { seat: Seat::West },
        SpotlightTarget::IndicatorTile,
        SpotlightTarget::TableMeld { meld_id: MeldId(4) },
        SpotlightTarget::action_button("declare_indicator"),
        SpotlightTarget::PartnerBadge { seat: Seat::North },
    ];
    for target in spotlights {
        let json = serde_json::to_string(&target).unwrap();
        let decoded: SpotlightTarget = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, target);
    }

    // 3. TutorialProgress, TutorialHint, StepOutcome (WrongMove, Advanced, Completed)
    let mut session = TutorialSession::start(TutorialId::ClassicBasics).unwrap();
    let progress = session.progress();
    let progress_json = serde_json::to_string(&progress).unwrap();
    let progress_decoded: TutorialProgress = serde_json::from_str(&progress_json).unwrap();
    assert_eq!(progress_decoded, progress);

    let hint = session.request_hint();
    let hint_json = serde_json::to_string(&hint).unwrap();
    let hint_decoded: TutorialHint = serde_json::from_str(&hint_json).unwrap();
    assert_eq!(hint_decoded, hint);

    // WrongMove roundtrip
    let wrong = session.submit_action(ClassicAction::DrawFromStock).unwrap();
    assert!(matches!(wrong, StepOutcome::WrongMove { .. }));
    let wrong_json = serde_json::to_string(&wrong).unwrap();
    let wrong_decoded: StepOutcome = serde_json::from_str(&wrong_json).unwrap();
    assert_eq!(wrong_decoded, wrong);

    // Advanced & Completed roundtrips
    let steps = session.steps().to_vec();
    for (idx, step) in steps.iter().enumerate() {
        let outcome = session
            .submit_action(step.canonical_action.clone())
            .unwrap();
        if idx + 1 < steps.len() {
            assert!(matches!(outcome, StepOutcome::Advanced { .. }));
        } else {
            assert!(matches!(outcome, StepOutcome::Completed { .. }));
        }
        let json = serde_json::to_string(&outcome).unwrap();
        let decoded: StepOutcome = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, outcome);
    }

    // Post-completion hint roundtrip (ai_hint = None)
    let done_hint = session.request_hint();
    let done_hint_json = serde_json::to_string(&done_hint).unwrap();
    let done_hint_decoded: TutorialHint = serde_json::from_str(&done_hint_json).unwrap();
    assert_eq!(done_hint_decoded, done_hint);
}
