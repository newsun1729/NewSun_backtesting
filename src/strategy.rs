use crate::{
    data::{parse_time, Dataset},
    Result,
};
use anyhow::{ensure, Context};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Signal {
    Buy,
    Sell,
    #[default]
    Hold,
}
impl Signal {
    /// Numeric signal convention used in CSV and JSON.
    pub fn code(self) -> i8 {
        match self {
            Self::Buy => 1,
            Self::Sell => -1,
            Self::Hold => 0,
        }
    }
}
impl std::str::FromStr for Signal {
    type Err = anyhow::Error;
    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "+1" | "1" => Ok(Self::Buy),
            "-1" => Ok(Self::Sell),
            "0" => Ok(Self::Hold),
            _ => anyhow::bail!("invalid signal {value:?}; expected +1, -1 or 0"),
        }
    }
}
impl Serialize for Signal {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_i8(self.code())
    }
}
impl<'de> Deserialize<'de> for Signal {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Number(i64),
            Text(String),
        }
        let s = match Repr::deserialize(deserializer)? {
            Repr::Number(n) => n.to_string(),
            Repr::Text(s) => s,
        };
        s.parse().map_err(serde::de::Error::custom)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SignalEvent {
    pub signal: Signal,
    pub stop: Option<f64>,
    pub target: Option<f64>,
    pub confidence: Option<f64>,
    #[serde(default)]
    pub conflict: bool,
}
impl From<Signal> for SignalEvent {
    fn from(signal: Signal) -> Self {
        Self {
            signal,
            ..Default::default()
        }
    }
}

/// A reference to an existing signal file. This package never generates signals.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum StrategySpec {
    External { path: PathBuf },
}
impl StrategySpec {
    pub fn load(&self, dataset: &Dataset) -> Result<Vec<SignalEvent>> {
        match self {
            Self::External { path } => load_signals(path, dataset),
        }
    }
}

/// Read timestamped decisions and align them to the dataset. Missing rows are hold.
pub fn load_signals(
    path: impl AsRef<std::path::Path>,
    dataset: &Dataset,
) -> Result<Vec<SignalEvent>> {
    let loaded = ExternalSignals::read(path.as_ref(), dataset)?;
    let mut events = vec![SignalEvent::default(); dataset.candles.len()];
    for (index, event) in loaded.events {
        events[index] = event;
    }
    Ok(events)
}
#[derive(Deserialize)]
struct ExternalRow {
    time: String,
    signal: String,
    #[serde(default, alias = "sl", alias = "stop_loss")]
    stop: Option<f64>,
    #[serde(default, alias = "tp", alias = "take_profit")]
    target: Option<f64>,
    #[serde(default)]
    confidence: Option<f64>,
}
struct ExternalSignals {
    events: BTreeMap<usize, SignalEvent>,
}
impl ExternalSignals {
    fn read(path: &std::path::Path, d: &Dataset) -> Result<Self> {
        let mut r = csv::Reader::from_path(path)?;
        let mut events = BTreeMap::new();
        let mut conflicts = BTreeSet::new();
        for (i, row) in r.deserialize::<ExternalRow>().enumerate() {
            let row = row.with_context(|| format!("signal row {}", i + 2))?;
            let t = parse_time(&row.time)?;
            let idx = d
                .candles
                .binary_search_by_key(&t, |c| c.time)
                .map_err(|_| {
                    anyhow::anyhow!("signal timestamp {} not present in dataset", row.time)
                })?;
            let signal: Signal = row
                .signal
                .parse()
                .with_context(|| format!("signal row {}", i + 2))?;
            for v in [row.stop, row.target].into_iter().flatten() {
                ensure!(v.is_finite() && v > 0.0, "invalid custom level");
            }
            if let Some(v) = row.confidence {
                ensure!((0.0..=1.0).contains(&v), "confidence outside [0,1]");
            }
            let event = SignalEvent {
                signal,
                stop: row.stop,
                target: row.target,
                confidence: row.confidence,
                conflict: false,
            };
            if conflicts.contains(&idx) {
                continue;
            }
            if let Some(existing) = events.get(&idx) {
                if *existing != event {
                    events.remove(&idx);
                    conflicts.insert(idx);
                }
            } else {
                events.insert(idx, event);
            }
        }
        for idx in conflicts {
            events.insert(
                idx,
                SignalEvent {
                    conflict: true,
                    ..Default::default()
                },
            );
        }
        Ok(Self { events })
    }
}
