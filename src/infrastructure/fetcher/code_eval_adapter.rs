use std::collections::HashMap;
use serde::Deserialize;
use crate::domain::source_leaderboard::{
    build_source_leaderboard, SourceLeaderboard, SourceLeaderboardEntry,
};
use super::helpers::normalize_arena_key;

const BIGCODE_P1_URL: &str = "https://datasets-server.huggingface.co/rows?dataset=bigcode/bigcodebench-results&config=default&split=train&offset=0&limit=100";
const BIGCODE_P2_URL: &str = "https://datasets-server.huggingface.co/rows?dataset=bigcode/bigcodebench-results&config=default&split=train&offset=100&limit=100";
const EVALPLUS_URL: &str = "https://evalplus.github.io/results.json";

#[derive(Deserialize, Debug)]
struct BigCodeResp {
    #[serde(default)]
    rows: Vec<BigCodeContainer>,
}

#[derive(Deserialize, Debug)]
struct BigCodeContainer {
    row: BigCodeRow,
}

#[derive(Deserialize, Debug)]
struct BigCodeRow {
    model: Option<String>,
    link: Option<String>,
    complete: Option<f64>,
    instruct: Option<f64>,
    size: Option<f64>,
}

#[derive(Deserialize, Debug)]
struct EvalPlusEntry {
    link: Option<String>,
    size: Option<f64>,
    #[serde(rename = "pass@1")]
    pass_at_1: Option<EvalPlusPass>,
}

#[derive(Deserialize, Debug)]
struct EvalPlusPass {
    #[serde(rename = "humaneval+")]
    humaneval_plus: Option<f64>,
    #[serde(rename = "mbpp+")]
    mbpp_plus: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct CodeEvalRecord {
    pub coding_score: f32,
}

pub struct CodeEvalAdapter {
    client: reqwest::Client,
}

impl CodeEvalAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    /// Dynamically fetches BigCodeBench (HF dataset) and EvalPlus (HumanEval+ & MBPP+).
    pub async fn fetch_all(&self) -> (HashMap<String, CodeEvalRecord>, Vec<SourceLeaderboard>) {
        let ((bc_map, bc_board), (ep_map, ep_board)) = tokio::join!(
            self.fetch_bigcode(),
            self.fetch_evalplus(),
        );
        let mut combined = bc_map;
        for (k, v) in ep_map {
            combined
                .entry(k)
                .and_modify(|prev| { prev.coding_score = prev.coding_score.max(v.coding_score); })
                .or_insert(v);
        }
        let mut boards = Vec::new();
        if !bc_board.entries.is_empty() { boards.push(bc_board); }
        if !ep_board.entries.is_empty() { boards.push(ep_board); }
        (combined, boards)
    }

    async fn fetch_bigcode(&self) -> (HashMap<String, CodeEvalRecord>, SourceLeaderboard) {
        let mut map = HashMap::new();
        let mut entries = Vec::new();
        let (r1, r2) = tokio::join!(
            self.client.get(BIGCODE_P1_URL).timeout(std::time::Duration::from_secs(12)).send(),
            self.client.get(BIGCODE_P2_URL).timeout(std::time::Duration::from_secs(12)).send(),
        );
        for res in [r1, r2].into_iter().flatten() {
            if let Ok(parsed) = res.json::<BigCodeResp>().await {
                for c in parsed.rows {
                    let Some(name) = c.row.model.as_deref().map(|s| s.trim()).filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    let best = match (c.row.complete, c.row.instruct) {
                        (Some(a), Some(b)) => a.max(b),
                        (Some(a), None) => a,
                        (None, Some(b)) => b,
                        (None, None) => continue,
                    };
                    if !best.is_finite() || best <= 0.0 { continue; }
                    let score = ((best as f32).clamp(0.0, 98.0) * 10.0).round() / 10.0;
                    let hf_repo = c.row.link.as_deref()
                        .and_then(|u| u.strip_prefix("https://huggingface.co/"))
                        .map(|s| s.trim_end_matches('/').to_string());

                    for key in [Some(normalize_arena_key(name)), hf_repo.as_deref().map(normalize_arena_key)].into_iter().flatten() {
                        if key.len() >= 3 {
                            map.entry(key).and_modify(|e: &mut CodeEvalRecord| e.coding_score = e.coding_score.max(score))
                                .or_insert(CodeEvalRecord { coding_score: score });
                        }
                    }
                    let note = c.row.size.map(|s| format!("{s:.1}B | Complete {:.1}% / Instruct {:.1}%", c.row.complete.unwrap_or(0.0), c.row.instruct.unwrap_or(0.0)));
                    entries.push(SourceLeaderboardEntry {
                        rank: 0,
                        model_name: name.to_string(),
                        model_id: hf_repo,
                        provider_or_org: None,
                        raw_score: score,
                        normalized_score: score,
                        unit_label: "%".into(),
                        detail_note: note,
                    });
                }
            }
        }
        let board = build_source_leaderboard(
            "bigcodebench",
            "BigCodeBench (Complete & Instruct)",
            "Coding",
            "Pass@1 (%)",
            "https://datasets-server.huggingface.co/rows?dataset=bigcode/bigcodebench-results",
            false,
            entries,
        );
        (map, board)
    }

    async fn fetch_evalplus(&self) -> (HashMap<String, CodeEvalRecord>, SourceLeaderboard) {
        let mut map = HashMap::new();
        let mut entries = Vec::new();
        if let Ok(resp) = self.client.get(EVALPLUS_URL).timeout(std::time::Duration::from_secs(12)).send().await {
            if let Ok(parsed) = resp.json::<HashMap<String, EvalPlusEntry>>().await {
                for (name, ep) in parsed {
                    let Some(p) = ep.pass_at_1 else { continue; };
                    let avg_raw = match (p.humaneval_plus, p.mbpp_plus) {
                        (Some(h), Some(m)) => (h + m) / 2.0,
                        (Some(h), None) => h,
                        (None, Some(m)) => m,
                        (None, None) => continue,
                    };
                    if !avg_raw.is_finite() || avg_raw <= 0.0 { continue; }
                    let score = ((avg_raw as f32).clamp(0.0, 99.0) * 10.0).round() / 10.0;
                    let hf_repo = ep.link.as_deref()
                        .and_then(|u| u.strip_prefix("https://huggingface.co/"))
                        .map(|s| s.trim_end_matches('/').to_string());

                    for key in [Some(normalize_arena_key(&name)), hf_repo.as_deref().map(normalize_arena_key)].into_iter().flatten() {
                        if key.len() >= 3 {
                            map.entry(key).and_modify(|e: &mut CodeEvalRecord| e.coding_score = e.coding_score.max(score))
                                .or_insert(CodeEvalRecord { coding_score: score });
                        }
                    }
                    let note = Some(format!(
                        "HE+: {:.1}% | MBPP+: {:.1}%{}",
                        p.humaneval_plus.unwrap_or(0.0),
                        p.mbpp_plus.unwrap_or(0.0),
                        ep.size.map_or_else(String::new, |s| format!(" | {s:.1}B"))
                    ));
                    entries.push(SourceLeaderboardEntry {
                        rank: 0,
                        model_name: name,
                        model_id: hf_repo,
                        provider_or_org: None,
                        raw_score: score,
                        normalized_score: score,
                        unit_label: "%".into(),
                        detail_note: note,
                    });
                }
            }
        }
        let board = build_source_leaderboard(
            "evalplus",
            "EvalPlus (HumanEval+ & MBPP+)",
            "Coding",
            "Avg Pass@1 (%)",
            EVALPLUS_URL,
            false,
            entries,
        );
        (map, board)
    }
}
