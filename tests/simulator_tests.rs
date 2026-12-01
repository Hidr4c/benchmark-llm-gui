use benchmark_llm_gui::domain::hardware::HardwarePlatform;
use benchmark_llm_gui::domain::hardware_detector::DetectedHardware;
use benchmark_llm_gui::domain::license::{LicenseCategory, ModelLicense};
use benchmark_llm_gui::domain::model::ModelBenchmark;
use benchmark_llm_gui::domain::simulator::{GpuTier, HardwareRigConfig, SimTargetMode};
use benchmark_llm_gui::presentation::filtering::{FilterService, FilterState};

#[test]
fn test_license_detection_and_commercial_viability() {
    let qwen_lic = ModelLicense::detect("Qwen/Qwen2.5-Coder-32B-Instruct-GGUF", None, false);
    assert_eq!(qwen_lic, ModelLicense::Apache2);
    assert!(qwen_lic.is_permissive_commercial());
    assert_eq!(qwen_lic.category(), LicenseCategory::PermissiveCommercial);

    let deepseek_lic = ModelLicense::detect("deepseek-ai/DeepSeek-R1-Distill-Qwen-32B-GGUF", None, false);
    assert_eq!(deepseek_lic, ModelLicense::Mit);
    assert!(deepseek_lic.is_permissive_commercial());

    let llama_lic = ModelLicense::detect("meta-llama/Llama-3.3-70B-Instruct-GGUF", None, false);
    assert_eq!(llama_lic, ModelLicense::LlamaCommunity);
    assert!(!llama_lic.is_permissive_commercial());
    assert_eq!(llama_lic.category(), LicenseCategory::CommunityCommercial);

    let cloud_lic = ModelLicense::detect("openai/gpt-4o", Some("OpenAI"), true);
    assert_eq!(cloud_lic, ModelLicense::ProprietaryCloud);
    assert_eq!(cloud_lic.category(), LicenseCategory::CloudProprietary);
}

#[test]
fn test_hardware_platform_matcher() {
    let plat_5090 = DetectedHardware::match_platform(Some(32.0), Some("NVIDIA GeForce RTX 5090"), 64.0);
    assert_eq!(plat_5090, HardwarePlatform::Gpu32Gb);

    let plat_4090 = DetectedHardware::match_platform(Some(24.0), Some("NVIDIA GeForce RTX 4090"), 32.0);
    assert_eq!(plat_4090, HardwarePlatform::Gpu24Gb);

    let plat_4060 = DetectedHardware::match_platform(Some(8.0), Some("NVIDIA GeForce RTX 4060 Laptop"), 16.0);
    assert_eq!(plat_4060, HardwarePlatform::Gpu8Gb);

    let plat_nas = DetectedHardware::match_platform(None, None, 8.0);
    assert_eq!(plat_nas, HardwarePlatform::MiniPcCpu);

    let plat_iot = DetectedHardware::match_platform(None, None, 0.5);
    assert_eq!(plat_iot, HardwarePlatform::MicroIoT);
}

#[test]
fn test_dedicated_workstation_simulation() {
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
    assert!(sim.usable_vram_gb >= 31.0);
    assert!(sim.effective_bandwidth_gbps >= 1700.0);
    assert!(sim.max_pure_vram_params_b >= 40.0);
    assert!(sim.projected_speed_tps > 80.0);
    assert!(sim.stability_percent >= 90.0);
    assert!(sim.savings_percent > 85.0);
}

#[test]
fn test_multi_service_nas_web_scenario_stability() {
    let nas_rig = HardwareRigConfig {
        mode: SimTargetMode::HomeServerNas,
        gpu: GpuTier::None,
        vram_gb: 0.0,
        ram_gb: 8.0,
        nas_web_ram_gb: 6.5,
        platform: HardwarePlatform::MiniPcCpu,
        max_storage_gb: None,
    };

    let sim = nas_rig.simulate();
    assert_eq!(sim.usable_vram_gb, 0.0);
    // Reserved RAM is 2.0 (OS) + 6.5 (Web/Docker) = 8.5 GB > 8.0 GB RAM!
    assert!(sim.ram_headroom_gb < 1.0);
    assert!(sim.stability_percent < 50.0);
    assert!(sim.stability_verdict.contains("Risque OOM"));
}

#[test]
fn test_license_category_filtering() {
    let models = vec![
        ModelBenchmark {
            id: "Qwen/Qwen2.5-Coder-7B-Instruct-GGUF".into(),
            name: "Qwen 2.5 Coder 7B".into(),
            is_cloud: false,
            ..Default::default()
        },
        ModelBenchmark {
            id: "meta-llama/Llama-3.2-3B-Instruct-GGUF".into(),
            name: "Llama 3.2 3B".into(),
            is_cloud: false,
            ..Default::default()
        },
        ModelBenchmark {
            id: "openai/gpt-4o".into(),
            name: "GPT-4o".into(),
            is_cloud: true,
            ..Default::default()
        },
    ];

    let mut filters = FilterState::default();
    filters.license = LicenseCategory::PermissiveCommercial;
    let filtered = FilterService::compute_filtered_indices(&models, &filters);
    assert_eq!(filtered.len(), 1);
    assert_eq!(models[filtered[0]].name, "Qwen 2.5 Coder 7B");
}

#[test]
fn test_smartphone_on_device_hardware_tiers() {
    let mid = HardwarePlatform::SmartphoneMid;
    assert!(mid.is_embedded());
    assert_eq!(mid.max_usable_memory_gb(), Some(2.2));
    assert!(mid.fits_model(1.8, 2.5));
    assert!(!mid.fits_model(3.5, 5.0));

    let high = HardwarePlatform::SmartphoneHigh;
    assert!(high.is_embedded());
    assert_eq!(high.max_usable_memory_gb(), Some(5.5));
    assert!(high.fits_model(5.2, 7.0));
    assert!(!high.fits_model(8.5, 12.0));

    let pro = HardwarePlatform::SmartphonePro;
    assert!(pro.is_embedded());
    assert_eq!(pro.max_usable_memory_gb(), Some(9.0));
    assert!(pro.fits_model(8.2, 11.0));
    assert!(!pro.fits_model(15.0, 19.0));
}

#[test]
fn test_live_system_detector() {
    use benchmark_llm_gui::infrastructure::hardware::system_detector::SystemHardwareDetector;
    use benchmark_llm_gui::domain::hardware_detector::IHardwareDetector;
    let detector = SystemHardwareDetector::new();
    let res = detector.detect();
    println!("Live detect result: {:?}", res);
    assert!(res.is_ok());
}

#[test]
fn test_storage_footprint_filtering_in_simulation() {
    let rig_storage = HardwareRigConfig {
        mode: SimTargetMode::WorkstationPc,
        platform: HardwarePlatform::SmartphoneMid,
        gpu: GpuTier::SmartphoneMid,
        vram_gb: 2.2,
        ram_gb: 4.0,
        nas_web_ram_gb: 0.0,
        max_storage_gb: Some(1.0),
    };
    let sim = rig_storage.simulate();
    assert!(sim.total_ai_capacity_gb <= 1.25);
}

#[test]
fn test_simulator_continuous_sliders_cluster_and_strict_filtering() {
    use benchmark_llm_gui::domain::model::{BenchmarkScores, SourceSelection};
    use benchmark_llm_gui::domain::simulator_ranker::{rank_compatible_models, SimTableSort};

    let make_m = |id: &str, name: &str, size_gb: f32, vram_rec_gb: f32, score: f32| ModelBenchmark {
        id: id.into(),
        name: name.into(),
        size_gb,
        vram_rec_gb,
        scores: BenchmarkScores { average: Some(score), open_llm: Some(score), ..Default::default() },
        ..Default::default()
    };
    let models = vec![
        make_m("small/4b", "Small 4B", 3.0, 4.4, 70.0),
        make_m("med/24b", "Medium 24B", 12.0, 14.0, 82.0),
        make_m("cluster/671b", "Cluster 671B", 380.0, 410.0, 93.0),
    ];

    // 1. 8 GB GPU + 12 GB RAM: strictly excludes 14.0 GB VRAM model (no fake offload!)
    let mut rig_8g = HardwareRigConfig { vram_gb: 8.0, ram_gb: 12.0, ..Default::default() };
    rig_8g.sync_tier_from_sliders();
    let r_8g = rank_compatible_models(&models, &rig_8g, &rig_8g.simulate(), &SourceSelection::default(), SimTableSort::Score, false);
    assert_eq!(r_8g.len(), 1);
    assert_eq!(r_8g[0].name, "Small 4B");

    // 2. 32 GB GPU + 8 GB RAM (usable RAM 4.5 GB): excludes Medium 24B (12 GB footprint) when RAM drops!
    let mut rig_low_ram = HardwareRigConfig { vram_gb: 32.0, ram_gb: 8.0, ..Default::default() };
    rig_low_ram.sync_tier_from_sliders();
    let r_low_ram = rank_compatible_models(&models, &rig_low_ram, &rig_low_ram.simulate(), &SourceSelection::default(), SimTableSort::Score, false);
    assert_eq!(r_low_ram.len(), 1);
    assert_eq!(r_low_ram[0].name, "Small 4B");

    // 3. Zero RAM / Zero usable headroom -> 0 models compatible
    let mut rig_zero = HardwareRigConfig { vram_gb: 32.0, ram_gb: 0.0, ..Default::default() };
    rig_zero.sync_tier_from_sliders();
    let r_zero = rank_compatible_models(&models, &rig_zero, &rig_zero.simulate(), &SourceSelection::default(), SimTableSort::Score, false);
    assert!(r_zero.is_empty());

    // 4. CPU-only mode (0 GB VRAM, 32 GB RAM) runs models fitting inside usable host RAM
    let mut rig_cpu = HardwareRigConfig { vram_gb: 0.0, ram_gb: 32.0, ..Default::default() };
    rig_cpu.sync_tier_from_sliders();
    let r_cpu = rank_compatible_models(&models, &rig_cpu, &rig_cpu.simulate(), &SourceSelection::default(), SimTableSort::Score, false);
    assert_eq!(r_cpu.len(), 2);

    // 5. Pro Cluster mode (1024 GB VRAM + 2048 GB RAM) unlocks massive cluster models cleanly
    let mut rig_cluster = HardwareRigConfig { vram_gb: 1024.0, ram_gb: 2048.0, ..Default::default() };
    rig_cluster.sync_tier_from_sliders();
    let sim_cluster = rig_cluster.simulate();
    assert!(sim_cluster.usable_vram_gb >= 1020.0);
    assert!(sim_cluster.usable_ram_gb >= 2030.0);
    let r_cluster = rank_compatible_models(&models, &rig_cluster, &sim_cluster, &SourceSelection::default(), SimTableSort::Score, false);
    assert_eq!(r_cluster.len(), 3);
    assert_eq!(r_cluster[0].name, "Cluster 671B");
}

#[test]
fn test_simulator_sliders_render_monotonic_positions() {
    use eframe::egui;
    use benchmark_llm_gui::presentation::components::simulator_config_bar::render_simulator_config_bar;
    use benchmark_llm_gui::presentation::i18n::Language;

    let ctx = egui::Context::default();
    let sample_handle_x = |vram: f32, ram: f32| -> (f32, f32) {
        let mut cfg = HardwareRigConfig { vram_gb: vram, ram_gb: ram, ..Default::default() };
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1400.0, 400.0)));
        let out = ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_simulator_config_bar(ui, &mut cfg, 10, Language::French.t(), Language::French);
            });
        });
        let circles: Vec<egui::Pos2> = out.shapes.iter().filter_map(|c| {
            if let egui::epaint::Shape::Circle(ci) = &c.shape {
                if ci.radius >= 4.0 { Some(ci.center) } else { None }
            } else {
                None
            }
        }).collect();
        // First handle circle is VRAM slider (top row), second is RAM slider (bottom row)
        assert!(circles.len() >= 2, "Expected at least 2 slider handles, got {}", circles.len());
        (circles[0].x, circles[1].x)
    };

    let (vx0, rx0) = sample_handle_x(0.0, 0.0);
    let (vx8, rx8) = sample_handle_x(8.0, 8.0);
    let (vx64, rx64) = sample_handle_x(64.0, 64.0);
    let (vx_max, rx_max) = sample_handle_x(1024.0, 2048.0);
    let (_vx_small, rx_small) = sample_handle_x(8.0, 0.1);

    assert!(vx0 < vx8 && vx8 < vx64 && vx64 < vx_max);
    assert!(rx0 < rx8 && rx8 < rx64 && rx64 < rx_max);
    // Low value 0.1 Go MUST remain near the left edge, never near the center (50%)
    let rel_01 = (rx_small - rx0) / (rx_max - rx0);
    assert!(rel_01 < 0.05, "0.1 GB RAM handle fraction was {rel_01:.3}, must stay near left edge (<0.05)");
}

#[test]
fn test_simulator_eco_tables_fill_tall_window_without_clipping_or_dead_void() {
    use benchmark_llm_gui::domain::harness::{HarnessCategory, HarnessProfile, HarnessSnapshotData};
    use benchmark_llm_gui::domain::harness_theme::HarnessTheme;
    use benchmark_llm_gui::domain::model::BenchmarkScores;
    use benchmark_llm_gui::domain::runtime::LocalRuntimeProfile;
    use benchmark_llm_gui::presentation::components::simulator_view::render_simulator_view;
    use benchmark_llm_gui::presentation::i18n::Language;
    use eframe::egui;

    let models = (1..=8).map(|i| ModelBenchmark {
        id: format!("org/model-{i}"),
        name: format!("SimModel {i}"),
        family: format!("Family{i}"),
        size_gb: 6.0,
        vram_rec_gb: 8.0,
        scores: BenchmarkScores {
            open_llm: Some(90.0 - i as f32),
            coding: Some(88.0 - i as f32),
            average: Some(90.0 - i as f32),
            ..Default::default()
        },
        ..Default::default()
    }).collect::<Vec<_>>();

    let harnesses = HarnessSnapshotData {
        profiles: (1..=15).map(|i| HarnessProfile {
            name: format!("Harness-{i:02}"),
            repo_slug: format!("org/harness-{i:02}"),
            org: "org".into(),
            category: HarnessCategory::CliAgent,
            theme: HarnessTheme::DevCoding,
            url: format!("https://github.com/org/harness-{i:02}"),
            stars: 20_000 - (i as u64 * 400),
            runs_count: 10,
            description: format!("Dev harness {i}"),
            ..Default::default()
        }).collect(),
        runs: Vec::new(),
    };

    let runtimes = (1..=15).map(|i| LocalRuntimeProfile {
        name: format!("Runtime-{i:02}"),
        repo_slug: format!("org/runtime-{i:02}"),
        category: "Desktop Engine".into(),
        official_url: format!("https://example.org/runtime-{i:02}"),
        stars: 50_000 - (i as u64 * 500),
        latest_version: "1.0".into(),
        last_updated: "2026-11-01".into(),
        license: "MIT".into(),
        language: "Rust".into(),
        platforms: vec!["Windows".into(), "Linux".into()],
        backends: vec!["CUDA".into(), "Vulkan".into()],
        supports_desktop_gpu: true,
        supports_apple_silicon: false,
        supports_cpu_edge: true,
        supports_off_grid_mobile: false,
        measured_avg_tps: Some(80.0 - i as f32),
        measured_runs: 12,
        sample_hardware: "RTX 5090".into(),
        install_cmd: format!("install runtime-{i:02}"),
        description: format!("Runtime engine {i}"),
    }).collect::<Vec<_>>();

    let filters = FilterState::default();

    // 1. Standard 1180x840 window: bottom scroll cue appears, clicking jumps down to stacked full-width tables cleanly
    let ctx_std = egui::Context::default();
    let mut cfg_std = HardwareRigConfig {
        mode: SimTargetMode::WorkstationPc,
        gpu: GpuTier::Rtx5090_32G,
        vram_gb: 32.0,
        ram_gb: 64.0,
        platform: HardwarePlatform::Gpu32Gb,
        ..Default::default()
    };
    let mut sel_std = Some("org/model-1".to_string());
    let mut dummy_sync = false;
    let mut cue_pos = None;
    for _ in 0..3 {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1180.0, 840.0)));
        let out = ctx_std.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_simulator_view(ui, &mut cfg_std, None, &models, &harnesses, &runtimes, &filters, &mut sel_std, false, &mut dummy_sync, Language::French);
            });
        });
        for sh in &out.shapes {
            if let egui::epaint::Shape::Text(t) = &sh.shape {
                if t.galley.text().contains("Harnais IA & Moteurs Locaux") {
                    cue_pos = Some(t.pos);
                }
            }
        }
    }
    let cue_hit = cue_pos.expect("Bottom overflow scroll cue must appear at 1180x840");
    let mut scrolled_out = None;
    for frame_idx in 0..2 {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1180.0, 840.0)));
        if frame_idx == 0 {
            let p = egui::pos2(cue_hit.x + 12.0, cue_hit.y + 4.0);
            raw.events = vec![
                egui::Event::PointerMoved(p),
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE },
                egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE },
            ];
        }
        scrolled_out = Some(ctx_std.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_simulator_view(ui, &mut cfg_std, None, &models, &harnesses, &runtimes, &filters, &mut sel_std, false, &mut dummy_sync, Language::French);
            });
        }));
    }
    let shapes_std = &scrolled_out.unwrap().shapes;
    let max_x_std = |needle: &str| -> Option<f32> {
        shapes_std.iter().filter_map(|sh| {
            if let egui::epaint::Shape::Text(t) = &sh.shape {
                if t.galley.text() == needle { return Some(t.pos.x + t.galley.size().x); }
            }
            None
        }).next()
    };
    let h_btn_x = max_x_std("GitHub").expect("Stacked Harnesses table GitHub header must render");
    let r_btn_x = max_x_std("Web").expect("Stacked Runtimes table Web button must render");
    assert!(h_btn_x <= 1180.0 && r_btn_x <= 1180.0, "Stacked action columns must fit without clipping: GitHub={h_btn_x}, Web={r_btn_x}");

    // 2. Tall wide 1440x1280 window: side-by-side tables expand beyond 165px (>=10 rows visible) with zero horizontal clipping
    let ctx_wide = egui::Context::default();
    let mut cfg_wide = cfg_std.clone();
    let mut sel_wide = Some("org/model-1".to_string());
    let mut last_wide = None;
    for _ in 0..3 {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1440.0, 1280.0)));
        last_wide = Some(ctx_wide.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                render_simulator_view(ui, &mut cfg_wide, None, &models, &harnesses, &runtimes, &filters, &mut sel_wide, false, &mut dummy_sync, Language::French);
            });
        }));
    }
    let shapes_wide = &last_wide.unwrap().shapes;
    let mut texts_wide: Vec<(String, f32, f32)> = Vec::new();
    for sh in shapes_wide {
        if let egui::epaint::Shape::Text(t) = &sh.shape {
            texts_wide.push((t.galley.text().to_string(), t.pos.x, t.pos.x + t.galley.size().x));
        }
    }
    let h_hdr = texts_wide.iter().find(|(s, _, _)| s.contains("Meilleurs Harnais IA")).map(|t| t.1);
    let r_hdr = texts_wide.iter().find(|(s, _, _)| s.contains("Meilleurs Moteurs & Apps")).map(|t| t.1);
    assert!(h_hdr.is_some() && r_hdr.is_some() && (r_hdr.unwrap() - h_hdr.unwrap()).abs() > 300.0, "Expected side-by-side layout at 1440px width");
    assert!(texts_wide.iter().any(|(s, _, _)| s == "Harness-10"), "Tall viewport must show >=10 harness rows dynamically");
    assert!(texts_wide.iter().any(|(s, _, _)| s == "Runtime-10"), "Tall viewport must show >=10 runtime rows dynamically");
    let gh_end = texts_wide.iter().find(|(s, _, _)| s == "GitHub").map(|t| t.2).expect("Side-by-side GitHub col missing");
    let web_end = texts_wide.iter().find(|(s, _, _)| s == "Web").map(|t| t.2).expect("Side-by-side Web col missing");
    assert!(gh_end <= 730.0, "Harnesses GitHub column must fit cleanly inside left half (end={gh_end})");
    assert!(web_end <= 1440.0, "Runtimes Action column must fit cleanly inside right half without clipping (end={web_end})");
}