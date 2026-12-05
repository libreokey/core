//! Deterministic interactive [`TutorialSession`] driving real [`ClassicOkey`] and [`Okey101`]
//! rule engines behind zero-information-leakage [`PlayerView`] projections.

use std::collections::HashSet;

use libreokey_101::{Okey101, Okey101Action, Okey101State, check_discard_risk, validate_meld};
use libreokey_ai::suggest_hint;
use libreokey_classic::{ClassicAction, ClassicEvent, ClassicOkey, ClassicState};
use libreokey_core::{OkeyVariant, SeededRng, TileId};
use libreokey_view::{
    PlayerEvent, PlayerView, filter_classic_events, filter_okey101_events, project_classic_view,
    project_okey101_view,
};

use crate::error::TutorialError;
use crate::model::{
    ExpectedMove, LEARNER_SEAT, ScriptedOpponentMove, SpotlightTarget, StepOutcome, TutorialAction,
    TutorialDescriptor, TutorialHint, TutorialId, TutorialProgress, TutorialStepSpec,
};
use crate::scenarios::{ScenarioSetup, TutorialCatalog, TutorialScenario, build_scenario};

/// Authoritative underlying rule-engine state owned by [`TutorialSession`].
///
/// Never exposed directly to callers — callers only inspect [`PlayerView`] projected strictly
/// for [`LEARNER_SEAT`] (`Seat::South`).
#[derive(Debug, Clone)]
enum EngineState {
    Classic(Box<ClassicState>),
    Okey101(Box<Okey101State>),
}

impl EngineState {
    fn variant_id(&self) -> &'static str {
        match self {
            Self::Classic(_) => libreokey_core::VariantId::CLASSIC,
            Self::Okey101(_) => libreokey_core::VariantId::OKEY_101,
        }
    }

    fn current_turn(&self) -> libreokey_core::Seat {
        match self {
            Self::Classic(state) => state.current_turn(),
            Self::Okey101(state) => state.current_turn(),
        }
    }

    fn project_learner_view(&self) -> PlayerView {
        match self {
            Self::Classic(state) => PlayerView::from(project_classic_view(state, LEARNER_SEAT)),
            Self::Okey101(state) => PlayerView::from(project_okey101_view(state, LEARNER_SEAT)),
        }
    }

    fn validate_learner_action(&self, action: &TutorialAction) -> Result<(), String> {
        match (self, action) {
            (Self::Classic(state), TutorialAction::Classic(a)) => ClassicOkey
                .validate_action(state, LEARNER_SEAT, a)
                .map_err(|err| err.to_string()),
            (Self::Okey101(state), TutorialAction::Okey101(a)) => Okey101
                .validate_action(state, LEARNER_SEAT, a)
                .map_err(|err| err.to_string()),
            _ => Err("action variant mismatch".to_owned()),
        }
    }

    fn apply_seat_action(
        &mut self,
        seat: libreokey_core::Seat,
        action: TutorialAction,
    ) -> Result<Vec<PlayerEvent>, TutorialError> {
        match (self, action) {
            (Self::Classic(state), TutorialAction::Classic(a)) => {
                let raw = ClassicOkey.apply_action(state, seat, a)?;
                Ok(filter_classic_events(&raw, LEARNER_SEAT)
                    .into_iter()
                    .map(PlayerEvent::from)
                    .collect())
            }
            (Self::Okey101(state), TutorialAction::Okey101(a)) => {
                let raw = Okey101.apply_action(state, seat, a)?;
                Ok(filter_okey101_events(&raw, LEARNER_SEAT)
                    .into_iter()
                    .map(PlayerEvent::from)
                    .collect())
            }
            (engine, action) => Err(TutorialError::VariantMismatch {
                expected: engine.variant_id(),
                actual: action.variant_id(),
            }),
        }
    }
}

/// Interactive, 100% deterministic tutorial session executing against the real LibreOkey rule
/// engines (`ClassicOkey` and `Okey101`) with zero-information-leakage [`PlayerView`] output.
#[derive(Debug, Clone)]
pub struct TutorialSession {
    scenario: TutorialScenario,
    engine: EngineState,
    step_index: usize,
    mistakes_made: u32,
    hints_used: u32,
    initial_events: Vec<PlayerEvent>,
}

impl TutorialSession {
    /// Starts a fresh deterministic tutorial session for `id`.
    ///
    /// Builds the fixed 106-tile deal, initializes the real [`ClassicOkey`] or [`Okey101`] engine,
    /// and executes any scripted opening setup turns before Step 0.
    pub fn start(id: TutorialId) -> Result<Self, TutorialError> {
        let scenario = build_scenario(id);
        let (engine, initial_events) = initialize_engine(&scenario)?;
        Ok(Self {
            scenario,
            engine,
            step_index: 0,
            mistakes_made: 0,
            hints_used: 0,
            initial_events,
        })
    }

    /// Returns the identifier of the active tutorial scenario.
    pub const fn id(&self) -> TutorialId {
        self.scenario.id
    }

    /// Returns the static catalog descriptor for the active tutorial scenario.
    pub fn descriptor(&self) -> &'static TutorialDescriptor {
        TutorialCatalog::get(self.scenario.id)
    }

    /// Returns the learner's seat (always [`LEARNER_SEAT`] / `Seat::South`).
    pub const fn learner_seat(&self) -> libreokey_core::Seat {
        LEARNER_SEAT
    }

    /// Returns the specification for the currently active step, or `None` once completed.
    pub fn current_step(&self) -> Option<&TutorialStepSpec> {
        self.scenario.steps.get(self.step_index)
    }

    /// Returns all step specifications in this tutorial scenario in order.
    pub fn steps(&self) -> &[TutorialStepSpec] {
        &self.scenario.steps
    }

    /// Returns zero-leakage [`PlayerEvent`]s emitted during initial round setup before Step 0.
    pub fn initial_events(&self) -> &[PlayerEvent] {
        &self.initial_events
    }

    /// Returns `true` if the learner has completed every step of this tutorial.
    pub fn is_completed(&self) -> bool {
        self.step_index >= self.scenario.steps.len()
    }

    /// Returns a strictly zero-information-leakage [`PlayerView`] projected for `Seat::South`.
    pub fn player_view(&self) -> PlayerView {
        self.engine.project_learner_view()
    }

    /// Returns a snapshot of the learner's current progress, mistake count, and hint count.
    pub fn progress(&self) -> TutorialProgress {
        TutorialProgress {
            tutorial_id: self.scenario.id,
            step_index: self.step_index,
            total_steps: self.scenario.steps.len(),
            completed: self.is_completed(),
            mistakes_made: self.mistakes_made,
            hints_used: self.hints_used,
        }
    }

    /// Deterministically resets this session back to Step 0 with zero mistakes and zero hints used.
    pub fn reset(&mut self) {
        let (engine, initial_events) =
            initialize_engine(&self.scenario).expect("validated tutorial scenario resets cleanly");
        self.engine = engine;
        self.initial_events = initial_events;
        self.step_index = 0;
        self.mistakes_made = 0;
        self.hints_used = 0;
    }

    /// Requests a guided hint for the current step.
    ///
    /// Combines the scenario's curated bilingual hint and [`SpotlightTarget`] with an optional
    /// live zero-leakage recommendation computed by [`libreokey_ai::suggest_hint`] from
    /// [`Self::player_view`].
    pub fn request_hint(&mut self) -> TutorialHint {
        let Some(step) = self.scenario.steps.get(self.step_index) else {
            return TutorialHint {
                step_index: self.scenario.steps.len(),
                hint_key: self.scenario.completion_summary_key.clone(),
                hint_tr: self.scenario.completion_summary_tr.clone(),
                hint_en: self.scenario.completion_summary_en.clone(),
                spotlight: SpotlightTarget::action_button("hint"),
                suggested_tutorial_action: None,
                ai_hint: None,
            };
        };

        self.hints_used = self.hints_used.saturating_add(1);
        let view = self.player_view();
        let seed = deterministic_hint_seed(self.scenario.id, self.step_index);
        let mut rng = SeededRng::from_u64(seed);
        let ai_hint = suggest_hint(&view, &mut rng).ok();

        TutorialHint {
            step_index: step.step_index,
            hint_key: step.hint_key.clone(),
            hint_tr: step.hint_tr.clone(),
            hint_en: step.hint_en.clone(),
            spotlight: step.spotlight.clone(),
            suggested_tutorial_action: Some(step.canonical_action.clone()),
            ai_hint,
        }
    }

    /// Submits a learner action for the current step.
    ///
    /// - If the action is rules-illegal or does not satisfy the current step's [`ExpectedMove`],
    ///   the underlying game state is **not mutated** and [`StepOutcome::WrongMove`] is returned
    ///   with bilingual guidance and spotlight target.
    /// - If the action satisfies the step, it is applied through the real [`ClassicOkey`] or
    ///   [`Okey101`] engine, any scripted deterministic opponent turns run automatically, and
    ///   either [`StepOutcome::Advanced`] or [`StepOutcome::Completed`] is returned.
    pub fn submit_action(
        &mut self,
        action: impl Into<TutorialAction>,
    ) -> Result<StepOutcome, TutorialError> {
        let action = action.into();

        if self.is_completed() {
            return Err(TutorialError::AlreadyCompleted(self.scenario.id));
        }

        let expected_variant = self.engine.variant_id();
        if action.variant_id() != expected_variant {
            return Err(TutorialError::VariantMismatch {
                expected: expected_variant,
                actual: action.variant_id(),
            });
        }

        let step = self.scenario.steps[self.step_index].clone();

        // 1. Validate rules legality without mutating state.
        if let Err(rule_error) = self.engine.validate_learner_action(&action) {
            self.mistakes_made = self.mistakes_made.saturating_add(1);
            return Ok(StepOutcome::WrongMove {
                feedback_key: step.wrong_move_key,
                feedback_tr: step.wrong_move_tr,
                feedback_en: step.wrong_move_en,
                spotlight: step.spotlight,
                expected_hint_key: step.hint_key,
                rule_error: Some(rule_error),
            });
        }

        // 2. Validate pedagogical step expectation without mutating state.
        if !matches_expected(&self.engine, &step.expected, &action) {
            self.mistakes_made = self.mistakes_made.saturating_add(1);
            return Ok(StepOutcome::WrongMove {
                feedback_key: step.wrong_move_key,
                feedback_tr: step.wrong_move_tr,
                feedback_en: step.wrong_move_en,
                spotlight: step.spotlight,
                expected_hint_key: step.hint_key,
                rule_error: None,
            });
        }

        // 3. Apply the learner's legal, expected action through the real rule engine.
        let events = self.engine.apply_seat_action(LEARNER_SEAT, action)?;

        // 4. Execute deterministic scripted opponent/partner turns.
        let opponent_events =
            apply_scripted_moves(&mut self.engine, &step.scripted_opponent_turns)?;

        // 5. Advance step cursor.
        self.step_index += 1;

        if self.step_index >= self.scenario.steps.len() {
            Ok(StepOutcome::Completed {
                summary_key: self.scenario.completion_summary_key.clone(),
                summary_tr: self.scenario.completion_summary_tr.clone(),
                summary_en: self.scenario.completion_summary_en.clone(),
                total_steps: self.scenario.steps.len(),
                mistakes_made: self.mistakes_made,
                hints_used: self.hints_used,
                events,
                opponent_events,
            })
        } else {
            Ok(StepOutcome::Advanced {
                next_step_index: self.step_index,
                events,
                opponent_events,
            })
        }
    }
}

fn initialize_engine(
    scenario: &TutorialScenario,
) -> Result<(EngineState, Vec<PlayerEvent>), TutorialError> {
    let descriptor = TutorialCatalog::get(scenario.id);
    if descriptor.step_count != scenario.steps.len() {
        return Err(TutorialError::InvalidScenario {
            reason: format!(
                "descriptor step_count ({}) != scenario steps ({}) for {}",
                descriptor.step_count,
                scenario.steps.len(),
                scenario.id
            ),
        });
    }

    let (mut engine, mut initial_events): (EngineState, Vec<PlayerEvent>) = match &scenario.setup {
        ScenarioSetup::Classic {
            config,
            deal,
            stock,
        } => {
            let state = ClassicState::from_deal(config.clone(), deal.clone(), stock.clone())?;
            let start_event = ClassicEvent::RoundStarted {
                play_mode: config.play_mode,
                starting_seat: deal.starting_seat,
                indicator: deal.indicator,
                stock_remaining: state.stock_remaining(),
            };
            let events: Vec<PlayerEvent> = filter_classic_events(&[start_event], LEARNER_SEAT)
                .into_iter()
                .map(PlayerEvent::from)
                .collect();
            (EngineState::Classic(Box::new(state)), events)
        }
        ScenarioSetup::Okey101 {
            config,
            deal,
            stock,
        } => {
            let round = Okey101.start_round_from_deal(config, deal.clone(), stock.clone())?;
            let events: Vec<PlayerEvent> = filter_okey101_events(&round.events, LEARNER_SEAT)
                .into_iter()
                .map(PlayerEvent::from)
                .collect();
            (EngineState::Okey101(Box::new(round.state)), events)
        }
    };

    let setup_events = apply_scripted_moves(&mut engine, &scenario.initial_setup_moves)?;
    initial_events.extend(setup_events);

    if engine.current_turn() != LEARNER_SEAT {
        return Err(TutorialError::InvalidScenario {
            reason: format!(
                "expected learner seat ({LEARNER_SEAT}) to hold the turn at step 0, found {}",
                engine.current_turn()
            ),
        });
    }

    Ok((engine, initial_events))
}

fn apply_scripted_moves(
    engine: &mut EngineState,
    moves: &[ScriptedOpponentMove],
) -> Result<Vec<PlayerEvent>, TutorialError> {
    let mut emitted = Vec::new();
    for scripted in moves {
        let step_events = engine.apply_seat_action(scripted.seat, scripted.action.clone())?;
        emitted.extend(step_events);
    }
    Ok(emitted)
}

fn matches_expected(
    engine: &EngineState,
    expected: &ExpectedMove,
    action: &TutorialAction,
) -> bool {
    match (engine, expected, action) {
        (
            EngineState::Classic(_),
            ExpectedMove::ExactClassic { action: exp },
            TutorialAction::Classic(actual),
        ) => actual == exp,
        (
            EngineState::Classic(_),
            ExpectedMove::ClassicDiscardOneOf { allowed_tile_ids },
            TutorialAction::Classic(ClassicAction::Discard(tile_id)),
        ) => allowed_tile_ids.contains(tile_id),
        (
            EngineState::Classic(_),
            ExpectedMove::ClassicDiscardExcept { forbidden_tile_ids },
            TutorialAction::Classic(ClassicAction::Discard(tile_id)),
        ) => !forbidden_tile_ids.contains(tile_id),
        (
            EngineState::Classic(state),
            ExpectedMove::ClassicFinish {
                require_okey_discard,
            },
            TutorialAction::Classic(ClassicAction::FinishRound { discard_tile }),
        ) => {
            if !*require_okey_discard {
                return true;
            }
            state
                .rack(LEARNER_SEAT)
                .tiles()
                .find(|tile| tile.id() == *discard_tile)
                .is_some_and(|tile| state.indicator().is_real_okey(&tile))
        }
        (
            EngineState::Okey101(_),
            ExpectedMove::ExactOkey101 { action: exp },
            TutorialAction::Okey101(actual),
        ) => actual == exp,
        (
            EngineState::Okey101(state),
            ExpectedMove::Okey101OpenSeries {
                min_points,
                required_tiles,
            },
            TutorialAction::Okey101(Okey101Action::OpenSeries { melds }),
        ) => matches_okey101_open_series(state, melds, *min_points, required_tiles),
        (
            EngineState::Okey101(_),
            ExpectedMove::Okey101LayOff {
                tile_id,
                target_meld_id,
                placement,
            },
            TutorialAction::Okey101(Okey101Action::LayOff {
                tile_id: actual_tile,
                target_meld_id: actual_meld,
                placement: actual_placement,
            }),
        ) => {
            actual_tile == tile_id && actual_meld == target_meld_id && actual_placement == placement
        }
        (
            EngineState::Okey101(state),
            ExpectedMove::Okey101SafeDiscard {
                allowed_tile_ids,
                forbidden_tile_ids,
            },
            TutorialAction::Okey101(Okey101Action::Discard(tile_id)),
        ) => {
            if forbidden_tile_ids.contains(tile_id) {
                return false;
            }
            if !allowed_tile_ids.is_empty() && !allowed_tile_ids.contains(tile_id) {
                return false;
            }
            check_discard_risk(state, LEARNER_SEAT, *tile_id).is_ok_and(|report| report.is_safe)
        }
        (
            EngineState::Okey101(state),
            ExpectedMove::Okey101FinishDiscard {
                tile_id,
                require_okey_discard,
            },
            TutorialAction::Okey101(Okey101Action::Discard(actual_tile)),
        ) => {
            if actual_tile != tile_id {
                return false;
            }
            check_discard_risk(state, LEARNER_SEAT, *actual_tile).is_ok_and(|report| {
                report.would_finish_round && (!*require_okey_discard || report.is_real_okey_discard)
            })
        }
        _ => false,
    }
}

fn matches_okey101_open_series(
    state: &Okey101State,
    melds: &[Vec<TileId>],
    min_points: u16,
    required_tiles: &[TileId],
) -> bool {
    let rack = state.rack(LEARNER_SEAT);
    let mut used_ids: HashSet<TileId> = HashSet::new();
    let mut total_points: u16 = 0;

    for group in melds {
        let mut tiles = Vec::with_capacity(group.len());
        for &tile_id in group {
            if !used_ids.insert(tile_id) {
                return false;
            }
            let Some(tile) = rack.tiles().find(|t| t.id() == tile_id) else {
                return false;
            };
            tiles.push(tile);
        }
        let Ok(validated) = validate_meld(&tiles, &state.indicator()) else {
            return false;
        };
        total_points = total_points.saturating_add(validated.points);
    }

    total_points >= min_points && required_tiles.iter().all(|id| used_ids.contains(id))
}

fn deterministic_hint_seed(id: TutorialId, step_index: usize) -> u64 {
    let id_index = TutorialId::ALL
        .iter()
        .position(|&candidate| candidate == id)
        .unwrap_or(0) as u64;
    0x4C4F_5455_0000_0000u64 ^ (id_index << 16) ^ (step_index as u64)
}
