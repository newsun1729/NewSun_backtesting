use std::{
    fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_newsun_backtesting"))
}
#[test]
fn cli_reports_and_validation() {
    let dir = std::env::temp_dir().join(format!(
        "newsun-cli-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    let data = "fixtures/sample_ohlcv.csv";
    let signals = "fixtures/sample_signals.csv";
    let ok = binary()
        .args(["validate", "--data", data])
        .output()
        .unwrap();
    assert!(ok.status.success());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    let out = binary()
        .args([
            "consistency",
            "--data",
            data,
            "--signals",
            signals,
            "--config",
            "config/fixed_pips.json",
            "--output",
        ])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    assert!(dir.join("summary.csv").is_file());
    assert!(dir.join("confidence_intervals.csv").is_file());
    let bad = dir.join("missing_id.json");
    fs::write(&bad, "{}").unwrap();
    let fail = binary()
        .args([
            "backtest",
            "--data",
            "missing.csv",
            "--signals",
            signals,
            "--config",
        ])
        .arg(&bad)
        .output()
        .unwrap();
    assert!(!fail.status.success());
    assert!(String::from_utf8_lossy(&fail.stderr).contains("strategy_id"));
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn example_configs_validate() {
    for entry in fs::read_dir("config").unwrap() {
        let p = entry.unwrap().path();
        if p.extension().is_some_and(|e| e == "json") {
            newsun_backtesting::Config::from_json(&p)
                .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        }
    }
}
