// Copyright the uaid contributors
// SPDX-License-Identifier: Apache-2.0

use askama::Template;
use std::collections::BTreeSet;

#[derive(Template)]
#[template(path = "charts/bars.html")]
pub struct Bars {
    label: String,
    rows: Vec<Bar>,
}

struct Bar {
    name: String,
    link: Option<String>,
    value: String,
    width: String,
}

#[derive(Template)]
#[template(path = "charts/split.html")]
pub struct Split {
    label: String,
    segments: Vec<Segment>,
}

struct Segment {
    name: &'static str,
    value: String,
    share: String,
    bar: Option<(String, String)>,
}

#[derive(Template)]
#[template(path = "charts/lines.html")]
pub struct Lines {
    label: String,
    grid: Vec<(String, String, String)>,
    dates: Vec<(String, &'static str, &'static str)>,
    lines: Vec<Line>,
}

struct Line {
    name: String,
    latest: String,
    date: &'static str,
    points: String,
    end: (String, String),
}

const WIDTH: f64 = 640.0;
const HEIGHT: f64 = 220.0;
const LEFT: f64 = 48.0;
const BOTTOM: f64 = 26.0;
const STEPS: [f64; 10] = [0.001, 0.002, 0.005, 0.01, 0.02, 0.025, 0.05, 0.1, 0.2, 0.25];

pub fn number(value: usize) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

pub fn percent(value: f64) -> String {
    let decimals = if value < 0.1 { 1 } else { 0 };
    format!("{:.decimals$}%", value * 100.0)
}

impl Bars {
    pub fn counts(
        label: impl Into<String>,
        rows: impl IntoIterator<Item = (String, usize, Option<String>)>,
    ) -> Self {
        let rows = rows.into_iter();
        let rows = rows.map(|(name, value, link)| (name, value as f64, link));
        Self::new(label, rows.collect(), |value| number(value as usize))
    }

    pub fn shares(
        label: impl Into<String>,
        rows: impl IntoIterator<Item = (String, f64, Option<String>)>,
    ) -> Self {
        Self::new(label, rows.into_iter().collect(), percent)
    }

    fn new(
        label: impl Into<String>,
        rows: Vec<(String, f64, Option<String>)>,
        format: impl Fn(f64) -> String,
    ) -> Self {
        let top = rows.iter().map(|(_, value, _)| *value).fold(0.0, f64::max);
        let top = if top == 0.0 { 1.0 } else { top };
        let bars = rows.into_iter().map(|(name, value, link)| Bar {
            name,
            link,
            value: format(value),
            width: format!("{:.2}", (value / top * 100.0).max(0.6)),
        });
        Self {
            label: label.into(),
            rows: bars.collect(),
        }
    }
}

impl Split {
    pub fn new(label: impl Into<String>, parts: [(&'static str, usize); 3]) -> Self {
        let total = parts.iter().map(|(_, value)| value).sum::<usize>().max(1) as f64;
        let mut offset = 0.0;
        let segments = parts.map(|(name, value)| {
            let share = value as f64 / total;
            let width = share * 100.0;
            let bar = (width > 0.0).then(|| {
                (
                    format!("{offset:.2}"),
                    format!("{:.2}", (width - 0.5).max(0.3)),
                )
            });
            offset += width;
            Segment {
                name,
                value: number(value),
                share: percent(share),
                bar,
            }
        });
        Self {
            label: label.into(),
            segments: segments.into(),
        }
    }
}

impl Lines {
    pub fn new(
        label: impl Into<String>,
        dates: &'static [String],
        series: &[(&str, &[Option<f32>])],
    ) -> Option<Self> {
        let values = series
            .iter()
            .flat_map(|(_, points)| points.iter().flatten());
        let highest = values.copied().map(f64::from).reduce(f64::max)?;
        let top = STEPS.into_iter().map(|step| step * 4.0);
        let top = top
            .into_iter()
            .find(|top| *top >= highest * 1.05)
            .unwrap_or(1.0);

        let step = (WIDTH - LEFT - 12.0) / dates.len().saturating_sub(1).max(1) as f64;
        let x = |index: usize| LEFT + index as f64 * step;
        let y = |value: f64| (HEIGHT - BOTTOM) * (1.0 - value / top) + 4.0;

        let grid = (0..5).map(|step| {
            let value = top * f64::from(step) / 4.0;
            (
                format!("{:.1}", y(value)),
                format!("{:.1}", y(value) + 4.0),
                percent(value),
            )
        });
        let last = dates.len() - 1;
        let shown = BTreeSet::from([0, dates.len() / 2, last]);
        let shown = shown.into_iter().map(|index| {
            let anchor = match index {
                0 => "start",
                _ if index == last => "end",
                _ => "middle",
            };
            (format!("{:.1}", x(index)), anchor, dates[index].as_str())
        });

        let lines = series.iter().filter_map(|(name, points)| {
            let points = points.iter().enumerate();
            let points: Vec<_> = points
                .filter_map(|(index, value)| Some((index, f64::from((*value)?))))
                .map(|(index, value)| {
                    (
                        format!("{:.1}", x(index)),
                        format!("{:.1}", y(value)),
                        value,
                    )
                })
                .collect();
            let (end_x, end_y, latest) = points.last()?.clone();
            let points: Vec<_> =
                points.iter().map(|(x, y, _)| format!("{x},{y}")).collect();
            Some(Line {
                name: name.to_string(),
                latest: percent(latest),
                date: &dates[last],
                points: points.join(" "),
                end: (end_x, end_y),
            })
        });
        Some(Self {
            label: label.into(),
            grid: grid.collect(),
            dates: shown.collect(),
            lines: lines.collect(),
        })
    }
}
