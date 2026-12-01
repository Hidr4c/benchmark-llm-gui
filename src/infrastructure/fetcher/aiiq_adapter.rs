use std::collections::HashMap;
use serde::Deserialize;
use crate::domain::source_leaderboard::{
    build_source_leaderboard, SourceLeaderboard, SourceLeaderboardEntry,
};
use super::helpers::normalize_arena_key;

const AIIQ_BASE: &str = "https://www.aiiq.org/api/rankings/";

#[derive(Deserialize, Debug)]
struct AiiqRankingResp {
    #[serde(default)]
    direction: String,
    #[serde(default)]
    models: Vec<AiiqModelRow>,
}

#[derive(Deserialize, Debug)]
struct AiiqModelRow {
    name: Option<String>,
    provider: Option<String>,
    score: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct AiiqScoreRecord {
    pub display_name: String,
    pub provider: String,
    pub open_llm: Option<f32>,
    pub coding: Option<f32>,
    pub agentic: Option<f32>,
    pub mmlu_pro: Option<f32>,
    pub gpqa: Option<f32>,
    pub math_lvl5: Option<f32>,
    pub ifeval: Option<f32>,
    pub real_world: Option<f32>,
}

struct AiiqTrackSpec<'a> {
    slug: &'a str,
    title: &'a str,
    cat: &'a str,
    metric: &'a str,
    unit: &'a str,
    field: &'a str,
    floor: f64,
    ceil: f64,
}

const AIIQ_TRACKS: [AiiqTrackSpec<'static>; 22] = [
    AiiqTrackSpec { slug: "composite-iq", title: "AIIQ — Composite IQ", cat: "General", metric: "IQ Index", unit: "IQ", field: "iq", floor: 48.0, ceil: 94.0 },
    AiiqTrackSpec { slug: "livecodebench", title: "AIIQ — LiveCodeBench", cat: "Coding", metric: "Pass@1 (%)", unit: "%", field: "coding", floor: 42.0, ceil: 93.0 },
    AiiqTrackSpec { slug: "swe-rebench", title: "AIIQ — SWE-rebench", cat: "Coding", metric: "Resolve (%)", unit: "%", field: "coding", floor: 40.0, ceil: 91.0 },
    AiiqTrackSpec { slug: "scicode", title: "AIIQ — SciCode (Physics/Chem/Math)", cat: "Physique & Ingénierie", metric: "SciCode (%)", unit: "%", field: "coding", floor: 40.0, ceil: 91.0 },
    AiiqTrackSpec { slug: "programmatic-reasoning-iq", title: "AIIQ — Programmatic Reasoning IQ", cat: "Coding", metric: "IQ Index", unit: "IQ", field: "coding", floor: 44.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "terminal-bench-4-0", title: "AIIQ — Terminal-Bench 4.0", cat: "Agents", metric: "Success (%)", unit: "%", field: "agentic", floor: 40.0, ceil: 91.0 },
    AiiqTrackSpec { slug: "osworld-verified", title: "AIIQ — OSWorld Verified (GUI)", cat: "Agents", metric: "Success (%)", unit: "%", field: "agentic", floor: 40.0, ceil: 90.0 },
    AiiqTrackSpec { slug: "mcp-atlas", title: "AIIQ — MCP-Atlas (Tool Use)", cat: "Agents", metric: "Pass (%)", unit: "%", field: "agentic", floor: 40.0, ceil: 90.0 },
    AiiqTrackSpec { slug: "computer-use-iq", title: "AIIQ — Computer Use IQ", cat: "Agents", metric: "IQ Index", unit: "IQ", field: "agentic", floor: 42.0, ceil: 90.0 },
    AiiqTrackSpec { slug: "agent-arena", title: "AIIQ — Agent Arena", cat: "Agents", metric: "Score", unit: "pts", field: "agentic", floor: 45.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "humanitys-last-exam", title: "AIIQ — Humanity's Last Exam", cat: "Academic", metric: "HLE (%)", unit: "%", field: "gpqa", floor: 38.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "gpqa-diamond", title: "AIIQ — GPQA Diamond", cat: "Academic", metric: "Accuracy (%)", unit: "%", field: "gpqa", floor: 42.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "critpt", title: "AIIQ — CritPt (Physics Research)", cat: "Physique & Ingénierie", metric: "Solved (%)", unit: "%", field: "gpqa", floor: 40.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "arc-agi-2", title: "AIIQ — ARC-AGI-2", cat: "Academic", metric: "Solved (%)", unit: "%", field: "gpqa", floor: 42.0, ceil: 93.0 },
    AiiqTrackSpec { slug: "mmlu-pro", title: "AIIQ — MMLU-Pro", cat: "Academic", metric: "Accuracy (%)", unit: "%", field: "mmlu_pro", floor: 45.0, ceil: 93.0 },
    AiiqTrackSpec { slug: "mmmu-pro", title: "AIIQ — MMMU-Pro", cat: "Vision VLM (Entrée)", metric: "Accuracy (%)", unit: "%", field: "mmlu_pro", floor: 42.0, ceil: 91.0 },
    AiiqTrackSpec { slug: "aa-omniscience", title: "AIIQ — AA-Omniscience", cat: "General (LLM)", metric: "Omniscience", unit: "pts", field: "iq", floor: 45.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "simpleqa-verified", title: "AIIQ — SimpleQA Verified", cat: "General (LLM)", metric: "Factuality (%)", unit: "%", field: "ifeval", floor: 42.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "ifbench", title: "AIIQ — IFBench", cat: "Academic", metric: "Instruction (%)", unit: "%", field: "ifeval", floor: 42.0, ceil: 92.0 },
    AiiqTrackSpec { slug: "matharena", title: "AIIQ — MathArena", cat: "Academic", metric: "Math (%)", unit: "%", field: "math", floor: 40.0, ceil: 93.0 },
    AiiqTrackSpec { slug: "frontiermath-t13", title: "AIIQ — FrontierMath Tier 1-3", cat: "Academic", metric: "Solved (%)", unit: "%", field: "math_hard", floor: 42.0, ceil: 93.0 },
    AiiqTrackSpec { slug: "gdpval-aa-v2", title: "AIIQ — GDPval-AA v2", cat: "Economic", metric: "Normalized Score", unit: "pts", field: "real_world", floor: 42.0, ceil: 88.0 },
];

pub struct AiiqAdapter {
    client: reqwest::Client,
}

impl AiiqAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    async fn fetch_dimension(client: reqwest::Client, slug: &'static str) -> Option<AiiqRankingResp> {
        let url = format!("{AIIQ_BASE}{slug}");
        let resp = client.get(&url).timeout(std::time::Duration::from_secs(12)).send().await.ok()?;
        resp.json::<AiiqRankingResp>().await.ok()
    }

    /// Fetches all 19 live AIIQ benchmark dimensions and emits per-source leaderboards (Zero Hardcoding).
    pub async fn fetch_all_with_boards(&self) -> (HashMap<String, AiiqScoreRecord>, Vec<SourceLeaderboard>) {
        let futs = AIIQ_TRACKS.iter().map(|t| Self::fetch_dimension(self.client.clone(), t.slug));
        let results = super::helpers::join_indexed(futs).await;

        let mut map: HashMap<String, AiiqScoreRecord> = HashMap::new();
        let mut boards = Vec::new();
        for (spec, resp) in AIIQ_TRACKS.iter().zip(results) {
            if let Some(lb) = Self::ingest_track(&mut map, resp.flatten(), spec) {
                boards.push(lb);
            }
        }
        (map, boards)
    }

    pub async fn fetch_all(&self) -> HashMap<String, AiiqScoreRecord> {
        self.fetch_all_with_boards().await.0
    }

    fn ingest_track(
        map: &mut HashMap<String, AiiqScoreRecord>,
        resp: Option<AiiqRankingResp>,
        spec: &AiiqTrackSpec<'_>,
    ) -> Option<SourceLeaderboard> {
        let r = resp?;
        let allow_non_positive = spec.slug == "aa-omniscience";
        let valid: Vec<(&str, &str, f64)> = r.models.iter()
            .filter_map(|m| {
                let name = m.name.as_deref()?.trim();
                let sc = m.score.filter(|v| v.is_finite() && (allow_non_positive || *v > 0.0))?;
                let prov = m.provider.as_deref().unwrap_or("Cloud").trim();
                if name.is_empty() { None } else { Some((name, prov, sc)) }
            })
            .collect();
        if valid.is_empty() { return None; }

        let min_v = valid.iter().map(|v| v.2).fold(f64::INFINITY, f64::min);
        let max_v = valid.iter().map(|v| v.2).fold(f64::NEG_INFINITY, f64::max);
        let span = (max_v - min_v).max(1.0);
        let lower_better = r.direction.eq_ignore_ascii_case("lower_is_better");
        let use_dynamic_scale = matches!(spec.field, "iq" | "coding" | "agentic" | "math_hard") || max_v > 100.5 || span < 55.0;

        let mut lb_entries = Vec::with_capacity(valid.len());
        for (name, prov, raw) in valid {
            let scaled = if use_dynamic_scale {
                let ratio = if lower_better { (max_v - raw) / span } else { (raw - min_v) / span };
                spec.floor + (spec.ceil - spec.floor) * ratio.clamp(0.0, 1.0)
            } else {
                raw.clamp(0.0, 98.0)
            };
            let score = ((scaled * 10.0).round() / 10.0) as f32;

            for k in build_candidate_keys(name, prov) {
                let entry = map.entry(k).or_insert_with(|| AiiqScoreRecord {
                    display_name: name.to_string(),
                    provider: prov.to_string(),
                    ..Default::default()
                });
                match spec.field {
                    "iq" => entry.open_llm = Some(entry.open_llm.map_or(score, |o| o.max(score))),
                    "coding" => entry.coding = Some(entry.coding.map_or(score, |o| o.max(score))),
                    "agentic" => entry.agentic = Some(entry.agentic.map_or(score, |o| o.max(score))),
                    "mmlu_pro" => entry.mmlu_pro = Some(entry.mmlu_pro.map_or(score, |o| o.max(score))),
                    "gpqa" => entry.gpqa = Some(entry.gpqa.map_or(score, |o| o.max(score))),
                    "math" => entry.math_lvl5 = Some(entry.math_lvl5.map_or(score, |o| o.max(score))),
                    "ifeval" => entry.ifeval = Some(entry.ifeval.map_or(score, |o| o.max(score))),
                    "real_world" => entry.real_world = Some(entry.real_world.map_or(score, |o| o.max(score))),
                    _ => {}
                }
            }

            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: name.to_string(),
                model_id: None,
                provider_or_org: Some(prov.to_string()),
                raw_score: ((raw as f32) * 100.0).round() / 100.0,
                normalized_score: score,
                unit_label: spec.unit.to_string(),
                detail_note: None,
            });
        }
        Some(build_source_leaderboard(
            &format!("aiiq_{}", spec.slug),
            spec.title,
            spec.cat,
            spec.metric,
            &format!("{AIIQ_BASE}{}", spec.slug),
            lower_better,
            lb_entries,
        ))
    }
}

fn build_candidate_keys(name: &str, provider: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let base = normalize_arena_key(name);
    if base.len() >= 3 { keys.push(base.clone()); }
    let prov_norm = normalize_arena_key(provider);
    if prov_norm.len() >= 3 && !prov_norm.contains("world") && !base.starts_with(&prov_norm) {
        keys.push(format!("{prov_norm}{base}"));
    }
    keys
}
