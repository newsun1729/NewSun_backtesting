use crate::{config::StatisticsConfig, execution::Trade};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal, StudentsT};
use std::{collections::BTreeMap, ops::Range};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Interval {
    pub lower: Option<f64>,
    pub upper: Option<f64>,
    pub confidence: f64,
    pub method: String,
    pub status: String,
}
impl Interval {
    pub fn missing(confidence: f64, method: &str, status: &str) -> Self {
        Self {
            confidence,
            method: method.into(),
            status: status.into(),
            ..Default::default()
        }
    }
    pub fn new(lower: f64, upper: f64, confidence: f64, method: &str) -> Self {
        Self {
            lower: Some(lower),
            upper: Some(upper),
            confidence,
            method: method.into(),
            status: "ok".into(),
        }
    }
    pub fn width(&self) -> Option<f64> {
        self.lower.zip(self.upper).map(|(a, b)| b - a)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Moments {
    pub n: usize,
    pub mean: f64,
    pub m2: f64,
}
impl Moments {
    pub fn push(&mut self, x: f64) {
        if !x.is_finite() {
            return;
        }
        self.n += 1;
        let delta = x - self.mean;
        self.mean += delta / self.n as f64;
        self.m2 += delta * (x - self.mean);
    }
    pub fn mean(&self) -> Option<f64> {
        (self.n > 0).then_some(self.mean)
    }
    pub fn std(&self) -> Option<f64> {
        (self.n >= 2).then(|| (self.m2 / (self.n - 1) as f64).max(0.0).sqrt())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Summary {
    pub count: usize,
    pub mean: Option<f64>,
    pub std: Option<f64>,
    pub standard_error: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub median: Option<f64>,
    pub p75: Option<f64>,
    pub p90: Option<f64>,
    pub p95: Option<f64>,
    pub range: Option<f64>,
    pub ci: Interval,
}
pub fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() || !(0.0..=1.0).contains(&q) {
        return None;
    }
    let x = q * (sorted.len() - 1) as f64;
    let i = x.floor() as usize;
    let w = x - i as f64;
    Some(sorted[i] * (1.0 - w) + sorted[(i + 1).min(sorted.len() - 1)] * w)
}
pub fn normal_z(confidence: f64) -> Option<f64> {
    if !(0.0 < confidence && confidence < 1.0) {
        return None;
    }
    Some(
        Normal::new(0.0, 1.0)
            .ok()?
            .inverse_cdf((1.0 + confidence) / 2.0),
    )
}
pub fn wilson(wins: usize, n: usize, confidence: f64) -> Interval {
    let Some(z) = normal_z(confidence) else {
        return Interval::missing(confidence, "wilson", "invalid_confidence");
    };
    if n == 0 || wins > n {
        return Interval::missing(confidence, "wilson", "insufficient_or_invalid_data");
    }
    let n = n as f64;
    let p = wins as f64 / n;
    let d = 1.0 + z * z / n;
    let center = (p + z * z / (2.0 * n)) / d;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
    Interval::new(
        100.0 * (center - half).max(0.0),
        100.0 * (center + half).min(1.0),
        confidence,
        "wilson",
    )
}
pub fn summarize(values: impl IntoIterator<Item = f64>, confidence: f64) -> Summary {
    let mut values: Vec<_> = values.into_iter().filter(|v| v.is_finite()).collect();
    let mut m = Moments::default();
    for &x in &values {
        m.push(x);
    }
    values.sort_by(f64::total_cmp);
    let std = m.std();
    let se = std.map(|s| s / (m.n as f64).sqrt());
    let ci = if let Some(se) = se {
        if 0.0 < confidence && confidence < 1.0 {
            let t = StudentsT::new(0.0, 1.0, (m.n - 1) as f64)
                .unwrap()
                .inverse_cdf((1.0 + confidence) / 2.0);
            Interval::new(m.mean - t * se, m.mean + t * se, confidence, "student_t")
        } else {
            Interval::missing(confidence, "student_t", "invalid_confidence")
        }
    } else {
        Interval::missing(confidence, "student_t", "insufficient_data")
    };
    Summary {
        count: m.n,
        mean: m.mean(),
        std,
        standard_error: se,
        min: values.first().copied(),
        max: values.last().copied(),
        median: quantile(&values, 0.5),
        p75: quantile(&values, 0.75),
        p90: quantile(&values, 0.90),
        p95: quantile(&values, 0.95),
        range: values.first().zip(values.last()).map(|(a, b)| b - a),
        ci,
    }
}
pub const BOOT_METRICS: [&str; 9] = [
    "win_rate",
    "net_pips",
    "mae_pips",
    "mfe_pips",
    "realized_r",
    "gross_pips",
    "planned_rr",
    "winning_pips",
    "losing_pips",
];
#[derive(Clone, Copy, Default)]
struct Sum {
    n: u64,
    sum: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BootstrapMetric {
    pub valid_historical_blocks: usize,
    pub valid_replicates: usize,
    pub invalid_replicates: usize,
    pub interval: Interval,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BootstrapReport {
    pub block_size_bars: usize,
    pub historical_blocks: usize,
    pub trade_bearing_blocks: usize,
    pub repetitions: usize,
    pub seed: u64,
    pub metrics: BTreeMap<String, BootstrapMetric>,
}
fn observation(t: &Trade) -> [Option<f64>; 9] {
    [
        Some(if t.is_win { 100.0 } else { 0.0 }),
        Some(t.net_pips),
        Some(t.mae_pips),
        Some(t.mfe_pips),
        t.realized_r,
        Some(t.gross_pips),
        t.planned_rr,
        (t.net_pips > 0.0).then_some(t.net_pips),
        (t.net_pips < 0.0).then_some(-t.net_pips),
    ]
}
/// Joint moving-block bootstrap of entry-indexed trade statistics using prefix sums.
/// Empty bars remain in the calendar. No synthetic price paths are constructed.
pub fn bootstrap(
    trades: &[Trade],
    timeline: Range<usize>,
    block: usize,
    c: &StatisticsConfig,
) -> BootstrapReport {
    let n = timeline.len();
    let blocks = n.checked_div(block).unwrap_or(0);
    let trade_bearing_blocks = if block > 0 {
        trades
            .iter()
            .filter(|t| timeline.contains(&t.entry_index))
            .map(|t| (t.entry_index - timeline.start) / block)
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    } else {
        0
    };
    let mut result = BootstrapReport {
        block_size_bars: block,
        historical_blocks: blocks,
        trade_bearing_blocks,
        repetitions: c.bootstrap_repetitions,
        seed: c.seed,
        metrics: BTreeMap::new(),
    };
    let mut samples: [Vec<f64>; 9] = std::array::from_fn(|_| Vec::new());
    let mut metric_blocks: [std::collections::BTreeSet<usize>; 9] =
        std::array::from_fn(|_| Default::default());
    if block > 0
        && block <= n
        && blocks >= c.min_bootstrap_blocks
        && trade_bearing_blocks >= c.min_bootstrap_blocks
        && c.bootstrap_repetitions > 0
    {
        // Aggregate using sorted entry indices, storing prefixes only at occupied bars.
        let mut sorted: Vec<_> = trades
            .iter()
            .filter(|t| timeline.contains(&t.entry_index))
            .collect();
        sorted.sort_by_key(|t| t.entry_index);
        let entries: Vec<_> = sorted
            .iter()
            .map(|t| t.entry_index - timeline.start)
            .collect();
        let mut prefix = Vec::with_capacity(entries.len() + 1);
        prefix.push([Sum::default(); 9]);
        for t in sorted {
            let mut p = *prefix.last().unwrap();
            for (k, value) in observation(t).into_iter().enumerate() {
                if let Some(v) = value.filter(|x| x.is_finite()) {
                    metric_blocks[k].insert((t.entry_index - timeline.start) / block);
                    p[k].n += 1;
                    p[k].sum += v;
                }
            }
            prefix.push(p);
        }
        let mut rng = ChaCha8Rng::seed_from_u64(c.seed);
        for _ in 0..c.bootstrap_repetitions {
            let mut counts = [Sum::default(); 9];
            let mut remaining = n;
            while remaining > 0 {
                let s = rng.gen_range(0..=n - block);
                let len = remaining.min(block);
                let lo = entries.partition_point(|&i| i < s);
                let hi = entries.partition_point(|&i| i < s + len);
                for (j, x) in counts.iter_mut().enumerate() {
                    x.n += prefix[hi][j].n - prefix[lo][j].n;
                    x.sum += prefix[hi][j].sum - prefix[lo][j].sum;
                }
                remaining -= len;
            }
            for (j, s) in counts.iter().enumerate() {
                if s.n > 0 {
                    samples[j].push(s.sum / s.n as f64);
                }
            }
        }
    }
    for (j, key) in BOOT_METRICS.iter().enumerate() {
        let v = &mut samples[j];
        v.sort_by(f64::total_cmp);
        let usable = metric_blocks[j].len() >= c.min_bootstrap_blocks
            && !v.is_empty()
            && v.len() as f64 >= c.bootstrap_repetitions as f64 * c.min_valid_replicate_ratio;
        let interval = if usable {
            let alpha = (1.0 - c.confidence) / 2.0;
            Interval::new(
                quantile(v, alpha).unwrap(),
                quantile(v, 1.0 - alpha).unwrap(),
                c.confidence,
                "moving_block_bootstrap",
            )
        } else {
            Interval::missing(
                c.confidence,
                "moving_block_bootstrap",
                "insufficient_bootstrap_data",
            )
        };
        result.metrics.insert(
            (*key).into(),
            BootstrapMetric {
                valid_historical_blocks: metric_blocks[j].len(),
                valid_replicates: v.len(),
                invalid_replicates: c.bootstrap_repetitions - v.len(),
                interval,
            },
        );
    }
    result
}
