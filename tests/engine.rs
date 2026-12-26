use chrono::{Duration, TimeZone, Utc};
use newsun_backtesting::{
    config::*,
    data::{parse_time, simple_atr, Candle, Dataset},
    execution::{run_backtest, Direction, ExitReason, Phase},
    metrics::calculate,
    partition::split,
    research::{run_research, Status},
    statistics::{bootstrap, summarize, wilson},
    strategy::{load_signals, Signal, SignalEvent},
    validation::{walk_forward, WalkForwardConfig, WindowMode},
    Config,
};

fn approx(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "actual {a} expected {b}");
}
fn data(bars: &[(f64, f64, f64, f64)], c: &Config) -> Dataset {
    let start = Utc.with_ymd_and_hms(2026, 9, 10, 19, 38, 0).unwrap();
    let candles = bars
        .iter()
        .enumerate()
        .map(|(i, &(o, h, l, cl))| Candle {
            time: start + Duration::minutes(i as i64),
            open: o,
            high: h,
            low: l,
            close: cl,
            volume: 1.0,
            original_row: i + 2,
        })
        .collect();
    Dataset::from_candles(candles, c).unwrap()
}
fn signals(v: &[Signal]) -> Vec<SignalEvent> {
    v.iter().copied().map(Into::into).collect()
}
fn cfg() -> Config {
    let mut c = Config::default();
    c.risk.method = RiskMethod::Fixed;
    c.risk.stop_loss_pips = Some(15.0);
    c.risk.take_profit_pips = Some(30.0);
    c.risk.max_holding_bars = None;
    c.partition.n_divisions = 2;
    c.consistency.min_total_trades = 1;
    c.consistency.min_trades_per_division = 1;
    c
}
fn cycle() -> Config {
    let mut c = cfg();
    c.backtest_mode = Mode::SignalCycle;
    c.risk.method = RiskMethod::None;
    c
}
const BASE: (f64, f64, f64, f64) = (1.1, 1.1001, 1.0999, 1.1);
fn test_trade(
    dir: Signal,
    bar: (f64, f64, f64, f64),
    c: &Config,
) -> newsun_backtesting::execution::Trade {
    let d = data(&[BASE, bar], c);
    let r = run_backtest(
        &d,
        &signals(&[dir, Signal::Hold]),
        0..2,
        c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades.len(), 1);
    r.trades[0].clone()
}
#[test]
fn long_tp() {
    let t = test_trade(Signal::Buy, (1.1, 1.104, 1.0998, 1.102), &cfg());
    approx(t.gross_pips, 30.0);
    assert_eq!(t.exit_reason, ExitReason::TakeProfit);
    approx(t.mae_pips, 2.0);
    approx(t.mfe_pips, 30.0);
}
#[test]
fn long_sl() {
    let t = test_trade(Signal::Buy, (1.1, 1.101, 1.098, 1.1), &cfg());
    approx(t.gross_pips, -15.0);
    assert_eq!(t.exit_reason, ExitReason::StopLoss);
    approx(t.mfe_pips, 0.0);
}
#[test]
fn short_tp() {
    let t = test_trade(Signal::Sell, (1.1, 1.1002, 1.096, 1.098), &cfg());
    approx(t.gross_pips, 30.0);
    assert_eq!(t.exit_reason, ExitReason::TakeProfit);
    assert_eq!(t.direction, Direction::Short);
}
#[test]
fn short_sl() {
    let t = test_trade(Signal::Sell, (1.1, 1.102, 1.099, 1.1), &cfg());
    approx(t.gross_pips, -15.0);
    assert_eq!(t.exit_reason, ExitReason::StopLoss);
}
#[test]
fn both_barriers_stop_first() {
    let t = test_trade(Signal::Buy, (1.1, 1.104, 1.098, 1.1), &cfg());
    assert!(t.is_ambiguous);
    assert_eq!(t.exit_reason, ExitReason::StopLoss);
}
#[test]
fn both_barriers_target_first() {
    let mut c = cfg();
    c.execution.intrabar_policy = IntrabarPolicy::TargetFirst;
    let t = test_trade(Signal::Buy, (1.1, 1.104, 1.098, 1.1), &c);
    assert!(t.is_ambiguous);
    assert_eq!(t.exit_reason, ExitReason::TakeProfit);
    approx(t.mae_pips, 0.0);
}
#[test]
fn reject_ambiguous() {
    let mut c = cfg();
    c.execution.intrabar_policy = IntrabarPolicy::RejectAmbiguous;
    let d = data(&[BASE, (1.1, 1.104, 1.098, 1.1)], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Hold]),
        0..2,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert!(r.trades.is_empty());
    assert_eq!(r.unresolved[0].reason, ExitReason::Ambiguous);
}
#[test]
fn opening_stop_gap() {
    let c = cfg();
    let d = data(&[BASE, BASE, (1.097, 1.099, 1.096, 1.098)], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Hold, Signal::Hold]),
        0..3,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades[0].exit_reason, ExitReason::StopGap);
    approx(r.trades[0].net_pips, -30.0);
    approx(r.trades[0].mae_pips, 30.0);
}
#[test]
fn opening_target_gap() {
    let c = cfg();
    let d = data(&[BASE, BASE, (1.105, 1.106, 1.104, 1.105)], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Hold, Signal::Hold]),
        0..3,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades[0].exit_reason, ExitReason::TargetGap);
    approx(r.trades[0].net_pips, 30.0);
    approx(r.trades[0].mfe_pips, 30.0);
}
#[test]
fn buy_sell_cycle() {
    let c = cycle();
    let d = data(
        &[
            (0.7165, 0.7165, 0.7165, 0.7165),
            (0.7165, 0.7166, 0.7164, 0.7165),
            (0.7172, 0.7200, 0.7000, 0.7172),
        ],
        &c,
    );
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Sell, Signal::Hold]),
        0..3,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades.len(), 1);
    approx(r.trades[0].gross_pips, 7.0);
    approx(r.trades[0].mfe_pips, 7.0);
    approx(r.trades[0].mae_pips, 1.0);
    assert_eq!(r.trades[0].exit_phase, Phase::Open);
    assert_eq!(r.unresolved.len(), 1);
}
#[test]
fn sell_buy_cycle() {
    let c = cycle();
    let d = data(
        &[
            (0.7172, 0.7172, 0.7172, 0.7172),
            (0.7172, 0.7173, 0.7171, 0.7172),
            (0.7165, 0.7166, 0.7164, 0.7165),
        ],
        &c,
    );
    let r = run_backtest(
        &d,
        &signals(&[Signal::Sell, Signal::Buy, Signal::Hold]),
        0..3,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    approx(r.trades[0].gross_pips, 7.0);
    assert_eq!(r.trades[0].direction, Direction::Short);
}
#[test]
fn repeats_are_ignored() {
    let c = cycle();
    let d = data(&[BASE; 5], &c);
    let r = run_backtest(
        &d,
        &signals(&[
            Signal::Buy,
            Signal::Buy,
            Signal::Buy,
            Signal::Sell,
            Signal::Hold,
        ]),
        0..5,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades.len(), 1);
    assert_eq!(r.ignored_signals, 2);
}
#[test]
fn reversal_two_cycles() {
    let c = cycle();
    let d = data(&[BASE; 4], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Sell, Signal::Buy, Signal::Hold]),
        0..4,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades.len(), 2);
    assert_eq!(r.trades[0].direction, Direction::Long);
    assert_eq!(r.trades[1].direction, Direction::Short);
    assert_eq!(r.unresolved[0].direction, Direction::Long);
}
#[test]
fn no_next_open() {
    let c = cycle();
    let d = data(&[BASE; 2], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Hold, Signal::Buy]),
        0..2,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert!(r.trades.is_empty());
    assert_eq!(r.rejected.len(), 1);
}
#[test]
fn long_only() {
    let mut c = cycle();
    c.execution.position_policy = PositionPolicy::LongOnly;
    let d = data(&[BASE; 5], &c);
    let r = run_backtest(
        &d,
        &signals(&[
            Signal::Sell,
            Signal::Buy,
            Signal::Sell,
            Signal::Sell,
            Signal::Hold,
        ]),
        0..5,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades.len(), 1);
    assert!(r.unresolved.is_empty());
}
#[test]
fn same_close_no_earlier_wicks() {
    let mut c = cycle();
    c.execution.entry = EntryTiming::SameClose;
    c.execution.position_policy = PositionPolicy::LongOnly;
    let d = data(&[(1.1, 1.2, 1.0, 1.1), (1.1, 1.101, 1.099, 1.1)], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Sell]),
        0..2,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    approx(r.trades[0].mae_pips, 10.0);
    approx(r.trades[0].mfe_pips, 10.0);
}
#[test]
fn timestamp() {
    assert_eq!(
        parse_time("2026-09-10 19:38:00+00:00").unwrap(),
        Utc.with_ymd_and_hms(2026, 9, 10, 19, 38, 0).unwrap()
    );
    assert!(parse_time("2026-09-10T19:38:00Z").is_err());
}
#[test]
fn calendar_vs_trading_days() {
    let mut c = cfg();
    let mut d = data(&[BASE; 3], &c);
    d.candles[0].time = parse_time("2026-09-10 23:59:00+00:00").unwrap();
    d.candles[1].time = parse_time("2026-09-11 00:00:00+00:00").unwrap();
    d.candles[2].time = parse_time("2026-09-14 00:00:00+00:00").unwrap();
    c.partition.mode = PartitionMode::Days;
    c.partition.days_per_division = 1;
    let p = split(&d, &c.partition).unwrap();
    assert_eq!(p.len(), 5);
    assert!(p[2].empty && p[3].empty);
    c.partition.day_type = DayType::ObservedTradingDays;
    assert_eq!(split(&d, &c.partition).unwrap().len(), 3);
}
#[test]
fn timezone_partition() {
    let mut c = cfg();
    let mut d = data(&[BASE; 2], &c);
    d.candles[0].time = parse_time("2026-09-10 18:29:00+00:00").unwrap();
    d.candles[1].time = parse_time("2026-09-10 18:30:00+00:00").unwrap();
    c.partition.mode = PartitionMode::Days;
    c.partition.days_per_division = 1;
    assert_eq!(split(&d, &c.partition).unwrap().len(), 1);
    c.partition.timezone = "Asia/Kolkata".into();
    assert_eq!(split(&d, &c.partition).unwrap().len(), 2);
}
#[test]
fn bar_partitions() {
    let mut c = cfg();
    let d = data(&[BASE; 30_000], &c);
    c.partition.mode = PartitionMode::Bars;
    c.partition.bars_per_division = 3000;
    let p = split(&d, &c.partition).unwrap();
    assert_eq!(p.len(), 10);
    assert!(p.iter().all(|p| p.candle_count == 3000));
}
#[test]
fn equal_partitions() {
    let mut c = cfg();
    let d = data(&[BASE; 30_000], &c);
    c.partition.n_divisions = 5;
    let p = split(&d, &c.partition).unwrap();
    assert_eq!(p.len(), 5);
    assert!(p.iter().all(|p| p.candle_count == 6000));
}
#[test]
fn partial_division() {
    let mut c = cfg();
    let d = data(&[BASE; 7], &c);
    c.partition.mode = PartitionMode::Bars;
    c.partition.bars_per_division = 3;
    let p = split(&d, &c.partition).unwrap();
    assert_eq!(p.len(), 3);
    assert!(p[2].partial_division);
    c.partition.partial_division = PartialDivision::Drop;
    assert_eq!(split(&d, &c.partition).unwrap().len(), 2);
}
#[test]
fn wilson_ci() {
    let ci = wilson(65, 100, 0.95);
    assert!((ci.lower.unwrap() - 55.25).abs() < 0.1);
    assert!((ci.upper.unwrap() - 73.64).abs() < 0.1);
    assert!(wilson(0, 0, 0.95).lower.is_none());
}
#[test]
fn student_t_ci() {
    let delta = 20.0 * (99.0_f64 / 100.0).sqrt();
    let s = summarize(
        (0..100).map(|i| 8.0 + if i < 50 { delta } else { -delta }),
        0.95,
    );
    approx(s.mean.unwrap(), 8.0);
    approx(s.std.unwrap(), 20.0);
    assert!((s.ci.lower.unwrap() - 4.032).abs() < 0.001);
    assert!((s.ci.upper.unwrap() - 11.968).abs() < 0.001);
}
#[test]
fn censor_boundary_and_cohorts() {
    let mut c = cycle();
    c.partition.n_divisions = 2;
    let d = data(&[BASE; 6], &c);
    let events = signals(&[
        Signal::Buy,
        Signal::Hold,
        Signal::Hold,
        Signal::Sell,
        Signal::Hold,
        Signal::Hold,
    ]);
    let r = run_research(&d, &events, &c).unwrap();
    assert_eq!(r.overall.metrics.closed_trades, 1);
    assert_eq!(r.pooled_divisions.metrics.closed_trades, 0);
    assert_eq!(r.divisions[0].boundary_censored_count, 1);
    c.partition.boundary_policy = BoundaryPolicy::AllowCross;
    let r = run_research(&d, &events, &c).unwrap();
    assert_eq!(r.pooled_divisions.metrics.closed_trades, 1);
    assert_eq!(r.divisions[0].boundary_crossing_count, 1);
    assert_eq!(r.division_kind, "entry_cohort");
}
#[test]
fn force_close() {
    let c = cycle();
    let d = data(&[BASE; 3], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Hold, Signal::Hold]),
        0..2,
        &c,
        BoundaryPolicy::ForceClose,
    )
    .unwrap();
    assert_eq!(r.trades[0].exit_reason, ExitReason::DivisionBoundary);
    assert!(r.trades[0].is_forced_exit);
}
#[test]
fn no_trades_and_no_losses() {
    let c = cfg();
    let m = calculate(&Default::default(), 0.95);
    assert!(m.win_rate.is_none());
    assert!(m.profit_factor.is_none());
    assert_eq!(m.profit_factor_status, "no_trades");
    let t = test_trade(Signal::Buy, (1.1, 1.104, 1.0999, 1.1), &c);
    let r = newsun_backtesting::BacktestResult {
        trades: vec![t],
        ..Default::default()
    };
    assert_eq!(calculate(&r, 0.95).profit_factor_status, "no_losses");
}
#[test]
fn supplied_signals_are_independent_of_price_changes() {
    let c = cycle();
    let mut d = data(&[BASE; 50], &c);
    let p = std::env::temp_dir().join(format!("newsun-supplied-{}.csv", std::process::id()));
    std::fs::write(&p, "time,signal\n2026-09-10 19:38:00+00:00,+1\n").unwrap();
    let a = load_signals(&p, &d).unwrap();
    d.candles[49].close = 1.2;
    let b = load_signals(&p, &d).unwrap();
    assert_eq!(a, b);
    assert_eq!(a[0].signal, Signal::Buy);
    assert_eq!(a[1].signal, Signal::Hold);
    std::fs::remove_file(p).unwrap();
}
#[test]
fn prior_atr_and_insufficient_atr() {
    let mut c = cfg();
    c.risk.method = RiskMethod::Atr;
    c.risk.atr_period = 2;
    let d = data(&[BASE; 4], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Buy, Signal::Hold, Signal::Hold]),
        0..4,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.rejected[0].reason, "insufficient ATR");
    assert_eq!(r.unresolved.len(), 1);
    let a = simple_atr(&d.candles, 2);
    approx(a[1].unwrap(), 0.0002);
}
#[test]
fn bootstrap_repeatability() {
    let mut c = cycle();
    c.statistics.bootstrap_enabled = true;
    c.statistics.bootstrap_repetitions = 100;
    c.statistics.min_bootstrap_blocks = 2;
    let d = data(&[BASE; 30], &c);
    let events: Vec<_> = (0..30)
        .map(|i| {
            if i % 2 == 0 {
                Signal::Buy.into()
            } else {
                Signal::Sell.into()
            }
        })
        .collect();
    let r = run_backtest(&d, &events, 0..30, &c, BoundaryPolicy::Censor).unwrap();
    let a = bootstrap(&r.trades, 0..30, 5, &c.statistics);
    let b = bootstrap(&r.trades, 0..30, 5, &c.statistics);
    assert!(a.metrics["net_pips"].interval.lower.is_some());
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(b).unwrap()
    );
}
#[test]
fn insufficient_bootstrap() {
    let c = cycle();
    let x = bootstrap(&[], 0..10, 500, &c.statistics);
    assert!(x.metrics["net_pips"].interval.lower.is_none());
}
#[test]
fn cost_applied_once() {
    let mut c = cfg();
    c.costs.cost_pips = 1.0;
    let t = test_trade(Signal::Buy, (1.1, 1.104, 1.0999, 1.1), &c);
    approx(t.net_pips, 29.0);
}
#[test]
fn risk_undefined_for_signal_cycle() {
    let c = cycle();
    let d = data(&[BASE; 3], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Sell, Signal::Hold]),
        0..3,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert!(r.trades[0].realized_r.is_none());
    assert!(r.trades[0].planned_rr.is_none());
}
#[test]
fn warmup_no_trades() {
    let c = cycle();
    let d = data(&[BASE; 4], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Hold, Signal::Sell, Signal::Hold]),
        2..4,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert!(r.trades.is_empty());
    assert_eq!(r.unresolved[0].entry_index, 3);
}
#[test]
fn min_rr_cost_adjusted() {
    let mut c = cfg();
    c.costs.cost_pips = 2.0;
    c.risk.rr_after_costs = true;
    c.risk.min_planned_rr = Some(1.9);
    let d = data(&[BASE; 2], &c);
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Hold]),
        0..2,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.rejected[0].reason, "planned RR below minimum");
}
#[test]
fn timeout_and_tp_win_definition() {
    let mut c = cfg();
    c.risk.max_holding_bars = Some(1);
    c.execution.win_definition = WinDefinition::TpBeforeSl;
    let t = test_trade(Signal::Buy, (1.1, 1.101, 1.0998, 1.1005), &c);
    assert_eq!(t.exit_reason, ExitReason::MaxHolding);
    assert!(t.net_pips > 0.0 && !t.is_win);
    assert_eq!(t.holding_bars, 1);
}
#[test]
fn csv_validation_duplicate() {
    let c = cfg();
    let d = data(&[BASE; 2], &c);
    let mut candles = d.candles;
    candles[1].time = candles[0].time;
    assert!(Dataset::from_candles(candles, &c).is_err());
}
#[test]
fn conflict_record() {
    let c = cycle();
    let d = data(&[BASE; 2], &c);
    let a = SignalEvent {
        signal: Signal::Buy,
        conflict: true,
        ..Default::default()
    };
    let r = run_backtest(
        &d,
        &[a, SignalEvent::default()],
        0..2,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.conflict_count, 1);
    assert!(r.trades.is_empty() && r.unresolved.is_empty());
}
#[test]
fn consistency_insufficient() {
    let c = cycle();
    let d = data(&[BASE; 4], &c);
    let r = run_research(&d, &signals(&[Signal::Hold; 4]), &c).unwrap();
    assert_eq!(r.consistency.status, Status::InsufficientData);
    assert!(!r.screening.selected);
}
#[test]
fn walk_forward_no_training_label_overlap() {
    let c = cycle();
    let d = data(&[BASE; 40], &c);
    let w = WalkForwardConfig {
        mode: WindowMode::Rolling,
        training_bars: 10,
        validation_bars: 5,
        test_bars: 5,
        step_bars: 5,
        purge_bars: 2,
    };
    let supplied = vec![SignalEvent::default(); d.candles.len()];
    let folds = walk_forward(&d, &c, &w, &supplied).unwrap();
    assert_eq!(folds.len(), 5);
    assert_eq!(folds[0].fitted_training, 0..8);
    assert_eq!(folds[0].test, 15..20);
    assert_eq!(folds[1].test, 20..25);
}
#[test]
fn custom_barriers() {
    let mut c = cfg();
    c.risk.method = RiskMethod::Custom;
    let d = data(&[BASE, (1.1, 1.102, 1.0998, 1.101)], &c);
    let e = SignalEvent {
        signal: Signal::Buy,
        stop: Some(1.099),
        target: Some(1.101),
        ..Default::default()
    };
    let r = run_backtest(
        &d,
        &[e, SignalEvent::default()],
        0..2,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert_eq!(r.trades[0].exit_reason, ExitReason::TakeProfit);
    approx(r.trades[0].net_pips, 10.0);
}

#[test]
fn fixed_lot_account_marks_and_margin() {
    let mut c = cycle();
    c.execution.position_policy = PositionPolicy::LongOnly;
    c.costs.cost_pips = 1.0;
    c.portfolio = Some(PortfolioConfig {
        initial_capital: 1000.0,
        position_size_lots: 0.1,
        contract_size: 100_000.0,
        quote_to_account: 1.0,
        leverage: 30.0,
        max_simultaneous_positions: 1,
        record_equity_curve: true,
    });
    let d = data(
        &[
            BASE,
            (1.1, 1.102, 1.099, 1.101),
            (1.102, 1.103, 1.101, 1.102),
        ],
        &c,
    );
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Sell, Signal::Hold]),
        0..3,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    let p = r.portfolio.unwrap();
    approx(p.final_marked_equity, 1019.0);
    assert_eq!(p.equity_curve.len(), 3);
    assert_eq!(p.status, "ok");
    c.portfolio.as_mut().unwrap().initial_capital = 100.0;
    let r = run_backtest(
        &d,
        &signals(&[Signal::Buy, Signal::Sell, Signal::Hold]),
        0..3,
        &c,
        BoundaryPolicy::Censor,
    )
    .unwrap();
    assert!(r.trades.is_empty());
    assert_eq!(r.portfolio.unwrap().margin_rejections, 1);
}
