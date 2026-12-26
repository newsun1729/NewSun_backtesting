use crate::{
    config::*,
    data::Dataset,
    execution::{run_prepared, BacktestResult, Direction, ExitReason, Prepared},
    metrics::{calculate, direction_result, numeric_fields, Metrics},
    partition::{split, Division},
    statistics::{bootstrap, summarize, BootstrapReport, Interval, Summary},
    strategy::SignalEvent,
    Result,
};
use anyhow::ensure;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::Range};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScopeReport {
    pub portfolio: Option<crate::portfolio::PortfolioReport>,
    pub metrics: Metrics,
    pub long_metrics: Metrics,
    pub short_metrics: Metrics,
    pub bootstrap: Vec<BootstrapReport>,
    pub start_index: usize,
    pub end_index_exclusive: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger: Option<BacktestResult>,
}
impl ScopeReport {
    pub fn ci(&self, metric: &str, c: &Config) -> Option<&Interval> {
        if c.statistics.screening_ci == ConfidenceMethod::BlockBootstrap {
            self.bootstrap
                .first()?
                .metrics
                .get(metric)
                .map(|m| &m.interval)
        } else if metric == "win_rate" {
            Some(&self.metrics.win_rate_ci)
        } else {
            self.metrics.statistics.get(metric).map(|s| &s.ci)
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub passed: bool,
    pub observed: Option<f64>,
    pub op: Comparison,
    pub threshold: f64,
    pub reason: Option<String>,
}
fn check(name: &str, observed: Option<f64>, op: Comparison, threshold: f64) -> Check {
    let passed = observed.is_some_and(|x| match op {
        Comparison::Gt => x > threshold,
        Comparison::Ge => x >= threshold,
        Comparison::Lt => x < threshold,
        Comparison::Le => x <= threshold,
    });
    Check {
        name: name.into(),
        passed,
        observed,
        op,
        threshold,
        reason: if passed {
            None
        } else if observed.is_none() {
            Some("missing_metric".into())
        } else {
            Some("threshold_not_met".into())
        },
    }
}
fn opt_check(
    checks: &mut Vec<Check>,
    name: &str,
    value: Option<f64>,
    op: Comparison,
    t: Option<f64>,
) {
    if let Some(t) = t {
        checks.push(check(name, value, op, t));
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Consistent,
    NotConsistent,
    InsufficientData,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DivisionReport {
    pub division: Division,
    pub scope: ScopeReport,
    pub boundary_crossing_count: usize,
    pub boundary_censored_count: usize,
    pub eligible: bool,
    pub passed: bool,
    pub checks: Vec<Check>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConsistencyReport {
    pub status: Status,
    pub total_divisions: usize,
    pub eligible_divisions: usize,
    pub passing_divisions: usize,
    pub failing_divisions: usize,
    pub insufficient_divisions: usize,
    pub coverage: Option<f64>,
    pub pass_ratio: Option<f64>,
    pub win_rate: Summary,
    pub expectancy_pips: Summary,
    pub positive_expectancy_ratio: Option<f64>,
    pub recent_mean_expectancy: Option<f64>,
    pub earlier_mean_expectancy: Option<f64>,
    pub overall_checks: Vec<Check>,
    pub stability_checks: Vec<Check>,
    pub failure_reasons: Vec<String>,
    pub score: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScreeningReport {
    pub selected: bool,
    pub checks: Vec<Check>,
    pub any_of_groups: Vec<Vec<Check>>,
    pub failure_reasons: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResearchResult {
    pub strategy_id: String,
    pub strategy_name: String,
    pub symbol: String,
    pub timeframe: String,
    pub config: Config,
    pub overall: ScopeReport,
    pub divisions: Vec<DivisionReport>,
    pub pooled_divisions: ScopeReport,
    pub division_statistics: BTreeMap<String, Summary>,
    pub consistency: ConsistencyReport,
    pub screening: ScreeningReport,
    pub division_kind: String,
    pub dropped_candles: usize,
}
pub fn scope_report(
    r: &BacktestResult,
    timeline: Range<usize>,
    c: &Config,
    retain_ledger: bool,
) -> ScopeReport {
    let confidence = c.statistics.confidence;
    let mut bs = Vec::new();
    if c.statistics.bootstrap_enabled {
        let mut sizes = vec![c.statistics.bootstrap_block_size_bars];
        for &b in &c.statistics.additional_block_sizes {
            if !sizes.contains(&b) {
                sizes.push(b);
            }
        }
        for b in sizes {
            bs.push(bootstrap(&r.trades, timeline.clone(), b, &c.statistics));
        }
    }
    ScopeReport {
        portfolio: r.portfolio.clone(),
        metrics: calculate(r, confidence),
        long_metrics: calculate(&direction_result(r, Direction::Long), confidence),
        short_metrics: calculate(&direction_result(r, Direction::Short), confidence),
        bootstrap: bs,
        start_index: timeline.start,
        end_index_exclusive: timeline.end,
        ledger: retain_ledger.then(|| r.clone()),
    }
}
fn base_checks(r: &ScopeReport, c: &Config) -> Vec<Check> {
    let k = &c.consistency;
    let m = &r.metrics;
    let mut v = Vec::new();
    opt_check(
        &mut v,
        "win_rate",
        m.win_rate,
        Comparison::Gt,
        k.min_win_rate,
    );
    opt_check(
        &mut v,
        "win_rate_ci_lower",
        r.ci("win_rate", c).and_then(|x| x.lower),
        Comparison::Gt,
        k.min_win_rate_ci_lower,
    );
    opt_check(
        &mut v,
        "win_rate_ci_width",
        r.ci("win_rate", c).and_then(|x| x.width()),
        Comparison::Le,
        k.max_win_rate_ci_width,
    );
    opt_check(
        &mut v,
        "mean_net_pips",
        m.mean("net_pips"),
        Comparison::Gt,
        k.min_mean_net_pips,
    );
    opt_check(
        &mut v,
        "net_pips_ci_lower",
        r.ci("net_pips", c).and_then(|x| x.lower),
        Comparison::Gt,
        k.min_net_pips_ci_lower,
    );
    if let Some(threshold) = k.min_profit_factor {
        let mut x = check("profit_factor", m.profit_factor, Comparison::Ge, threshold);
        if k.allow_no_losses && m.profit_factor_status == "no_losses" {
            x.passed = true;
            x.reason = Some("no_losses_explicit_policy".into());
        }
        v.push(x);
    }
    opt_check(
        &mut v,
        "mean_realized_r",
        m.mean("realized_r"),
        Comparison::Gt,
        k.min_mean_realized_r,
    );
    opt_check(
        &mut v,
        "realized_r_ci_lower",
        r.ci("realized_r", c).and_then(|x| x.lower),
        Comparison::Gt,
        k.min_realized_r_ci_lower,
    );
    v
}
fn aggregate_divisions(divs: &[DivisionReport], confidence: f64) -> BTreeMap<String, Summary> {
    let mut vals: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for d in divs {
        for (key, v) in numeric_fields(&d.scope.metrics) {
            let a = vals.entry(key).or_default();
            if let Some(x) = v {
                a.push(x);
            }
        }
    }
    vals.into_iter()
        .map(|(k, v)| (k, summarize(v, confidence)))
        .collect()
}
fn cohort(full: &BacktestResult, d: &Division, signals: &[SignalEvent]) -> BacktestResult {
    let range = d.range();
    BacktestResult {
        portfolio: None,
        trades: full
            .trades
            .iter()
            .filter(|t| range.contains(&t.entry_index))
            .cloned()
            .collect(),
        unresolved: full
            .unresolved
            .iter()
            .filter(|t| range.contains(&t.entry_index))
            .cloned()
            .collect(),
        rejected: full
            .rejected
            .iter()
            .filter(|t| range.contains(&t.decision_index))
            .cloned()
            .collect(),
        signal_count: signals[range.clone()]
            .iter()
            .filter(|s| !s.conflict && s.signal != crate::strategy::Signal::Hold)
            .count(),
        ignored_signals: full
            .ignored_decisions
            .iter()
            .filter(|i| range.contains(i))
            .count(),
        ignored_decisions: full
            .ignored_decisions
            .iter()
            .copied()
            .filter(|i| range.contains(i))
            .collect(),
        conflict_count: signals[range.clone()].iter().filter(|s| s.conflict).count(),
        start: range.start,
        end: range.end,
    }
}
fn pool(parts: &mut BacktestResult, mut item: BacktestResult) {
    let offset = parts.trades.len() + parts.unresolved.len();
    for t in &mut item.trades {
        t.trade_id += offset;
    }
    for u in &mut item.unresolved {
        u.trade_id += offset;
    }
    parts.trades.append(&mut item.trades);
    parts.unresolved.append(&mut item.unresolved);
    parts.rejected.append(&mut item.rejected);
    parts.signal_count += item.signal_count;
    parts.ignored_signals += item.ignored_signals;
    parts.conflict_count += item.conflict_count;
    parts.ignored_decisions.append(&mut item.ignored_decisions);
}
fn evaluate(overall: &ScopeReport, divisions: &[DivisionReport], c: &Config) -> ConsistencyReport {
    let k = &c.consistency;
    let conf = c.statistics.confidence;
    let eligible: Vec<_> = divisions.iter().filter(|d| d.eligible).collect();
    let n = eligible.len();
    let total = divisions.len();
    let passed = eligible.iter().filter(|d| d.passed).count();
    let coverage = (total > 0).then_some(n as f64 / total as f64);
    let pass_ratio = (n > 0).then_some(passed as f64 / n as f64);
    let win = summarize(
        eligible.iter().filter_map(|d| d.scope.metrics.win_rate),
        conf,
    );
    let expectancy = summarize(
        eligible
            .iter()
            .filter_map(|d| d.scope.metrics.mean("net_pips")),
        conf,
    );
    let positive = (expectancy.count > 0).then(|| {
        eligible
            .iter()
            .filter(|d| d.scope.metrics.mean("net_pips").is_some_and(|x| x > 0.0))
            .count() as f64
            / expectancy.count as f64
    });
    // Split chronological eligible sequence into early and recent halves, requiring
    // the actual last division to be eligible when recent deterioration is enabled.
    let mid = n / 2;
    let early = summarize(
        eligible[..mid]
            .iter()
            .filter_map(|d| d.scope.metrics.mean("net_pips")),
        conf,
    )
    .mean;
    let recent = summarize(
        eligible[mid..]
            .iter()
            .filter_map(|d| d.scope.metrics.mean("net_pips")),
        conf,
    )
    .mean;
    let mut overall_checks = base_checks(overall, c);
    overall_checks.push(check(
        "min_total_trades",
        Some(overall.metrics.closed_trades as f64),
        Comparison::Ge,
        k.min_total_trades as f64,
    ));
    opt_check(
        &mut overall_checks,
        "overall_net_pips_ci_lower",
        overall.ci("net_pips", c).and_then(|x| x.lower),
        Comparison::Gt,
        k.overall_min_net_pips_ci_lower,
    );
    opt_check(
        &mut overall_checks,
        "max_realized_pip_drawdown",
        overall.metrics.max_realized_pip_drawdown,
        Comparison::Le,
        k.max_realized_pip_drawdown,
    );
    let mut stability = vec![
        check(
            "eligible_divisions",
            Some(n as f64),
            Comparison::Ge,
            k.min_eligible_divisions as f64,
        ),
        check(
            "coverage",
            coverage,
            Comparison::Ge,
            k.min_eligible_division_ratio,
        ),
        check(
            "pass_ratio",
            pass_ratio,
            Comparison::Ge,
            k.required_pass_ratio,
        ),
    ];
    opt_check(
        &mut stability,
        "win_rate_std",
        win.std,
        Comparison::Le,
        k.max_win_rate_std,
    );
    opt_check(
        &mut stability,
        "worst_win_rate",
        win.min,
        Comparison::Ge,
        k.worst_win_rate_floor,
    );
    let decline = if divisions.last().is_some_and(|d| d.eligible) {
        early.zip(recent).map(|(a, b)| a - b)
    } else {
        None
    };
    opt_check(
        &mut stability,
        "recent_decline_pips",
        decline,
        Comparison::Le,
        k.max_recent_decline_pips,
    );
    let mae_std = summarize(
        eligible
            .iter()
            .filter_map(|d| d.scope.metrics.mean("mae_pips")),
        conf,
    )
    .std;
    let mfe_std = summarize(
        eligible
            .iter()
            .filter_map(|d| d.scope.metrics.mean("mfe_pips")),
        conf,
    )
    .std;
    opt_check(
        &mut stability,
        "mae_mean_std",
        mae_std,
        Comparison::Le,
        k.max_mae_mean_std,
    );
    opt_check(
        &mut stability,
        "mfe_mean_std",
        mfe_std,
        Comparison::Le,
        k.max_mfe_mean_std,
    );
    let enough = n >= k.min_eligible_divisions
        && coverage.is_some_and(|x| x >= k.min_eligible_division_ratio)
        && overall.metrics.closed_trades >= k.min_total_trades;
    let pass = overall_checks.iter().chain(&stability).all(|x| x.passed);
    let status = if !enough {
        Status::InsufficientData
    } else if pass {
        Status::Consistent
    } else {
        Status::NotConsistent
    };
    let score = if k.scoring_enabled && enough {
        pass_ratio
            .zip(win.std)
            .zip(positive)
            .zip(win.min)
            .zip(recent)
            .map(|((((p, s), e), w), r)| {
                30.0 * p
                    + 20.0 * (1.0 - s / 20.0).clamp(0.0, 1.0)
                    + 20.0 * e
                    + 15.0 * w / 100.0
                    + 15.0 * if r > 0.0 { 1.0 } else { 0.0 }
            })
    } else {
        None
    };
    let failure_reasons = overall_checks
        .iter()
        .chain(&stability)
        .filter(|x| !x.passed)
        .map(|x| format!("{}: {}", x.name, x.reason.as_deref().unwrap_or("failed")))
        .collect();
    ConsistencyReport {
        status,
        total_divisions: total,
        eligible_divisions: n,
        passing_divisions: passed,
        failing_divisions: n - passed,
        insufficient_divisions: total - n,
        coverage,
        pass_ratio,
        win_rate: win,
        expectancy_pips: expectancy,
        positive_expectancy_ratio: positive,
        recent_mean_expectancy: recent,
        earlier_mean_expectancy: early,
        overall_checks,
        stability_checks: stability,
        failure_reasons,
        score,
    }
}
fn screening(
    overall: &ScopeReport,
    consistency: &ConsistencyReport,
    c: &Config,
) -> ScreeningReport {
    let mut fields = numeric_fields(&overall.metrics);
    fields.insert(
        "win_rate_ci_lower".into(),
        overall.ci("win_rate", c).and_then(|x| x.lower),
    );
    fields.insert(
        "mean_net_pips_ci_lower".into(),
        overall.ci("net_pips", c).and_then(|x| x.lower),
    );
    fields.insert(
        "realized_r_ci_lower".into(),
        overall.ci("realized_r", c).and_then(|x| x.lower),
    );
    fields.insert("consistency_pass_ratio".into(), consistency.pass_ratio);
    fields.insert("consistency_score".into(), consistency.score);
    fields.insert(
        "eligible_divisions".into(),
        Some(consistency.eligible_divisions as f64),
    );
    fields.insert(
        "passing_divisions".into(),
        Some(consistency.passing_divisions as f64),
    );
    fields.insert("coverage".into(), consistency.coverage);
    fields.insert(
        "positive_expectancy_ratio".into(),
        consistency.positive_expectancy_ratio,
    );
    fields.insert(
        "mean_expectancy_pips".into(),
        consistency.expectancy_pips.mean,
    );
    fields.insert(
        "std_expectancy_pips".into(),
        consistency.expectancy_pips.std,
    );
    if let Some(p) = &overall.portfolio {
        if p.status == "ok" {
            for (key, value) in [
                ("portfolio_initial_capital", p.initial_capital),
                ("portfolio_closed_trade_balance", p.closed_trade_balance),
                ("portfolio_final_marked_equity", p.final_marked_equity),
                ("portfolio_max_marked_drawdown", p.max_marked_drawdown),
                (
                    "portfolio_max_marked_drawdown_pct",
                    p.max_marked_drawdown_pct,
                ),
                ("portfolio_margin_rejections", p.margin_rejections as f64),
                ("portfolio_margin_breach_bars", p.margin_breach_bars as f64),
            ] {
                fields.insert(key.into(), Some(value));
            }
        }
    }
    let rule = |r: &ScreenRule| {
        check(
            &r.metric,
            fields.get(&r.metric).copied().flatten(),
            r.op,
            r.value,
        )
    };
    let mut checks = consistency.overall_checks.clone();
    checks.extend(c.screening.all_of.iter().map(rule));
    let groups: Vec<Vec<_>> = c
        .screening
        .any_of
        .iter()
        .map(|g| g.iter().map(rule).collect())
        .collect();
    let groups_ok = groups.is_empty() || groups.iter().any(|g| g.iter().all(|x| x.passed));
    let mut reasons: Vec<_> = checks
        .iter()
        .filter(|x| !x.passed)
        .map(|x| x.name.clone())
        .collect();
    if !groups_ok {
        reasons.push("no_any_of_group_passed".into());
    }
    if c.consistency.require_consistency && consistency.status != Status::Consistent {
        reasons.push("consistency_not_passed".into());
    }
    ScreeningReport {
        selected: reasons.is_empty(),
        checks,
        any_of_groups: groups,
        failure_reasons: reasons,
    }
}
pub fn run_research(data: &Dataset, signals: &[SignalEvent], c: &Config) -> Result<ResearchResult> {
    c.validate()?;
    ensure!(
        data.pip_size == c.pip_size,
        "dataset and configuration pip sizes differ"
    );
    let prep = Prepared::new(data, c);
    let partitions = split(data, &c.partition)?;
    run_research_prepared(&prep, &c.strategy_id, "external", signals, c, &partitions)
}
fn run_research_prepared(
    prep: &Prepared<'_>,
    strategy_id: &str,
    name: &str,
    signals: &[SignalEvent],
    c: &Config,
    partitions: &[Division],
) -> Result<ResearchResult> {
    let data = prep.data;
    let n = data.candles.len();
    let full = run_prepared(prep, signals, 0..n, c, c.execution.end_of_data)?;
    let overall = scope_report(&full, 0..n, c, true);
    let end = partitions
        .last()
        .map(|d| d.end_index_exclusive)
        .unwrap_or(0);
    let mut pooled = BacktestResult {
        start: 0,
        end,
        ..Default::default()
    };
    let mut divisions = Vec::new();
    for d in partitions.iter().cloned() {
        let r = if c.partition.boundary_policy == BoundaryPolicy::AllowCross {
            cohort(&full, &d, signals)
        } else {
            run_prepared(prep, signals, d.range(), c, c.partition.boundary_policy)?
        };
        let crossings = r
            .trades
            .iter()
            .filter(|t| t.exit_index >= d.end_index_exclusive)
            .count()
            + r.unresolved
                .iter()
                .filter(|t| t.observed_through >= d.end_index_exclusive)
                .count();
        let censored = r
            .unresolved
            .iter()
            .filter(|t| {
                matches!(
                    t.reason,
                    ExitReason::DivisionBoundary | ExitReason::EndOfData
                )
            })
            .count();
        let scope = scope_report(&r, d.range(), c, true);
        let eligible = scope.metrics.closed_trades >= c.consistency.min_trades_per_division;
        let mut checks = base_checks(&scope, c);
        checks.push(check(
            "min_trades_per_division",
            Some(scope.metrics.closed_trades as f64),
            Comparison::Ge,
            c.consistency.min_trades_per_division as f64,
        ));
        let passed = eligible && checks.iter().all(|x| x.passed);
        divisions.push(DivisionReport {
            division: d,
            scope,
            boundary_crossing_count: crossings,
            boundary_censored_count: censored,
            eligible,
            passed,
            checks,
        });
        pool(&mut pooled, r);
    }
    let pooled_divisions = scope_report(&pooled, 0..end, c, true);
    let division_statistics = aggregate_divisions(&divisions, c.statistics.confidence);
    let consistency = evaluate(&overall, &divisions, c);
    let screening = screening(&overall, &consistency, c);
    Ok(ResearchResult {
        strategy_id: strategy_id.into(),
        strategy_name: name.into(),
        symbol: data.symbol.clone(),
        timeframe: data.timeframe.clone(),
        config: c.clone(),
        overall,
        divisions,
        pooled_divisions,
        division_statistics,
        consistency,
        screening,
        division_kind: if c.partition.boundary_policy == BoundaryPolicy::AllowCross {
            "entry_cohort"
        } else {
            "isolated"
        }
        .into(),
        dropped_candles: n - end,
    })
}
