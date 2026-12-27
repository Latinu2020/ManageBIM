//! Model health: a score from 0 to 100 for every model (every discipline is a file), built from the quality checks
//! that need no rules (missing level, name, classification, material or geometry, degenerate geometry, duplicates,
//! duplicated GUIDs), with a grade A - E, and the trend between the versions of the model: a snapshot is kept in the
//! project every time the model is sent again, so the report can say "82 -> 91, 140 fewer elements without a level".
//! The Dashboard and its PDF / Word report carry the same figures.

use crate::model::Model;
use serde::{Deserialize, Serialize};

/// one quality check of one model
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CheckRow {
    pub name: String,
    pub about: String,
    pub checked: usize,
    pub failed: usize,
}

impl CheckRow {
    /// the share of the checked elements that fail, 0..=1 (0 when nothing was checked)
    pub fn rate(&self) -> f64 {
        if self.checked == 0 {
            0.0
        } else {
            (self.failed as f64 / self.checked as f64).clamp(0.0, 1.0)
        }
    }
}

/// the health of one model
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HealthRow {
    pub model: String,
    pub slot: usize,
    pub elements: usize,
    pub checks: Vec<CheckRow>,
    pub score: u32,
}

impl HealthRow {
    pub fn grade(&self) -> &'static str {
        grade(self.score)
    }
    /// the check with the most failing elements ("Without level: 140"), for the one-line summary
    pub fn worst(&self) -> Option<&CheckRow> {
        self.checks
            .iter()
            .filter(|c| c.failed > 0)
            .max_by(|a, b| (a.rate() * weight(&a.name)).total_cmp(&(b.rate() * weight(&b.name))))
    }
}

/// How much each check counts in the score (they add up to 100). A level or a GUID missing hurts more than a missing
/// classification, which most models do not carry at all.
pub fn weight(check: &str) -> f64 {
    match check {
        "Without level" => 20.0,
        "Duplicate GUID" => 15.0,
        "Without geometry" => 15.0,
        "Without name" => 12.0,
        "Duplicates" => 12.0,
        "Without material" => 10.0,
        "Without classification" => 10.0,
        "Degenerate geometry" => 6.0,
        _ => 5.0,
    }
}

/// 0..=100: 100 minus the weighted share of failing elements; the checks that checked nothing leave their weight out.
pub fn score(checks: &[CheckRow]) -> u32 {
    let (mut lost, mut total) = (0.0, 0.0);
    for c in checks.iter().filter(|c| c.checked > 0) {
        let w = weight(&c.name);
        lost += w * c.rate();
        total += w;
    }
    if total == 0.0 {
        100
    } else {
        (100.0 * (1.0 - lost / total)).round().clamp(0.0, 100.0) as u32
    }
}

pub fn grade(score: u32) -> &'static str {
    match score {
        90..=100 => "A",
        80..=89 => "B",
        65..=79 => "C",
        50..=64 => "D",
        _ => "E",
    }
}

/// The health of the project in one line: its score, the weakest model and the score of that model.
pub type Overview = (u32, String, u32);

/// The health of every model (point clouds have no elements to check and are left out).
pub fn compute(models: &[(usize, &Model)]) -> Vec<HealthRow> {
    compute_with(models, &[])
}

/// The same, plus the project's own rules (Model Checker / IDS): each rule is a check, weight 5 by default, so a
/// model that does not meet the project's requirements loses points.
pub fn compute_with(models: &[(usize, &Model)], rules: &[crate::check::Rule]) -> Vec<HealthRow> {
    models
        .iter()
        .filter(|(_, m)| m.cloud.is_none() && !m.elements.is_empty())
        .map(|(slot, m)| {
            let mut checks: Vec<CheckRow> = crate::check::quick_checks(&[(*slot, m)])
                .into_iter()
                .map(|q| CheckRow {
                    name: q.name.to_string(),
                    about: q.about.to_string(),
                    checked: q.result.checked,
                    failed: q.result.failed.len(),
                })
                .collect();
            for r in rules.iter().filter(|r| r.enabled) {
                if let Some(q) = crate::check::run(std::slice::from_ref(r), &[(*slot, m)]).first() {
                    checks.push(CheckRow {
                        name: format!("Rule: {}", r.name),
                        about: if r.description.is_empty() { "The project's own requirement (Model Checker)".into() } else { r.description.clone() },
                        checked: q.checked,
                        failed: q.failed.len(),
                    });
                }
            }
            HealthRow {
                model: m.name.clone(),
                slot: *slot,
                elements: m.elements.len(),
                score: score(&checks),
                checks,
            }
        })
        .collect()
}

/// the score of the whole project: the models, each by its number of elements
pub fn project_score(rows: &[HealthRow]) -> Option<u32> {
    let n: usize = rows.iter().map(|r| r.elements).sum();
    (n > 0).then(|| {
        (rows
            .iter()
            .map(|r| r.score as f64 * r.elements as f64)
            .sum::<f64>()
            / n as f64)
            .round() as u32
    })
}

// ---------------------------------------------------------------- the history: one snapshot per version

/// one model in a snapshot: the score and the failing elements of every check
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SnapRow {
    pub model: String,
    pub elements: usize,
    pub score: u32,
    /// (check, checked, failed)
    pub checks: Vec<(String, usize, usize)>,
}

/// the health of the project at one moment (a new version of a model, or "Save snapshot")
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct HealthSnapshot {
    /// ISO date and time
    pub date: String,
    pub label: String,
    pub rows: Vec<SnapRow>,
}

impl HealthSnapshot {
    pub fn new(rows: &[HealthRow], label: &str, date: &str) -> HealthSnapshot {
        HealthSnapshot {
            date: date.to_string(),
            label: label.to_string(),
            rows: rows
                .iter()
                .map(|r| SnapRow {
                    model: r.model.clone(),
                    elements: r.elements,
                    score: r.score,
                    checks: r
                        .checks
                        .iter()
                        .map(|c| (c.name.clone(), c.checked, c.failed))
                        .collect(),
                })
                .collect(),
        }
    }

    pub fn row(&self, model: &str) -> Option<&SnapRow> {
        self.rows.iter().find(|r| r.model == model)
    }

    /// the project score of this snapshot
    pub fn project_score(&self) -> Option<u32> {
        let n: usize = self.rows.iter().map(|r| r.elements).sum();
        (n > 0).then(|| {
            (self
                .rows
                .iter()
                .map(|r| r.score as f64 * r.elements as f64)
                .sum::<f64>()
                / n as f64)
                .round() as u32
        })
    }

    /// the same health as these rows? (a snapshot of an unchanged model is not worth keeping)
    pub fn same_as(&self, rows: &[HealthRow]) -> bool {
        *self == HealthSnapshot::new(rows, &self.label, &self.date)
    }
}

/// The last snapshot that has the model: what the trend compares with.
pub fn last_row<'a>(history: &'a [HealthSnapshot], model: &str) -> Option<&'a SnapRow> {
    history.iter().rev().find_map(|s| s.row(model))
}

/// What changed in a model since a snapshot: the score and, per check, the failing elements (negative = fixed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trend {
    pub score: i32,
    pub failed: Vec<(String, i64)>,
}

pub fn trend(now: &HealthRow, before: &SnapRow) -> Trend {
    Trend {
        score: now.score as i32 - before.score as i32,
        failed: now
            .checks
            .iter()
            .map(|c| {
                let was = before
                    .checks
                    .iter()
                    .find(|b| b.0 == c.name)
                    .map(|b| b.2)
                    .unwrap_or(0);
                (c.name.clone(), c.failed as i64 - was as i64)
            })
            .collect(),
    }
}

/// "+9 points, 140 fewer elements without a level" - the sentence for the report
pub fn trend_text(t: &Trend) -> String {
    let mut parts: Vec<String> = Vec::new();
    parts.push(format!("{:+} points", t.score));
    let mut ch: Vec<&(String, i64)> = t.failed.iter().filter(|c| c.1 != 0).collect();
    ch.sort_by_key(|c| std::cmp::Reverse(c.1.abs()));
    for (name, d) in ch.into_iter().take(2) {
        let what = name.to_lowercase();
        parts.push(if *d < 0 {
            format!("{} fewer: {what}", -d)
        } else {
            format!("{d} more: {what}")
        });
    }
    parts.join(", ")
}

// ---------------------------------------------------------------- the explanation and the Excel report

/// How the score is built, in words (the window and the workbook print it)
pub fn method() -> Vec<String> {
    vec![
        "Every model (discipline file) is checked element by element with the quality checks that need no rules.".into(),
        "Score = 100 minus the weighted share of failing elements: for every check, failing / checked elements x its weight; the weights add up to 100. A check that found nothing to check leaves its weight out.".into(),
        "Weights: without level 20, duplicate GUID 15, without geometry 15, without name 12, duplicates 12, without material 10, without classification 10, degenerate geometry 6.".into(),
        "Grade: A 90-100, B 80-89, C 65-79, D 50-64, E below 50. The project score weighs every model by its number of elements.".into(),
        "A snapshot of the score and of every check is kept in the project file each time a model is reloaded with a new version, or with Save snapshot; the trend compares a model with its last snapshot.".into(),
    ]
}

/// The workbook: the models, the checks of every model, the history and the method.
pub fn xlsx(rows: &[HealthRow], history: &[HealthSnapshot], project: &str) -> Vec<u8> {
    use crate::qto::{Cell, Sheet};
    let s = |t: &str| Cell::S(t.to_string());
    let n = |v: f64| Cell::N(v);
    let proj = project_score(rows);
    let mut models: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            let t = last_row(history, &r.model)
                .map(|b| trend_text(&trend(r, b)))
                .unwrap_or_else(|| "no snapshot yet".into());
            vec![
                s(&r.model),
                n(r.elements as f64),
                n(r.score as f64),
                s(r.grade()),
                s(&r.worst()
                    .map(|w| format!("{}: {} of {}", w.name, w.failed, w.checked))
                    .unwrap_or_else(|| "no findings".into())),
                s(&t),
            ]
        })
        .collect();
    if let Some(p) = proj {
        models.push(vec![
            s("PROJECT"),
            n(rows.iter().map(|r| r.elements).sum::<usize>() as f64),
            n(p as f64),
            s(grade(p)),
            Cell::Empty,
            Cell::Empty,
        ]);
    }
    let checks: Vec<Vec<Cell>> = rows
        .iter()
        .flat_map(|r| {
            r.checks.iter().map(move |c| {
                vec![
                    s(&r.model),
                    s(&c.name),
                    s(&c.about),
                    n(c.checked as f64),
                    n(c.failed as f64),
                    n((c.rate() * 1000.0).round() / 10.0),
                    n(weight(&c.name)),
                ]
            })
        })
        .collect();
    let hist: Vec<Vec<Cell>> = history
        .iter()
        .flat_map(|h| {
            h.rows.iter().map(move |r| {
                vec![
                    s(&h.date),
                    s(&h.label),
                    s(&r.model),
                    n(r.elements as f64),
                    n(r.score as f64),
                    s(grade(r.score)),
                ]
            })
        })
        .collect();
    let how: Vec<Vec<Cell>> = method().iter().map(|l| vec![s(l)]).collect();
    crate::qto::xlsx(&[
        Sheet {
            name: "Models".into(),
            title: format!("Model health - {project}"),
            headers: [
                "Model",
                "Elements",
                "Score",
                "Grade",
                "Main finding",
                "Since last snapshot",
            ]
            .map(String::from)
            .to_vec(),
            widths: vec![34.0, 12.0, 9.0, 8.0, 40.0, 50.0],
            rows: models,
            total_from: None,
        },
        Sheet {
            name: "Checks".into(),
            title: "Quality checks per model".into(),
            headers: [
                "Model",
                "Check",
                "What it finds",
                "Checked",
                "Failing",
                "Failing %",
                "Weight",
            ]
            .map(String::from)
            .to_vec(),
            widths: vec![30.0, 24.0, 52.0, 11.0, 11.0, 11.0, 9.0],
            rows: checks,
            total_from: None,
        },
        Sheet {
            name: "History".into(),
            title: "Snapshots kept in the project".into(),
            headers: ["Date", "Label", "Model", "Elements", "Score", "Grade"]
                .map(String::from)
                .to_vec(),
            widths: vec![22.0, 30.0, 30.0, 11.0, 9.0, 8.0],
            rows: hist,
            total_from: None,
        },
        Sheet {
            name: "Method".into(),
            title: "How the score is calculated".into(),
            headers: vec!["Rule".into()],
            widths: vec![140.0],
            rows: how,
            total_from: None,
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checks(failed: [usize; 8]) -> Vec<CheckRow> {
        [
            "Without level",
            "Without name",
            "Without classification",
            "Without material",
            "Without geometry",
            "Degenerate geometry",
            "Duplicates",
            "Duplicate GUID",
        ]
        .iter()
        .zip(failed)
        .map(|(n, f)| CheckRow {
            name: n.to_string(),
            about: String::new(),
            checked: 100,
            failed: f,
        })
        .collect()
    }

    #[test]
    fn the_weights_add_up_to_a_hundred() {
        let s: f64 = [
            "Without level",
            "Without name",
            "Without classification",
            "Without material",
            "Without geometry",
            "Degenerate geometry",
            "Duplicates",
            "Duplicate GUID",
        ]
        .iter()
        .map(|n| weight(n))
        .sum();
        assert_eq!(s, 100.0);
    }

    #[test]
    fn the_score_goes_from_a_clean_model_to_a_broken_one() {
        assert_eq!(score(&checks([0; 8])), 100);
        assert_eq!(score(&checks([100; 8])), 0);
        // half the elements without a level: 20 % of the weight, half of it
        assert_eq!(score(&checks([50, 0, 0, 0, 0, 0, 0, 0])), 90);
        // a missing classification costs less than a missing level
        assert!(
            score(&checks([0, 0, 100, 0, 0, 0, 0, 0])) > score(&checks([100, 0, 0, 0, 0, 0, 0, 0]))
        );
        // a check that checked nothing does not count
        let mut c = checks([0; 8]);
        c[0].checked = 0;
        c[0].failed = 0;
        assert_eq!(score(&c), 100);
        assert_eq!(score(&[]), 100);
    }

    #[test]
    fn the_workbook_has_the_models_the_checks_the_history_and_the_method() {
        let rows = vec![HealthRow {
            model: "MEP".into(),
            elements: 10,
            score: 90,
            checks: checks([1; 8]),
            ..Default::default()
        }];
        let snap = HealthSnapshot::new(&rows, "v1", "2026-12-01T10:00:00");
        let x = xlsx(&rows, &[snap], "Tower");
        assert_eq!(&x[..2], b"PK");
        assert!(method().iter().any(|l| l.contains("weights add up to 100")));
    }

    #[test]
    fn the_grades() {
        assert_eq!(
            [100, 90, 89, 80, 79, 65, 64, 50, 49, 0].map(grade),
            ["A", "A", "B", "B", "C", "C", "D", "D", "E", "E"]
        );
    }

    #[test]
    fn the_project_score_weighs_the_models_by_their_elements() {
        let row = |elements, score| HealthRow {
            elements,
            score,
            ..Default::default()
        };
        assert_eq!(project_score(&[row(900, 100), row(100, 0)]), Some(90));
        assert_eq!(project_score(&[]), None);
    }

    #[test]
    fn the_trend_between_two_versions_reads_well() {
        let before = HealthRow {
            model: "MEP".into(),
            elements: 100,
            score: 82,
            checks: checks([60, 0, 0, 0, 0, 0, 0, 0]),
            ..Default::default()
        };
        let snap = HealthSnapshot::new(&[before], "v1", "2026-12-01T10:00:00");
        let now = HealthRow {
            model: "MEP".into(),
            elements: 100,
            score: 91,
            checks: checks([20, 0, 0, 5, 0, 0, 0, 0]),
            ..Default::default()
        };
        let t = trend(&now, snap.row("MEP").unwrap());
        assert_eq!(t.score, 9);
        assert_eq!(t.failed[0], ("Without level".into(), -40));
        assert_eq!(t.failed[3], ("Without material".into(), 5));
        assert_eq!(
            trend_text(&t),
            "+9 points, 40 fewer: without level, 5 more: without material"
        );
        // a model that was not in the snapshot has no trend
        assert!(snap.row("Architecture").is_none());
    }

    #[test]
    fn a_snapshot_of_an_unchanged_model_is_recognised() {
        let rows = vec![HealthRow {
            model: "A".into(),
            elements: 10,
            score: 90,
            checks: checks([10; 8]),
            ..Default::default()
        }];
        let snap = HealthSnapshot::new(&rows, "x", "2026");
        assert!(snap.same_as(&rows));
        let mut other = rows.clone();
        other[0].checks[2].failed = 11;
        assert!(!snap.same_as(&other));
        // and it survives the project file
        let json = serde_json::to_string(&snap).unwrap();
        assert_eq!(serde_json::from_str::<HealthSnapshot>(&json).unwrap(), snap);
    }

    #[test]
    fn the_last_snapshot_with_the_model_is_the_baseline() {
        let r = |model: &str, score| HealthRow {
            model: model.into(),
            elements: 1,
            score,
            checks: vec![],
            ..Default::default()
        };
        let h = vec![
            HealthSnapshot::new(&[r("A", 50), r("B", 60)], "1", "d1"),
            HealthSnapshot::new(&[r("A", 70)], "2", "d2"),
        ];
        assert_eq!(last_row(&h, "A").map(|x| x.score), Some(70));
        assert_eq!(last_row(&h, "B").map(|x| x.score), Some(60));
        assert!(last_row(&h, "C").is_none());
    }
}
