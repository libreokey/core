//! Integration tests for `libreokey-telemetry` accumulators, online-only mode guard,
//! batch validation, and server-side anti-cheat schemas.

use std::collections::BTreeMap;

use libreokey_core::Seat;
use libreokey_protocol::{AccountId, TableId};
use libreokey_telemetry::{
    AntiCheatEvent, AntiCheatSeverity, AntiCheatSignalKind, ClientInputSummary,
    DesktopPointerAccumulator, DesktopPointerSummary, MAX_TRUST_SCORE, MIN_TRUST_SCORE,
    MobileTouchAccumulator, MobileTouchSummary, MoveTimingAccumulator, MoveTimingSample,
    MoveTimingSummary, OnlineMatchTelemetryBatch, OnlineTelemetryContext, PointerPoint, QueuePool,
    TELEMETRY_SCHEMA_VERSION, TelemetryError, TelemetryMode, TelemetryProtocolMessage,
    TouchEventSample, TrustStateSnapshot,
};

fn sample_table_id() -> TableId {
    TableId::new("tbl-online-42").expect("valid table id")
}

fn sample_account_id() -> AccountId {
    AccountId::new("acc-player-7").expect("valid account id")
}

fn assert_approx_eq(lhs: f64, rhs: f64, label: &str) {
    assert!(
        (lhs - rhs).abs() < 1e-12,
        "{label}: expected {rhs}, got {lhs} (diff = {})",
        (lhs - rhs).abs()
    );
}

fn assert_timing_approx_eq(lhs: &MoveTimingSummary, rhs: &MoveTimingSummary) {
    assert_eq!(lhs.sample_count, rhs.sample_count);
    assert_eq!(lhs.min_ms, rhs.min_ms);
    assert_eq!(lhs.max_ms, rhs.max_ms);
    assert_approx_eq(lhs.mean_ms, rhs.mean_ms, "timing.mean_ms");
    assert_approx_eq(lhs.stddev_ms, rhs.stddev_ms, "timing.stddev_ms");
    assert_eq!(lhs.p50_ms, rhs.p50_ms);
    assert_eq!(lhs.p95_ms, rhs.p95_ms);
    assert_eq!(lhs.sub_threshold_fast_moves, rhs.sub_threshold_fast_moves);
}

fn assert_batch_approx_eq(lhs: &OnlineMatchTelemetryBatch, rhs: &OnlineMatchTelemetryBatch) {
    assert_eq!(lhs.schema_version, rhs.schema_version);
    assert_eq!(lhs.table_id, rhs.table_id);
    assert_eq!(lhs.match_id, rhs.match_id);
    assert_eq!(lhs.seat, rhs.seat);
    assert_eq!(lhs.window_start_turn, rhs.window_start_turn);
    assert_eq!(lhs.window_end_turn, rhs.window_end_turn);
    assert_timing_approx_eq(&lhs.timing, &rhs.timing);
    match (&lhs.input, &rhs.input) {
        (ClientInputSummary::Desktop(a), ClientInputSummary::Desktop(b)) => {
            assert_eq!(a.stroke_count, b.stroke_count);
            assert_approx_eq(
                a.mean_straightness_ratio,
                b.mean_straightness_ratio,
                "desktop.mean_straightness_ratio",
            );
            assert_approx_eq(
                a.mean_curvature_entropy,
                b.mean_curvature_entropy,
                "desktop.mean_curvature_entropy",
            );
            assert_approx_eq(
                a.mean_velocity_cv,
                b.mean_velocity_cv,
                "desktop.mean_velocity_cv",
            );
            assert_approx_eq(
                a.zero_jitter_stroke_ratio,
                b.zero_jitter_stroke_ratio,
                "desktop.zero_jitter_stroke_ratio",
            );
        }
        (ClientInputSummary::Mobile(a), ClientInputSummary::Mobile(b)) => {
            assert_eq!(a.tap_count, b.tap_count);
            assert_approx_eq(
                a.spatial_entropy_bits,
                b.spatial_entropy_bits,
                "mobile.spatial_entropy_bits",
            );
            assert_approx_eq(
                a.inter_tap_interval_mean_ms,
                b.inter_tap_interval_mean_ms,
                "mobile.inter_tap_interval_mean_ms",
            );
            assert_approx_eq(
                a.inter_tap_interval_stddev_ms,
                b.inter_tap_interval_stddev_ms,
                "mobile.inter_tap_interval_stddev_ms",
            );
            assert_approx_eq(
                a.inter_tap_entropy_bits,
                b.inter_tap_entropy_bits,
                "mobile.inter_tap_entropy_bits",
            );
            assert_approx_eq(
                a.contact_duration_mean_ms,
                b.contact_duration_mean_ms,
                "mobile.contact_duration_mean_ms",
            );
            assert_approx_eq(
                a.contact_duration_stddev_ms,
                b.contact_duration_stddev_ms,
                "mobile.contact_duration_stddev_ms",
            );
            assert_approx_eq(
                a.exact_repeat_coord_ratio,
                b.exact_repeat_coord_ratio,
                "mobile.exact_repeat_coord_ratio",
            );
        }
        _ => panic!("mismatched ClientInputSummary variants"),
    }
}

fn sample_human_timing_summary() -> MoveTimingSummary {
    let mut acc = MoveTimingAccumulator::new();
    for (idx, &ms) in [180_u32, 950, 1420, 620, 2100, 840, 1150, 240, 1760, 1290]
        .iter()
        .enumerate()
    {
        acc.record_sample(&MoveTimingSample::new(idx as u64 + 1, ms, "discard"));
    }
    acc.summarize().expect("non-empty timing summary")
}

fn sample_human_desktop_summary() -> DesktopPointerSummary {
    let mut acc = DesktopPointerAccumulator::new();
    // Curved, accelerating/decelerating trajectory with natural micro-jitter.
    let human_stroke = [
        PointerPoint::new(100.0, 200.0, 0),
        PointerPoint::new(108.0, 203.0, 16),
        PointerPoint::new(124.0, 214.0, 32),
        PointerPoint::new(152.0, 232.0, 48),
        PointerPoint::new(190.0, 244.0, 64),
        PointerPoint::new(236.0, 241.0, 80),
        PointerPoint::new(278.0, 224.0, 96),
        PointerPoint::new(306.0, 204.0, 112),
        PointerPoint::new(318.0, 198.0, 128),
        PointerPoint::new(322.0, 199.0, 144),
    ];
    acc.record_stroke(&human_stroke);
    acc.summarize().expect("non-empty desktop summary")
}

fn sample_human_mobile_summary() -> MobileTouchSummary {
    let mut acc = MobileTouchAccumulator::new();
    let human_taps = [
        TouchEventSample::new(0.12, 0.81, 1_000, 68, Some(0.42)),
        TouchEventSample::new(0.28, 0.77, 1_640, 95, Some(0.51)),
        TouchEventSample::new(0.49, 0.52, 2_980, 54, Some(0.37)),
        TouchEventSample::new(0.74, 0.85, 3_410, 118, Some(0.63)),
        TouchEventSample::new(0.35, 0.64, 5_120, 81, Some(0.48)),
        TouchEventSample::new(0.86, 0.44, 5_890, 62, Some(0.39)),
        TouchEventSample::new(0.61, 0.79, 7_450, 107, Some(0.55)),
        TouchEventSample::new(0.19, 0.47, 8_110, 73, Some(0.44)),
    ];
    for tap in human_taps {
        acc.try_record_tap(tap).expect("valid human tap");
    }
    acc.summarize().expect("non-empty mobile summary")
}

#[test]
fn offline_mode_forbids_telemetry_context_and_online_mode_succeeds() {
    assert!(TelemetryMode::Offline.is_offline());
    assert!(!TelemetryMode::Offline.is_online());
    assert!(TelemetryMode::Online.is_online());
    assert!(!TelemetryMode::Online.is_offline());

    let err = OnlineTelemetryContext::try_new(
        TelemetryMode::Offline,
        sample_table_id(),
        "match-offline-1",
        Seat::South,
    )
    .expect_err("offline mode must forbid telemetry");
    assert!(matches!(err, TelemetryError::OfflineTelemetryForbidden));

    let bad_match_err =
        OnlineTelemetryContext::for_online_match(sample_table_id(), "bad match id", Seat::South)
            .expect_err("whitespace in match_id must fail");
    assert!(matches!(
        bad_match_err,
        TelemetryError::InvalidIdentifier {
            kind: "match_id",
            ..
        }
    ));

    let ctx =
        OnlineTelemetryContext::for_online_match(sample_table_id(), "match-online-99", Seat::East)
            .expect("online context should construct cleanly");
    assert_eq!(ctx.mode(), TelemetryMode::Online);
    assert_eq!(ctx.table_id().as_str(), "tbl-online-42");
    assert_eq!(ctx.match_id(), "match-online-99");
    assert_eq!(ctx.seat(), Seat::East);

    let batch = ctx
        .build_batch(
            1,
            10,
            sample_human_timing_summary(),
            ClientInputSummary::Desktop(sample_human_desktop_summary()),
        )
        .expect("online batch should validate");
    assert_eq!(batch.schema_version, TELEMETRY_SCHEMA_VERSION);
    assert_eq!(batch.seat, Seat::East);
}

#[test]
fn move_timing_accumulator_exact_stats_robotic_vs_human() {
    let empty = MoveTimingAccumulator::new();
    assert!(empty.is_empty());
    assert!(empty.summarize().is_none());

    // Robotic constant timing: stddev must be exactly 0.0.
    let mut bot_acc = MoveTimingAccumulator::new();
    for _ in 0..20 {
        bot_acc.record(500);
    }
    let bot = bot_acc.summarize().expect("bot summary");
    assert_eq!(bot.sample_count, 20);
    assert_eq!(bot.min_ms, 500);
    assert_eq!(bot.max_ms, 500);
    assert!((bot.mean_ms - 500.0).abs() < 1e-9);
    assert_eq!(bot.stddev_ms, 0.0);
    assert_eq!(bot.p50_ms, 500);
    assert_eq!(bot.p95_ms, 500);
    assert_eq!(bot.sub_threshold_fast_moves, 0);
    bot.validate().expect("bot timing summary valid");

    // Human variable timing including boundary around 250ms fast-move threshold.
    let samples = [100_u32, 249, 250, 400, 600, 800, 1000, 1200, 1400, 2001];
    let mut human_acc = MoveTimingAccumulator::new();
    for &ms in &samples {
        human_acc.record(ms);
    }
    let human = human_acc.summarize().expect("human summary");
    human.validate().expect("human timing summary valid");

    let expected_mean = samples.iter().map(|&v| f64::from(v)).sum::<f64>() / samples.len() as f64;
    let expected_var = samples
        .iter()
        .map(|&v| {
            let d = f64::from(v) - expected_mean;
            d * d
        })
        .sum::<f64>()
        / samples.len() as f64;
    let expected_stddev = expected_var.sqrt();

    assert_eq!(human.sample_count, 10);
    assert_eq!(human.min_ms, 100);
    assert_eq!(human.max_ms, 2001);
    assert!((human.mean_ms - expected_mean).abs() < 1e-9);
    assert!((human.stddev_ms - expected_stddev).abs() < 1e-9);
    // Nearest-rank on 10 sorted items: p50 -> index 4 (600), p95 -> index 9 (2001).
    assert_eq!(human.p50_ms, 600);
    assert_eq!(human.p95_ms, 2001);
    // Strictly below 250ms: 100 and 249 (250 is NOT counted).
    assert_eq!(human.sub_threshold_fast_moves, 2);
    assert!(human.stddev_ms > 500.0);
    assert!(bot.stddev_ms < human.stddev_ms);

    human_acc.clear();
    assert!(human_acc.is_empty());
    assert!(human_acc.summarize().is_none());
}

#[test]
fn desktop_pointer_accumulator_distinguishes_linear_bot_from_curved_human() {
    let mut bot_acc = DesktopPointerAccumulator::new();
    // Degenerate inputs are safely ignored.
    bot_acc.record_stroke(&[]);
    bot_acc.record_stroke(&[PointerPoint::new(10.0, 10.0, 0)]);
    bot_acc.record_stroke(&[
        PointerPoint::new(10.0, 10.0, 0),
        PointerPoint::new(10.0, 10.0, 16),
    ]);
    bot_acc.record_stroke(&[
        PointerPoint::new(f32::NAN, 10.0, 0),
        PointerPoint::new(20.0, 20.0, 16),
    ]);
    assert!(bot_acc.is_empty());

    // Perfectly linear constant-velocity bot strokes.
    let bot_stroke_1: Vec<PointerPoint> = (0..12)
        .map(|i| PointerPoint::new(100.0 + i as f32 * 20.0, 100.0 + i as f32 * 10.0, i * 16))
        .collect();
    let bot_stroke_2: Vec<PointerPoint> = (0..10)
        .map(|i| PointerPoint::new(400.0 - i as f32 * 15.0, 300.0, i * 20))
        .collect();
    bot_acc.record_stroke(&bot_stroke_1);
    bot_acc.record_stroke(&bot_stroke_2);

    let bot = bot_acc.summarize().expect("bot desktop summary");
    bot.validate().expect("bot desktop summary valid");
    assert_eq!(bot.stroke_count, 2);
    assert!(
        (bot.mean_straightness_ratio - 1.0).abs() < 1e-6,
        "expected linear bot straightness ~ 1.0, got {}",
        bot.mean_straightness_ratio
    );
    assert!(
        bot.mean_curvature_entropy < 1e-9,
        "expected linear bot curvature entropy ~ 0.0, got {}",
        bot.mean_curvature_entropy
    );
    assert!(
        bot.mean_velocity_cv < 1e-6,
        "expected constant-velocity bot CV ~ 0.0, got {}",
        bot.mean_velocity_cv
    );
    assert!((bot.zero_jitter_stroke_ratio - 1.0).abs() < 1e-9);

    // Human curved strokes with realistic speed variation and hand jitter.
    let human = sample_human_desktop_summary();
    human.validate().expect("human desktop summary valid");
    assert_eq!(human.stroke_count, 1);
    assert!(
        human.mean_straightness_ratio < 0.96,
        "expected curved human straightness < 0.96, got {}",
        human.mean_straightness_ratio
    );
    assert!(
        human.mean_curvature_entropy > 1.5,
        "expected varied human curvature entropy > 1.5 bits, got {}",
        human.mean_curvature_entropy
    );
    assert!(
        human.mean_velocity_cv > 0.3,
        "expected human acceleration/deceleration CV > 0.3, got {}",
        human.mean_velocity_cv
    );
    assert_eq!(human.zero_jitter_stroke_ratio, 0.0);
}

#[test]
fn mobile_touch_accumulator_distinguishes_autoclicker_from_human() {
    let mut autoclicker_acc = MobileTouchAccumulator::new();
    // Invalid normalized coordinates and pressures are rejected by try_record_tap.
    assert!(
        autoclicker_acc
            .try_record_tap(TouchEventSample::new(-0.01, 0.5, 100, 50, None))
            .is_err()
    );
    assert!(
        autoclicker_acc
            .try_record_tap(TouchEventSample::new(0.5, 1.05, 100, 50, None))
            .is_err()
    );
    assert!(
        autoclicker_acc
            .try_record_tap(TouchEventSample::new(f32::NAN, 0.5, 100, 50, None))
            .is_err()
    );
    assert!(
        autoclicker_acc
            .try_record_tap(TouchEventSample::new(0.5, 0.5, 100, 50, Some(-0.2)))
            .is_err()
    );
    assert!(autoclicker_acc.is_empty());

    // Autoclicker hitting exact same normalized pixel every 500ms with constant 30ms contact.
    for i in 0..15_u64 {
        autoclicker_acc.record_tap(TouchEventSample::new(0.500, 0.750, i * 500, 30, Some(1.0)));
    }
    let bot = autoclicker_acc
        .summarize()
        .expect("autoclicker mobile summary");
    bot.validate().expect("bot mobile summary valid");
    assert_eq!(bot.tap_count, 15);
    assert_eq!(bot.spatial_entropy_bits, 0.0);
    assert!((bot.exact_repeat_coord_ratio - 1.0).abs() < 1e-9);
    assert!((bot.inter_tap_interval_mean_ms - 500.0).abs() < 1e-9);
    assert_eq!(bot.inter_tap_interval_stddev_ms, 0.0);
    assert_eq!(bot.inter_tap_entropy_bits, 0.0);
    assert!((bot.contact_duration_mean_ms - 30.0).abs() < 1e-9);
    assert_eq!(bot.contact_duration_stddev_ms, 0.0);

    // Human natural touch taps across varied targets, cadences, and contact durations.
    let human = sample_human_mobile_summary();
    human.validate().expect("human mobile summary valid");
    assert_eq!(human.tap_count, 8);
    assert!(
        human.spatial_entropy_bits > 2.5,
        "expected human spatial entropy > 2.5 bits, got {}",
        human.spatial_entropy_bits
    );
    assert_eq!(human.exact_repeat_coord_ratio, 0.0);
    assert!(human.inter_tap_interval_stddev_ms > 200.0);
    assert!(human.inter_tap_entropy_bits > 2.0);
    assert!(human.contact_duration_stddev_ms > 15.0);

    // Partial exact repeat ratio: 2 identical taps + 3 distinct taps => 2/5 = 0.4.
    let mut mixed = MobileTouchAccumulator::new();
    mixed.record_tap(TouchEventSample::new(0.200, 0.200, 100, 60, None));
    mixed.record_tap(TouchEventSample::new(0.200, 0.200, 700, 65, None));
    mixed.record_tap(TouchEventSample::new(0.400, 0.300, 1500, 80, None));
    mixed.record_tap(TouchEventSample::new(0.600, 0.500, 2100, 55, None));
    mixed.record_tap(TouchEventSample::new(0.800, 0.700, 3200, 90, None));
    let mixed_summary = mixed.summarize().expect("mixed summary");
    assert!((mixed_summary.exact_repeat_coord_ratio - 0.4).abs() < 1e-9);
}

#[test]
fn telemetry_batch_validation_rejects_malformed_inputs_and_roundtrips_json() {
    let ctx = OnlineTelemetryContext::for_online_match(
        sample_table_id(),
        "match-roundtrip-1",
        Seat::North,
    )
    .expect("online context");

    let desktop_batch = ctx
        .build_batch(
            1,
            12,
            sample_human_timing_summary(),
            ClientInputSummary::Desktop(sample_human_desktop_summary()),
        )
        .expect("valid desktop batch");

    let json = desktop_batch.to_json().expect("serialize desktop batch");
    let decoded = OnlineMatchTelemetryBatch::from_json(&json).expect("decode desktop batch");
    assert_batch_approx_eq(&decoded, &desktop_batch);

    let mobile_batch = ctx
        .build_batch(
            13,
            24,
            sample_human_timing_summary(),
            ClientInputSummary::Mobile(sample_human_mobile_summary()),
        )
        .expect("valid mobile batch");
    let wrapped = TelemetryProtocolMessage::from(mobile_batch.clone());
    let wrapped_json = wrapped.to_json().expect("serialize wrapped mobile batch");
    let decoded_wrapped =
        TelemetryProtocolMessage::from_json(&wrapped_json).expect("decode wrapped mobile batch");
    match decoded_wrapped {
        TelemetryProtocolMessage::OnlineMatchTelemetryBatch(decoded_mobile) => {
            assert_batch_approx_eq(&decoded_mobile, &mobile_batch);
        }
        other => panic!("unexpected decoded variant: {other:?}"),
    }

    // 1. NaN float rejection.
    let mut bad_nan = desktop_batch.clone();
    bad_nan.timing.stddev_ms = f64::NAN;
    assert!(matches!(
        bad_nan.validate(),
        Err(TelemetryError::NonFiniteFloat { .. })
    ));

    // 2. Infinity float rejection.
    let mut bad_inf = desktop_batch.clone();
    if let ClientInputSummary::Desktop(ref mut d) = bad_inf.input {
        d.mean_velocity_cv = f64::INFINITY;
    }
    assert!(matches!(
        bad_inf.validate(),
        Err(TelemetryError::NonFiniteFloat { .. })
    ));

    // 3. Out-of-range ratio rejection.
    let mut bad_ratio = desktop_batch.clone();
    if let ClientInputSummary::Desktop(ref mut d) = bad_ratio.input {
        d.mean_straightness_ratio = 1.05;
    }
    assert!(matches!(
        bad_ratio.validate(),
        Err(TelemetryError::FloatOutOfRange { .. })
    ));

    // 4. Negative non-negative float rejection.
    let mut bad_neg = desktop_batch.clone();
    if let ClientInputSummary::Desktop(ref mut d) = bad_neg.input {
        d.mean_curvature_entropy = -0.1;
    }
    assert!(matches!(
        bad_neg.validate(),
        Err(TelemetryError::NegativeFloat { .. })
    ));

    // 5. Inverted turn window rejection.
    let mut bad_window = desktop_batch.clone();
    bad_window.window_start_turn = 20;
    bad_window.window_end_turn = 10;
    assert!(matches!(
        bad_window.validate(),
        Err(TelemetryError::InvertedTurnWindow { start: 20, end: 10 })
    ));

    // 6. Zero sample counts rejection (timing, desktop, mobile).
    let mut zero_timing = desktop_batch.clone();
    zero_timing.timing.sample_count = 0;
    assert!(matches!(
        zero_timing.validate(),
        Err(TelemetryError::ZeroSamples {
            field: "timing.sample_count"
        })
    ));

    let mut zero_desktop = desktop_batch.clone();
    if let ClientInputSummary::Desktop(ref mut d) = zero_desktop.input {
        d.stroke_count = 0;
    }
    assert!(matches!(
        zero_desktop.validate(),
        Err(TelemetryError::ZeroSamples {
            field: "desktop.stroke_count"
        })
    ));

    let mut bad_mobile = sample_human_mobile_summary();
    bad_mobile.tap_count = 0;
    assert!(matches!(
        bad_mobile.validate(),
        Err(TelemetryError::ZeroSamples {
            field: "mobile.tap_count"
        })
    ));

    // 7. Timing summary statistical invariants.
    let mut bad_bounds = desktop_batch.clone();
    bad_bounds.timing.min_ms = 5000;
    assert!(matches!(
        bad_bounds.validate(),
        Err(TelemetryError::InvalidSummaryInvariant {
            field: "timing.min_ms",
            ..
        })
    ));

    let mut bad_fast = desktop_batch.clone();
    bad_fast.timing.sub_threshold_fast_moves = bad_fast.timing.sample_count + 1;
    assert!(matches!(
        bad_fast.validate(),
        Err(TelemetryError::InvalidSummaryInvariant {
            field: "timing.sub_threshold_fast_moves",
            ..
        })
    ));

    // 8. Mismatched schema version rejection (struct validation & JSON decoding).
    let mut bad_version = desktop_batch.clone();
    bad_version.schema_version = TELEMETRY_SCHEMA_VERSION + 1;
    assert!(matches!(
        bad_version.validate(),
        Err(TelemetryError::UnsupportedSchemaVersion {
            expected: 1,
            received: 2
        })
    ));

    let future_json = r#"{"schema_version":99,"future_only_field":true}"#;
    assert!(matches!(
        OnlineMatchTelemetryBatch::from_json(future_json),
        Err(TelemetryError::UnsupportedSchemaVersion {
            expected: 1,
            received: 99
        })
    ));
}

#[test]
fn anticheat_events_and_trust_snapshots_validate_and_roundtrip_all_variants() {
    // Verify severity ordering.
    assert!(AntiCheatSeverity::Info < AntiCheatSeverity::Low);
    assert!(AntiCheatSeverity::Low < AntiCheatSeverity::Medium);
    assert!(AntiCheatSeverity::Medium < AntiCheatSeverity::High);
    assert!(AntiCheatSeverity::High < AntiCheatSeverity::Critical);

    // Exhaustive roundtrip across all 8 AntiCheatSignalKind variants.
    for (idx, kind) in AntiCheatSignalKind::ALL.iter().copied().enumerate() {
        let severity = AntiCheatSeverity::ALL[idx % AntiCheatSeverity::ALL.len()];
        let mut metrics = BTreeMap::new();
        metrics.insert("z_score".to_owned(), 3.25 + idx as f64 * 0.1);
        metrics.insert("window_samples".to_owned(), 25.0);

        let event = AntiCheatEvent {
            event_id: format!("evt-ac-{idx}"),
            account_id: sample_account_id(),
            match_id: Some(format!("match-{idx}")),
            table_id: Some(sample_table_id()),
            kind,
            severity,
            confidence: 0.85,
            trust_delta: if severity == AntiCheatSeverity::Info {
                2.5
            } else {
                -12.5
            },
            occurred_at_ms: 1_700_000_000_000 + idx as u64,
            metrics,
        };

        let json = event.to_json().expect("event json encode");
        let decoded = AntiCheatEvent::from_json(&json).expect("event json decode");
        assert_eq!(decoded, event);

        let msg = TelemetryProtocolMessage::from(event.clone());
        let msg_json = msg.to_json().expect("protocol message encode");
        let msg_decoded =
            TelemetryProtocolMessage::from_json(&msg_json).expect("protocol message decode");
        assert_eq!(msg_decoded, TelemetryProtocolMessage::AntiCheatEvent(event));
    }

    // Invalid AntiCheatEvent checks.
    let base_event = AntiCheatEvent {
        event_id: "evt-1".to_owned(),
        account_id: sample_account_id(),
        match_id: None,
        table_id: None,
        kind: AntiCheatSignalKind::LowTimingVariance,
        severity: AntiCheatSeverity::High,
        confidence: 0.92,
        trust_delta: -20.0,
        occurred_at_ms: 1_700_000_000_000,
        metrics: BTreeMap::new(),
    };

    let mut bad_conf = base_event.clone();
    bad_conf.confidence = 1.2;
    assert!(matches!(
        bad_conf.validate(),
        Err(TelemetryError::FloatOutOfRange { .. })
    ));

    let mut bad_delta = base_event.clone();
    bad_delta.trust_delta = f64::NEG_INFINITY;
    assert!(matches!(
        bad_delta.validate(),
        Err(TelemetryError::NonFiniteFloat { .. })
    ));

    let mut bad_metric = base_event.clone();
    bad_metric.metrics.insert("entropy".to_owned(), f64::NAN);
    assert!(matches!(
        bad_metric.validate(),
        Err(TelemetryError::NonFiniteFloat { .. })
    ));

    // TrustStateSnapshot & QueuePool validation + JSON roundtrip.
    assert!(!QueuePool::Normal.is_shadow_queue());
    assert!(QueuePool::Normal.leaderboard_eligible());
    assert!(QueuePool::ShadowQueue.is_shadow_queue());
    assert!(!QueuePool::ShadowQueue.leaderboard_eligible());

    let normal_trust = TrustStateSnapshot {
        account_id: sample_account_id(),
        trust_score: MAX_TRUST_SCORE,
        pool: QueuePool::Normal,
        consecutive_clean_matches: 14,
        leaderboard_visible: true,
        updated_at_ms: 1_700_000_001_000,
    };
    let normal_json = normal_trust.to_json().expect("encode normal trust");
    assert_eq!(
        TrustStateSnapshot::from_json(&normal_json).expect("decode normal trust"),
        normal_trust
    );

    let shadow_trust = TrustStateSnapshot {
        account_id: sample_account_id(),
        trust_score: 22.5,
        pool: QueuePool::ShadowQueue,
        consecutive_clean_matches: 2,
        leaderboard_visible: false,
        updated_at_ms: 1_700_000_002_000,
    };
    let wrapped_trust = TelemetryProtocolMessage::from(shadow_trust.clone());
    let wrapped_trust_json = wrapped_trust.to_json().expect("encode shadow trust");
    assert_eq!(
        TelemetryProtocolMessage::from_json(&wrapped_trust_json).expect("decode shadow trust"),
        TelemetryProtocolMessage::TrustStateSnapshot(shadow_trust.clone())
    );

    // ShadowQueue + leaderboard_visible=true must be rejected!
    let mut leaked_shadow = shadow_trust.clone();
    leaked_shadow.leaderboard_visible = true;
    assert!(matches!(
        leaked_shadow.validate(),
        Err(TelemetryError::ShadowQueueLeaderboardLeak)
    ));

    // Out-of-range trust_score must be rejected!
    let mut bad_score = shadow_trust;
    bad_score.trust_score = MIN_TRUST_SCORE - 1.0;
    assert!(matches!(
        bad_score.validate(),
        Err(TelemetryError::FloatOutOfRange { .. })
    ));
}
