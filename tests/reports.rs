use chrono::{Duration, TimeZone, Utc};
use newsun_backtesting::{
    config::{Config, Mode, RiskMethod},
    data::{Candle, Dataset},
    reports::{write_research, CORE_METRICS},
    research::run_research,
    strategy::Signal,
};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp() -> PathBuf {
    std::env::temp_dir().join(format!(
        "newsun-report-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
#[test]
fn metric_major_reports_and_intervals() {
    let mut c = Config {
        strategy_id: "test,quoted".into(),
        backtest_mode: Mode::SignalCycle,
        ..Config::default()
    };
    c.risk.method = RiskMethod::None;
    c.partition.n_divisions = 12;
    let start = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
    let candles = (0..120)
        .map(|i| {
            let p = 1.1 + (i % 5) as f64 * 0.0001;
            Candle {
                time: start + Duration::minutes(i),
                open: p,
                high: p,
                low: p,
                close: p,
                volume: 1.0,
                original_row: i as usize + 2,
            }
        })
        .collect();
    let d = Dataset::from_candles(candles, &c).unwrap();
    let signals: Vec<_> = (0..120)
        .map(|i| {
            if i % 2 == 0 {
                Signal::Buy.into()
            } else {
                Signal::Sell.into()
            }
        })
        .collect();
    let r = run_research(&d, &signals, &c).unwrap();
    let path = temp();
    write_research(&path, &d, &r, &c).unwrap();
    fs::write(path.join("unrelated.txt"), "keep").unwrap();
    write_research(&path, &d, &r, &c).unwrap();
    assert_eq!(fs::read_dir(&path).unwrap().count(), 3);
    let mut reader = csv::Reader::from_path(path.join("summary.csv")).unwrap();
    let rows: Vec<_> = reader.records().map(|r| r.unwrap()).collect();
    assert_eq!(rows.len(), CORE_METRICS.len() * 13);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(&row[0], CORE_METRICS[i / 13]);
        assert_eq!(&row[1], "test,quoted");
    }
    assert_eq!(&rows[2][5], "2");
    assert_eq!(&rows[10][5], "10");
    let mut ci = csv::Reader::from_path(path.join("confidence_intervals.csv")).unwrap();
    for r in ci.records() {
        let r = r.unwrap();
        if &r[0] == "win_rate_pct" && &r[4] == "overall" {
            assert_eq!(&r[12], &rows[0][9]);
        }
        assert!(!r.iter().any(|v| v == "NaN" || v == "inf"));
    }
    fs::remove_dir_all(path).unwrap();
}
#[test]
fn config_requires_id_and_rejects_unknown_fields() {
    let c: Config = serde_json::from_str("{}").unwrap();
    assert!(c.validate().is_err());
    assert!(
        serde_json::from_str::<Config>(r#"{"strategy_id":"x","output":{"write_csv":false}}"#)
            .is_err()
    );
    let c: Config = serde_json::from_str(r#"{"strategy_id":"   "}"#).unwrap();
    assert!(c.validate().is_err());
}
