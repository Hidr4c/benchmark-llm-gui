use std::collections::HashSet;
use serde::Deserialize;

/// Purely tag-, pipeline-, and recency-driven Hugging Face Hub discovery queries (zero hardcoded model catalogs).
const HF_ENDPOINTS: [&str; 25] = [
    "https://huggingface.co/api/models?filter=gguf&sort=downloads&direction=-1&limit=160",
    "https://huggingface.co/api/models?filter=gguf&sort=trendingScore&direction=-1&limit=60",
    "https://huggingface.co/api/models?filter=gguf&sort=likes&direction=-1&limit=60",
    "https://huggingface.co/api/models?filter=dna&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?filter=genomics&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?filter=protein&sort=downloads&direction=-1&limit=15",
    "https://huggingface.co/api/models?filter=medical&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?filter=chemistry&sort=downloads&direction=-1&limit=15",
    "https://huggingface.co/api/models?filter=physics&sort=downloads&direction=-1&limit=15",
    "https://huggingface.co/api/models?filter=weather&sort=downloads&direction=-1&limit=12",
    "https://huggingface.co/api/models?search=verilog&sort=downloads&direction=-1&limit=12",
    "https://huggingface.co/api/models?pipeline_tag=robotics&sort=downloads&direction=-1&limit=15",
    "https://huggingface.co/api/models?filter=text-to-music&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?search=ace-step&sort=downloads&direction=-1&limit=10",
    "https://huggingface.co/api/models?search=YuE&sort=downloads&direction=-1&limit=10",
    "https://huggingface.co/api/models?search=songgeneration&sort=downloads&direction=-1&limit=10",
    "https://huggingface.co/api/models?pipeline_tag=image-text-to-text&sort=downloads&direction=-1&limit=30",
    "https://huggingface.co/api/models?author=Comfy-Org&sort=downloads&direction=-1&limit=35",
    "https://huggingface.co/api/models?pipeline_tag=text-to-image&sort=downloads&direction=-1&limit=25",
    "https://huggingface.co/api/models?pipeline_tag=text-to-video&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?pipeline_tag=image-to-video&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?pipeline_tag=image-to-3d&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?pipeline_tag=text-to-3d&sort=downloads&direction=-1&limit=15",
    "https://huggingface.co/api/models?pipeline_tag=text-to-audio&sort=downloads&direction=-1&limit=20",
    "https://huggingface.co/api/models?pipeline_tag=text-to-speech&sort=downloads&direction=-1&limit=20",
];

#[derive(Deserialize, Debug, Clone)]
pub struct HfSafetensors {
    #[serde(default)]
    pub total: Option<u64>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct HfModelItem {
    pub id: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub likes: u64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub pipeline_tag: Option<String>,
    #[serde(rename = "createdAt", default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub safetensors: Option<HfSafetensors>,
}

impl HfModelItem {
    pub fn safetensors_params_b(&self) -> Option<f32> {
        let total = self.safetensors.as_ref()?.total? as f64;
        let b = (total / 1_000_000_000.0) as f32;
        if (0.05..=2500.0).contains(&b) { Some((b * 10.0).round() / 10.0) } else { None }
    }
}

pub struct HuggingFaceAdapter {
    client: reqwest::Client,
}

impl HuggingFaceAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    async fn fetch_endpoint_client(client: reqwest::Client, url: &'static str) -> Vec<HfModelItem> {
        let expanded = format!(
            "{url}&expand%5B%5D=downloads&expand%5B%5D=likes&expand%5B%5D=tags&expand%5B%5D=pipeline_tag&expand%5B%5D=createdAt&expand%5B%5D=safetensors"
        );
        if let Ok(res) = client.get(&expanded).send().await {
            if let Ok(items) = res.json::<Vec<HfModelItem>>().await {
                return items;
            }
        }
        Vec::new()
    }

    pub async fn fetch_models(&self) -> Result<Vec<HfModelItem>, String> {
        let mut seen = HashSet::new();
        let mut all = Vec::new();
        let futs = HF_ENDPOINTS.iter().map(|url| Self::fetch_endpoint_client(self.client.clone(), url));
        for batch_opt in super::helpers::join_indexed(futs).await {
            if let Some(batch) = batch_opt {
                for item in batch {
                    if seen.insert(item.id.clone()) {
                        all.push(item);
                    }
                }
            }
        }

        if all.is_empty() {
            return Err("No models retrieved from Hugging Face Hub".into());
        }
        Ok(all)
    }
}
