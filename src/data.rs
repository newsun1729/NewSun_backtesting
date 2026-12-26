use crate::config::Config;
use anyhow::{bail, ensure, Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candle {
    pub time: DateTime<Utc>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub original_row: usize,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Diagnostics {
    pub sorted: bool,
    pub typical_interval_seconds: Option<i64>,
    pub expected_interval_seconds: Option<i64>,
    pub irregular_intervals: usize,
    pub gap_intervals: usize,
    pub first_gaps: Vec<(usize, i64)>,
}
#[derive(Clone, Debug)]
pub struct Dataset {
    pub candles: Vec<Candle>,
    pub symbol: String,
    pub timeframe: String,
    pub pip_size: f64,
    pub diagnostics: Diagnostics,
}
#[derive(Deserialize)]
struct CsvCandle {
    time: String,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

pub fn parse_time(s: &str) -> Result<DateTime<Utc>> {
    ensure!(
        s.len() == 25 && s.as_bytes().get(10) == Some(&b' '),
        "timestamp must match YYYY-MM-DD HH:MM:SS+00:00"
    );
    Ok(DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%:z")?.with_timezone(&Utc))
}
pub fn timeframe_seconds(s: &str) -> Result<Option<i64>> {
    if s.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let u = s.to_ascii_uppercase();
    ensure!(u.len() >= 2 && u.is_ascii(), "invalid timeframe {s}");
    let (unit, num) = if u.as_bytes()[0].is_ascii_alphabetic() {
        (&u[..1], &u[1..])
    } else {
        (&u[u.len() - 1..], &u[..u.len() - 1])
    };
    let n = num.parse::<i64>()?;
    let factor = match unit {
        "S" => 1,
        "M" => 60,
        "H" => 3600,
        "D" => 86400,
        "W" => 604800,
        _ => bail!("invalid timeframe {s}"),
    };
    ensure!(n > 0, "timeframe must be positive");
    Ok(Some(n.checked_mul(factor).context("timeframe overflow")?))
}
impl Candle {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            [self.open, self.high, self.low, self.close]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0),
            "invalid price"
        );
        ensure!(
            self.volume.is_finite() && self.volume >= 0.0,
            "invalid volume"
        );
        ensure!(
            self.high >= self.open
                && self.high >= self.close
                && self.low <= self.open
                && self.low <= self.close
                && self.high >= self.low,
            "inconsistent OHLC"
        );
        Ok(())
    }
}
impl Dataset {
    pub fn from_csv(path: impl AsRef<Path>, config: &Config) -> Result<Self> {
        let mut rdr = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_path(path.as_ref())?;
        let header = rdr.headers()?.clone();
        for name in ["time", "open", "high", "low", "close", "volume"] {
            ensure!(
                header.iter().filter(|h| *h == name).count() == 1,
                "expected exactly one {name} column"
            );
        }
        let mut candles = Vec::new();
        for (i, row) in rdr.deserialize::<CsvCandle>().enumerate() {
            let row = row.with_context(|| format!("CSV record {}", i + 2))?;
            let c = Candle {
                time: parse_time(&row.time).with_context(|| format!("CSV record {}", i + 2))?,
                open: row.open,
                high: row.high,
                low: row.low,
                close: row.close,
                volume: row.volume,
                original_row: i + 2,
            };
            c.validate()
                .with_context(|| format!("CSV record {}", i + 2))?;
            candles.push(c);
        }
        Self::from_candles(candles, config)
    }
    pub fn from_candles(mut candles: Vec<Candle>, config: &Config) -> Result<Self> {
        ensure!(!candles.is_empty(), "empty dataset");
        for c in &candles {
            c.validate()
                .with_context(|| format!("record {}", c.original_row))?;
        }
        let mut d = Diagnostics::default();
        if candles.windows(2).any(|p| p[0].time > p[1].time) {
            ensure!(config.allow_sort, "timestamps out of order");
            candles.sort_by_key(|c| c.time);
            d.sorted = true;
        }
        let mut counts = BTreeMap::new();
        for p in candles.windows(2) {
            let delta = (p[1].time - p[0].time).num_seconds();
            ensure!(
                delta > 0,
                "duplicate or non-increasing timestamp at record {}",
                p[1].original_row
            );
            *counts.entry(delta).or_insert(0usize) += 1;
        }
        d.typical_interval_seconds = counts
            .into_iter()
            .max_by_key(|(gap, count)| (*count, std::cmp::Reverse(*gap)))
            .map(|(gap, _)| gap);
        d.expected_interval_seconds =
            timeframe_seconds(&config.timeframe)?.or(d.typical_interval_seconds);
        if let Some(expected) = d.expected_interval_seconds {
            for (i, p) in candles.windows(2).enumerate() {
                let delta = (p[1].time - p[0].time).num_seconds();
                if delta != expected {
                    d.irregular_intervals += 1;
                }
                if delta > expected {
                    d.gap_intervals += 1;
                    if d.first_gaps.len() < 100 {
                        d.first_gaps.push((i + 1, delta));
                    }
                }
            }
        }
        ensure!(
            !config.reject_gaps || d.irregular_intervals == 0,
            "irregular timestamps; disable reject_gaps to allow market closures"
        );
        let timeframe = if config.timeframe.eq_ignore_ascii_case("auto") {
            d.typical_interval_seconds
                .map(|v| {
                    if v % 60 == 0 {
                        format!("M{}", v / 60)
                    } else {
                        format!("S{v}")
                    }
                })
                .unwrap_or("unknown".into())
        } else {
            config.timeframe.clone()
        };
        Ok(Self {
            candles,
            symbol: config.symbol.clone(),
            timeframe,
            pip_size: config.pip_size,
            diagnostics: d,
        })
    }
}
pub fn simple_atr(candles: &[Candle], period: usize) -> Vec<Option<f64>> {
    if period == 0 {
        return vec![None; candles.len()];
    }
    let mut tr = Vec::with_capacity(candles.len());
    let mut rolling = 0.0;
    let mut result = Vec::with_capacity(candles.len());
    for (i, b) in candles.iter().enumerate() {
        let v = if i == 0 {
            b.high - b.low
        } else {
            (b.high - b.low)
                .max((b.high - candles[i - 1].close).abs())
                .max((b.low - candles[i - 1].close).abs())
        };
        tr.push(v);
        rolling += v;
        if i >= period {
            rolling -= tr[i - period];
        }
        result.push(if i + 1 >= period {
            Some((rolling / period as f64).max(0.0))
        } else {
            None
        });
    }
    result
}
