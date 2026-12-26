//! Deterministic metric-major exports. Only the two named CSVs are written.
use crate::{
    config::{Config, ReportCiMethod},
    data::Dataset,
    execution::{BacktestResult, Direction, ExitReason, Trade},
    metrics::{calculate, numeric_fields, Metrics},
    research::{ResearchResult, ScopeReport},
    statistics::{quantile, summarize, wilson},
    validation::Fold,
    Result,
};
use anyhow::{ensure, Context};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    ops::Range,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const CORE_METRICS: [&str; 29] = [
    "win_rate_pct",
    "loss_rate_pct",
    "breakeven_rate_pct",
    "max_time_rate_pct",
    "max_time_win_pct",
    "max_time_loss_pct",
    "max_time_breakeven_pct",
    "trades",
    "profitable_trades",
    "losing_trades",
    "breakeven_trades",
    "max_time_trades",
    "max_time_profitable_trades",
    "max_time_losing_trades",
    "max_time_breakeven_trades",
    "total_net_pips",
    "mean_net_pips",
    "all_mean_mae_pips",
    "all_mean_mfe_pips",
    "all_mean_holding_bars",
    "winning_mean_mae_pips",
    "winning_mean_mfe_pips",
    "winning_mean_holding_bars",
    "losing_mean_mae_pips",
    "losing_mean_mfe_pips",
    "losing_mean_holding_bars",
    "max_time_mean_mae_pips",
    "max_time_mean_mfe_pips",
    "max_time_mean_holding_bars",
];
const LEGACY: &[&str] = &[
    "closed_trades",
    "long_trades",
    "short_trades",
    "wins",
    "losses",
    "breakevens",
    "tp",
    "sl",
    "timeout",
    "opposite_signal",
    "forced_exits",
    "ambiguous_trades",
    "unresolved",
    "rejected",
    "signal_count",
    "ignored_signals",
    "conflict_count",
    "tp_achieved_trades",
    "sl_exit_trades",
    "max_holding_trades",
    "timeout_profitable_trades",
    "timeout_losing_trades",
    "timeout_breakeven_trades",
    "timeout_net_pips",
    "win_rate",
    "net_positive_rate",
    "loss_rate",
    "profit_factor",
    "payoff_ratio",
    "max_realized_pip_drawdown",
    "win_rate_ci_lower",
    "win_rate_ci_upper",
    "win_rate_ci_width",
    "gross_profit_pips",
    "gross_loss_pips",
    "consistency_status",
    "consistency_pass_ratio",
    "consistency_score",
    "eligible_divisions",
    "passing_divisions",
    "coverage",
    "positive_expectancy_ratio",
    "mean_expectancy_pips",
    "std_expectancy_pips",
    "screening_selected",
    "portfolio_initial_capital",
    "portfolio_closed_trade_balance",
    "portfolio_final_marked_equity",
    "portfolio_max_marked_drawdown",
    "portfolio_max_marked_drawdown_pct",
    "portfolio_margin_rejections",
    "portfolio_margin_breach_bars",
    "portfolio_status",
];
const DIST: &[&str] = &[
    "gross_pips",
    "net_pips",
    "winning_pips",
    "losing_pips",
    "mae_pips",
    "mfe_pips",
    "realized_r",
    "planned_rr",
    "holding_bars",
    "initial_risk_pips",
];
const PREFIX: &[&str] = &[
    "mean", "std", "median", "min", "max", "p75", "p90", "p95", "ci_lower", "ci_upper",
];

pub fn known_metric(name: &str) -> bool {
    CORE_METRICS.contains(&name)
        || LEGACY.contains(&name)
        || PREFIX.iter().any(|p| {
            name.strip_prefix(&format!("{p}_"))
                .is_some_and(|m| DIST.contains(&m))
        })
}

/// Numeric keys accepted by screening rules.
pub fn known_screening_metric(name: &str) -> bool {
    let fields = numeric_fields(&Metrics::default());
    fields.contains_key(name)
        || PREFIX.iter().any(|p| {
            name.strip_prefix(&format!("{p}_"))
                .is_some_and(|m| DIST.contains(&m))
        })
        || [
            "mean_net_pips",
            "realized_r_ci_lower",
            "consistency_pass_ratio",
            "consistency_score",
            "eligible_divisions",
            "passing_divisions",
            "coverage",
            "positive_expectancy_ratio",
            "mean_expectancy_pips",
            "std_expectancy_pips",
            "portfolio_initial_capital",
            "portfolio_closed_trade_balance",
            "portfolio_final_marked_equity",
            "portfolio_max_marked_drawdown",
            "portfolio_max_marked_drawdown_pct",
            "portfolio_margin_rejections",
            "portfolio_margin_breach_bars",
        ]
        .contains(&name)
}

#[derive(Clone, Debug)]
pub struct ReportScope {
    pub scope: String,
    pub subset_id: String,
    pub range: Range<usize>,
    pub result: BacktestResult,
    pub metrics: Metrics,
}
impl ReportScope {
    pub fn from_result(
        scope: &str,
        id: &str,
        range: Range<usize>,
        result: BacktestResult,
        confidence: f64,
    ) -> Self {
        let metrics = calculate(&result, confidence);
        Self {
            scope: scope.into(),
            subset_id: id.into(),
            range,
            result,
            metrics,
        }
    }
    fn from_report(scope: &str, id: &str, r: &ScopeReport) -> Result<Self> {
        Ok(Self {
            scope: scope.into(),
            subset_id: id.into(),
            range: r.start_index..r.end_index_exclusive,
            result: r
                .ledger
                .clone()
                .context("report requires retained scope ledger")?,
            metrics: r.metrics.clone(),
        })
    }
}

#[derive(Clone, Copy)]
struct Sample {
    bar: usize,
    value: f64,
}
type Bounds = (
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    &'static str,
);
type MetricRow = (String, String, String, String, usize, usize, Metric);

#[derive(Clone)]
struct Metric {
    name: String,
    unit: &'static str,
    value: Option<f64>,
    text: Option<String>,
    integer: bool,
    n: usize,
    ci: Option<Bounds>,
}
impl Metric {
    fn scalar(name: &str, unit: &'static str, value: Option<f64>, integer: bool) -> Self {
        Self {
            name: name.into(),
            unit,
            value,
            text: None,
            integer,
            n: 0,
            ci: None,
        }
    }
    fn value_string(&self) -> String {
        if let Some(s) = &self.text {
            return s.clone();
        }
        match self.value.filter(|x| x.is_finite()) {
            Some(v) if self.integer => format!("{v:.0}"),
            Some(v) => format!("{v:.6}"),
            None => String::new(),
        }
    }
}
fn fmt(v: Option<f64>) -> String {
    v.filter(|x| x.is_finite())
        .map(|x| format!("{x:.6}"))
        .unwrap_or_default()
}

fn samples_for<F>(trades: &[Trade], mut f: F) -> Vec<Sample>
where
    F: FnMut(&Trade) -> Option<f64>,
{
    trades
        .iter()
        .filter_map(|t| {
            f(t).filter(|x| x.is_finite()).map(|value| Sample {
                bar: t.entry_index,
                value,
            })
        })
        .collect()
}
fn make_rate<F, P>(name: &str, trades: &[Trade], include: F, predicate: P) -> (Metric, Vec<Sample>)
where
    F: Fn(&Trade) -> bool,
    P: Fn(&Trade) -> bool,
{
    let samples = samples_for(trades, |t| {
        include(t).then(|| if predicate(t) { 100.0 } else { 0.0 })
    });
    let n = samples.len();
    let k = samples.iter().filter(|s| s.value > 0.0).count();
    let a = wilson(k, n, 0.90);
    let b = wilson(k, n, 0.95);
    let mut m = Metric::scalar(
        name,
        "percent",
        (n > 0).then_some(100.0 * k as f64 / n as f64),
        false,
    );
    m.n = n;
    m.ci = Some((a.lower, a.upper, b.lower, b.upper, "Wilson"));
    (m, samples)
}
fn make_mean<F>(name: &str, unit: &'static str, trades: &[Trade], f: F) -> (Metric, Vec<Sample>)
where
    F: FnMut(&Trade) -> Option<f64>,
{
    let samples = samples_for(trades, f);
    let a = summarize(samples.iter().map(|s| s.value), 0.90);
    let b = summarize(samples.iter().map(|s| s.value), 0.95);
    let mut m = Metric::scalar(name, unit, a.mean, false);
    m.n = samples.len();
    m.ci = Some((a.ci.lower, a.ci.upper, b.ci.lower, b.ci.upper, "Student t"));
    (m, samples)
}

// Percentile moving-block bootstrap of entry-indexed observations. Empty bars
// stay in the timeline. A metric's denominator is recomputed per replicate.
fn bootstrap_bounds(
    samples: &[Sample],
    range: Range<usize>,
    c: &Config,
) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
    let n = range.len();
    let block = c.statistics.bootstrap_block_size_bars;
    let missing = (None, None, None, None);
    if block == 0 || block > n || n / block < c.statistics.min_bootstrap_blocks {
        return missing;
    }
    let occupied: BTreeSet<_> = samples
        .iter()
        .filter(|s| range.contains(&s.bar))
        .map(|s| (s.bar - range.start) / block)
        .collect();
    if occupied.len() < c.statistics.min_bootstrap_blocks {
        return missing;
    }
    let mut sums = vec![0.0; n + 1];
    let mut counts = vec![0usize; n + 1];
    for s in samples.iter().filter(|s| range.contains(&s.bar)) {
        let i = s.bar - range.start + 1;
        sums[i] += s.value;
        counts[i] += 1;
    }
    for i in 1..=n {
        sums[i] += sums[i - 1];
        counts[i] += counts[i - 1];
    }
    let mut rng = ChaCha8Rng::seed_from_u64(c.statistics.seed);
    let mut replicates = Vec::with_capacity(c.statistics.bootstrap_repetitions);
    for _ in 0..c.statistics.bootstrap_repetitions {
        let (mut remaining, mut sum, mut count) = (n, 0.0, 0usize);
        while remaining > 0 {
            let start = rng.gen_range(0..=n - block);
            let len = remaining.min(block);
            sum += sums[start + len] - sums[start];
            count += counts[start + len] - counts[start];
            remaining -= len;
        }
        if count > 0 {
            replicates.push(sum / count as f64);
        }
    }
    if (replicates.len() as f64)
        < c.statistics.bootstrap_repetitions as f64 * c.statistics.min_valid_replicate_ratio
    {
        return missing;
    }
    replicates.sort_by(f64::total_cmp);
    (
        quantile(&replicates, 0.05),
        quantile(&replicates, 0.95),
        quantile(&replicates, 0.025),
        quantile(&replicates, 0.975),
    )
}

fn core_metrics(trades: &[Trade], range: Range<usize>, c: &Config) -> Vec<Metric> {
    let all = |_: &Trade| true;
    let timeout = |t: &Trade| t.exit_reason == ExitReason::MaxHolding;
    let win = |t: &Trade| t.net_pips > 0.0;
    let loss = |t: &Trade| t.net_pips < 0.0;
    let flat = |t: &Trade| t.net_pips == 0.0;
    let mut rates = vec![
        make_rate("win_rate_pct", trades, all, win),
        make_rate("loss_rate_pct", trades, all, loss),
        make_rate("breakeven_rate_pct", trades, all, flat),
        make_rate("max_time_rate_pct", trades, all, timeout),
        make_rate("max_time_win_pct", trades, timeout, win),
        make_rate("max_time_loss_pct", trades, timeout, loss),
        make_rate("max_time_breakeven_pct", trades, timeout, flat),
    ];
    rates.push(make_mean("mean_net_pips", "pips", trades, |t| {
        Some(t.net_pips)
    }));
    for group in ["all", "winning", "losing", "max_time"] {
        for field in ["mae_pips", "mfe_pips", "holding_bars"] {
            let name = format!("{group}_mean_{field}");
            let unit = if field == "holding_bars" {
                "bars"
            } else {
                "pips"
            };
            rates.push(make_mean(&name, unit, trades, |t| {
                let in_group = match group {
                    "winning" => win(t),
                    "losing" => loss(t),
                    "max_time" => timeout(t),
                    _ => true,
                };
                in_group.then_some(match field {
                    "mae_pips" => t.mae_pips,
                    "mfe_pips" => t.mfe_pips,
                    _ => t.holding_bars as f64,
                })
            }));
        }
    }
    if c.report.ci_method == ReportCiMethod::BlockBootstrap {
        for (m, samples) in &mut rates {
            let (a, b, d, e) = bootstrap_bounds(samples, range.clone(), c);
            m.ci = Some((a, b, d, e, "moving_block_bootstrap"));
        }
    }
    let n = trades.len();
    let nw = trades.iter().filter(|t| win(t)).count();
    let nl = trades.iter().filter(|t| loss(t)).count();
    let nt = trades.iter().filter(|t| timeout(t)).count();
    let tw = trades.iter().filter(|t| timeout(t) && win(t)).count();
    let tl = trades.iter().filter(|t| timeout(t) && loss(t)).count();
    let mut out: Vec<Metric> = rates.into_iter().map(|(m, _)| m).collect();
    for (name, count) in [
        ("trades", n),
        ("profitable_trades", nw),
        ("losing_trades", nl),
        ("breakeven_trades", n - nw - nl),
        ("max_time_trades", nt),
        ("max_time_profitable_trades", tw),
        ("max_time_losing_trades", tl),
        ("max_time_breakeven_trades", nt - tw - tl),
    ] {
        out.push(Metric::scalar(name, "trades", Some(count as f64), true));
    }
    out.push(Metric::scalar(
        "total_net_pips",
        "pips",
        Some(trades.iter().map(|t| t.net_pips).sum()),
        false,
    ));
    out
}

fn unit_for(name: &str) -> &'static str {
    if name.contains("status") || name == "screening_selected" {
        "category"
    } else if name.contains("pct")
        || matches!(
            name,
            "win_rate"
                | "net_positive_rate"
                | "loss_rate"
                | "win_rate_ci_lower"
                | "win_rate_ci_upper"
                | "win_rate_ci_width"
        )
    {
        "percent"
    } else if name.contains("pips") || name.contains("pip_drawdown") {
        "pips"
    } else if name.contains("bars") {
        "bars"
    } else if name.starts_with("portfolio_")
        && !name.contains("rejections")
        && !name.contains("breach_bars")
    {
        "account_currency"
    } else if name.contains("factor")
        || name.contains("ratio")
        || name.contains("realized_r")
        || name.contains("planned_rr")
        || name.contains("score")
        || name == "coverage"
    {
        "ratio"
    } else {
        "trades"
    }
}

fn extra_metric(name: &str, scope: &ReportScope, research: Option<&ResearchResult>) -> Metric {
    let fields = numeric_fields(&scope.metrics);
    let mut value = fields.get(name).copied().flatten();
    let mut text = None;
    if let Some(r) = research {
        match name {
            "consistency_status" => {
                text = Some(
                    match r.consistency.status {
                        crate::research::Status::Consistent => "consistent",
                        crate::research::Status::NotConsistent => "not_consistent",
                        crate::research::Status::InsufficientData => "insufficient_data",
                    }
                    .into(),
                )
            }
            "consistency_pass_ratio" => value = r.consistency.pass_ratio,
            "consistency_score" => value = r.consistency.score,
            "eligible_divisions" => value = Some(r.consistency.eligible_divisions as f64),
            "passing_divisions" => value = Some(r.consistency.passing_divisions as f64),
            "coverage" => value = r.consistency.coverage,
            "positive_expectancy_ratio" => value = r.consistency.positive_expectancy_ratio,
            "mean_expectancy_pips" => value = r.consistency.expectancy_pips.mean,
            "std_expectancy_pips" => value = r.consistency.expectancy_pips.std,
            "screening_selected" => text = Some(r.screening.selected.to_string()),
            _ => {}
        }
    }
    if let Some(p) = &scope.result.portfolio {
        value = match name {
            "portfolio_initial_capital" => Some(p.initial_capital),
            "portfolio_closed_trade_balance" => Some(p.closed_trade_balance),
            "portfolio_final_marked_equity" => Some(p.final_marked_equity),
            "portfolio_max_marked_drawdown" => Some(p.max_marked_drawdown),
            "portfolio_max_marked_drawdown_pct" => Some(p.max_marked_drawdown_pct),
            "portfolio_margin_rejections" => Some(p.margin_rejections as f64),
            "portfolio_margin_breach_bars" => Some(p.margin_breach_bars as f64),
            _ => value,
        };
        if p.status != "ok" && name.starts_with("portfolio_") && name != "portfolio_status" {
            value = None;
        }
        if name == "portfolio_status" {
            text = Some(p.status.clone());
        }
    }
    let integer = matches!(
        name,
        "closed_trades"
            | "long_trades"
            | "short_trades"
            | "wins"
            | "losses"
            | "breakevens"
            | "tp"
            | "sl"
            | "timeout"
            | "opposite_signal"
            | "forced_exits"
            | "ambiguous_trades"
            | "unresolved"
            | "rejected"
            | "signal_count"
            | "ignored_signals"
            | "conflict_count"
            | "tp_achieved_trades"
            | "sl_exit_trades"
            | "max_holding_trades"
            | "timeout_profitable_trades"
            | "timeout_losing_trades"
            | "timeout_breakeven_trades"
            | "eligible_divisions"
            | "passing_divisions"
            | "portfolio_margin_rejections"
            | "portfolio_margin_breach_bars"
    );
    let mut m = Metric::scalar(name, unit_for(name), value, integer);
    if matches!(
        name,
        "consistency_status" | "screening_selected" | "portfolio_status"
    ) {
        m.unit = "category";
    }
    m.text = text;
    m
}

fn add_directions(scopes: &mut Vec<ReportScope>, base: &ReportScope, c: &Config) {
    for (suffix, direction) in [("long", Direction::Long), ("short", Direction::Short)] {
        let result = crate::metrics::direction_result(&base.result, direction);
        scopes.push(ReportScope::from_result(
            &format!("{}_{suffix}", base.scope),
            &base.subset_id,
            base.range.clone(),
            result,
            c.statistics.confidence,
        ));
    }
}

fn division_aggregates(data: &Dataset, divisions: &[ReportScope], c: &Config) -> Vec<Metric> {
    let _ = (data, c);
    let by_division: Vec<BTreeMap<String, Metric>> = divisions
        .iter()
        .map(|d| {
            core_metrics(&d.result.trades, d.range.clone(), c)
                .into_iter()
                .map(|m| (m.name.clone(), m))
                .collect()
        })
        .collect();
    let mut output = Vec::new();
    for core in CORE_METRICS {
        let vals: Vec<f64> = by_division
            .iter()
            .filter_map(|d| d.get(core)?.value)
            .collect();
        let s = summarize(vals.iter().copied(), 0.90);
        let s95 = summarize(vals.iter().copied(), 0.95);
        let unit = by_division
            .iter()
            .find_map(|d| d.get(core).map(|m| m.unit))
            .unwrap_or("trades");
        for (prefix, v) in [
            ("mean", s.mean),
            ("std", s.std),
            ("min", s.min),
            ("max", s.max),
            ("median", s.median),
            ("range", s.range),
            ("valid_count", Some(s.count as f64)),
        ] {
            let mut m = Metric::scalar(
                &format!("division_{prefix}_{core}"),
                if prefix == "valid_count" {
                    "divisions"
                } else {
                    unit
                },
                v,
                prefix == "valid_count",
            );
            if prefix == "mean" {
                m.n = s.count;
            }
            if prefix == "mean" {
                m.ci = Some((
                    s.ci.lower,
                    s.ci.upper,
                    s95.ci.lower,
                    s95.ci.upper,
                    "division_student_t",
                ));
            }
            output.push(m);
        }
    }
    output
}

fn scope_rank(s: &str) -> usize {
    match s {
        "overall" => 0,
        "overall_long" => 1,
        "overall_short" => 2,
        "division" => 3,
        "division_long" => 4,
        "division_short" => 5,
        "division_aggregate" => 6,
        "walk_forward_validation" => 7,
        "walk_forward_validation_long" => 8,
        "walk_forward_validation_short" => 9,
        "walk_forward_test" => 10,
        "walk_forward_test_long" => 11,
        "walk_forward_test_short" => 12,
        _ => 99,
    }
}
fn subset_number(s: &str) -> usize {
    s.parse().unwrap_or(0)
}

pub fn write_research(path: &Path, data: &Dataset, r: &ResearchResult, c: &Config) -> Result<()> {
    let mut scopes = vec![ReportScope::from_report("overall", "overall", &r.overall)?];
    let mut divisions = Vec::new();
    for d in &r.divisions {
        let s =
            ReportScope::from_report("division", &d.division.division_id.to_string(), &d.scope)?;
        divisions.push(s.clone());
        scopes.push(s);
    }
    if c.report.include_directional {
        for base in scopes.clone() {
            add_directions(&mut scopes, &base, c);
        }
    }
    let aggregates = if c.report.include_division_statistics {
        division_aggregates(data, &divisions, c)
    } else {
        Vec::new()
    };
    write_scopes(path, data, &scopes, &aggregates, Some(r), c)
}

pub fn write_backtest(path: &Path, data: &Dataset, r: &BacktestResult, c: &Config) -> Result<()> {
    let base = ReportScope::from_result(
        "overall",
        "overall",
        0..data.candles.len(),
        r.clone(),
        c.statistics.confidence,
    );
    let mut scopes = vec![base.clone()];
    if c.report.include_directional {
        add_directions(&mut scopes, &base, c);
    }
    write_scopes(path, data, &scopes, &[], None, c)
}

pub fn write_folds(path: &Path, data: &Dataset, folds: &[Fold], c: &Config) -> Result<()> {
    let mut scopes = Vec::new();
    for f in folds {
        let id = f.fold_id.to_string();
        if let Some(v) = &f.validation_report {
            scopes.push(ReportScope::from_report("walk_forward_validation", &id, v)?);
        }
        scopes.push(ReportScope::from_report(
            "walk_forward_test",
            &id,
            &f.test_report,
        )?);
    }
    if c.report.include_directional {
        for base in scopes.clone() {
            add_directions(&mut scopes, &base, c);
        }
    }
    write_scopes(path, data, &scopes, &[], None, c)
}

fn times(data: &Dataset, range: &Range<usize>) -> (String, String) {
    if range.is_empty() || range.end > data.candles.len() {
        return (String::new(), String::new());
    }
    let format = |i: usize| {
        data.candles[i]
            .time
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    };
    (format(range.start), format(range.end - 1))
}

fn write_scopes(
    path: &Path,
    data: &Dataset,
    scopes: &[ReportScope],
    aggregates: &[Metric],
    research: Option<&ResearchResult>,
    c: &Config,
) -> Result<()> {
    let mut scopes = scopes.to_vec();
    scopes.sort_by_key(|s| (scope_rank(&s.scope), subset_number(&s.subset_id)));
    let mut extras: BTreeSet<String> = c.report.additional_metrics.iter().cloned().collect();
    for name in CORE_METRICS {
        extras.remove(name);
    }
    let mut names: Vec<String> = CORE_METRICS.iter().map(|s| s.to_string()).collect();
    names.extend(extras);
    let mut rows: BTreeMap<String, Vec<MetricRow>> = BTreeMap::new();
    for scope in &scopes {
        let (first, last) = times(data, &scope.range);
        let trades = scope.result.trades.len();
        let max_time = scope
            .result
            .trades
            .iter()
            .filter(|t| t.exit_reason == ExitReason::MaxHolding)
            .count();
        let mut metrics: BTreeMap<String, Metric> =
            core_metrics(&scope.result.trades, scope.range.clone(), c)
                .into_iter()
                .map(|m| (m.name.clone(), m))
                .collect();
        for name in &names {
            let m = metrics.remove(name).unwrap_or_else(|| {
                extra_metric(
                    name,
                    scope,
                    if scope.scope == "overall" {
                        research
                    } else {
                        None
                    },
                )
            });
            rows.entry(name.clone()).or_default().push((
                scope.scope.clone(),
                scope.subset_id.clone(),
                first.clone(),
                last.clone(),
                trades,
                max_time,
                m,
            ));
        }
    }
    let mut order = names;
    if !aggregates.is_empty() {
        let mut sorted = aggregates.to_vec();
        sorted.sort_by(|a, b| a.name.cmp(&b.name));
        let range = scopes.iter().filter(|s| s.scope == "division").fold(
            None,
            |r: Option<Range<usize>>, s| {
                Some(match r {
                    Some(r) => r.start.min(s.range.start)..r.end.max(s.range.end),
                    None => s.range.clone(),
                })
            },
        );
        let (first, last) = range.map(|r| times(data, &r)).unwrap_or_default();
        for m in sorted {
            order.push(m.name.clone());
            rows.entry(m.name.clone()).or_default().push((
                "division_aggregate".into(),
                "all_divisions".into(),
                first.clone(),
                last.clone(),
                0,
                0,
                m,
            ));
        }
    }
    write_pair(path, |summary, confidence| {
        let mut sw = csv::Writer::from_writer(summary);
        let mut cw = csv::Writer::from_writer(confidence);
        sw.write_record([
            "metric",
            "strategy_id",
            "symbol",
            "timeframe",
            "scope",
            "subset_id",
            "unit",
            "first_candle_time",
            "last_candle_time",
            "value",
        ])?;
        cw.write_record([
            "metric",
            "strategy_id",
            "symbol",
            "timeframe",
            "scope",
            "subset_id",
            "unit",
            "first_candle_time",
            "last_candle_time",
            "closed_trades",
            "max_time_trades",
            "valid_n",
            "estimate",
            "ci90_lower",
            "ci90_upper",
            "ci95_lower",
            "ci95_upper",
            "method",
        ])?;
        for name in &order {
            if let Some(entries) = rows.get(name) {
                for (scope, id, first, last, n, nt, m) in entries {
                    let prefix = [
                        name.as_str(),
                        &c.strategy_id,
                        &data.symbol,
                        &data.timeframe,
                        scope,
                        id,
                        m.unit,
                        first,
                        last,
                    ];
                    let mut record: Vec<String> = prefix.iter().map(|s| s.to_string()).collect();
                    record.push(m.value_string());
                    sw.write_record(&record)?;
                    if let Some((a, b, d, e, method)) = m.ci {
                        let mut record: Vec<String> =
                            prefix.iter().map(|s| s.to_string()).collect();
                        record.extend([
                            n.to_string(),
                            nt.to_string(),
                            m.n.to_string(),
                            fmt(m.value),
                            fmt(a),
                            fmt(b),
                            fmt(d),
                            fmt(e),
                            method.to_string(),
                        ]);
                        cw.write_record(&record)?;
                    }
                }
            }
        }
        sw.flush()?;
        cw.flush()?;
        Ok(())
    })
}

// Stage both files before replacing either destination. Restore previous files
// on a failed rename. Files outside the two reserved names are never removed.
fn write_pair<F>(dir: &Path, write: F) -> Result<()>
where
    F: FnOnce(&mut fs::File, &mut fs::File) -> Result<()>,
{
    fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let tag = format!("{}.{}", std::process::id(), stamp);
    let dest = [
        dir.join("summary.csv"),
        dir.join("confidence_intervals.csv"),
    ];
    let temp: [PathBuf; 2] = [
        dir.join(format!(".summary.{tag}.tmp")),
        dir.join(format!(".confidence.{tag}.tmp")),
    ];
    let backup: [PathBuf; 2] = [
        dir.join(format!(".summary.{tag}.bak")),
        dir.join(format!(".confidence.{tag}.bak")),
    ];
    for p in &dest {
        ensure!(
            !p.exists() || p.is_file(),
            "report destination is not a file: {}",
            p.display()
        );
    }
    let mut created = [false; 2];
    let staged = (|| -> Result<()> {
        let mut a = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp[0])?;
        created[0] = true;
        let mut b = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp[1])?;
        created[1] = true;
        write(&mut a, &mut b)?;
        a.sync_all()?;
        b.sync_all()?;
        Ok(())
    })();
    if let Err(e) = staged {
        for i in 0..2 {
            if created[i] {
                let _ = fs::remove_file(&temp[i]);
            }
        }
        return Err(e).context("stage CSV report pair");
    }
    let mut backed = [false; 2];
    let mut installed = [false; 2];
    let commit = (|| -> Result<()> {
        for i in 0..2 {
            if dest[i].exists() {
                fs::rename(&dest[i], &backup[i])?;
                backed[i] = true;
            }
        }
        for i in 0..2 {
            fs::rename(&temp[i], &dest[i])?;
            installed[i] = true;
        }
        Ok(())
    })();
    if let Err(e) = commit {
        let mut recovery = Vec::new();
        for i in 0..2 {
            if installed[i] {
                if let Err(x) = fs::remove_file(&dest[i]) {
                    recovery.push(x.to_string());
                }
            }
            if backed[i] {
                if let Err(x) = fs::rename(&backup[i], &dest[i]) {
                    recovery.push(format!(
                        "restore {} from {}: {x}",
                        dest[i].display(),
                        backup[i].display()
                    ));
                }
            }
            let _ = fs::remove_file(&temp[i]);
        }
        return Err(e).context(format!(
            "commit CSV report pair; recovery issues: {recovery:?}"
        ));
    }
    for i in 0..2 {
        if backed[i] {
            let _ = fs::remove_file(&backup[i]);
        }
    }
    Ok(())
}

/// Public description of a registered export metric.
#[derive(Clone, Debug)]
pub struct MetricDefinition {
    pub name: String,
    pub unit: &'static str,
    pub has_interval: bool,
}

/// The metric registry, in export order for core metrics and lexical order for extras.
pub fn metric_registry() -> Vec<MetricDefinition> {
    let mut extra: BTreeSet<String> = LEGACY.iter().map(|s| s.to_string()).collect();
    for prefix in PREFIX {
        for field in DIST {
            extra.insert(format!("{prefix}_{field}"));
        }
    }
    for name in CORE_METRICS {
        extra.remove(name);
    }
    CORE_METRICS
        .iter()
        .map(|s| s.to_string())
        .chain(extra)
        .map(|name| {
            let has_interval = CORE_METRICS[..7].contains(&name.as_str())
                || name == "mean_net_pips"
                || name.starts_with("all_mean_")
                || name.starts_with("winning_mean_")
                || name.starts_with("losing_mean_")
                || name.starts_with("max_time_mean_");
            MetricDefinition {
                unit: unit_for(&name),
                name,
                has_interval,
            }
        })
        .collect()
}

/// One metric and its optional 90%/95% intervals for a single scope.
#[derive(Clone, Debug)]
pub struct CompactMetric {
    pub name: String,
    pub unit: &'static str,
    pub value: Option<f64>,
    pub category: Option<String>,
    pub valid_n: usize,
    pub interval: Option<CompactInterval>,
}

#[derive(Clone, Debug)]
pub struct CompactInterval {
    pub lower_90: Option<f64>,
    pub upper_90: Option<f64>,
    pub lower_95: Option<f64>,
    pub upper_95: Option<f64>,
    pub method: &'static str,
}

/// Build metric values for one scope. Research-wide fields are available only
/// when a ResearchResult is supplied for the overall scope.
pub fn build_scope_metrics(
    scope: &ReportScope,
    c: &Config,
    research: Option<&ResearchResult>,
) -> Vec<CompactMetric> {
    let mut metrics = core_metrics(&scope.result.trades, scope.range.clone(), c);
    let mut extras: BTreeSet<_> = c.report.additional_metrics.iter().cloned().collect();
    for name in CORE_METRICS {
        extras.remove(name);
    }
    metrics.extend(
        extras
            .iter()
            .map(|name| extra_metric(name, scope, research)),
    );
    metrics
        .into_iter()
        .map(|m| CompactMetric {
            name: m.name,
            unit: m.unit,
            value: m.value,
            category: m.text,
            valid_n: m.n,
            interval: m.ci.map(|(a, b, d, e, method)| CompactInterval {
                lower_90: a,
                upper_90: b,
                lower_95: d,
                upper_95: e,
                method,
            }),
        })
        .collect()
}
