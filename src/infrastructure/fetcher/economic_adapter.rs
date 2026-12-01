use std::collections::HashMap;
use reqwest::Client;
use serde::Deserialize;
use crate::domain::economic::EconomicScores;
use super::helpers::normalize;

#[derive(Deserialize)]
struct AiiqSimpleResp {
    #[serde(default)]
    models: Vec<AiiqSimpleRow>,
}

#[derive(Deserialize)]
struct AiiqSimpleRow {
    name: Option<String>,
    provider: Option<String>,
    score: Option<f64>,
}

pub struct EconomicBenchmarkAdapter {
    client: Client,
}

impl EconomicBenchmarkAdapter {
    pub fn new(client: Client) -> Self {
        Self { client }
    }

    pub async fn fetch_all(&self) -> HashMap<String, EconomicScores> {
        let mut map: HashMap<String, EconomicScores> = HashMap::new();

        let rli_fut = self.fetch_rli();
        let clar_fut = self.fetch_swe_clar();
        let web_fut = self.fetch_webarena();
        let mle_fut = self.fetch_mle_bench();
        let osworld_fut = self.fetch_osworld_live();
        let gdp_fut = self.fetch_gdpval_live();

        let (rli_res, clar_res, web_res, mle_res, os_res, gdp_res) =
            tokio::join!(rli_fut, clar_fut, web_fut, mle_fut, osworld_fut, gdp_fut);

        if let Ok(rli) = rli_res {
            for (k, val) in rli {
                map.entry(k).or_default().rli_automation_rate = Some(val);
            }
        }
        if let Ok(clar) = clar_res {
            for (k, (imp, clr)) in clar {
                let entry = map.entry(k).or_default();
                entry.swe_clar_impl = Some(imp);
                entry.swe_clar_clarif = Some(clr);
            }
        }
        if let Ok(web) = web_res {
            for (k, val) in web {
                map.entry(k).or_default().web_arena_success = Some(val);
            }
        }
        if let Ok(mle) = mle_res {
            for (k, (score, medals)) in mle {
                let entry = map.entry(k).or_default();
                entry.mle_bench_score = Some(score);
                entry.mle_bench_medals = Some(medals);
            }
        }
        if let Ok(os) = os_res {
            for (k, val) in os {
                map.entry(k).or_default().os_world_success = Some(val);
            }
        }
        if let Ok(gdp) = gdp_res {
            for (k, val) in gdp {
                let entry = map.entry(k).or_default();
                entry.swe_lancer_score = Some(val);
            }
        }

        map
    }

    /// 1. Remote Labor Index (RLI) from Scale AI / CAIS
    async fn fetch_rli(&self) -> Result<HashMap<String, f32>, String> {
        let resp = self.client
            .get("https://labs.scale.com/leaderboard/rli")
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let html = resp.text().await.map_err(|e| e.to_string())?;
        let mut results = HashMap::new();

        let mut cur = &html[..];
        while let Some(pos) = cur.find("\"model\":\"") {
            cur = &cur[pos + 9..];
            if let Some(end_m) = cur.find('"') {
                let model_name = &cur[..end_m];
                cur = &cur[end_m..];
                if let Some(s_pos) = cur[..cur.len().min(120)].find("\"score\":") {
                    let s_str = &cur[s_pos + 8..];
                    let num_end = s_str.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s_str.len());
                    if let Ok(score) = s_str[..num_end].parse::<f32>() {
                        results.insert(normalize(model_name), score);
                    }
                }
            }
        }
        Ok(results)
    }

    /// 2. SWE-Clar from Upwork official repository
    async fn fetch_swe_clar(&self) -> Result<HashMap<String, (f32, f32)>, String> {
        let resp = self.client
            .get("https://raw.githubusercontent.com/upwork/SWE-Clar/master/README.md")
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let md = resp.text().await.map_err(|e| e.to_string())?;
        let mut results = HashMap::new();

        for line in md.lines() {
            if !line.contains('|') || line.contains("Coding model") || line.contains("---") {
                continue;
            }
            let parts: Vec<&str> = line.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
            if parts.len() >= 3 {
                let model_raw = parts[0];
                let impl_raw = parts[1].replace("**", "").replace("<u>", "").replace("</u>", "");
                let clar_raw = parts[2].replace("**", "").replace("<u>", "").replace("</u>", "");

                let impl_num = impl_raw.split_whitespace().next().and_then(|s| s.parse::<f32>().ok());
                let clar_num = clar_raw.split_whitespace().next().and_then(|s| s.parse::<f32>().ok());

                if let (Some(imp), Some(clr)) = (impl_num, clar_num) {
                    results.insert(normalize(model_raw), (imp, clr));
                }
            }
        }
        Ok(results)
    }

    /// 3. WebArena official Google Sheet CSV export
    async fn fetch_webarena(&self) -> Result<HashMap<String, f32>, String> {
        let resp = self.client
            .get("https://docs.google.com/spreadsheets/d/1M801lEpBbKSNwP-vDBkC_pF7LdyGU1f_ufZb_NWNBZQ/export?format=csv")
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let csv = resp.text().await.map_err(|e| e.to_string())?;
        let mut results = HashMap::new();

        for line in csv.lines().skip(1) {
            let cols: Vec<&str> = line.split(',').collect();
            if cols.len() >= 5 {
                let model = cols[3].trim();
                let success_str = cols[4].trim();
                if let Ok(rate) = success_str.parse::<f32>() {
                    results.insert(normalize(model), rate);
                }
            }
        }
        Ok(results)
    }

    /// 4. MLE-bench from OpenAI repository README
    async fn fetch_mle_bench(&self) -> Result<HashMap<String, (f32, String)>, String> {
        let resp = self.client
            .get("https://raw.githubusercontent.com/openai/mle-bench/main/README.md")
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let md = resp.text().await.map_err(|e| e.to_string())?;
        let mut results = HashMap::new();

        for line in md.lines() {
            if !line.contains('|') || line.contains("LLM(s) used") || line.contains("---") {
                continue;
            }
            let parts: Vec<&str> = line.split('|').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
            if parts.len() >= 6 {
                let llm_used = parts[1];
                let low = parts[2].split('±').next().unwrap_or("").trim();
                let med = parts[3].split('±').next().unwrap_or("").trim();
                let high = parts[4].split('±').next().unwrap_or("").trim();
                let all_str = parts[5].split('±').next().unwrap_or("").trim();

                if let Ok(all_score) = all_str.parse::<f32>() {
                    let medals = format!("Low: {low}% | Med: {med}% | High: {high}%");
                    results.insert(normalize(llm_used), (all_score, medals));
                }
            }
        }
        Ok(results)
    }

    /// 5. Live OSWorld-Verified submissions from AIIQ API (100% dynamic, zero hardcoding)
    async fn fetch_osworld_live(&self) -> Result<HashMap<String, f32>, String> {
        self.fetch_aiiq_economic("https://www.aiiq.org/api/rankings/osworld-verified").await
    }

    /// 6. Live GDPval-AA v2 knowledge work & economic value leaderboard
    async fn fetch_gdpval_live(&self) -> Result<HashMap<String, f32>, String> {
        self.fetch_aiiq_economic("https://www.aiiq.org/api/rankings/gdpval-aa-v2").await
    }

    async fn fetch_aiiq_economic(&self, url: &str) -> Result<HashMap<String, f32>, String> {
        let resp = self.client
            .get(url)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let body = resp.json::<AiiqSimpleResp>().await.map_err(|e| e.to_string())?;
        let mut out = HashMap::new();
        for row in body.models {
            let (Some(name), Some(score)) = (row.name, row.score) else { continue; };
            let s = ((score as f32).clamp(0.0, 100.0) * 10.0).round() / 10.0;
            out.insert(normalize(&name), s);
            if let Some(prov) = row.provider {
                let pn = normalize(&format!("{prov} {name}"));
                out.entry(pn).or_insert(s);
            }
        }
        Ok(out)
    }
}
