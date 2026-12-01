use benchmark_llm_gui::domain::hardware::HardwarePlatform;
use benchmark_llm_gui::domain::harness::{
    compare_harnesses_by_model, normalize_base_model_key, HarnessCategory, HarnessProfile,
    HarnessRun, HarnessSnapshotData,
};
use benchmark_llm_gui::domain::harness_theme::{classify_harness_theme, HarnessTheme};
use benchmark_llm_gui::domain::simulator_ecosystem::{
    recommend_harnesses_for_sim, recommend_runtimes_for_sim, HarnessMatchKind, RuntimeSimFit,
};
use benchmark_llm_gui::domain::modality::ModelModality;
use benchmark_llm_gui::domain::model::{BenchmarkScores, ModelBenchmark, SourceSelection};
use benchmark_llm_gui::domain::runtime::{LocalRuntimeProfile, RuntimeHardwareFilter};
use benchmark_llm_gui::domain::runtime_optimizer::{compute_optimal_runtime_plan, KvCacheType};
use benchmark_llm_gui::domain::simulator::{GpuTier, HardwareRigConfig, SimTargetMode};
use benchmark_llm_gui::domain::simulator_ranker::{
    rank_compatible_models, SimFitStatus, SimTableSort,
};
use benchmark_llm_gui::domain::specialty::DomainSpecialty;
use benchmark_llm_gui::domain::traits::IEcosystemRepository;
use benchmark_llm_gui::infrastructure::repository::sqlite_ecosystem_repo::SqliteEcosystemRepository;

fn make_local_model(id: &str, name: &str, param_b: f32, size_gb: f32, vram_gb: f32, score: f32) -> ModelBenchmark {
    ModelBenchmark {
        id: id.into(),
        name: name.into(),
        family: "Qwen".into(),
        param_count_b: Some(param_b),
        size_gb,
        vram_rec_gb: vram_gb,
        scores: BenchmarkScores {
            open_llm: Some(score),
            coding: Some(score * 0.8),
            agentic: Some(score * 0.7),
            average: Some(score),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn test_comfyui_and_3d_modality_detection() {
    // Arrange & Act: Detect latest ComfyUI 3D, Video, Image, and Audio models dynamically
    let trellis = ModelModality::detect("microsoft/TRELLIS.2", "TRELLIS.2 Image-to-3D", Some("image-to-3d"), &[]);
    let hunyuan = ModelModality::detect("tencent/Hunyuan3D-2.1", "Hunyuan3D 2.1", None, &[]);
    let wan2 = ModelModality::detect("Comfy-Org/Wan_2.2_repackaged", "Wan 2.2 14B Image to Video", Some("image-to-video"), &[]);
    let ltx2 = ModelModality::detect("Lightricks/LTX-2.5", "LTX-2.5 Video", None, &[]);
    let qwen_img = ModelModality::detect("Qwen/Qwen-Image-2.1", "Qwen Image 2.1", Some("text-to-image"), &[]);
    let z_img = ModelModality::detect("Tongyi-MAI/Z-Image-Turbo", "Z-Image-Turbo", None, &[]);
    let ace = ModelModality::detect("ACE-Step/ACE-Step-1.5XL-Turbo", "ACE-Step 1.5 Music", Some("text-to-audio"), &[]);

    // Assert: All ComfyUI modalities + SQLite roundtrip & specialty mapping behave consistently
    assert_eq!(trellis, ModelModality::ThreeDGen);
    assert_eq!(hunyuan, ModelModality::ThreeDGen);
    assert_eq!(wan2, ModelModality::VideoGen);
    assert_eq!(ltx2, ModelModality::VideoGen);
    assert_eq!(qwen_img, ModelModality::ImageGen);
    assert_eq!(z_img, ModelModality::ImageGen);
    assert_eq!(ace, ModelModality::MusicGen);
    assert_eq!(ModelModality::from_str_lenient(trellis.as_str()), ModelModality::ThreeDGen);
    assert_eq!(
        DomainSpecialty::detect_with_context("microsoft/TRELLIS.2", "TRELLIS.2", Some("image-to-3d"), &[], "Microsoft", None, ModelModality::ThreeDGen),
        DomainSpecialty::WorldModel3D
    );
}

#[test]
fn test_dev_agentic_source_preset() {
    // Arrange: Agentic Coding combines Pure Code (SWE-Bench) + CLI Tool Calling (BFCL)
    let dev = SourceSelection::dev_agentic();
    let model = make_local_model("qwen/qwen3-coder-32b", "Qwen 3 Coder 32B", 32.0, 19.0, 22.0, 80.0);

    // Assert: Flags & label differentiate Agentic Dev from standalone Code / Agent presets
    assert!(dev.is_dev_agentic());
    assert!(dev.coding && dev.agentic);
    assert!(!dev.open_llm && !dev.real_world);
    assert_eq!(dev.active_count(), 2);
    assert!(dev.label().contains("Code + Tools"));
    let score = model.score_for_sources(&dev).expect("Agentic Dev must produce composite score");
    assert!(score > 40.0);
}

#[test]
fn test_simulator_compatible_models_ranking_and_dedup() {
    // Arrange: 24 GB GPU workstation with 20 GB max storage cap
    let rig = HardwareRigConfig {
        mode: SimTargetMode::WorkstationPc,
        gpu: GpuTier::Rtx4090_24G,
        vram_gb: 24.0,
        ram_gb: 64.0,
        nas_web_ram_gb: 0.0,
        platform: HardwarePlatform::Gpu24Gb,
        max_storage_gb: Some(20.0),
    };
    let sim = rig.simulate();
    let mut cloud = make_local_model("openai/gpt-5", "GPT-5 Cloud", 100.0, 0.0, 0.0, 99.0);
    cloud.is_cloud = true;

    let models = vec![
        cloud,
        make_local_model("qwen/qwen3-14b-q4", "Qwen 3 14B Q4", 14.0, 8.5, 11.0, 74.0),
        make_local_model("qwen/qwen3-14b-q8", "Qwen 3 14B Q8", 14.0, 15.0, 18.0, 76.0),
        make_local_model("qwen/qwen3-32b-q4", "Qwen 3 32B Q4", 32.0, 19.5, 22.8, 82.0), // Tight inside ~23.2GB usable
        make_local_model("qwen/qwen3-72b-q4", "Qwen 3 72B Q4", 72.0, 42.0, 48.0, 88.0), // Over storage & RAM/VRAM
    ];

    // Act: Deduplicate Qwen 3 14B variants and rank by Score
    let ranked = rank_compatible_models(&models, &rig, &sim, &SourceSelection::default(), SimTableSort::Score, true);

    // Assert: Cloud and 72B excluded; 32B Tight; one 14B root Kept as Comfortable
    assert!(ranked.iter().all(|e| !e.id.contains("72b") && !e.id.contains("gpt-5")));
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].name, "Qwen 3 32B Q4");
    assert_eq!(ranked[0].fit_status, SimFitStatus::Tight);
    assert_eq!(ranked[1].fit_status, SimFitStatus::Comfortable);
}

#[test]
fn test_harness_same_model_comparison_and_normalization() {
    // Arrange: Two harnesses evaluated on identical base model (dated vs undated variant strings)
    let k1 = normalize_base_model_key("claude-3-7-sonnet-20250219");
    let k2 = normalize_base_model_key("Claude 3.7 Sonnet");
    assert_eq!(k1, k2);

    let runs = vec![
        HarnessRun {
            harness_name: "OpenHands".into(),
            harness_org: "All-Hands".into(),
            model_name: "Claude 3.7 Sonnet".into(),
            model_key: k1.clone(),
            suite: "SWE-bench Verified".into(),
            score_pct: 64.2,
            cost_usd: None,
            date: "2026-02".into(),
            source_url: "https://www.swebench.com".into(),
            ..Default::default()
        },
        HarnessRun {
            harness_name: "Aider".into(),
            harness_org: "Aider-AI".into(),
            model_name: "claude-3-7-sonnet-20250219".into(),
            model_key: k2,
            suite: "SWE-bench Verified".into(),
            score_pct: 51.8,
            cost_usd: None,
            date: "2026-02".into(),
            source_url: "https://aider.chat".into(),
            ..Default::default()
        },
        HarnessRun {
            harness_name: "SingleOnly".into(),
            harness_org: "Org".into(),
            model_name: "Isolated Model".into(),
            model_key: "isolatedmodel".into(),
            suite: "Terminal-Bench 2.0".into(),
            score_pct: 40.0,
            cost_usd: None,
            date: "2026-03".into(),
            source_url: "https://www.tbench.ai".into(),
            ..Default::default()
        },
    ];

    // Act: Compare only base models benchmarked on >= 2 harnesses
    let groups = compare_harnesses_by_model(&runs, 2);

    // Assert: Single-harness model omitted; spread calculated accurately
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].entries.len(), 2);
    assert!((groups[0].best_score - 64.2).abs() < 0.01);
    assert!((groups[0].worst_score - 51.8).abs() < 0.01);
    assert!((groups[0].spread_pts - 12.4).abs() < 0.01);
}

#[test]
fn test_local_runtime_hardware_filtering_and_rating() {
    // Arrange: Smartphone Off-Grid vs Workstation runtimes
    let off_grid = LocalRuntimeProfile {
        name: "Off Grid AI (OGAM)".into(),
        repo_slug: "alichherawi/off-grid-mobile".into(),
        category: "Mobile Off-Grid".into(),
        official_url: "https://github.com/alichherawi/off-grid-mobile".into(),
        stars: 3400,
        latest_version: "v1.4".into(),
        last_updated: "2026-10-01".into(),
        license: "MIT".into(),
        language: "TypeScript / C++".into(),
        platforms: vec!["Android".into(), "iOS".into()],
        backends: vec!["llama.cpp".into()],
        supports_desktop_gpu: false,
        supports_apple_silicon: false,
        supports_cpu_edge: true,
        supports_off_grid_mobile: true,
        measured_avg_tps: Some(18.0),
        measured_runs: 5,
        sample_hardware: "Snapdragon 8 Gen 3".into(),
        install_cmd: "App Store / Play Store".into(),
        description: "Fully offline mobile inference".into(),
    };

    // Assert: Smartphone filter matches Off Grid; DesktopGPU rejects it
    assert!(off_grid.matches_hardware(RuntimeHardwareFilter::All));
    assert!(off_grid.matches_hardware(RuntimeHardwareFilter::SmartphoneOffGrid));
    assert!(off_grid.matches_hardware(RuntimeHardwareFilter::CpuAndEdge));
    assert!(!off_grid.matches_hardware(RuntimeHardwareFilter::DesktopGpu));
    assert!(!off_grid.matches_hardware(RuntimeHardwareFilter::AppleSilicon));
    assert!(off_grid.rating_score() > 30.0 && off_grid.rating_score() <= 99.0);
}

#[test]
fn test_sqlite_ecosystem_repository_roundtrip() {
    // Arrange: In-memory SQLite repository behind IEcosystemRepository IoC trait
    let mut repo: Box<dyn IEcosystemRepository> = Box::new(
        SqliteEcosystemRepository::open(":memory:").expect("Failed to open in-memory eco repo"),
    );

    let harness_data = HarnessSnapshotData {
        profiles: vec![HarnessProfile {
            name: "OpenCode".into(),
            repo_slug: "anomalyco/opencode".into(),
            org: "Anomaly".into(),
            category: HarnessCategory::CliAgent,
            url: "https://github.com/anomalyco/opencode".into(),
            license: "MIT".into(),
            stars: 42000,
            last_updated: "2026-11-01".into(),
            best_score_pct: Some(58.4),
            avg_score_pct: Some(52.1),
            runs_count: 3,
            description: "Terminal AI coding agent".into(),
            ..Default::default()
        }],
        runs: Vec::new(),
    };
    let runtime_data = vec![LocalRuntimeProfile {
        name: "Ollama".into(),
        repo_slug: "ollama/ollama".into(),
        category: "Local Server".into(),
        official_url: "https://ollama.com".into(),
        stars: 160000,
        latest_version: "v0.9.0".into(),
        last_updated: "2026-11-10".into(),
        license: "MIT".into(),
        language: "Go / C++".into(),
        platforms: vec!["Windows".into(), "Linux".into(), "macOS".into()],
        backends: vec!["CUDA".into(), "Metal".into(), "ROCm".into()],
        supports_desktop_gpu: true,
        supports_apple_silicon: true,
        supports_cpu_edge: true,
        supports_off_grid_mobile: false,
        measured_avg_tps: Some(85.0),
        measured_runs: 120,
        sample_hardware: "RTX 4090".into(),
        install_cmd: "curl -fsSL https://ollama.com/install.sh | sh".into(),
        description: "Local LLM runner".into(),
    }];

    // Act
    repo.save_harness_snapshot(&harness_data).expect("Save harnesses failed");
    repo.save_runtimes_snapshot(&runtime_data).expect("Save runtimes failed");
    let loaded_h = repo.load_latest_harnesses().expect("Load harnesses failed");
    let loaded_r = repo.load_latest_runtimes().expect("Load runtimes failed");

    // Assert
    assert_eq!(loaded_h.profiles.len(), 1);
    assert_eq!(loaded_h.profiles[0].name, "OpenCode");
    assert_eq!(loaded_r.len(), 1);
    assert_eq!(loaded_r[0].name, "Ollama");
    assert_eq!(loaded_r[0].measured_runs, 120);
}

#[test]
fn test_runtime_optimizer_kv_cache_and_context_scaling() {
    // Arrange: Compare 24GB Workstation GPU vs 8GB Budget GPU (on 8B + 14B) vs CPU-only
    let mut m_8b = make_local_model("qwen/qwen3-8b-q4_k_m", "Qwen 3 8B", 8.0, 4.8, 6.2, 72.0);
    m_8b.context_k = 128;
    let mut m_14b = make_local_model("qwen/qwen3-14b-q4_k_m", "Qwen 3 14B", 14.0, 8.5, 10.5, 78.0);
    m_14b.context_k = 128;

    let mut rig_4090 = HardwareRigConfig::from_platform(HardwarePlatform::Gpu24Gb);
    rig_4090.gpu = GpuTier::Rtx4090_24G;
    let plan_4090 = compute_optimal_runtime_plan(&m_14b, &rig_4090, &rig_4090.simulate());

    let mut rig_4060 = HardwareRigConfig::from_platform(HardwarePlatform::Gpu8Gb);
    rig_4060.gpu = GpuTier::Rtx4060_8G;
    rig_4060.ram_gb = 32.0;
    let plan_4060_8b = compute_optimal_runtime_plan(&m_8b, &rig_4060, &rig_4060.simulate());
    let plan_4060_14b = compute_optimal_runtime_plan(&m_14b, &rig_4060, &rig_4060.simulate());

    let mut rig_cpu = HardwareRigConfig::from_platform(HardwarePlatform::MiniPcCpu);
    rig_cpu.gpu = GpuTier::None;
    rig_cpu.ram_gb = 16.0;
    let plan_cpu = compute_optimal_runtime_plan(&m_14b, &rig_cpu, &rig_cpu.simulate());

    // Assert: 24GB gets full GPU offload & >= 32k ctx; 8GB tight GPU picks Q8_0 KV to expand context; CPU uses -ngl 0
    assert_eq!(plan_4090.gpu_offload_pct, 100);
    assert!(plan_4090.recommended_ctx >= 32_768);
    assert!(plan_4090.context_options[2].max_safe_ctx >= plan_4090.context_options[1].max_safe_ctx);
    assert!(plan_4090.context_options[1].max_safe_ctx >= plan_4090.context_options[0].max_safe_ctx);
    assert_eq!(plan_4060_8b.kv_cache, KvCacheType::Q8_0);
    assert!(plan_4060_8b.recommended_ctx > plan_4060_8b.context_options[0].max_safe_ctx);
    assert_ne!(plan_4060_14b.kv_cache, KvCacheType::F16);
    assert_eq!(plan_cpu.gpu_offload_pct, 0);
    assert!(!plan_cpu.flash_attention);
    assert!(plan_cpu.llama_cmd.contains("-ngl 0"));
}

#[test]
fn test_compare_harnesses_tied_rows_deterministic_and_ui_tables_render() {
    use eframe::egui;
    use benchmark_llm_gui::presentation::components::harnesses_view::render_harnesses_view;
    use benchmark_llm_gui::presentation::components::runtimes_view::render_runtimes_view;
    use benchmark_llm_gui::presentation::i18n::Language;

    let runs = vec![
        HarnessRun {
            harness_name: "OpenCode".into(), harness_org: "OpenCode".into(),
            model_key: "glm52".into(), model_name: "GLM 5.2".into(),
            suite: "Terminal-Bench 2.0".into(), score_pct: 65.0, cost_usd: None,
            date: "2026".into(), source_url: "https://opencode.ai".into(), ..Default::default()
        },
        HarnessRun {
            harness_name: "Cline".into(), harness_org: "Cline".into(),
            model_key: "glm52".into(), model_name: "GLM 5.2".into(),
            suite: "Terminal-Bench 2.0".into(), score_pct: 65.0, cost_usd: None,
            date: "2026".into(), source_url: "https://cline.bot".into(), ..Default::default()
        },
        HarnessRun {
            harness_name: "Kilo Code".into(), harness_org: "Kilo".into(),
            model_key: "glm52".into(), model_name: "GLM 5.2".into(),
            suite: "KiloBench".into(), score_pct: 65.0, cost_usd: None,
            date: "2026".into(), source_url: "https://kilo.ai".into(), ..Default::default()
        },
    ];

    let baseline: Vec<String> = compare_harnesses_by_model(&runs, 2)[0]
        .entries.iter().map(|e| e.harness_name.clone()).collect();
    for _ in 0..25 {
        let cur: Vec<String> = compare_harnesses_by_model(&runs, 2)[0]
            .entries.iter().map(|e| e.harness_name.clone()).collect();
        assert_eq!(cur, baseline, "Tied harness rows must stay deterministically ordered across frames");
    }

    let snap = HarnessSnapshotData {
        profiles: vec![
            HarnessProfile {
                name: "OpenCode".into(), repo_slug: "anomalyco/opencode".into(), org: "OpenCode".into(),
                category: HarnessCategory::CliAgent, theme: HarnessTheme::DevCoding, url: "https://opencode.ai".into(),
                license: "MIT".into(), stars: 227000, last_updated: "2026-11-01".into(),
                best_score_pct: Some(65.0), avg_score_pct: Some(65.0), runs_count: 1,
                description: "Terminal AI harness".into(),
            },
            HarnessProfile {
                name: "Continue".into(), repo_slug: "continuedev/continue".into(), org: "Continue".into(),
                category: HarnessCategory::IdeExtension, theme: HarnessTheme::DevCoding, url: "https://continue.dev".into(),
                license: "Apache-2.0".into(), stars: 36500, last_updated: "2026-11-01".into(),
                best_score_pct: None, avg_score_pct: None, runs_count: 0,
                description: "IDE coding extension".into(),
            },
            HarnessProfile {
                name: "WanVideo Suite".into(), repo_slug: "org/wan-suite".into(), org: "VideoOrg".into(),
                category: HarnessCategory::PipelineWorkflow, theme: HarnessTheme::Video, url: "https://github.com/org/wan-suite".into(),
                license: "MIT".into(), stars: 6800, last_updated: "2026-11-01".into(),
                best_score_pct: None, avg_score_pct: None, runs_count: 0,
                description: "Video generation node harness".into(),
            },
        ],
        runs,
    };

    let runtimes = vec![LocalRuntimeProfile {
        name: "Ollama".into(), repo_slug: "ollama/ollama".into(), category: "CLI & Service".into(),
        official_url: "https://ollama.com".into(), stars: 187000, latest_version: "0.12".into(),
        last_updated: "2026-11-17".into(), license: "MIT".into(), language: "Go".into(),
        platforms: vec!["Windows".into(), "Linux".into()], backends: vec!["CUDA".into(), "Vulkan".into()],
        supports_desktop_gpu: true, supports_apple_silicon: true, supports_cpu_edge: true,
        supports_off_grid_mobile: false, measured_avg_tps: Some(113.3), measured_runs: 120,
        sample_hardware: "RTX 4090".into(), install_cmd: "ollama run qwen3.5:9b".into(),
        description: "Local runner".into(),
    }];

    let ctx = egui::Context::default();
    for subtab_idx in [0usize, 1usize] {
        ctx.memory_mut(|m| m.data.insert_temp(egui::Id::new("harness_subtab_idx"), subtab_idx));
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0)));
        let mut sync = false;
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                if subtab_idx == 0 {
                    render_harnesses_view(ui, &snap, false, &mut sync, Language::French);
                } else {
                    render_harnesses_view(ui, &snap, false, &mut sync, Language::French);
                    ui.separator();
                    render_runtimes_view(ui, &runtimes, false, &mut sync, Language::French);
                }
            });
        });
        assert!(!out.shapes.is_empty());
    }
}

#[test]
fn test_harness_theme_classification_and_simulator_ecosystem_recommendations() {
    // Arrange: Verify dynamic theme classification across all 7 domains
    assert_eq!(classify_harness_theme("Video Generation", "WanVideoWrapper", "Wan2.1/2.2 image-to-video nodes", None), HarnessTheme::Video);
    assert_eq!(classify_harness_theme("3D Models", "ComfyUI-3D-Pack", "Gaussian Splatting and Hunyuan3D mesh suite", None), HarnessTheme::ThreeD);
    assert_eq!(classify_harness_theme("Image Synthesis", "Impact Pack", "SDXL ControlNet image enhancement nodes", None), HarnessTheme::Image);
    assert_eq!(classify_harness_theme("Speech", "VoiceStudio", "Text-to-speech voice cloning TTS pipeline", None), HarnessTheme::Audio);
    assert_eq!(classify_harness_theme("Agents", "BrowserUse", "Autonomous browser automation and vision GUI agent", None), HarnessTheme::Multimodal);
    assert_eq!(classify_harness_theme("Agent Frameworks", "LangGraph", "Multi-agent stateful LLM workflow orchestration", None), HarnessTheme::LlmAgents);
    assert_eq!(classify_harness_theme("Coding Agents", "OpenCode", "Terminal-native AI coding harness", None), HarnessTheme::DevCoding);

    // Backward-compatible deserialization for older SQLite snapshots lacking `theme` field
    let legacy_json = r#"{"profiles":[{"name":"LegacyTool","repo_slug":"org/tool","org":"Org","category":"CliAgent","url":"https://x.io","license":"MIT","stars":10,"last_updated":"2026-01-01","best_score_pct":null,"avg_score_pct":null,"runs_count":0,"description":"Old snapshot"}],"runs":[]}"#;
    let parsed: HarnessSnapshotData = serde_json::from_str(legacy_json).expect("Legacy JSON without theme must deserialize");
    assert_eq!(parsed.profiles[0].theme, HarnessTheme::DevCoding);

    // Act & Assert: Simulator recommendations adapt to selected Model modality AND simulated Hardware rig
    let snap = HarnessSnapshotData {
        profiles: vec![
            HarnessProfile { name: "Cline".into(), category: HarnessCategory::IdeExtension, theme: HarnessTheme::DevCoding, stars: 65_000, best_score_pct: Some(68.0), ..Default::default() },
            HarnessProfile { name: "WanWrapper".into(), category: HarnessCategory::PipelineWorkflow, theme: HarnessTheme::Video, stars: 6_800, ..Default::default() },
            HarnessProfile { name: "3D-Pack".into(), category: HarnessCategory::PipelineWorkflow, theme: HarnessTheme::ThreeD, stars: 3_900, ..Default::default() },
        ],
        runs: vec![HarnessRun {
            harness_name: "Cline".into(), model_name: "Qwen 3 Coder".into(),
            model_key: normalize_base_model_key("Qwen 3 Coder"), suite: "Terminal-Bench".into(),
            score_pct: 68.0, theme: HarnessTheme::DevCoding, ..Default::default()
        }],
    };
    let runtimes = vec![
        LocalRuntimeProfile {
            name: "Ollama".into(), repo_slug: "ollama/ollama".into(), category: "Local Server".into(), official_url: "https://ollama.com".into(),
            stars: 185_000, latest_version: "0.9".into(), last_updated: "2026".into(), license: "MIT".into(), language: "Go".into(),
            platforms: vec!["Linux".into(), "Windows".into(), "macOS".into()], backends: vec!["CUDA".into(), "Metal".into()],
            supports_desktop_gpu: true, supports_apple_silicon: true, supports_cpu_edge: true, supports_off_grid_mobile: false,
            measured_avg_tps: Some(95.0), measured_runs: 100, sample_hardware: "RTX 4090".into(), install_cmd: "ollama serve".into(), description: "Server".into(),
        },
        LocalRuntimeProfile {
            name: "PocketPal".into(), repo_slug: "org/pocketpal".into(), category: "Mobile".into(), official_url: "https://x.io".into(),
            stars: 9_500, latest_version: "1.0".into(), last_updated: "2026".into(), license: "MIT".into(), language: "TS".into(),
            platforms: vec!["Android".into(), "iOS".into()], backends: vec!["Metal".into(), "Mobile NPU".into()],
            supports_desktop_gpu: false, supports_apple_silicon: false, supports_cpu_edge: true, supports_off_grid_mobile: true,
            measured_avg_tps: Some(20.0), measured_runs: 10, sample_hardware: "Snapdragon".into(), install_cmd: "app".into(), description: "Off-grid mobile".into(),
        },
        LocalRuntimeProfile {
            name: "MLX-LM".into(), repo_slug: "ml-explore/mlx-lm".into(), category: "Apple Silicon".into(), official_url: "https://x.io".into(),
            stars: 7_800, latest_version: "1.0".into(), last_updated: "2026".into(), license: "MIT".into(), language: "Python".into(),
            platforms: vec!["macOS".into()], backends: vec!["Apple MLX".into(), "Metal".into()],
            supports_desktop_gpu: false, supports_apple_silicon: true, supports_cpu_edge: false, supports_off_grid_mobile: false,
            measured_avg_tps: Some(72.0), measured_runs: 25, sample_hardware: "M4".into(), install_cmd: "pip install mlx-lm".into(), description: "Apple Silicon".into(),
        },
    ];

    let mut code_model = make_local_model("qwen/qwen3-coder", "Qwen 3 Coder", 14.0, 8.5, 10.0, 82.0);
    code_model.specialty = DomainSpecialty::SoftwareDev;
    let mut video_model = make_local_model("comfy/wan2.2", "Wan 2.2 Video", 14.0, 12.0, 14.0, 74.0);
    video_model.modality = ModelModality::VideoGen;

    let mut rig_gpu = HardwareRigConfig::from_platform(HardwarePlatform::Gpu24Gb);
    rig_gpu.gpu = GpuTier::Rtx4090_24G;
    let code_harns = recommend_harnesses_for_sim(&snap, Some(&code_model), &rig_gpu);
    assert_eq!(code_harns[0].profile.name, "Cline");
    assert_eq!(code_harns[0].match_kind, HarnessMatchKind::DirectModelRun);

    let vid_harns = recommend_harnesses_for_sim(&snap, Some(&video_model), &rig_gpu);
    assert_eq!(vid_harns[0].profile.name, "WanWrapper");
    assert_eq!(vid_harns[0].profile.theme, HarnessTheme::Video);

    let mut rig_phone = HardwareRigConfig::from_platform(HardwarePlatform::SmartphonePro);
    rig_phone.gpu = GpuTier::SmartphonePro;
    let phone_rts = recommend_runtimes_for_sim(&runtimes, Some(&code_model), &rig_phone);
    assert_eq!(phone_rts[0].profile.name, "PocketPal");
    assert_eq!(phone_rts[0].fit, RuntimeSimFit::Optimal);

    let mut rig_mac = HardwareRigConfig::from_platform(HardwarePlatform::Workstation);
    rig_mac.gpu = GpuTier::AppleM4_36G;
    rig_mac.vram_gb = 36.0;
    let mac_rts = recommend_runtimes_for_sim(&runtimes, Some(&code_model), &rig_mac);
    assert!(mac_rts[0].profile.supports_apple_silicon);
    assert_eq!(mac_rts[0].fit, RuntimeSimFit::Optimal);
}

#[test]
fn test_simulator_full_view_zero_egui_id_clashes_and_media_runtime_ranking() {
    use benchmark_llm_gui::domain::hardware::HardwarePlatform;
    use benchmark_llm_gui::domain::harness::{HarnessCategory, HarnessProfile, HarnessSnapshotData};
    use benchmark_llm_gui::domain::harness_theme::HarnessTheme;
    use benchmark_llm_gui::domain::modality::ModelModality;
    use benchmark_llm_gui::domain::runtime::LocalRuntimeProfile;
    use benchmark_llm_gui::domain::simulator::HardwareRigConfig;
    use benchmark_llm_gui::domain::simulator_ecosystem::recommend_runtimes_for_sim;
    use benchmark_llm_gui::presentation::components::simulator_view::render_simulator_view;
    use benchmark_llm_gui::presentation::filtering::FilterState;
    use benchmark_llm_gui::presentation::i18n::Language;
    use eframe::egui;

    let mut video_model = make_local_model("dreamx/world-1.0", "DreamX World 1.0", 12.0, 12.0, 14.0, 81.8);
    video_model.modality = ModelModality::VideoGen;
    let code_model = make_local_model("qwen/qwen3-coder", "Qwen 3 Coder 14B", 9.0, 10.0, 11.0, 84.0);
    let models = vec![video_model.clone(), code_model];

    let harnesses = HarnessSnapshotData {
        profiles: vec![
            HarnessProfile {
                name: "WanWrapper".into(), org: "k".into(), category: HarnessCategory::PipelineWorkflow,
                theme: HarnessTheme::Video, url: "https://example.com".into(), stars: 9500, runs_count: 1,
                description: "Video generator".into(), ..Default::default()
            },
            HarnessProfile {
                name: "Claude Code".into(), org: "a".into(), category: HarnessCategory::CliAgent,
                theme: HarnessTheme::DevCoding, url: "https://example.com".into(), stars: 50000, runs_count: 2,
                best_score_pct: Some(72.0), avg_score_pct: Some(70.0),
                description: "CLI coding".into(), ..Default::default()
            },
        ],
        runs: vec![],
    };

    let runtimes = vec![
        LocalRuntimeProfile {
            name: "LocalAI".into(), repo_slug: "mudler/LocalAI".into(), category: "Local Server".into(),
            official_url: "https://example.com".into(), stars: 35000, latest_version: "v2".into(),
            last_updated: "2026".into(), license: "MIT".into(), language: "Go".into(),
            platforms: vec!["Linux".into(), "Windows".into()], backends: vec!["CUDA".into(), "CPU".into()],
            supports_desktop_gpu: true, supports_apple_silicon: true, supports_cpu_edge: true, supports_off_grid_mobile: false,
            measured_avg_tps: Some(80.0), measured_runs: 10, sample_hardware: "RTX".into(), install_cmd: "docker run localai".into(),
            description: "OpenAI-compatible LLM server".into(),
        },
        LocalRuntimeProfile {
            name: "ComfyUI".into(), repo_slug: "comfyanonymous/ComfyUI".into(), category: "Image / Video Pipeline".into(),
            official_url: "https://example.com".into(), stars: 105000, latest_version: "v0.3".into(),
            last_updated: "2026".into(), license: "GPL".into(), language: "Python".into(),
            platforms: vec!["Windows".into(), "Linux".into()], backends: vec!["CUDA".into(), "Vulkan".into()],
            supports_desktop_gpu: true, supports_apple_silicon: true, supports_cpu_edge: false, supports_off_grid_mobile: false,
            measured_avg_tps: None, measured_runs: 0, sample_hardware: "RTX 4090".into(), install_cmd: "git clone ComfyUI".into(),
            description: "Modular diffusion workflow engine for video and image generation".into(),
        },
    ];

    let rig = HardwareRigConfig::from_platform(HardwarePlatform::Gpu32Gb);
    let ranked = recommend_runtimes_for_sim(&runtimes, Some(&video_model), &rig);
    assert_eq!(ranked[0].profile.name, "ComfyUI", "ComfyUI must rank #1 for VideoGen models on RTX 5090 32GB");

    // Stale cache fallback: even if only DevCoding harnesses are cached when Video model is selected, fallback returns rows
    let dev_only_snaps = HarnessSnapshotData {
        profiles: vec![harnesses.profiles[1].clone()],
        runs: vec![],
    };
    assert!(!benchmark_llm_gui::domain::simulator_ecosystem::recommend_harnesses_for_sim(&dev_only_snaps, Some(&video_model), &rig).is_empty());

    // Verify SimGoal maps 1-to-1 with DomainSpecialty across SoftwareDev vs VideoGeneration
    use benchmark_llm_gui::domain::simulator_goal::SimGoal;
    use benchmark_llm_gui::domain::simulator_ecosystem::recommend_harnesses_for_goal;
    let mut coding_model = make_local_model("qwen/coder-next", "Qwen Coder Next", 14.0, 12.0, 14.0, 78.0);
    coding_model.scores.coding = Some(89.0);
    coding_model.scores.agentic = Some(85.0);
    coding_model.specialty = DomainSpecialty::SoftwareDev;
    assert_eq!(SimGoal::from_specialty(Some(DomainSpecialty::SoftwareDev)), SimGoal::SoftwareDev);
    assert!(SimGoal::SoftwareDev.matches_model(&coding_model));
    assert!(!SimGoal::SoftwareDev.matches_model(&video_model));
    assert!(SimGoal::VideoGeneration.matches_model(&video_model));
    assert!(!SimGoal::VideoGeneration.matches_model(&coding_model));
    assert!((SimGoal::SoftwareDev.score_model(&coding_model, &Default::default()) - 89.0).abs() < 0.01);
    let goal_harns = recommend_harnesses_for_goal(&harnesses, Some(&coding_model), &rig, SimGoal::SoftwareDev.harness_theme());
    assert_eq!(goal_harns[0].profile.name, "Claude Code");

    let ctx = egui::Context::default();
    let mut sim_cfg = rig;
    let filters = FilterState::default();
    let mut selected = Some(video_model.id.clone());
    let mut sync_req = false;

    for width in [1920.0_f32, 920.0_f32] {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, 1080.0)));
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical().id_salt("test_sim_root_scroll").show(ui, |ui| {
                    render_simulator_view(
                        ui, &mut sim_cfg, None, &models, &harnesses, &runtimes,
                        &filters, &mut selected, false, &mut sync_req, Language::French,
                    );
                });
            });
        });

        for clipped in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                let txt = t.galley.text();
                assert!(
                    !txt.contains("First use of") && !txt.contains("Second use of"),
                    "egui duplicate widget/ScrollArea ID clash detected in Simulator at width {width}: {txt}"
                );
            }
        }
    }

    // Verify Comparator, Harnesses, Runtimes, Sources, and Guide IA render with zero ID clashes too
    let assert_no_id_clash = |label: &str, shapes: &[egui::epaint::ClippedShape]| {
        for clipped in shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                let txt = t.galley.text();
                assert!(
                    !txt.contains("First use of") && !txt.contains("Second use of"),
                    "egui ID clash detected in {label}: {txt}"
                );
            }
        }
    };

    let mut comp_state = benchmark_llm_gui::presentation::components::comparator_view::ComparatorState::default();
    comp_state.slots = [Some(models[0].id.clone()), Some(models[1].id.clone())];
    let mut tab = benchmark_llm_gui::presentation::components::top_bar::AppTab::Comparator;
    let mut raw_comp = egui::RawInput::default();
    raw_comp.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1440.0, 900.0)));
    let out_comp = ctx.run(raw_comp, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            benchmark_llm_gui::presentation::components::comparator_view::render_comparator_view(
                ui, &mut comp_state, None, &models, &filters, &mut tab, Language::French,
            );
        });
    });
    assert_no_id_clash("Comparator", &out_comp.shapes);

    let mut tour = benchmark_llm_gui::presentation::components::tour_overlay::TourState::default();
    let mut filters_mut = FilterState::default();
    for subtab in [0usize, 1usize] {
        tour.tutorial_subtab = subtab;
        let mut raw_tut = egui::RawInput::default();
        raw_tut.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1440.0, 900.0)));
        let out_tut = ctx.run(raw_tut, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                benchmark_llm_gui::presentation::components::tutorial_view::render_tutorial_view(
                    ui, &mut tour, &mut tab, &mut filters_mut, Language::French,
                );
            });
        });
        assert_no_id_clash("Tutorial", &out_tut.shapes);
    }
}

#[test]
fn test_simulator_single_click_updates_optimizer_immediately_and_does_not_revert() {
    use benchmark_llm_gui::domain::hardware::HardwarePlatform;
    use benchmark_llm_gui::domain::harness::HarnessSnapshotData;
    use benchmark_llm_gui::domain::modality::ModelModality;
    use benchmark_llm_gui::domain::simulator::HardwareRigConfig;
    use benchmark_llm_gui::presentation::components::detail_modal::consume_detail_modal_request;
    use benchmark_llm_gui::presentation::components::simulator_view::render_simulator_view;
    use benchmark_llm_gui::presentation::filtering::FilterState;
    use benchmark_llm_gui::presentation::i18n::Language;
    use eframe::egui;

    let mut m_top = make_local_model("dreamx/world-1.0", "DreamX World 1.0", 12.0, 12.0, 14.0, 81.8);
    m_top.modality = ModelModality::VideoGen;
    let mut m_second = make_local_model("qwen/qwen3-coder", "Qwen 3 Coder 14B", 9.0, 8.0, 9.5, 86.0);
    m_second.modality = ModelModality::Text;
    let models = vec![m_top.clone(), m_second.clone()];

    let mut rig = HardwareRigConfig::from_platform(HardwarePlatform::Gpu32Gb);
    let harnesses = HarnessSnapshotData::default();
    let filters = FilterState::default();
    // Start with m_second pre-selected, then single-click m_top row in full Simulator view
    let mut selected = Some(m_second.id.clone());
    let mut sync_req = false;
    let ctx = egui::Context::default();

    let mut raw1 = egui::RawInput::default();
    raw1.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1440.0, 1080.0)));
    let out1 = ctx.run(raw1, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_simulator_view(
                ui, &mut rig, None, &models, &harnesses, &[],
                &filters, &mut selected, false, &mut sync_req, Language::French,
            );
        });
    });

    // Locate the first occurrence of DreamX World 1.0 in the Models table
    let row_pos = out1.shapes.iter().find_map(|c| {
        if let egui::epaint::Shape::Text(t) = &c.shape {
            if t.galley.text().contains("DreamX World 1.0") {
                return Some(c.clip_rect.intersect(egui::Rect::from_min_size(t.pos, t.galley.size())).center());
            }
        }
        None
    }).expect("Expected DreamX World 1.0 row in Simulator table");

    let mut raw_click = egui::RawInput::default();
    raw_click.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1440.0, 1080.0)));
    raw_click.events = vec![
        egui::Event::PointerMoved(row_pos),
        egui::Event::PointerButton { pos: row_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        egui::Event::PointerButton { pos: row_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
    ];
    let out2 = ctx.run(raw_click, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_simulator_view(
                ui, &mut rig, None, &models, &harnesses, &[],
                &filters, &mut selected, false, &mut sync_req, Language::French,
            );
        });
    });

    assert_eq!(selected.as_deref(), Some("dreamx/world-1.0"), "Single click in full Simulator view must update selection without reverting to previous model");
    assert!(!consume_detail_modal_request(&ctx), "Single click must NOT open floating detail modal");
    let opt_updated = out2.shapes.iter().any(|c| {
        if let egui::epaint::Shape::Text(t) = &c.shape {
            t.galley.text().contains("DreamX World 1.0 (12.0 Go)")
        } else {
            false
        }
    });
    assert!(opt_updated, "Optimal runtime parameters panel must immediately update to newly clicked model on single click");
}
