use std::collections::{HashMap, HashSet};
use serde::Deserialize;
use crate::domain::harness::{HarnessCategory, HarnessProfile};
use crate::domain::harness_theme::{classify_harness_theme, HarnessTheme};
use super::awesome_discovery::{
    enrich_repos_via_ungh, parse_awesome_markdown, search_github_topic_repos, DiscoveredGitHubRepo,
};

const COMFY_NODES_URL: &str = "https://raw.githubusercontent.com/Comfy-Org/ComfyUI-Manager/main/custom-node-list.json";
const COMFY_STATS_URL: &str = "https://raw.githubusercontent.com/Comfy-Org/ComfyUI-Manager/main/github-stats.json";

const CREATIVE_GH_QUERIES: &[(&str, usize, HarnessTheme)] = &[
    ("org:Comfy-Org+stars:>200", 15, HarnessTheme::Multimodal),
    ("topic:comfyui+stars:>2000", 18, HarnessTheme::Image),
    ("topic:text-to-video+stars:>3000", 10, HarnessTheme::Video),
    ("topic:stable-diffusion+stars:>10000", 12, HarnessTheme::Image),
    ("topic:text-to-speech+stars:>5000", 10, HarnessTheme::Audio),
    ("gaussian-splatting+stars:>2000", 8, HarnessTheme::ThreeD),
];

const MULTI_HARNESS_FEEDS: &[(&str, &[&str], HarnessTheme)] = &[
    (
        "https://raw.githubusercontent.com/rafska/awesome-local-llm/main/README.md",
        &["agent frameworks", "model context protocol", "retrieval-augmented", "computer use", "browser automation"],
        HarnessTheme::LlmAgents,
    ),
    (
        "https://raw.githubusercontent.com/steven2358/awesome-generative-ai/master/README.md",
        &["image", "video", "audio", "speech", "music", "agents", "custom interfaces", "coding assistants"],
        HarnessTheme::LlmAgents,
    ),
    (
        "https://raw.githubusercontent.com/filipecalegario/awesome-generative-ai/main/README.md",
        &["image", "video", "audio", "speech", "multimodal", "autonomous llm", "multi-agents", "rag", "vibe coding"],
        HarnessTheme::Image,
    ),
    (
        "https://raw.githubusercontent.com/MrNeRF/awesome-3D-gaussian-splatting/main/README.md",
        &["official reference", "community implementations", "editors", "frameworks"],
        HarnessTheme::ThreeD,
    ),
];

#[derive(Deserialize)]
struct ComfyNodeRoot {
    #[serde(default)]
    custom_nodes: Vec<ComfyNodeEntry>,
}

#[derive(Deserialize)]
struct ComfyNodeEntry {
    #[serde(default)]
    title: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    reference: String,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct ComfyRepoStat {
    #[serde(default)]
    stars: u64,
    #[serde(default)]
    last_update: String,
}

/// Discovers AI harnesses across Video, 3D, Image, Audio, Multimodal, LLM Agents & Coding (Zero Hardcoding).
pub async fn fetch_multimodal_harnesses(client: &reqwest::Client) -> Vec<HarnessProfile> {
    let (md_candidates, gh_candidates, comfy_profiles) = tokio::join!(
        fetch_multi_markdown_candidates(client),
        fetch_creative_github_candidates(client),
        fetch_comfy_manager_harnesses(client),
    );

    let mut seen_slugs: HashSet<String> = HashSet::new();
    let mut profiles = Vec::new();
    for (repo, hint) in gh_candidates {
        let low_desc = repo.description.to_lowercase();
        if low_desc.contains("[archived]") || low_desc.contains("superseded by") {
            continue;
        }
        if !seen_slugs.insert(repo.slug.to_lowercase()) {
            continue;
        }
        let org = repo.slug.split('/').next().unwrap_or("Community").to_string();
        let theme = classify_harness_theme(&repo.section, &repo.name, &repo.description, Some(hint));
        let category = classify_multimodal_category(&repo.section, &repo.description, theme);
        profiles.push(HarnessProfile {
            name: clean_title(&repo.name, &repo.slug),
            repo_slug: repo.slug.clone(),
            org,
            category,
            theme,
            url: if repo.url.is_empty() { format!("https://github.com/{}", repo.slug) } else { repo.url },
            license: repo.license.unwrap_or_else(|| "Open-Source".into()),
            stars: repo.inline_stars,
            last_updated: if repo.pushed_at.is_empty() { "-".into() } else { repo.pushed_at.chars().take(10).collect() },
            best_score_pct: None,
            avg_score_pct: None,
            runs_count: 0,
            description: if repo.description.is_empty() { format!("{} ({})", repo.section, repo.slug) } else { repo.description },
        });
    }

    for cp in comfy_profiles {
        if cp.repo_slug.is_empty() || seen_slugs.insert(cp.repo_slug.to_lowercase()) {
            profiles.push(cp);
        }
    }

    let mut filtered_md: Vec<(DiscoveredGitHubRepo, HarnessTheme)> = Vec::new();
    for (repo, hint) in md_candidates {
        if seen_slugs.insert(repo.slug.to_lowercase()) {
            filtered_md.push((repo, hint));
        }
    }

    filtered_md.sort_by(|a, b| b.0.inline_stars.cmp(&a.0.inline_stars));
    filtered_md.truncate(50);

    let slugs: Vec<String> = filtered_md.iter().map(|(r, _)| r.slug.clone()).collect();
    let meta_map = enrich_repos_via_ungh(client, &slugs).await;
    for (c, hint) in filtered_md {
        let meta = meta_map.get(&c.slug.to_lowercase());
        let stars = meta.map(|m| m.stars).filter(|&s| s > 0).unwrap_or(c.inline_stars);
        let pushed = meta.map(|m| m.pushed_at.clone()).filter(|s| !s.is_empty()).unwrap_or_default();
        let desc = meta.and_then(|m| m.description.clone()).filter(|d| !d.is_empty()).unwrap_or(c.description.clone());
        let license = meta.and_then(|m| m.license.clone()).unwrap_or_else(|| "Open-Source".into());
        let org = c.slug.split('/').next().unwrap_or("Community").to_string();
        let theme = classify_harness_theme(&c.section, &c.name, &desc, Some(hint));
        let category = classify_multimodal_category(&c.section, &desc, theme);

        profiles.push(HarnessProfile {
            name: clean_title(&c.name, &c.slug),
            repo_slug: c.slug.clone(),
            org,
            category,
            theme,
            url: if c.url.is_empty() { format!("https://github.com/{}", c.slug) } else { c.url },
            license,
            stars,
            last_updated: if pushed.is_empty() { "-".into() } else { pushed.chars().take(10).collect() },
            best_score_pct: None,
            avg_score_pct: None,
            runs_count: 0,
            description: if desc.is_empty() { format!("{} ({})", c.section, c.slug) } else { desc },
        });
    }
    profiles
}

async fn fetch_creative_github_candidates(client: &reqwest::Client) -> Vec<(DiscoveredGitHubRepo, HarnessTheme)> {
    let mut set = tokio::task::JoinSet::new();
    for (idx, &(query, limit, hint)) in CREATIVE_GH_QUERIES.iter().enumerate() {
        let c = client.clone();
        set.spawn(async move { (idx, search_github_topic_repos(&c, query, limit).await, hint) });
    }
    let mut batches: Vec<Option<(Vec<DiscoveredGitHubRepo>, HarnessTheme)>> = vec![None; CREATIVE_GH_QUERIES.len()];
    while let Some(Ok((idx, items, hint))) = set.join_next().await {
        if idx < batches.len() { batches[idx] = Some((items, hint)); }
    }
    batches.into_iter().flatten().flat_map(|(items, hint)| items.into_iter().map(move |it| (it, hint))).collect()
}

async fn fetch_multi_markdown_candidates(client: &reqwest::Client) -> Vec<(DiscoveredGitHubRepo, HarnessTheme)> {
    let mut set = tokio::task::JoinSet::new();
    for (idx, &(url, secs, hint)) in MULTI_HARNESS_FEEDS.iter().enumerate() {
        let c = client.clone();
        set.spawn(async move {
            let txt = c.get(url).timeout(std::time::Duration::from_secs(10)).send().await.ok()?.text().await.ok()?;
            let items = parse_awesome_markdown(&txt, secs, &["archived", "book", "course", "papers", "datasets"]);
            Some((idx, items, hint))
        });
    }

    let mut batches: Vec<Option<(Vec<DiscoveredGitHubRepo>, HarnessTheme)>> = vec![None; MULTI_HARNESS_FEEDS.len()];
    while let Some(Ok(Some((idx, items, hint)))) = set.join_next().await {
        if idx < batches.len() {
            batches[idx] = Some((items, hint));
        }
    }

    let mut out = Vec::new();
    for (items, hint) in batches.into_iter().flatten() {
        for it in items {
            out.push((it, hint));
        }
    }
    out
}

async fn fetch_comfy_manager_harnesses(client: &reqwest::Client) -> Vec<HarnessProfile> {
    let (nodes_res, stats_res) = tokio::join!(
        client.get(COMFY_NODES_URL).timeout(std::time::Duration::from_secs(10)).send(),
        client.get(COMFY_STATS_URL).timeout(std::time::Duration::from_secs(10)).send(),
    );
    let (Ok(nr), Ok(sr)) = (nodes_res, stats_res) else { return Vec::new(); };
    let (Ok(ntxt), Ok(stxt)) = tokio::join!(nr.text(), sr.text()) else { return Vec::new(); };
    parse_comfy_manager_nodes(&ntxt, &stxt, 12)
}

/// Parses ComfyUI-Manager JSON registries dynamically and retains top starred harnesses per theme.
pub fn parse_comfy_manager_nodes(nodes_json: &str, stats_json: &str, max_per_theme: usize) -> Vec<HarnessProfile> {
    let Ok(root) = serde_json::from_str::<ComfyNodeRoot>(nodes_json) else { return Vec::new(); };
    let stats: HashMap<String, ComfyRepoStat> = serde_json::from_str(stats_json).unwrap_or_default();

    let mut candidates = Vec::new();
    let mut seen_slugs = HashSet::new();
    for n in root.custom_nodes {
        let Some(slug) = extract_github_repo_slug(&n.reference) else { continue };
        let slug_low = slug.to_lowercase();
        if !seen_slugs.insert(slug_low) { continue; }

        let stat = stats.get(&n.reference)
            .or_else(|| stats.get(n.reference.trim_end_matches('/')));
        let stars = stat.map(|s| s.stars).unwrap_or(0);
        if stars < 350 { continue; }

        let last_updated = stat.map(|s| s.last_update.chars().take(10).collect::<String>()).unwrap_or_else(|| "-".into());
        let theme = classify_harness_theme("ComfyUI Workflows", &n.title, &n.description, Some(HarnessTheme::Image));
        if matches!(theme, HarnessTheme::DevCoding) { continue; }

        candidates.push(HarnessProfile {
            name: clean_title(&n.title, &slug),
            repo_slug: slug.clone(),
            org: if n.author.trim().is_empty() { slug.split('/').next().unwrap_or("ComfyUI").into() } else { n.author.trim().into() },
            category: HarnessCategory::PipelineWorkflow,
            theme,
            url: n.reference.clone(),
            license: "Open-Source".into(),
            stars,
            last_updated,
            best_score_pct: None,
            avg_score_pct: None,
            runs_count: 0,
            description: n.description.split_whitespace().collect::<Vec<_>>().join(" "),
        });
    }

    candidates.sort_by(|a, b| b.stars.cmp(&a.stars).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let mut counts: HashMap<HarnessTheme, usize> = HashMap::new();
    let mut balanced = Vec::new();
    for p in candidates {
        let c = counts.entry(p.theme).or_insert(0);
        if *c < max_per_theme {
            *c += 1;
            balanced.push(p);
        }
    }
    balanced
}

fn extract_github_repo_slug(url: &str) -> Option<String> {
    let tail = url.trim().strip_prefix("https://github.com/")?;
    let mut parts = tail.split('/').filter(|p| !p.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?.trim_end_matches(".git");
    if owner.is_empty() || repo.is_empty() { None } else { Some(format!("{owner}/{repo}")) }
}

fn clean_title(title: &str, slug: &str) -> String {
    let t = title.trim();
    if t.len() >= 2 && t.len() <= 44 { t.to_string() } else { slug.split('/').last().unwrap_or(t).to_string() }
}

fn classify_multimodal_category(section: &str, desc: &str, theme: HarnessTheme) -> HarnessCategory {
    let blob = format!("{section} {desc}").to_lowercase();
    if matches!(theme, HarnessTheme::Image | HarnessTheme::Video | HarnessTheme::ThreeD | HarnessTheme::Audio) {
        HarnessCategory::PipelineWorkflow
    } else if blob.contains("vscode") || blob.contains("vs code") || blob.contains("jetbrains") || blob.contains("ide") {
        HarnessCategory::IdeExtension
    } else if blob.contains("cli") || blob.contains("terminal") {
        HarnessCategory::CliAgent
    } else {
        HarnessCategory::PipelineWorkflow
    }
}
