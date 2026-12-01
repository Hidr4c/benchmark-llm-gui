use std::collections::HashMap;
use serde_json::Value;
use crate::domain::source_leaderboard::{
    build_source_leaderboard, SourceLeaderboard, SourceLeaderboardEntry,
};
use super::helpers::normalize_arena_key;

const MUSIC_ARENA_CONFIG_URL: &str = "https://music-arena-music-arena.hf.space/config";
const PROTEINGYM_DMS_CSV_URL: &str = "https://raw.githubusercontent.com/OATML-Markslab/ProteinGym/main/benchmarks/DMS_zero_shot/substitutions/AUC/DMS_substitutions_AUC_DMS_level.csv";
const PROTEINGYM_INDELS_CSV_URL: &str = "https://raw.githubusercontent.com/OATML-Markslab/ProteinGym/main/benchmarks/DMS_zero_shot/indels/AUC/DMS_indels_AUC_DMS_level.csv";
const PROTEINGYM_CLIN_CSV_URL: &str = "https://raw.githubusercontent.com/OATML-Markslab/ProteinGym/main/benchmarks/clinical_zero_shot/substitutions/AUC/Summary_performance_clinical_substitutions_AUC.csv";

#[derive(Debug, Clone)]
pub struct MusicArenaEntry {
    pub display_name: String,
    pub org: String,
    pub is_cloud: bool,
    pub is_vocal_song: bool,
    pub votes: u64,
    pub score: f32,
}

#[derive(Debug, Clone)]
pub struct ProteinGymEntry {
    pub display_name: String,
    pub mean_auc: f32,
    pub score: f32,
}

pub struct MusicBioAdapter {
    client: reqwest::Client,
}

impl MusicBioAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    pub async fn fetch_all(&self) -> (HashMap<String, MusicArenaEntry>, HashMap<String, ProteinGymEntry>) {
        let (m, b, _) = self.fetch_all_with_boards().await;
        (m, b)
    }

    pub async fn fetch_all_with_boards(&self) -> (HashMap<String, MusicArenaEntry>, HashMap<String, ProteinGymEntry>, Vec<SourceLeaderboard>) {
        let ((m_map, mut m_boards), (b_dms, b_indels, b_clin, b_boards)) = tokio::join!(
            self.fetch_music_arena(),
            self.fetch_proteingym_suite(),
        );
        let mut combined_bio = b_dms;
        for (k, v) in b_indels.into_iter().chain(b_clin.into_iter()) {
            combined_bio.entry(k).and_modify(|prev| {
                if v.score > prev.score { *prev = v.clone(); }
            }).or_insert(v);
        }
        m_boards.extend(b_boards);
        (m_map, combined_bio, m_boards)
    }

    async fn fetch_music_arena(&self) -> (HashMap<String, MusicArenaEntry>, Vec<SourceLeaderboard>) {
        let mut out: HashMap<String, MusicArenaEntry> = HashMap::new();
        let mut boards = Vec::new();
        let Ok(resp) = self.client.get(MUSIC_ARENA_CONFIG_URL).timeout(std::time::Duration::from_secs(12)).send().await else {
            return (out, boards);
        };
        let Ok(root) = resp.json::<Value>().await else { return (out, boards); };
        let Some(comps) = root.get("components").and_then(|v| v.as_array()) else { return (out, boards); };

        let mut table_batches = Vec::new();
        let mut all_rows: Vec<(String, f64, u64, String, bool)> = Vec::new();
        for c in comps {
            if c.get("type").and_then(|v| v.as_str()) != Some("dataframe") { continue; }
            let Some(val) = c.pointer("/props/value") else { continue; };
            let headers: Vec<String> = val.get("headers").and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_lowercase())).collect())
                .unwrap_or_default();
            let Some(model_col) = headers.iter().position(|h| h == "model") else { continue; };
            let Some(elo_col) = headers.iter().position(|h| h.contains("arena score")) else { continue; };
            let votes_col = headers.iter().position(|h| h.contains("votes"));
            let org_col = headers.iter().position(|h| h.contains("organization"));
            let access_col = headers.iter().position(|h| h.contains("access"));
            let Some(rows) = val.get("data").and_then(|v| v.as_array()) else { continue; };

            let mut table_rows = Vec::new();
            for row in rows {
                let Some(cells) = row.as_array() else { continue; };
                let Some(name) = cells.get(model_col).and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) else { continue; };
                let Some(elo) = cells.get(elo_col).and_then(|v| v.as_f64()) else { continue; };
                let votes = votes_col.and_then(|vc| cells.get(vc).and_then(|v| v.as_u64())).unwrap_or(100);
                let org = org_col.and_then(|oc| cells.get(oc).and_then(|v| v.as_str())).unwrap_or("Cloud").to_string();
                let is_cloud = access_col.and_then(|ac| cells.get(ac).and_then(|v| v.as_str())).map_or(true, |a| !a.to_lowercase().contains("open"));
                let item = (name.to_string(), elo, votes, org, is_cloud);
                all_rows.push(item.clone());
                table_rows.push(item);
            }
            if !table_rows.is_empty() { table_batches.push(table_rows); }
        }

        if all_rows.is_empty() { return (out, boards); }
        let min_e = all_rows.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
        let max_e = all_rows.iter().map(|r| r.1).fold(f64::NEG_INFINITY, f64::max);
        let span = (max_e - min_e).max(80.0);

        for (t_idx, batch) in table_batches.into_iter().enumerate() {
            let mut lb_entries = Vec::new();
            for (name, elo, votes, org, is_cloud) in batch {
                let score = ((46.0 + 44.5 * ((elo - min_e) / span).clamp(0.0, 1.0)).clamp(44.0, 91.5) * 10.0).round() as f32 / 10.0;
                let key = normalize_arena_key(&name);
                if key.len() >= 3 {
                    let is_vocal = t_idx == 0;
                    out.entry(key.clone())
                        .and_modify(|prev| { if score > prev.score { prev.score = score; prev.is_vocal_song = is_vocal; } prev.votes = prev.votes.max(votes); })
                        .or_insert(MusicArenaEntry { display_name: name.clone(), org: org.clone(), is_cloud, is_vocal_song: is_vocal, votes, score });
                }
                lb_entries.push(SourceLeaderboardEntry {
                    rank: 0,
                    model_name: name,
                    model_id: None,
                    provider_or_org: Some(org),
                    raw_score: elo as f32,
                    normalized_score: score,
                    unit_label: "ELO".into(),
                    detail_note: Some(format!("{votes} votes | {}", if is_cloud { "API" } else { "Open weights" })),
                });
            }
            let (id, title, cat) = if t_idx == 0 {
                ("music_arena_full", "Music Arena — Chant & Chansons (Full Song)", "Chant & Chansons")
            } else {
                ("music_arena_inst", "Music Arena — Musique Instrumentale", "Musique Instrumentale")
            };
            boards.push(build_source_leaderboard(id, title, cat, "Arena ELO", "https://huggingface.co/spaces/music-arena/music-arena", false, lb_entries));
        }
        (out, boards)
    }

    async fn fetch_proteingym_suite(&self) -> (HashMap<String, ProteinGymEntry>, HashMap<String, ProteinGymEntry>, HashMap<String, ProteinGymEntry>, Vec<SourceLeaderboard>) {
        let ((m1, b1), (m2, b2), (m3, b3)) = tokio::join!(
            self.fetch_proteingym_matrix(PROTEINGYM_DMS_CSV_URL, "pg_dms_subs", "ProteinGym — DMS Substitutions AUC"),
            self.fetch_proteingym_matrix(PROTEINGYM_INDELS_CSV_URL, "pg_dms_indels", "ProteinGym — DMS Indels AUC"),
            self.fetch_proteingym_clinical(),
        );
        let mut boards = Vec::new();
        for b in [b1, b2, b3].into_iter().flatten() {
            boards.push(b);
        }
        (m1, m2, m3, boards)
    }

    async fn fetch_proteingym_matrix(&self, url: &str, sid: &str, title: &str) -> (HashMap<String, ProteinGymEntry>, Option<SourceLeaderboard>) {
        let mut out = HashMap::new();
        let Ok(resp) = self.client.get(url).timeout(std::time::Duration::from_secs(12)).send().await else { return (out, None); };
        let Ok(text) = resp.text().await else { return (out, None); };
        let mut rdr = csv::ReaderBuilder::new().has_headers(true).flexible(true).from_reader(text.as_bytes());
        let Ok(hdrs) = rdr.headers().cloned() else { return (out, None); };
        let n_cols = hdrs.len();
        if n_cols < 3 { return (out, None); }

        let mut sums = vec![0.0_f64; n_cols];
        let mut counts = vec![0_u32; n_cols];
        for rec in rdr.records().flatten() {
            for col_idx in 1..n_cols.min(rec.len()) {
                if let Some(val) = rec.get(col_idx).and_then(|s| s.trim().parse::<f64>().ok()).filter(|v| (0.0..=1.0).contains(v)) {
                    sums[col_idx] += val;
                    counts[col_idx] += 1;
                }
            }
        }
        let means: Vec<(String, f64, u32)> = (1..n_cols)
            .filter_map(|c| (counts[c] >= 10).then(|| (hdrs.get(c).unwrap_or("").trim().to_string(), sums[c] / counts[c] as f64, counts[c])))
            .filter(|(n, m, _)| !n.is_empty() && m.is_finite())
            .collect();
        if means.is_empty() { return (out, None); }

        let min_a = means.iter().map(|m| m.1).fold(f64::INFINITY, f64::min);
        let max_a = means.iter().map(|m| m.1).fold(f64::NEG_INFINITY, f64::max);
        let span = (max_a - min_a).max(0.08);

        let mut lb_entries = Vec::new();
        for (name, mean_auc, assay_cnt) in means {
            let score = ((40.0 + 48.0 * ((mean_auc - min_a) / span).clamp(0.0, 1.0)).clamp(38.0, 89.0) * 10.0).round() as f32 / 10.0;
            let key = normalize_arena_key(&name);
            if key.len() >= 3 {
                out.entry(key).or_insert(ProteinGymEntry { display_name: name.clone(), mean_auc: mean_auc as f32, score });
            }
            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: name,
                model_id: None,
                provider_or_org: Some("ProteinGym".into()),
                raw_score: ((mean_auc * 1000.0).round() / 1000.0) as f32,
                normalized_score: score,
                unit_label: "AUC".into(),
                detail_note: Some(format!("{assay_cnt} assays")),
            });
        }
        (out, Some(build_source_leaderboard(sid, title, "Bio / DNA", "Mean AUC", url, false, lb_entries)))
    }

    async fn fetch_proteingym_clinical(&self) -> (HashMap<String, ProteinGymEntry>, Option<SourceLeaderboard>) {
        let mut out = HashMap::new();
        let Ok(resp) = self.client.get(PROTEINGYM_CLIN_CSV_URL).timeout(std::time::Duration::from_secs(12)).send().await else { return (out, None); };
        let Ok(text) = resp.text().await else { return (out, None); };
        let mut rdr = csv::ReaderBuilder::new().has_headers(true).flexible(true).from_reader(text.as_bytes());
        let mut lb_entries = Vec::new();
        for rec in rdr.records().flatten() {
            let name = rec.get(2).unwrap_or("").trim();
            let kind = rec.get(3).unwrap_or("").trim();
            let Some(auc) = rec.get(4).and_then(|s| s.trim().parse::<f64>().ok()) else { continue; };
            if name.is_empty() || !auc.is_finite() { continue; }
            let score = ((auc * 95.0).clamp(35.0, 92.0) * 10.0).round() as f32 / 10.0;
            let key = normalize_arena_key(name);
            if key.len() >= 3 {
                out.entry(key).or_insert(ProteinGymEntry { display_name: name.to_string(), mean_auc: auc as f32, score });
            }
            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: name.to_string(),
                model_id: None,
                provider_or_org: (!kind.is_empty()).then(|| kind.to_string()),
                raw_score: ((auc * 1000.0).round() / 1000.0) as f32,
                normalized_score: score,
                unit_label: "AUC".into(),
                detail_note: (!kind.is_empty()).then(|| kind.to_string()),
            });
        }
        let lb = (!lb_entries.is_empty()).then(|| build_source_leaderboard(
            "pg_clinical_subs", "ProteinGym — Clinical Variants AUC", "Bio / DNA", "Clinical AUC", PROTEINGYM_CLIN_CSV_URL, false, lb_entries
        ));
        (out, lb)
    }
}
