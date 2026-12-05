//! Full multi-turn simulation, determinism, and zero-leakage tests for `libreokey-ai`.

use libreokey_101::{FoldingMode, Okey101, Okey101Config, Okey101State, TurnPhase as Okey101Phase};
use libreokey_ai::{
    AiDifficulty, SuggestedAction, choose_action, choose_classic_action, choose_okey101_action,
    suggest_classic_hint, suggest_hint, suggest_okey101_hint,
};
use libreokey_classic::{ClassicConfig, ClassicOkey, ClassicState, TurnPhase as ClassicPhase};
use libreokey_core::{OkeyVariant, Seat, SeededRng};
use libreokey_view::{PlayerView, project_classic_view, project_okey101_view};

fn simulate_classic_round(
    config: &ClassicConfig,
    difficulties: [AiDifficulty; 4],
    seed: u64,
    use_polymorphic: bool,
) -> (ClassicState, usize) {
    let mut deal_rng = SeededRng::from_u64(seed);
    let mut ai_rng = SeededRng::from_u64(seed ^ 0xA5A5_5A5A);
    let mut state = ClassicOkey
        .start_round(config, Seat::South, &mut deal_rng)
        .expect("classic round starts")
        .state;

    let mut steps = 0usize;
    while state.phase() != ClassicPhase::Finished {
        assert!(
            steps < 600,
            "classic round exceeded max step bound (seed={seed})"
        );
        let seat = state.current_turn();
        let view = project_classic_view(&state, seat);
        let diff = difficulties[seat.index()];

        let action = if use_polymorphic {
            let poly = PlayerView::from(view);
            match choose_action(&poly, diff, &mut ai_rng).expect("polymorphic classic action") {
                SuggestedAction::Classic(a) => a,
                SuggestedAction::Okey101(_) => panic!("expected Classic action"),
            }
        } else {
            choose_classic_action(&view, diff, &mut ai_rng).expect("classic AI action")
        };

        ClassicOkey
            .validate_action(&state, seat, &action)
            .unwrap_or_else(|err| {
                panic!(
                    "classic AI chose illegal action {action:?} for {seat} (diff={diff:?}, seed={seed}, step={steps}): {err}"
                )
            });
        ClassicOkey
            .apply_action(&mut state, seat, action)
            .expect("validated classic action applies");
        steps += 1;
    }

    assert!(ClassicOkey.round_summary(&state).is_some());
    (state, steps)
}

fn simulate_okey101_round(
    config: &Okey101Config,
    difficulties: [AiDifficulty; 4],
    seed: u64,
    use_polymorphic: bool,
) -> (Okey101State, usize) {
    let mut deal_rng = SeededRng::from_u64(seed);
    let mut ai_rng = SeededRng::from_u64(seed ^ 0x5A5A_A5A5);
    let mut state = Okey101
        .start_round(config, Seat::South, &mut deal_rng)
        .expect("101 round starts")
        .state;

    let mut steps = 0usize;
    while state.phase() != Okey101Phase::Finished {
        assert!(
            steps < 1200,
            "101 round exceeded max step bound (seed={seed})"
        );
        let seat = state.current_turn();
        let view = project_okey101_view(&state, seat);
        let diff = difficulties[seat.index()];

        let action = if use_polymorphic {
            let poly = PlayerView::from(view);
            match choose_action(&poly, diff, &mut ai_rng).expect("polymorphic 101 action") {
                SuggestedAction::Okey101(a) => a,
                SuggestedAction::Classic(_) => panic!("expected Okey101 action"),
            }
        } else {
            choose_okey101_action(&view, diff, &mut ai_rng).expect("101 AI action")
        };

        Okey101
            .validate_action(&state, seat, &action)
            .unwrap_or_else(|err| {
                panic!(
                    "101 AI chose illegal action {action:?} for {seat} (diff={diff:?}, seed={seed}, step={steps}, must_use={:?}): {err}",
                    state.turn_drawn_from_discard()
                )
            });
        Okey101
            .apply_action(&mut state, seat, action)
            .expect("validated 101 action applies");
        steps += 1;
    }

    assert!(Okey101.round_summary(&state).is_some());
    (state, steps)
}

#[test]
fn classic_solo_and_partnership_full_games_all_difficulties() {
    let configs = [ClassicConfig::solo(), ClassicConfig::partnership()];
    let setups = [
        [AiDifficulty::Easy; 4],
        [AiDifficulty::Medium; 4],
        [AiDifficulty::Hard; 4],
        [
            AiDifficulty::Easy,
            AiDifficulty::Medium,
            AiDifficulty::Hard,
            AiDifficulty::Hard,
        ],
    ];

    for (cfg_idx, config) in configs.iter().enumerate() {
        for (setup_idx, &diffs) in setups.iter().enumerate() {
            for seed_offset in 0..4u64 {
                let seed = 1000 + (cfg_idx as u64) * 100 + (setup_idx as u64) * 10 + seed_offset;
                let use_poly = seed_offset == 0;
                let (_state, steps) = simulate_classic_round(config, diffs, seed, use_poly);
                assert!(steps >= 1);
            }
        }
    }
}

#[test]
fn okey101_all_modes_and_folding_full_games_all_difficulties() {
    let configs = [
        Okey101Config::solo(FoldingMode::NonFolding),
        Okey101Config::solo(FoldingMode::Folding),
        Okey101Config::partnership(FoldingMode::NonFolding),
        Okey101Config::partnership(FoldingMode::Folding),
    ];
    let setups = [
        [AiDifficulty::Easy; 4],
        [AiDifficulty::Medium; 4],
        [AiDifficulty::Hard; 4],
        [
            AiDifficulty::Easy,
            AiDifficulty::Medium,
            AiDifficulty::Hard,
            AiDifficulty::Medium,
        ],
    ];

    for (cfg_idx, config) in configs.iter().enumerate() {
        for (setup_idx, &diffs) in setups.iter().enumerate() {
            for seed_offset in 0..3u64 {
                let seed = 2000 + (cfg_idx as u64) * 100 + (setup_idx as u64) * 10 + seed_offset;
                let use_poly = seed_offset == 0;
                let (_state, steps) = simulate_okey101_round(config, diffs, seed, use_poly);
                assert!(steps >= 1);
            }
        }
    }
}

#[test]
fn ai_and_hints_are_strictly_deterministic_for_identical_view_and_seed() {
    // Classic determinism across all 3 difficulties and hint engine
    let mut deal_rng = SeededRng::from_u64(4242);
    let classic_state = ClassicOkey
        .start_round(&ClassicConfig::solo(), Seat::South, &mut deal_rng)
        .unwrap()
        .state;
    let classic_view = project_classic_view(&classic_state, Seat::South);

    for diff in [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut r1 = SeededRng::from_u64(999);
        let mut r2 = SeededRng::from_u64(999);
        assert_eq!(
            choose_classic_action(&classic_view, diff, &mut r1).unwrap(),
            choose_classic_action(&classic_view, diff, &mut r2).unwrap()
        );
    }
    let mut hr1 = SeededRng::from_u64(777);
    let mut hr2 = SeededRng::from_u64(777);
    assert_eq!(
        suggest_classic_hint(&classic_view, &mut hr1).unwrap(),
        suggest_classic_hint(&classic_view, &mut hr2).unwrap()
    );

    // 101 determinism across all 3 difficulties and polymorphic hint engine
    let mut deal_rng_101 = SeededRng::from_u64(8484);
    let state_101 = Okey101
        .start_round(
            &Okey101Config::partnership(FoldingMode::Folding),
            Seat::South,
            &mut deal_rng_101,
        )
        .unwrap()
        .state;
    let view_101 = project_okey101_view(&state_101, Seat::South);
    let poly_101 = PlayerView::from(view_101.clone());

    for diff in [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard] {
        let mut r1 = SeededRng::from_u64(1234);
        let mut r2 = SeededRng::from_u64(1234);
        assert_eq!(
            choose_okey101_action(&view_101, diff, &mut r1).unwrap(),
            choose_okey101_action(&view_101, diff, &mut r2).unwrap()
        );
    }
    let mut hr3 = SeededRng::from_u64(555);
    let mut hr4 = SeededRng::from_u64(555);
    assert_eq!(
        suggest_okey101_hint(&view_101, &mut hr3).unwrap(),
        suggest_okey101_hint(&view_101, &mut hr4).unwrap()
    );

    let mut pr1 = SeededRng::from_u64(555);
    let mut pr2 = SeededRng::from_u64(555);
    assert_eq!(
        suggest_hint(&poly_101, &mut pr1).unwrap(),
        suggest_hint(&poly_101, &mut pr2).unwrap()
    );
}
