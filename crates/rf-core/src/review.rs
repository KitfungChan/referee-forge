//! Structured outputs exchanged between the reviewer and the author.
//!
//! Parsing is deliberately lenient: agents write JSON by hand, so unknown
//! fields are ignored and every field has a default.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Recommendation {
    Accept,
    MinorRevision,
    MajorRevision,
    Reject,
    #[default]
    #[serde(other)]
    Unknown,
}

impl Recommendation {
    pub fn label_zh(self) -> &'static str {
        match self {
            Recommendation::Accept => "接收",
            Recommendation::MinorRevision => "小修",
            Recommendation::MajorRevision => "大修",
            Recommendation::Reject => "拒稿",
            Recommendation::Unknown => "未给出",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Recommendation::Accept => "Accept",
            Recommendation::MinorRevision => "Minor revision",
            Recommendation::MajorRevision => "Major revision",
            Recommendation::Reject => "Reject",
            Recommendation::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Major,
    #[default]
    #[serde(other)]
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IssueStatus {
    #[default]
    New,
    Resolved,
    PartiallyResolved,
    Unresolved,
    /// The reviewer accepts the author's rebuttal.
    RebuttalAccepted,
    #[serde(other)]
    Other,
}

impl IssueStatus {
    pub fn is_open(self) -> bool {
        matches!(
            self,
            IssueStatus::New | IssueStatus::PartiallyResolved | IssueStatus::Unresolved
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            IssueStatus::New => "新问题",
            IssueStatus::Resolved => "已解决",
            IssueStatus::PartiallyResolved => "部分解决",
            IssueStatus::Unresolved => "未解决",
            IssueStatus::RebuttalAccepted => "接受反驳",
            IssueStatus::Other => "其他",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Scores {
    pub soundness: Option<f32>,
    pub novelty: Option<f32>,
    pub significance: Option<f32>,
    pub clarity: Option<f32>,
    pub data_quality: Option<f32>,
    pub venue_fit: Option<f32>,
}

impl Scores {
    pub fn entries(&self) -> [(&'static str, Option<f32>); 6] {
        [
            ("方法可靠性", self.soundness),
            ("创新性", self.novelty),
            ("研究意义", self.significance),
            ("清晰度", self.clarity),
            ("数据质量", self.data_quality),
            ("期刊契合", self.venue_fit),
        ]
    }

    pub fn mean(&self) -> Option<f32> {
        let v: Vec<f32> = self.entries().iter().filter_map(|(_, s)| *s).collect();
        if v.is_empty() {
            None
        } else {
            Some(v.iter().sum::<f32>() / v.len() as f32)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Issue {
    /// Stable across rounds, e.g. "R1-3".
    pub id: String,
    pub severity: Severity,
    /// methodology | data | interpretation | novelty | significance | clarity | figures | references | other
    pub category: String,
    pub title: String,
    pub detail: String,
    pub suggestion: String,
    /// Where in the paper (section, figure, equation).
    pub location: String,
    pub status: IssueStatus,
    /// Reviewer's comment on the author's reply (rounds ≥ 2).
    pub assessment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Review {
    pub recommendation: Recommendation,
    /// 1–5.
    pub confidence: Option<f32>,
    /// 1–5 each.
    pub scores: Scores,
    pub summary: String,
    pub strengths: Vec<String>,
    pub issues: Vec<Issue>,
    pub missing_references: Vec<String>,
    /// Analyses the reviewer ran on the data, with outcome.
    pub verification: Vec<String>,
    pub confidential_to_editor: String,
}

impl Review {
    pub fn open_issues(&self) -> impl Iterator<Item = &Issue> {
        self.issues.iter().filter(|i| i.status.is_open())
    }

    pub fn open_major(&self) -> usize {
        self.open_issues()
            .filter(|i| i.severity == Severity::Major)
            .count()
    }

    /// Normalised ids of the open major issues.
    fn open_major_ids(&self) -> std::collections::BTreeSet<String> {
        self.open_issues()
            .filter(|i| i.severity == Severity::Major)
            .map(|i| norm_id(&i.id))
            .collect()
    }

    /// Only minor issues are left and the reviewer is leaning towards acceptance.
    pub fn minor_only(&self) -> bool {
        self.open_major() == 0
            && matches!(
                self.recommendation,
                Recommendation::MinorRevision | Recommendation::Accept
            )
    }

    /// Deadlock against the previous review: the same major issues are still
    /// open and the reviewer marks every one of them `unresolved` (no partial
    /// progress). Returns their ids.
    pub fn stalemate_with(&self, previous: &Review) -> Option<Vec<String>> {
        let now = self.open_major_ids();
        if now.is_empty() || now != previous.open_major_ids() {
            return None;
        }
        let all_unresolved = self
            .open_issues()
            .filter(|i| i.severity == Severity::Major)
            .all(|i| i.status == IssueStatus::Unresolved);
        all_unresolved.then(|| now.into_iter().collect())
    }
}

fn norm_id(id: &str) -> String {
    id.trim().to_ascii_uppercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AuthorAction {
    Revised,
    PartiallyRevised,
    Rebutted,
    Clarified,
    #[default]
    #[serde(other)]
    Other,
}

impl AuthorAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            AuthorAction::Revised => "已修改",
            AuthorAction::PartiallyRevised => "部分修改",
            AuthorAction::Rebutted => "反驳",
            AuthorAction::Clarified => "澄清",
            AuthorAction::Other => "其他",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct IssueReply {
    pub issue_id: String,
    pub action: AuthorAction,
    pub reply: String,
    /// What changed in the manuscript (sections, figures, new analyses).
    pub changes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct AuthorResponse {
    pub summary_of_changes: String,
    pub replies: Vec<IssueReply>,
    /// Analysis scripts the author ran (paths under analysis/).
    pub new_analyses: Vec<String>,
    /// Points the author thinks the human author must decide.
    pub needs_human: Vec<String>,
}

pub fn parse_review(v: serde_json::Value) -> Option<Review> {
    serde_json::from_value(normalize(v)).ok()
}

pub fn parse_response(v: serde_json::Value) -> Option<AuthorResponse> {
    let mut v = normalize(v);
    // Accept "responses" as an alias for "replies".
    if let Some(obj) = v.as_object_mut() {
        if !obj.contains_key("replies") {
            if let Some(r) = obj.remove("responses") {
                obj.insert("replies".into(), r);
            }
        }
    }
    serde_json::from_value(v).ok()
}

/// Lower-case enum-ish string values and map common spellings so that
/// "Major Revision", "major-revision" and "MAJOR_REVISION" all parse.
fn normalize(v: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    const ENUM_KEYS: &[&str] = &["recommendation", "severity", "status", "action"];
    match v {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, val)| {
                    let val = match (&val, ENUM_KEYS.contains(&k.as_str())) {
                        (Value::String(s), true) => Value::String(
                            s.trim().to_lowercase().replace([' ', '-'], "_"),
                        ),
                        _ => normalize(val),
                    };
                    (k, val)
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(normalize).collect()),
        // Scores may come as strings like "4/5".
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rv(rec: Recommendation, issues: &[(&str, Severity, IssueStatus)]) -> Review {
        Review {
            recommendation: rec,
            issues: issues
                .iter()
                .map(|(id, severity, status)| Issue {
                    id: id.to_string(),
                    severity: *severity,
                    status: *status,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn stalemate_detection() {
        use IssueStatus::*;
        use Severity::*;
        let r1 = rv(Recommendation::Reject, &[("R1-1", Major, New), ("R1-2", Major, New)]);
        // Same majors, all explicitly unresolved, a new minor appears: stalemate.
        let r2 = rv(
            Recommendation::Reject,
            &[("r1-1 ", Major, Unresolved), ("R1-2", Major, Unresolved), ("R2-1", Minor, New)],
        );
        assert_eq!(r2.stalemate_with(&r1), Some(vec!["R1-1".into(), "R1-2".into()]));
        // Partial progress on one of them: not a stalemate.
        let r2p = rv(
            Recommendation::MajorRevision,
            &[("R1-1", Major, Unresolved), ("R1-2", Major, PartiallyResolved)],
        );
        assert_eq!(r2p.stalemate_with(&r1), None);
        // One major resolved: the open set changed.
        let r2r = rv(
            Recommendation::MajorRevision,
            &[("R1-1", Major, Unresolved), ("R1-2", Major, Resolved)],
        );
        assert_eq!(r2r.stalemate_with(&r1), None);
        // No open majors is never a stalemate.
        let r3 = rv(Recommendation::MinorRevision, &[("R1-1", Major, Resolved)]);
        assert_eq!(r3.stalemate_with(&r3), None);
        assert!(r3.minor_only());
        assert!(!rv(Recommendation::MajorRevision, &[]).minor_only());
        assert!(!r2.minor_only());
    }

    #[test]
    fn lenient_review_parsing() {
        let v = serde_json::json!({
            "recommendation": "Major Revision",
            "confidence": 4,
            "scores": {"soundness": 3, "novelty": 4.5},
            "issues": [{"id": "R1-1", "severity": "MAJOR", "title": "x", "status": "partially-resolved", "extra": 1}],
            "unknown_field": true
        });
        let r = parse_review(v).unwrap();
        assert_eq!(r.recommendation, Recommendation::MajorRevision);
        assert_eq!(r.issues[0].severity, Severity::Major);
        assert_eq!(r.issues[0].status, IssueStatus::PartiallyResolved);
        assert_eq!(r.open_major(), 1);
        assert_eq!(r.scores.mean(), Some(3.75));
    }

    #[test]
    fn response_alias() {
        let v = serde_json::json!({"responses": [{"issue_id": "R1-1", "action": "Rebutted"}]});
        let r = parse_response(v).unwrap();
        assert_eq!(r.replies[0].action, AuthorAction::Rebutted);
    }
}
