# Changelog

All notable changes to **LLM Benchmark Explorer** are documented in this file.

## [1.3.1] - 2026-12-01

### Fixed & Improved
- **Visible Solid Scrollbars & Simulator Bottom Overflow Cue**: Enabled solid, high-contrast scrollbars (`ScrollStyle::solid()`, `bar_width = 10.0`) app-wide and added a clickable bottom overflow banner on the Simulator view (`simulator_view.rs`) that jumps directly to the AI Harnesses & Local Engines section when content extends below the viewport.
- **Dynamic Full-Height Simulator Eco Tables**: Removed hardcoded `165 px` height caps and `auto_shrink([false, false])` horizontal wrappers from `simulator_eco_tables.rs` and `simulator_runtime_table.rs` so both bottom tables dynamically expand to fill tall windows with zero empty dead space.
- **Zero Horizontal Clipping on Narrow & Standard Windows**: Raised the side-by-side layout breakpoint to `1320 px` (stacking both bottom tables at full width on `< 1320 px` windows) and calculated proportional column widths across `simulator_eco_tables.rs`, `simulator_runtime_table.rs`, and `simulator_table_view.rs` so `Backends`, `GitHub`, and `Action` (`Cmd`/`Web`) stay unclipped.
- **Headless Layout Regression Coverage**: Added `test_simulator_eco_tables_fill_tall_window_without_clipping_or_dead_void` verifying both `1180x840` overflow/stacked layout and `1440x1280` side-by-side full-height rendering (121 automated tests total).

## [1.3.0] - 2026-12-01

### Added
- **17 Unified AI Domains & Arena-Style Domain Chip Bar**: Replaced ambiguous overlapping type/domain filters with 17 clear domains separating Reasoning/LLM, Coding & Agents, Vision Understanding, Image Generation, Image Editing, Video Generation, 3D & World Models, Web Search & RAG, Audio splits (Speech & Voice, Music Generation, Songs & Vocals), and Specialized Science domains (Medical & Health, Chemistry & Materials, Physics & Math, Robotics & Embodied, Biology & Genomics), accessible via a single-click chip bar with hover tooltips (`domain_chip_bar.rs`).
- **Official Arena.ai Parquet CDN Ingestion (`lmarena_parquet.rs`)**: Ingests official Arena.ai static Parquet CDN snapshots (`huggingface.co/spaces/lmarena-ai/lmarena-leaderboard`) with bounded concurrency (batches of 4 with 50 ms pacing) feeding 31 Arena leaderboards alongside new dynamic adapters for Science (`science_bench_adapter.rs`), Music/Bio (`music_bio_adapter.rs`), Code Eval (`code_eval_adapter.rs`), Hugging Face leaderboards (`hf_leaderboards_adapter.rs`), and AIIQ (`aiiq_adapter.rs`).
- **Interactive Per-Source Leaderboard Explorer (`sources_leaderboard_panel.rs`)**: Browse and filter raw per-source leaderboards (98+ live source leaderboards) directly inside the Sources view.
- **Continuous Hardware Simulator Sliders & Eco Tables (`simulator_config_bar.rs`, `simulator_eco_tables.rs`, `simulator_runtime_table.rs`)**: Continuous VRAM/RAM sliders, strict hardware compatibility filtering, domain-aligned simulator goals, and integrated compatible runtime/ecosystem tables.
- **Column Header Autocomplete & Floating Detail Modal (`filter_autocomplete.rs`, `detail_modal.rs`)**: Live value autocomplete inside column filters and movable floating model detail popups.
- **8-Tab Interactive Feature Guide (`tutorial_features_guide.rs`)**: Responsive feature walkthrough covering every view, filter, and hardware workflow.
- **Multimodal Harnesses & Comparator Cross-Domain Guards (`harness_theme_bar.rs`, `comparator_view.rs`)**: Multi-theme harness browsing and cross-modality mismatch warnings in VS Comparator.

### Changed & Fixed
- **Cross-Domain Isolation & Variant Matching Guards**: Prevented cross-family contamination across Text LLM, Vision, Image/Video Generation, Audio, and Science benchmarks, tightened variant matching, and refined legacy SQLite snapshot migration.
- **Expanded Automated Verification**: Grew test coverage to 120 automated unit, BDD, integration, and headless AccessKit/egui UI tests covering domain taxonomy, Parquet batching, variant guards, sliders, and source leaderboards.

## [1.2.2] - 2026-11-18

### Added & Improved
- **Direct Windows `.exe` Release Binary**: GitHub Releases now publish standalone `benchmark-llm-gui-windows-x64.exe` directly alongside the compressed `.zip`, Linux `.tar.gz`, and macOS ARM64 `.tar.gz` bundles.
- **Complete Repository Documentation**: Overhauled `README.md` with dynamic GitHub Release badge, accurate Clean Architecture tree, and full `v1.2.x` documentation, added `CHANGELOG.md`, and refined live dynamic source descriptions in `sources_ecosystem`.

## [1.2.1] - 2026-11-18

### Added
- **Unified Column Header Filters & Sorting Across All Tables**: Shared `table_filter_header` component delivering clickable Asc/Desc headers, right-click menus, and inline column search operators (`~`, `=`, `<=`, `>=`, `!~`, `.*`, `!.*`) across Harnesses Catalog, Local Runtimes, and the Simulator Compatible Models table.
- **100% Dynamic Ecosystem Discovery (`awesome_discovery`)**: Replaced all static software and harness repository lists in `RuntimeAdapter` and `HarnessAdapter` with live Markdown catalog parsing (`shvyac/awesome-local-llm`, `rafska/awesome-local-llm`, `janhq/awesome-local-ai`, `bradAGI/awesome-cli-coding-agents`), live GitHub topic search, Hugging Face `llm-speed` runs, and real-time `ungh.cc` metadata enrichment.
- **Live-Reactive Simulator & Embedded Clickable Table**: Removed the manual Apply/Refresh friction and floating modal blocker in favor of instant RAM/hardware updates, uniform clickable Top 4 cards (without redundant Inspect buttons), and an embedded Compatible Models table with reliable full-row click inspection.
- **Cloud API Pareto Refinements**: Added blended 3:1 Cloud API pricing calculation, clean exclusion of unpriced API endpoints (preventing misleading `$0.00` Pareto champions), default logarithmic USD X-axis ticks (`$0.01` to `$50+`), and Speed-axis fallback notice for unpriced media APIs.

### Changed & Fixed
- **Zero Hardcoded Catalogs**: Removed remaining hardcoded family/provider lists via morphological dynamic extraction (`extract_dynamic_family`).
- **Media Benchmarks Isolation**: Dedicated `ImageBench`, `VideoBench`, and `AudioBench` columns fed by VBench, OpenASR, LMArena Media, TTS Arena, and ComfyUI indices without polluting `Open LLM 2`.
- **Self-Updater & Version Indicator**: Replaced static update button with live current version display, startup/refresh GitHub Releases auto-check, and automated archive extraction + binary restart flow.
- **Tied-Row Render Stability**: Fixed frame-to-frame row swapping on tied scores using deterministic total-order comparators.

## [1.2.0] - 2026-11-17

### Added
- Windows GUI subsystem launch (`windows_subsystem = "windows"`), complete FR/EN localization parity, live hardware profiler improvements, and automated release packaging.

## [1.1.0] - 2026-11-05

### Added
- Specialized industrial domains (6 verticals), asynchronous in-process hardware detection, side-by-side VS comparator bars, interactive walkthrough tour, and embedded database time-travel snapshots.

## [1.0.0] - 2026-11-01

### Added
- Initial public desktop release with Rust `eframe`/`egui` UI, embedded SQLite persistence, multi-source score calibration, and multiplatform release automation.
