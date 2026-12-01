use benchmark_llm_gui::domain::hardware::HardwarePlatform;
use benchmark_llm_gui::domain::harness_theme::HarnessTheme;
use benchmark_llm_gui::domain::model::{BenchmarkScores, ModelBenchmark, SourceSelection};
use benchmark_llm_gui::domain::simulator::{GpuTier, HardwareRigConfig, SimTargetMode};
use benchmark_llm_gui::infrastructure::fetcher::awesome_discovery::parse_awesome_markdown;
use benchmark_llm_gui::infrastructure::fetcher::harness_multimodal::parse_comfy_manager_nodes;
use benchmark_llm_gui::presentation::components::detail_modal::{
    consume_detail_modal_request, render_floating_detail_modal,
};
use benchmark_llm_gui::presentation::components::simulator_table_view::render_simulator_compatible_table;
use benchmark_llm_gui::presentation::i18n::Language;
use eframe::egui;

#[test]
fn test_awesome_markdown_dynamic_discovery_and_noise_filtering() {
    let sample_md = r#"
## Inference engines
- [Ollama](https://ollama.com/) ![stars](https://img.shields.io/github/stars/ollama/ollama?style=flat) - Run local LLMs cleanly on GPU & CPU
- **[llama.cpp](https://github.com/ggml-org/llama.cpp)** `135k` — Fast C/C++ inference engine supporting CUDA, Metal & Vulkan
- [Awesome-LLM](https://github.com/Hannibal046/Awesome-LLM) - Meta link list should be excluded
## Tutorials
- [Beginner Guide](https://github.com/example/llm-tutorial) - Should be excluded by section filter
## Coding Agents
- **[OpenCode](https://github.com/anomalyco/opencode)** `227k` — Terminal-native coding agent harness
- [Kilo Code](https://github.com/Kilo-Org/kilocode) - AI coding extension for VS Code & JetBrains
"#;

    let runtimes = parse_awesome_markdown(sample_md, &["inference engines"], &["tutorials", "archived"]);
    assert_eq!(runtimes.len(), 2);
    assert_eq!(runtimes[0].slug, "ollama/ollama");
    assert_eq!(runtimes[1].slug, "ggml-org/llama.cpp");
    assert_eq!(runtimes[1].inline_stars, 135_000);

    let harnesses = parse_awesome_markdown(sample_md, &["coding agents"], &["tutorials"]);
    assert_eq!(harnesses.len(), 2);
    assert_eq!(harnesses[0].name, "OpenCode");
    assert_eq!(harnesses[0].inline_stars, 227_000);
    assert_eq!(harnesses[1].slug, "Kilo-Org/kilocode");
}

#[test]
fn test_zero_hardcoded_runtime_or_harness_catalogs_in_adapters() {
    let rt_src = include_str!("../src/infrastructure/fetcher/runtime_adapter.rs");
    let hn_src = include_str!("../src/infrastructure/fetcher/harness_adapter.rs");
    let mm_src = include_str!("../src/infrastructure/fetcher/harness_multimodal.rs");
    assert!(!rt_src.contains("RuntimeSourceSpec"), "Static RuntimeSourceSpec array must stay deleted");
    assert!(!rt_src.contains("nomic-ai/gpt4all"), "No hardcoded software repo slugs in runtime_adapter");
    assert!(!hn_src.contains("gh_specs"), "Static gh_specs harness list must stay deleted");
    assert!(!hn_src.contains("anthropics/claude-code"), "No hardcoded harness repo slugs in harness_adapter");
    assert!(!mm_src.contains("ComfyUI-WanVideoWrapper"), "No hardcoded video/3D repo slugs in harness_multimodal");
    assert!(!mm_src.contains("ComfyUI-3D-Pack"), "No hardcoded 3D repo slugs in harness_multimodal");
}

#[test]
fn test_dynamic_comfy_manager_multitheme_parsing_and_floating_modal_double_click() {
    let nodes_json = r#"{
        "custom_nodes": [
            {"title": "WanVideo Wrapper", "author": "k", "reference": "https://github.com/org/wan-suite", "description": "Video generation workflow nodes for Wan2.2"},
            {"title": "Mesh3D Suite", "author": "m", "reference": "https://github.com/org/mesh-3d", "description": "Gaussian splatting and 3D mesh reconstruction"},
            {"title": "Detailer Pack", "author": "d", "reference": "https://github.com/org/img-pack", "description": "Image upscaler and ControlNet nodes"},
            {"title": "VoiceFlow", "author": "v", "reference": "https://github.com/org/tts-node", "description": "Text-to-speech voice synthesis pipeline"},
            {"title": "Tiny Node", "author": "t", "reference": "https://github.com/org/tiny-node", "description": "Low star count should be filtered out"}
        ]
    }"#;
    let stats_json = r#"{
        "https://github.com/org/wan-suite": {"stars": 6800, "last_update": "2026-11-10 12:00:00"},
        "https://github.com/org/mesh-3d": {"stars": 3900, "last_update": "2026-11-08 09:00:00"},
        "https://github.com/org/img-pack": {"stars": 3300, "last_update": "2026-11-07 09:00:00"},
        "https://github.com/org/tts-node": {"stars": 950, "last_update": "2026-11-05 09:00:00"},
        "https://github.com/org/tiny-node": {"stars": 12, "last_update": "2026-01-01 00:00:00"}
    }"#;
    let parsed = parse_comfy_manager_nodes(nodes_json, stats_json, 10);
    assert_eq!(parsed.len(), 4);
    assert_eq!(parsed[0].theme, HarnessTheme::Video);
    assert_eq!(parsed[1].theme, HarnessTheme::ThreeD);
    assert_eq!(parsed[2].theme, HarnessTheme::Image);
    assert_eq!(parsed[3].theme, HarnessTheme::Audio);
}

#[test]
fn test_simulator_table_row_click_reliably_selects_model_across_entire_row() {
    let ctx = egui::Context::default();
    let rig = HardwareRigConfig {
        mode: SimTargetMode::WorkstationPc,
        gpu: GpuTier::Rtx5090_32G,
        vram_gb: 32.0,
        ram_gb: 64.0,
        nas_web_ram_gb: 0.0,
        platform: HardwarePlatform::Gpu32Gb,
        max_storage_gb: None,
    };
    let sim = rig.simulate();
    let models = vec![ModelBenchmark {
        id: "qwen/qwen3-14b-q4".into(),
        name: "Qwen3-14B".into(),
        family: "Qwen".into(),
        param_count_b: Some(14.0),
        size_gb: 9.0,
        vram_rec_gb: 11.0,
        scores: BenchmarkScores {
            open_llm: Some(82.0),
            average: Some(82.0),
            ..Default::default()
        },
        ..Default::default()
    }];

    let mut selected = None;

    // Settle layout across two frames before locating row coordinates
    let mut click_target: Option<egui::Pos2> = None;
    for _ in 0..2 {
        let mut raw1 = egui::RawInput::default();
        raw1.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)));
        let out1 = ctx.run(raw1, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_simulator_compatible_table(
                    ui, &rig, &sim, &models, &SourceSelection::default(), &mut selected, Language::French,
                );
            });
        });
        for clipped in &out1.shapes {
            if let egui::epaint::Shape::Text(t) = &clipped.shape {
                if t.galley.text().contains("Qwen3-14B") {
                    click_target = Some(egui::pos2(t.pos.x + 120.0, t.pos.y + 6.0));
                }
            }
        }
    }
    let pos = click_target.expect("Qwen3-14B row must render in table");

    // Simulate single-frame pointer click (move + down + up) like UiDriver
    let mut raw_click = egui::RawInput::default();
    raw_click.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)));
    raw_click.events = vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
    ];
    let _ = ctx.run(raw_click, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_simulator_compatible_table(
                ui, &rig, &sim, &models, &SourceSelection::default(), &mut selected, Language::French,
            );
        });
    });

    assert_eq!(selected.as_deref(), Some("qwen/qwen3-14b-q4"), "Clicking row padding must reliably select the model for inspection");

    // Verify clicking another column on the exact same row (padding at +380px) also detects clicks
    selected = None;
    let pos2 = egui::pos2(pos.x + 260.0, pos.y);
    let mut raw_click2 = egui::RawInput::default();
    raw_click2.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)));
    raw_click2.events = vec![
        egui::Event::PointerMoved(pos2),
        egui::Event::PointerButton { pos: pos2, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        egui::Event::PointerButton { pos: pos2, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
    ];
    let _ = ctx.run(raw_click2, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_simulator_compatible_table(
                ui, &rig, &sim, &models, &SourceSelection::default(), &mut selected, Language::French,
            );
        });
    });
    assert_eq!(selected.as_deref(), Some("qwen/qwen3-14b-q4"), "Clicking downstream metric columns must also select the model");
    assert!(!consume_detail_modal_request(&ctx), "Single click must select without opening floating modal");

    // Simulate double click on same row -> selects AND opens floating detail modal
    let dbl_events = vec![
        egui::Event::PointerMoved(pos2),
        egui::Event::PointerButton { pos: pos2, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        egui::Event::PointerButton { pos: pos2, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
        egui::Event::PointerButton { pos: pos2, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
        egui::Event::PointerButton { pos: pos2, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
    ];
    let mut raw_dbl = egui::RawInput::default();
    raw_dbl.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)));
    raw_dbl.time = Some(1.0);
    raw_dbl.events = dbl_events;
    let _ = ctx.run(raw_dbl, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_simulator_compatible_table(
                ui, &rig, &sim, &models, &SourceSelection::default(), &mut selected, Language::French,
            );
        });
    });
    assert!(consume_detail_modal_request(&ctx), "Double click must open floating model inspection modal");

    // Render floating modal and close with Escape without dropping selection
    let mut modal_open = true;
    let mut raw_modal = egui::RawInput::default();
    raw_modal.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)));
    let modal_out = ctx.run(raw_modal, |ctx| {
        render_floating_detail_modal(ctx, &models[0], &mut modal_open, Language::French);
    });
    assert!(modal_open && !modal_out.shapes.is_empty());

    let mut raw_esc = egui::RawInput::default();
    raw_esc.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 720.0)));
    raw_esc.events = vec![
        egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE },
    ];
    let _ = ctx.run(raw_esc, |ctx| {
        render_floating_detail_modal(ctx, &models[0], &mut modal_open, Language::French);
    });
    assert!(!modal_open, "Escape key must close floating model detail window");
    assert_eq!(selected.as_deref(), Some("qwen/qwen3-14b-q4"), "Closing modal must preserve active Simulator selection");
}

#[test]
fn test_comfy_desktop_multidomain_matching_and_video_theme_fallback() {
    use benchmark_llm_gui::domain::harness::{HarnessCategory, HarnessProfile, HarnessRun, HarnessSnapshotData};
    use benchmark_llm_gui::domain::harness_theme::classify_harness_theme;
    use benchmark_llm_gui::presentation::components::harnesses_view::render_harnesses_view;

    let desktop_theme = classify_harness_theme("GitHub Discovery", "Comfy-Desktop", "The desktop app for ComfyUI", Some(HarnessTheme::Multimodal));
    assert_eq!(desktop_theme, HarnessTheme::Multimodal);

    let comfy_desktop = HarnessProfile {
        name: "Comfy-Desktop".into(),
        repo_slug: "Comfy-Org/Comfy-Desktop".into(),
        org: "Comfy-Org".into(),
        category: HarnessCategory::PipelineWorkflow,
        theme: desktop_theme,
        url: "https://github.com/Comfy-Org/Comfy-Desktop".into(),
        stars: 724,
        description: "The desktop app for ComfyUI".into(),
        ..Default::default()
    };
    assert!(comfy_desktop.matches_theme(HarnessTheme::Video));
    assert!(comfy_desktop.matches_theme(HarnessTheme::Image));
    assert!(comfy_desktop.matches_theme(HarnessTheme::ThreeD));
    assert!(comfy_desktop.matches_theme(HarnessTheme::Audio));
    assert!(!comfy_desktop.matches_theme(HarnessTheme::DevCoding));

    let snap = HarnessSnapshotData {
        profiles: vec![comfy_desktop],
        runs: vec![HarnessRun {
            harness_name: "OpenCode".into(), harness_org: "OpenCode".into(),
            model_key: "qwen3".into(), model_name: "Qwen 3".into(),
            suite: "SWE-bench".into(), score_pct: 65.0, theme: HarnessTheme::DevCoding,
            ..Default::default()
        }],
    };
    let ctx = egui::Context::default();
    ctx.memory_mut(|m| {
        m.data.insert_temp(egui::Id::new("harness_subtab_idx"), 0usize);
        m.data.insert_temp(egui::Id::new("harness_theme_filter"), Some(HarnessTheme::Video));
    });
    let mut sync = false;
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0)));
    let out = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_harnesses_view(ui, &snap, false, &mut sync, Language::French);
        });
    });
    let saw_desktop = out.shapes.iter().any(|c| {
        if let egui::epaint::Shape::Text(t) = &c.shape {
            t.galley.text().contains("Comfy-Desktop")
        } else {
            false
        }
    });
    assert!(saw_desktop, "Selecting Video theme with 0 Video runs must immediately display matching Comfy-Desktop harnesses");
}

#[test]
#[ignore = "Live network verification of 100% dynamic catalog fetchers"]
fn test_live_dynamic_runtime_and_harness_sync_smoke() {
    use benchmark_llm_gui::infrastructure::fetcher::ecosystem_fetcher::LiveEcosystemFetcher;
    use benchmark_llm_gui::domain::traits::IEcosystemFetcher;

    let rt = tokio::runtime::Runtime::new().unwrap();
    let fetcher = LiveEcosystemFetcher::default();
    let (h_res, r_res) = rt.block_on(async {
        tokio::join!(fetcher.fetch_harnesses(), fetcher.fetch_runtimes())
    });
    let harnesses = h_res.expect("fetch_harnesses failed");
    let runtimes = r_res.expect("fetch_runtimes failed");
    println!("LIVE Harnesses: {} profiles, {} runs", harnesses.profiles.len(), harnesses.runs.len());
    for theme in HarnessTheme::all() {
        let cnt = harnesses.profiles.iter().filter(|p| p.theme == theme).count();
        println!("  Theme {:?}: {} harnesses", theme, cnt);
    }
    for p in harnesses.profiles.iter().take(10) {
        println!("  H: {} [{:?}, best={:?}, runs={}, stars={}]", p.name, p.theme, p.best_score_pct, p.runs_count, p.stars);
    }
    println!("LIVE Runtimes: {} profiles", runtimes.len());
    for p in runtimes.iter().take(15) {
        println!("  R: {} [score={:.1}, tps={:?}, stars={}, cat={}]", p.name, p.rating_score(), p.measured_avg_tps, p.stars, p.category);
    }
    assert!(harnesses.profiles.len() >= 80, "Expected 80+ dynamic multi-theme harnesses");
    assert!(harnesses.runs.len() >= 100, "Expected 100+ live harness runs");
    assert!(harnesses.profiles.iter().any(|p| p.theme == HarnessTheme::Video), "Expected live Video harnesses");
    assert!(harnesses.profiles.iter().any(|p| p.theme == HarnessTheme::ThreeD), "Expected live 3D harnesses");
    assert!(harnesses.profiles.iter().any(|p| p.theme == HarnessTheme::Image), "Expected live Image harnesses");
    assert!(harnesses.profiles.iter().any(|p| p.theme == HarnessTheme::LlmAgents), "Expected live LLM Agent harnesses");
    assert!(harnesses.profiles.iter().any(|p| p.theme == HarnessTheme::DevCoding), "Expected live Dev Coding harnesses");
    assert!(runtimes.len() >= 20, "Expected 20+ dynamic local runtimes");
    assert!(runtimes.iter().any(|r| r.stars > 50_000), "Expected live GitHub stars");
    assert!(runtimes.iter().any(|r| r.name.to_lowercase().contains("comfyui")), "Expected ComfyUI dynamically discovered in live runtimes");
    assert!(harnesses.profiles.iter().any(|p| p.repo_slug.to_lowercase().contains("comfy-desktop") || p.name.to_lowercase().contains("comfy-desktop")), "Expected Comfy-Desktop dynamically discovered in live harnesses");
}
