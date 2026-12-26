# NEWSUN backtesting 0.3

A CPU-only Rust library and CLI for testing **one supplied strategy at a time** on OHLCV candles. The program reads timestamped +1 / -1 / 0 decisions, simulates one position, and exports exactly two metric-first CSV files. It does not generate signals, train models, optimize parameters, connect to a broker, or place orders.

The Cargo project is the recommended way to build. The standalone file in standalone/newsun_backtesting.rs contains the same modules and CLI in one source file and uses the dependencies in Cargo.toml.

## Build

Install stable Rust (1.85 or newer) with rustup. Windows also needs the Visual Studio C++ Build Tools and Windows SDK for the MSVC linker. On Linux install a system C linker (for example build-essential on Debian/Ubuntu). On macOS install the Xcode command-line tools with xcode-select --install.

From the project directory, in PowerShell, Bash or zsh

~~~sh
rustc --version
cargo --version
cargo build --release --locked
cargo test --all-targets --locked
cargo run --release --locked -- --help
~~~

The executable is target/release/newsun_backtesting.exe on Windows and target/release/newsun_backtesting elsewhere. Cargo downloads dependencies on the first build. For an offline build, fetch them first with cargo fetch --locked.

## Quick start

Run these commands from the project root. Paths are relative to the working directory.

~~~sh
cargo run --release --locked -- validate --data fixtures/sample_ohlcv.csv
cargo run --release --locked -- consistency --data fixtures/sample_ohlcv.csv --signals fixtures/sample_signals.csv --config config/fixed_pips.json --output results/D01
cargo run --release --locked -- backtest --data fixtures/sample_ohlcv.csv --signals fixtures/sample_signals.csv --config config/signal_cycle.json --output results/cycle
cargo run --release --locked -- walk-forward --data fixtures/sample_ohlcv.csv --signals fixtures/sample_signals.csv --config config/walk_forward.json --output results/wf
cargo run --release --locked -- default-config --output my_config.json
~~~

On Windows PowerShell, the same commands work on one line each. For a local dataset substitute quoted paths such as "E:\TRADING\data\AUDUSD_M1.csv". Edit strategy_id in the JSON and provide the matching signal file. The ID is a label and is not inferred from the filename. Each run uses one ID. Use distinct output directories to preserve earlier runs.

Commands

- validate --data PATH [--config PATH] checks candles and prints diagnostics. It writes no reports.
- backtest --data PATH --signals PATH --config PATH runs the full dataset.
- consistency uses the same arguments and independently tests the configured divisions as well as the full dataset, except for the explicit allow_cross cohort mode.
- walk-forward uses the same arguments and requires the walk_forward configuration object.
- default-config prints the full template. --output PATH writes that template to the specified file.
- --help and --version print CLI information.

All three simulation commands accept --output PATH, --symbol NAME, --timeframe NAME, --seed INTEGER, --mode stop_target or signal_cycle, and --verbose. Explicit CLI values override the corresponding JSON fields before validation. A mode override must still be compatible with the risk settings. There is no --id flag. A missing or blank strategy_id in a supplied config fails validation. The default-config ID is a placeholder.

## Project layout

~~~text
Cargo.toml, Cargo.lock       build and dependency lock
src/config.rs                typed configuration and validation
src/data.rs                  OHLCV loading, timestamps, ATR
src/strategy.rs              supplied signal parsing
src/execution.rs             causal one-position simulator
src/partition.rs             chronological divisions
src/metrics.rs               trade metrics and exit breakdowns
src/statistics.rs            intervals, summaries, bootstrap
src/research.rs              consistency and screening
src/portfolio.rs             optional fixed-lot accounting
src/validation.rs            walk-forward windows
src/reports.rs               metric registry and two CSV exports
src/main.rs                  CLI
standalone/newsun_backtesting.rs  single-file source snapshot
config/                      default and runnable JSON examples
fixtures/                    synthetic CSV inputs
examples/                    runnable Rust library examples
tests/                       engine, statistics, report and CLI tests
~~~

## Input files

OHLCV requires exactly one column of each name time, open, high, low, close, volume. Extra columns are permitted. Prices must be finite and positive, volume finite and nonnegative, and high/low must enclose open and close. Timestamps must match YYYY-MM-DD HH:MM:SS+00:00. Numeric offsets such as +05:30 are normalized to UTC. Timestamps label candle opens. Duplicate times fail. Sorting is permitted only with allow_sort. The loader detects cadence differences and gaps without filling them. reject_gaps rejects any irregular interval, including market closures.

Signals require time,signal. Accepted values are +1 or 1 for long, -1 for short and 0 for hold. Missing timestamps mean hold. Optional stop (aliases sl, stop_loss), target (aliases tp, take_profit) are absolute prices for custom risk. Optional confidence is metadata in [0,1]. Unknown timestamps and invalid levels fail loading. Identical repeated events collapse. Conflicting events at one time become a conflict and do not enter. Rejected decisions remain accessible in BacktestResult.

A combined file can be passed to both --data and --signals.

~~~csv
time,open,high,low,close,volume,signal,sl,tp
2026-09-10 19:38:00+00:00,0.71658,0.71661,0.71654,0.71654,46,+1,0.71635,0.71695
2026-09-10 19:39:00+00:00,0.71655,0.71661,0.71653,0.71657,58,0,,
2026-09-10 19:40:00+00:00,0.71658,0.71660,0.71652,0.71658,51,-1,0.71678,0.71618
~~~

These levels are illustrative. A next-open fill can differ from the decision close. Custom barriers must be on the correct side of the actual entry or the entry is rejected. Supply decisions using only information available at the decision candle. The engine cannot verify how an external signal was produced.

## Configuration

config/default.json contains the full default template. Every supplied config must explicitly contain strategy_id. Other omitted fields use defaults. Unknown fields are rejected at every config level. Old output.write_csv, output.write_json and output.write_trade_ledger switches are obsolete. Remove them and use output.output_directory. Detailed trades are available from the Rust API.

### Root fields

| Field | Default | Meaning |
|---|---|---|
| strategy_id | strategy_001 in generated template | Required nonblank string, exported verbatim |
| symbol | UNKNOWN | Instrument label |
| timeframe | auto | Positive S/M/H/D/W interval, e.g. M1 or 1M. Auto infers the most frequent interval |
| pip_size | 0.0001 | Positive price change per pip. price_unit_size is an alias. Typical JPY FX uses 0.01 |
| price_unit_label | pips | Nonempty reporting label |
| backtest_mode | stop_target | stop_target or signal_cycle |
| allow_sort | false | Permit chronological sorting |
| reject_gaps | false | Reject irregular candle intervals |
| execution, risk, costs, partition, statistics, consistency, screening, output, report | objects | Nested settings below |
| portfolio | null | Enable fixed-lot accounting with an object |
| walk_forward | null | Set window parameters for walk-forward |

### Execution

| Field | Default | Values and effect |
|---|---|---|
| entry | next_open | next_open executes at the following open; same_close fills at the decision close and can be optimistic |
| intrabar_policy | stop_first | stop_first, target_first or reject_ambiguous when both barriers are touched |
| position_policy | long_short_reversal | long_short_reversal, long_only, short_only, long_short_flat |
| allow_pyramiding | false | Must be false |
| exit_on_opposite_signal | false | Enable opposite exits in stop_target; signal_cycle always exits on an opposite signal |
| end_of_data | censor | censor or force_close |
| win_definition | net_positive | net_positive or tp_before_sl for legacy metrics. Cycle mode requires net_positive. Compact win_rate_pct always uses net P&L |

### Risk

| Field | Default | Values and effect |
|---|---|---|
| method | atr | atr, fixed, percentage, structure, custom, none |
| atr_period | 14 | Positive simple ATR lookback in bars |
| sl_atr, tp_atr | 1.5, 3 | Positive ATR multiples or null |
| stop_loss_pips, take_profit_pips | 10, 20 | Positive fixed distances or null |
| sl_pct, tp_pct | 0.5, 1 | Positive percentages or null; 0.5 means 0.5% |
| structure_lookback | 20 | Positive historical high/low window |
| structure_reward_multiple | 2 | Positive reward/risk multiple or null |
| min_planned_rr | null | Optional positive minimum planned reward/risk |
| rr_after_costs | false | Apply round-trip costs to the planned ratio calculation |
| max_holding_bars | 100 | Positive candle count or null to disable |

Only parameters for the selected method are used. ATR and structure use historical information through the decision candle. Custom uses absolute signal levels. A stop_target strategy needs at least one possible exit. In signal_cycle mode barriers and the time limit are ignored and min_planned_rr must be null. Stops may be absent for one-sided plans, in which case R is undefined.

### Costs

costs.model defaults to fixed_round_trip. zero charges nothing. fixed_round_trip uses cost_pips (default 0). components sums entry_commission_pips, exit_commission_pips, spread_pips, entry_slippage_pips and exit_slippage_pips once per completed trade. All default to 0 and must be finite and nonnegative. CostConfig::entry_cost_pips and round_trip expose the conversion.

### Partitions

| Field | Default | Values and effect |
|---|---|---|
| mode | equal_divisions | equal_divisions, days, bars |
| n_divisions | 5 | Positive number of chronological equal-bar divisions |
| days_per_division | 7 | Positive number of days |
| bars_per_division | 3000 | Positive number of candles |
| day_type | calendar_days | calendar_days or observed_trading_days |
| timezone | UTC | IANA timezone used for day boundaries |
| partial_division | keep | keep or drop the final incomplete window |
| boundary_policy | censor | censor, force_close or allow_cross |

Equal divisions use integer index boundaries. Calendar windows begin on the first local date and can include empty windows. Observed trading days count dates with candles. Bars count rows. Dropping a partial division leaves the full run intact. Censor and force_close start each division flat. Allow_cross assigns trades from the full run to their entry division, including exits after the division ends. It is an entry-cohort analysis. Division trade totals can differ from the independent full run.

### Statistics

| Field | Default | Values and effect |
|---|---|---|
| confidence | 0.95 | Internal confidence level in (0,1); exports always use 90% and 95% |
| win_rate_ci, mean_ci | wilson, student_t | Only these values are supported |
| bootstrap_enabled | false | Compute bootstrap diagnostics; required for bootstrap reporting or screening |
| bootstrap_repetitions | 5000 | At least 100 when enabled |
| bootstrap_block_size_bars | 500 | Positive primary block length |
| additional_block_sizes | [] | Additional positive lengths for API sensitivity reports |
| min_bootstrap_blocks | 5 | At least 2 historical blocks |
| min_valid_replicate_ratio | 0.9 | Required fraction of valid bootstrap replicates in (0,1] |
| seed | 42 | Reproducible random seed |
| screening_ci | analytic | analytic or block_bootstrap |

### Consistency and screening

Consistency thresholds are nullable where the template uses null. A null threshold disables that check. Missing observations fail an enabled check.

| consistency field | Default | Comparison |
|---|---|---|
| min_total_trades | 150 | Overall closed trades >= threshold |
| min_trades_per_division | 30 | Division eligibility >= threshold |
| min_eligible_divisions | 3 | Eligible count >= threshold, minimum 2 |
| min_eligible_division_ratio | 0.8 | Eligible / all divisions >= threshold |
| min_win_rate | 60 | Legacy win percentage > threshold |
| min_win_rate_ci_lower | 55 | Lower confidence bound > threshold |
| max_win_rate_ci_width | null | Interval width <= threshold |
| min_mean_net_pips | 0 | Mean net pips > threshold |
| min_net_pips_ci_lower | 0 | Lower mean net pips bound > threshold |
| overall_min_net_pips_ci_lower | 0 | Overall lower bound > threshold |
| min_profit_factor | 1.2 | Profit factor >= threshold |
| allow_no_losses | false | Permit positive profit factor with no losses when enabled |
| min_mean_realized_r, min_realized_r_ci_lower | null, null | Mean or lower bound > threshold; unavailable in signal_cycle |
| max_win_rate_std | 7.5 | Sample std of eligible division win percentages <= threshold |
| worst_win_rate_floor | 50 | Minimum eligible win percentage >= threshold |
| max_recent_decline_pips | null | Early minus recent eligible mean expectancy <= threshold; requires last division eligible |
| max_mae_mean_std, max_mfe_mean_std | null, null | Sample std across eligible division means <= threshold |
| required_pass_ratio | 0.8 | Passing / eligible divisions >= threshold |
| max_realized_pip_drawdown | null | Overall realized drawdown <= threshold |
| require_consistency | true | Require consistent status for screening selection |
| scoring_enabled | false | Compute optional heuristic score when sufficient data exist |

An eligible division passes its base checks when all enabled rate, CI, expectancy, profit-factor and R checks pass. Overall consistency additionally checks overall thresholds, coverage, pass ratio and stability. Insufficient eligibility or total trades yields insufficient_data. The API exposes individual checks and reasons. The legacy win definition controls consistency rate checks. Ratios use 0–1 and rate thresholds use 0–100.

screening.all_of is an array of numeric rules, all required. screening.any_of is an array of nonempty rule arrays, at least one entire group required when present. Each rule has metric, op (gt, ge, lt, le) and finite value. Missing values fail. Example {"metric":"closed_trades","op":"ge","value":30}. Built-in consistency overall checks also participate in selection. Numeric keys include metrics::numeric_fields and consistency_pass_ratio, consistency_score and realized_r_ci_lower. The configured screening CI method is used for CI checks.

### Optional portfolio, reports and walk-forward

portfolio is null or an object. Defaults for its fields are shown by the Rust PortfolioConfig default and the example config/portfolio.json. initial_capital is account currency, position_size_lots times contract_size gives units, quote_to_account is a fixed conversion, leverage is positive, max_simultaneous_positions must be 1, and record_equity_curve controls API-only marks. Entry is rejected when margin is insufficient. Equity is marked at closes. Margin breaches are counted without inventing broker liquidations. Ambiguous paths invalidate the account; affected exported portfolio values are blank. No extra file is produced.

output.output_directory defaults to results. report.ci_method is analytic or block_bootstrap. report.additional_metrics defaults to [] and accepts registered names. report.include_directional and report.include_division_statistics default to false. The latter adds unweighted division summaries. See the metric registry below.

walk_forward is null or an object with mode fixed, rolling or expanding, training_bars, validation_bars, test_bars, step_bars and purge_bars. Training must exceed purge, test must be positive, and step must be at least test length. Fixed produces one fold. Rolling advances a fixed training window. Expanding retains the first training index. Purge removes the end of the nominal training window from fitted_training metadata. Validation and test are contiguous after the nominal training window. Only complete folds are used. No fitting occurs and the engine cannot establish whether supplied signals were trained causally. Validation can be zero. Window ranges and fold IDs are available in Fold.

## Execution model

At each candle the engine handles an opening gap on an existing position, executes an eligible prior-close signal at the open, models the intrabar path, checks the holding limit after barriers, and processes close decisions. same_close entries cannot use earlier wicks. Repeated same-side signals are ignored. In stop_target, opposite signals are ignored unless exit_on_opposite_signal is enabled. In cycle mode an opposite signal closes the position. long_short_reversal may open the opposite side at the same execution; long_short_flat closes without reversing. Long-only and short-only permit entries only in their direction.

Opening stop gaps fill at the open. Target gaps fill at the target under the conservative rule. OHLC cannot reveal the actual path when both barriers are touched. stop_first and target_first select a modeled path. reject_ambiguous makes the position unresolved and clears it; subsequent signals can enter. Unresolved and rejected trades are excluded from closed-trade statistics. Forced closes are included. MAE and MFE use the modeled visits through exit. Costs are subtracted once from gross pips.

Holding bars are exit_index - entry_index + 1 for open entries and exit_index - entry_index for close entries. An open entry stopped in the same candle has one holding bar; a close entry exiting at the next candle has one. This is a candle convention, not elapsed time. Weekends and gaps do not add bars.

## CSV output

Report commands write summary.csv and confidence_intervals.csv only. Existing files with those names are staged and replaced, with rollback attempted on failure. Unrelated files are preserved. The pair is not an atomic filesystem transaction across a machine crash. Empty numeric fields mean undefined. Counts are integers and other values are serialized to six decimals.

~~~csv
metric,strategy_id,symbol,timeframe,scope,subset_id,unit,first_candle_time,last_candle_time,value
~~~

~~~csv
metric,strategy_id,symbol,timeframe,scope,subset_id,unit,first_candle_time,last_candle_time,closed_trades,max_time_trades,valid_n,estimate,ci90_lower,ci90_upper,ci95_lower,ci95_upper,method
~~~

Illustrative summary ordering, with abbreviated timestamps

~~~csv
metric,strategy_id,symbol,timeframe,scope,subset_id,unit,first_candle_time,last_candle_time,value
win_rate_pct,D01_Fixed,AUDUSD,M1,overall,overall,percent,2026-09-10T00:00:00Z,2026-09-11T00:00:00Z,60.000000
win_rate_pct,D01_Fixed,AUDUSD,M1,division,1,percent,2026-09-10T00:00:00Z,2026-09-10T12:00:00Z,50.000000
win_rate_pct,D01_Fixed,AUDUSD,M1,division,2,percent,2026-09-10T12:01:00Z,2026-09-11T00:00:00Z,70.000000
loss_rate_pct,D01_Fixed,AUDUSD,M1,overall,overall,percent,2026-09-10T00:00:00Z,2026-09-11T00:00:00Z,40.000000
~~~

Rows are metric-major. Overall comes first, then numeric division IDs. Directional scopes overall_long, overall_short, division_long, division_short follow their respective base scopes by rank. Aggregate scope is division_aggregate/all_divisions. Walk-forward uses walk_forward_validation and walk_forward_test with numeric fold IDs. Times are inclusive UTC candle opening labels. Empty windows have blank times. Zero-trade divisions remain present. Optional metrics follow the core metrics in lexical order. Aggregate metric names are prefixed division_mean_, division_std_, division_min_, division_max_, division_median_, division_range_ or division_valid_count_. These are unweighted statistics across valid division values.

### Core metric order and formulas

1. win_rate_pct, loss_rate_pct, breakeven_rate_pct, max_time_rate_pct, max_time_win_pct, max_time_loss_pct, max_time_breakeven_pct
2. trades, profitable_trades, losing_trades, breakeven_trades, max_time_trades, max_time_profitable_trades, max_time_losing_trades, max_time_breakeven_trades
3. total_net_pips, mean_net_pips
4. all_mean_mae_pips, all_mean_mfe_pips, all_mean_holding_bars
5. winning_mean_mae_pips, winning_mean_mfe_pips, winning_mean_holding_bars
6. losing_mean_mae_pips, losing_mean_mfe_pips, losing_mean_holding_bars
7. max_time_mean_mae_pips, max_time_mean_mfe_pips, max_time_mean_holding_bars

Gross pips = direction sign × (exit - entry) / pip_size. Net pips = gross minus round-trip cost. Wins have net > 0, losses net < 0, breakevens net == 0. Max-time trades have exit reason max_holding and overlap the three outcome groups. Overall outcome and max-time rates divide by all closed trades. Conditional max-time rates divide by max-time trades. Rates are multiplied by 100. Group means are arithmetic means of finite per-trade observations. MAE is the nonnegative adverse distance from entry, MFE the nonnegative favorable distance. Counts use trades, rate units percent, distances pips and holding duration bars. Total net is zero for an empty scope. Rates and means with no observations are blank.

The confidence file includes seven rates and thirteen means. valid_n is the rate denominator or number of finite observations. Wilson intervals use the two-sided normal quantile, center (p + z²/2n)/(1 + z²/n), and half-width z sqrt(p(1-p)/n + z²/4n²)/(1 + z²/n), clipped to [0,1] and scaled to percent. Student t intervals are mean ± t × sample_std / sqrt(n), using n-1 degrees of freedom. A single observation has a mean with blank bounds. No observations have blank estimates and bounds.

Analytic intervals are marginal and assume independent observations. They do not correct for serial dependence or multiple comparisons. A mean confidence interval does not describe the fraction of individual trades inside the interval. Moving-block bootstrap resamples contiguous entry-bar blocks, retaining empty bars and recalculating conditional denominators. The primary block length supplies exported bounds. Insufficient historical blocks or valid replicates leave bounds blank. Its method is moving_block_bootstrap. Block length selection and regime changes affect inference.

### Optional metric registry

Use report.additional_metrics to add rows. The Rust metric_registry() returns the registered names, units and interval eligibility. Unknown and duplicate names fail validation. Optional fields without an exported interval are summary-only.

- Counts in trades include closed_trades, long_trades, short_trades, wins, losses, breakevens, tp, sl, timeout, opposite_signal, forced_exits, ambiguous_trades, unresolved, rejected, signal_count, ignored_signals, conflict_count, tp_achieved_trades, sl_exit_trades, max_holding_trades, timeout_profitable_trades, timeout_losing_trades and timeout_breakeven_trades. TP and SL include gap exits.
- win_rate uses the configured legacy definition. net_positive_rate and loss_rate use net outcomes. win_rate_ci_lower, win_rate_ci_upper and win_rate_ci_width are internal confidence-level bounds in percent.
- profit_factor = gross_profit_pips / gross_loss_pips. payoff_ratio = mean winning net / absolute mean losing net. Undefined ratios are blank. gross_profit_pips and gross_loss_pips sum positive and absolute negative net outcomes. total_net_pips, timeout_net_pips and max_realized_pip_drawdown are in pips.
- Distribution names combine mean_, std_, median_, min_, max_, p75_, p90_, p95_, ci_lower_ or ci_upper_ with gross_pips, net_pips, winning_pips, losing_pips, mae_pips, mfe_pips, realized_r, planned_rr, holding_bars or initial_risk_pips. Losing pips are absolute loss magnitudes. R and RR are dimensionless. Missing stops make R unavailable. ci_lower_ and ci_upper_ are legacy bounds at statistics.confidence. These optional scalar summaries do not get another interval.
- consistency_status and screening_selected are categories. consistency_pass_ratio, consistency_score, coverage and positive_expectancy_ratio describe the whole consistency run. eligible_divisions and passing_divisions are counts. mean_expectancy_pips and std_expectancy_pips summarize division expectancy. These research-wide values are populated for the overall consistency scope.
- portfolio_initial_capital, portfolio_closed_trade_balance, portfolio_final_marked_equity and portfolio_max_marked_drawdown use account currency. portfolio_max_marked_drawdown_pct is percent. portfolio_margin_rejections and portfolio_margin_breach_bars count events and bars. portfolio_status is categorical. Disabled or invalid account values are blank.

Directional metrics use the corresponding side's closed trades. Signal-level diagnostics and portfolio values are not assigned to directional scopes. Division aggregate mean intervals are descriptive Student t intervals across valid division values, labeled division_student_t. Other aggregate statistics are summary-only.

## Examples and API

config/fixed_pips.json uses 2-pip SL, 4-pip TP and a 10-bar timeout. custom_levels.json expects absolute SL/TP columns. signal_cycle.json closes on opposite signals. Other configs demonstrate ATR, percentage, structure, day/bar partitions, component costs, bootstrap and screening, portfolio and walk-forward. Each file has its own ID. The synthetic fixtures are for software testing and do not establish profitability.

~~~sh
cargo run --release --locked --example library
cargo run --release --locked --example backtest
cargo run --release --locked --example walk_forward
cargo doc --no-deps --open
~~~

The examples load Config, Dataset and load_signals, then call run_research, run_backtest or walk_forward and the corresponding CSV writer. The Rust API returns anyhow::Result for fallible operations. Borrowed datasets and aligned signal slices avoid ownership transfer. Ranges are half-open candle indices. Signal slices must have exactly one element per candle. Prepared::new caches ATR for a dataset and period; run_prepared checks compatibility.

Public modules and principal calls

- config::Config::from_json(path), Config::validate(), Config::default(). Nested types ExecutionConfig, RiskConfig, CostConfig, PartitionConfig, StatisticsConfig, ConsistencyConfig, ScreeningConfig, ScreenRule, PortfolioConfig, OutputConfig and ReportConfig expose the fields above. All enum choices are listed in the configuration reference. CostConfig::entry_cost_pips() and round_trip() return f64.
- data::Dataset::from_csv(path, &Config), Dataset::from_candles(Vec<Candle>, &Config), Candle::validate(), parse_time(&str), timeframe_seconds(&str), simple_atr(&[Candle], usize). Diagnostics contains sorting, cadence and gap information.
- strategy::Signal, Signal::code(), SignalEvent and load_signals(path, &Dataset) -> Result<Vec<SignalEvent>>. StrategySpec::External and its load method are compatibility wrappers for a supplied file.
- execution::Direction::sign(), Phase, ExitReason, Trade, Unresolved, Rejected and BacktestResult. run_backtest(&Dataset, &[SignalEvent], Range<usize>, &Config, BoundaryPolicy) returns a BacktestResult. Prepared::new(&Dataset, &Config) and run_prepared(&Prepared, &[SignalEvent], Range<usize>, &Config, BoundaryPolicy) reuse ATR.
- partition::split(&Dataset, &PartitionConfig) -> Result<Vec<Division>>, Division::range() returns the index range.
- metrics::calculate(&BacktestResult, f64) -> Metrics, Metrics::mean(&str), direction_result(&BacktestResult, Direction), numeric_fields(&Metrics). Metrics includes ExitBreakdown and distribution summaries.
- statistics::Interval::missing, Interval::new, Interval::width, Moments::push, Moments::mean, Moments::std, Summary, quantile(&[f64], f64), normal_z(f64), wilson(usize, usize, f64), summarize(values, confidence), bootstrap(trades, timeline, block, &StatisticsConfig). BootstrapReport and BootstrapMetric expose valid replicate counts and intervals.
- research::scope_report(&BacktestResult, Range<usize>, &Config, bool), run_research(&Dataset, &[SignalEvent], &Config) -> Result<ResearchResult>. ScopeReport::ci returns a configured interval. DivisionReport, ConsistencyReport, ScreeningReport, Check and Status expose diagnostics. Set retain_ledger to true for report writing.
- portfolio::PortfolioReport and EquityPoint expose optional account results. validation::walk_forward(&Dataset, &Config, &WalkForwardConfig, &[SignalEvent]) returns Vec<Fold>. WindowMode controls the training window.
- reports::metric_registry(), known_metric(&str), build_scope_metrics(&ReportScope, &Config, Option<&ResearchResult>) expose compact metric definitions and values. ReportScope::from_result constructs a scope. write_backtest(path, data, result, config), write_research(path, data, result, config), write_folds(path, data, folds, config) write the two CSVs.

Public struct fields and exact signatures are available in generated rustdoc and the source. The old multi-strategy batch API and automatic JSON/trade exports were removed. Run once per strategy and use separate directories.

## Troubleshooting

- Timestamp errors: use a space between date and time and a numeric offset. Convert timestamps to the required format before loading.
- No entries: check signal values, alignment, position policy, next-open availability, warm-up history and rejected plans.
- Invalid SL/TP: check absolute prices against the actual fill. An entry after the last candle cannot fill.
- No timeouts: a barrier or opposite exit can occur first. In signal_cycle the time limit is ignored.
- Blank intervals: empty groups, fewer than two mean observations, or insufficient bootstrap blocks/replicates can produce blanks.
- Windows linker errors: install the C++ Build Tools and Windows SDK, then use the MSVC Rust toolchain.
- For detailed rejected and unresolved reasons, inspect BacktestResult through the library.

## Verification

The source includes synthetic engine, numeric, report and CLI tests. Run cargo test --all-targets --locked, cargo fmt --all -- --check and cargo clippy --all-targets --locked -- -D warnings. Build with cargo build --release --locked. Platform-specific Windows and macOS builds require verification on those platforms.

## Single-file build

The same implementation is included as standalone/newsun_backtesting.rs. Within this project run

~~~sh
cargo run --release --locked --bin newsun_backtesting_single_file -- consistency --data fixtures/sample_ohlcv.csv --signals fixtures/sample_signals.csv --config config/fixed_pips.json --output results/single
~~~

To use the file in a new Cargo project, copy it to src/main.rs and copy the [dependencies] section from the supplied Cargo.toml. The source requires those crates. The multi-module project is the editable source of truth. If you change modules, regenerate the single-file snapshot before distributing it.

## Verified example output

The following rows are taken from the included synthetic fixed-pips consistency run. Rows between the shown excerpts are omitted.

~~~csv
metric,strategy_id,symbol,timeframe,scope,subset_id,unit,first_candle_time,last_candle_time,closed_trades,max_time_trades,valid_n,estimate,ci90_lower,ci90_upper,ci95_lower,ci95_upper,method
win_rate_pct,D01_Fixed,AUDUSD,M1,overall,overall,percent,2026-09-10T08:00:00Z,2026-09-21T16:19:00Z,224,1,224,41.071429,35.802539,46.553428,34.832198,47.611735,Wilson
win_rate_pct,D01_Fixed,AUDUSD,M1,division,1,percent,2026-09-10T08:00:00Z,2026-09-11T12:59:00Z,45,0,45,40.000000,28.886646,52.247622,27.024887,54.548145,Wilson
~~~

PortfolioConfig defaults when the portfolio object is present are initial_capital 10000, position_size_lots 0.1, contract_size 100000, quote_to_account 1, leverage 30, max_simultaneous_positions 1 and record_equity_curve false. All numeric values must be positive. Walk-forward has no default window lengths and requires all six fields when enabled.

Verification on Linux used cargo fmt --all -- --check, cargo clippy --all-targets --locked -- -D warnings and cargo test --all-targets --locked. The 49 tests passed. The validate, consistency, backtest and walk-forward examples ran successfully. The single-file and modular builds produced byte-identical CSVs for the fixed-pips example. Windows and macOS were not tested.
