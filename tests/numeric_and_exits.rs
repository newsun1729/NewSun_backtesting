use chrono::{Duration, TimeZone, Utc};
use newsun_backtesting::{
    config::{BoundaryPolicy, Config, Mode, RiskMethod},
    data::{Candle, Dataset},
    execution::run_backtest,
    metrics::calculate,
    strategy::{load_signals, Signal, SignalEvent},
};

#[test]
fn numeric_signal_roundtrip() {
    for (code, sig) in [(1, Signal::Buy), (-1, Signal::Sell), (0, Signal::Hold)] {
        assert_eq!(serde_json::to_string(&sig).unwrap(), code.to_string());
        assert_eq!(
            serde_json::from_str::<Signal>(&code.to_string()).unwrap(),
            sig
        );
        assert_eq!(sig.code(), code);
    }
    assert_eq!("+1".parse::<Signal>().unwrap(), Signal::Buy);
    assert!(serde_json::from_str::<Signal>("2").is_err());
    assert!("".parse::<Signal>().is_err());
}
#[test]
fn timeout_outcomes_are_separate_from_tp_sl() {
    let mut c = Config {
        pip_size: 1.0,
        ..Config::default()
    };
    c.risk.method = RiskMethod::Fixed;
    c.risk.stop_loss_pips = Some(10.0);
    c.risk.take_profit_pips = Some(20.0);
    c.risk.max_holding_bars = Some(1);
    let t = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
    let closes = [100., 102., 100., 98., 100., 100., 100., 100.];
    let candles = closes
        .iter()
        .enumerate()
        .map(|(i, &close)| {
            let high = if i == 6 { 121.0 } else { 103.0 };
            let low = if i == 7 { 89.0 } else { 97.0 };
            Candle {
                time: t + Duration::minutes(i as i64),
                open: 100.0,
                high,
                low,
                close,
                volume: 1.0,
                original_row: i + 2,
            }
        })
        .collect();
    let d = Dataset::from_candles(candles, &c).unwrap();
    let mut s = vec![SignalEvent::default(); 8];
    for i in [0, 2, 4, 5, 6] {
        s[i] = Signal::Buy.into();
    }
    // Last two signals are consecutive while a one-bar trade is open,
    // and therefore execute on successive bars.
    let r = run_backtest(&d, &s, 0..8, &c, BoundaryPolicy::Censor).unwrap();
    let m = calculate(&r, 0.95);
    assert_eq!(m.closed_trades, 5);
    assert_eq!(m.timeout, 3);
    assert_eq!(m.timeout_profitable_trades, 1);
    assert_eq!(m.timeout_losing_trades, 1);
    assert_eq!(m.timeout_breakeven_trades, 1);
    assert_eq!(m.tp, 1);
    assert_eq!(m.sl, 1);
    assert_eq!(m.profitable_trades, 2);
    assert_eq!(m.losing_trades, 2);
    assert_eq!(m.exit_breakdown["max_holding"].trades, 3);
}
#[test]
fn combined_csv_signals_and_cycle_mode() {
    let p = std::env::temp_dir().join(format!("newsun-numeric-{}.csv", std::process::id()));
    std::fs::write(&p,"time,open,high,low,close,volume,signal\n2026-09-10 19:38:00+00:00,1.1,1.1,1.1,1.1,1,+1\n2026-09-10 19:39:00+00:00,1.1,1.1,1.1,1.1,1,-1\n2026-09-10 19:40:00+00:00,1.101,1.101,1.101,1.101,1,0\n").unwrap();
    let c = Config {
        backtest_mode: Mode::SignalCycle,
        ..Config::default()
    };
    let d = Dataset::from_csv(&p, &c).unwrap();
    let s = load_signals(&p, &d).unwrap();
    let r = run_backtest(&d, &s, 0..3, &c, BoundaryPolicy::Censor).unwrap();
    assert_eq!(r.trades.len(), 1);
    assert_eq!(calculate(&r, 0.95).timeout, 0);
    std::fs::remove_file(p).unwrap();
}
