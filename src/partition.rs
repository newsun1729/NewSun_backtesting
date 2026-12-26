use crate::{
    config::{DayType, PartialDivision, PartitionConfig, PartitionMode},
    data::Dataset,
    Result,
};
use anyhow::{ensure, Context};
use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, ops::Range};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Division {
    pub division_id: usize,
    pub start_index: usize,
    pub end_index_exclusive: usize,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub candle_count: usize,
    pub observed_days: usize,
    pub calendar_start: Option<NaiveDate>,
    pub calendar_end_exclusive: Option<NaiveDate>,
    pub partial_division: bool,
    pub empty: bool,
}
impl Division {
    pub fn range(&self) -> Range<usize> {
        self.start_index..self.end_index_exclusive
    }
}
pub fn split(data: &Dataset, c: &PartitionConfig) -> Result<Vec<Division>> {
    let n = data.candles.len();
    if n == 0 {
        return Ok(vec![]);
    }
    let zone = c
        .timezone
        .parse::<chrono_tz::Tz>()
        .map_err(|_| anyhow::anyhow!("invalid timezone {}", c.timezone))?;
    let dates: Vec<_> = data
        .candles
        .iter()
        .map(|b| b.time.with_timezone(&zone).date_naive())
        .collect();
    ensure!(
        dates.windows(2).all(|w| w[0] <= w[1]),
        "local dates are not monotonic in selected timezone"
    );
    let mut out = Vec::new();
    let mut add = |start: usize,
                   end: usize,
                   partial: bool,
                   calendar_start: Option<NaiveDate>,
                   calendar_end: Option<NaiveDate>| {
        if partial && c.partial_division == PartialDivision::Drop {
            return;
        }
        let empty = start == end;
        out.push(Division {
            division_id: out.len() + 1,
            start_index: start,
            end_index_exclusive: end,
            start_time: (!empty).then(|| data.candles[start].time),
            end_time: (!empty).then(|| data.candles[end - 1].time),
            candle_count: end - start,
            observed_days: dates[start..end].iter().collect::<BTreeSet<_>>().len(),
            partial_division: partial,
            empty,
            calendar_start,
            calendar_end_exclusive: calendar_end,
        });
    };
    match c.mode {
        PartitionMode::EqualDivisions => {
            let k = c.n_divisions;
            ensure!(
                k > 0 && k <= n,
                "n_divisions must be between 1 and candle count"
            );
            for j in 0..k {
                let start = (j as u128 * n as u128 / k as u128) as usize;
                let end = ((j + 1) as u128 * n as u128 / k as u128) as usize;
                add(start, end, false, None, None);
            }
        }
        PartitionMode::Bars => {
            let b = c.bars_per_division;
            ensure!(b > 0, "bars_per_division must be positive");
            let mut start = 0;
            while start < n {
                let end = start.saturating_add(b).min(n);
                add(start, end, end - start < b, None, None);
                start = end;
            }
        }
        PartitionMode::Days => {
            let k = c.days_per_division;
            ensure!(k > 0, "days_per_division must be positive");
            if c.day_type == DayType::CalendarDays {
                let first = dates[0];
                let last = dates[n - 1];
                let mut start_date = first;
                let mut start = 0;
                loop {
                    let end_date = start_date
                        .checked_add_days(Days::new(k as u64))
                        .context("calendar interval overflow")?;
                    let end = start + dates[start..].partition_point(|d| *d < end_date);
                    let partial = (last - start_date).num_days() + 1
                        < i64::try_from(k).context("day interval overflow")?;
                    add(start, end, partial, Some(start_date), Some(end_date));
                    if end_date > last {
                        break;
                    }
                    start = end;
                    start_date = end_date;
                }
            } else {
                let mut start = 0;
                while start < n {
                    let mut end = start + 1;
                    let mut count = 1;
                    while end < n {
                        if dates[end] != dates[end - 1] {
                            if count == k {
                                break;
                            }
                            count += 1;
                        }
                        end += 1;
                    }
                    add(
                        start,
                        end,
                        count < k,
                        Some(dates[start]),
                        dates[end - 1].succ_opt(),
                    );
                    start = end;
                }
            }
        }
    }
    Ok(out)
}
