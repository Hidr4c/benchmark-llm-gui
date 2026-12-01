use std::collections::HashMap;
use crate::domain::source_leaderboard::{
    build_source_leaderboard, SourceLeaderboard, SourceLeaderboardEntry,
};
use super::helpers::normalize;

const TTS_ARENA_TSV_URL: &str = "https://huggingface.co/datasets/Pendrokar/TTS_Arena/raw/main/tts_arena_vote_summary.tsv";

pub struct TtsArenaAdapter {
    client: reqwest::Client,
}

impl TtsArenaAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    pub async fn fetch_tts_win_rates(&self) -> HashMap<String, (String, f32, u64)> {
        self.fetch_tts_with_board().await.0
    }

    /// Computes Bayesian-smoothed & vote-weighted win scores from TTS Arena vote logs and emits a SourceLeaderboard.
    pub async fn fetch_tts_with_board(&self) -> (HashMap<String, (String, f32, u64)>, Option<SourceLeaderboard>) {
        let mut stats: HashMap<String, (String, u64, u64)> = HashMap::new();
        let Ok(resp) = self.client.get(TTS_ARENA_TSV_URL).timeout(std::time::Duration::from_secs(10)).send().await else {
            return (HashMap::new(), None);
        };
        let Ok(body) = resp.text().await else {
            return (HashMap::new(), None);
        };

        for (idx, line) in body.lines().enumerate() {
            if idx == 0 { continue; }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 4 { continue; }
            let rejected_raw = cols[1].trim();
            let weight = cols[2].trim().parse::<u64>().unwrap_or(1).max(1);
            let rej_key = normalize(rejected_raw);
            if !rej_key.is_empty() {
                let entry = stats.entry(rej_key).or_insert_with(|| (rejected_raw.to_string(), 0, 0));
                entry.2 += weight;
            }
            for item_raw in cols[3].split(',') {
                let mut trimmed = item_raw.trim();
                if let Some((num_part, rest)) = trimmed.split_once("  ") {
                    if num_part.trim().chars().all(|c| c.is_ascii_digit()) {
                        trimmed = rest.trim();
                    }
                }
                let ck = normalize(trimmed);
                if !ck.is_empty() {
                    let entry = stats.entry(ck).or_insert_with(|| (trimmed.to_string(), 0, 0));
                    entry.1 += weight;
                }
            }
        }

        let mut out = HashMap::new();
        let mut lb_entries = Vec::new();
        for (key, (name, wins, losses)) in stats {
            let total = wins + losses;
            if total < 5 { continue; }
            let smoothed = (wins as f32 + 2.5) / (total as f32 + 5.5);
            let volume_bonus = ((total as f32).max(1.0).log10() * 2.4).clamp(0.0, 7.5);
            let calibrated = ((36.0 + smoothed * 42.0 + volume_bonus).clamp(36.0, 86.0) * 10.0).round() / 10.0;
            out.insert(key, (name.clone(), calibrated, total));
            let org = name.split('/').next().map(|s| s.to_string());
            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: name.split('/').last().unwrap_or(&name).to_string(),
                model_id: Some(name),
                provider_or_org: org,
                raw_score: calibrated,
                normalized_score: calibrated,
                unit_label: "Score".into(),
                detail_note: Some(format!("{wins}/{total} wins")),
            });
        }
        let lb = (!lb_entries.is_empty()).then(|| build_source_leaderboard(
            "tts_arena", "TTS Arena — Synthèse Vocale (Open Votes)", "Voix (TTS Sortie)", "Smoothed Win Score",
            TTS_ARENA_TSV_URL, false, lb_entries,
        ));
        (out, lb)
    }
}
