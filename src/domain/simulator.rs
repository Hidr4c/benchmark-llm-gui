use serde::{Deserialize, Serialize};
use crate::domain::hardware::HardwarePlatform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimTargetMode {
    WorkstationPc,
    HomeServerNas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuTier {
    None,            // CPU Only (0 GB VRAM)
    SmartphoneMid,   // Smartphone 4-6 Go (2.2 GB usable, 34 GB/s, 8W)
    SmartphoneHigh,  // Smartphone 8-12 Go (5.5 GB usable, 51 GB/s, 10W)
    SmartphonePro,   // Smartphone 16 Go+ (9.0 GB usable, 68 GB/s, 12W)
    MicroIoT,        // Micro-IoT (0.8 GB usable, 15 GB/s, 2W)
    RaspberryPi4,    // Raspberry Pi 4 (2.5 GB usable, 17 GB/s, 10W)
    RaspberryPi5,    // Raspberry Pi 5 (5.5 GB usable, 34 GB/s, 15W)
    JetsonOrinNano,  // Jetson Orin Nano (6.5 GB usable, 68 GB/s, 15W)
    MiniPcCpu,       // Mini-PC N100 (12.0 GB usable, 38 GB/s, 25W)
    Rtx4060_8G,      // 8 GB GDDR6 (272 GB/s, 115W)
    Rtx4070_12G,     // 12 GB GDDR6X (504 GB/s, 200W)
    Rtx4080_16G,     // 16 GB GDDR6X (717 GB/s, 320W)
    Rtx4090_24G,     // 24 GB GDDR6X (1008 GB/s, 450W)
    Rtx5090_32G,     // 32 GB GDDR7 (1792 GB/s, 600W)
    AppleM4_36G,     // 36 GB Unified (273 GB/s, 40W)
    AppleM4_128G,    // 128 GB Unified (546 GB/s, 60W)
}

impl GpuTier {
    pub fn all() -> [Self; 16] {
        [
            Self::SmartphoneMid,
            Self::SmartphoneHigh,
            Self::SmartphonePro,
            Self::MicroIoT,
            Self::RaspberryPi4,
            Self::RaspberryPi5,
            Self::JetsonOrinNano,
            Self::MiniPcCpu,
            Self::None,
            Self::Rtx4060_8G,
            Self::Rtx4070_12G,
            Self::Rtx4080_16G,
            Self::Rtx4090_24G,
            Self::Rtx5090_32G,
            Self::AppleM4_36G,
            Self::AppleM4_128G,
        ]
    }

    fn specs(&self) -> (f32, f32, f32, &'static str) {
        match self {
            Self::None => (0.0, 45.0, 0.0, "[CPU] Aucun GPU dédié (Inférence CPU/iGPU)"),
            Self::SmartphoneMid => (2.2, 34.0, 8.0, "Smartphone 4-6 Go (iPhone / Android)"),
            Self::SmartphoneHigh => (5.5, 51.0, 10.0, "Smartphone 8-12 Go (iPhone Pro, S24)"),
            Self::SmartphonePro => (9.0, 68.0, 12.0, "Smartphone Pro 16 Go+ (Ultra / ROG)"),
            Self::MicroIoT => (0.8, 15.0, 2.0, "Micro-IoT (<= 1 Go RAM)"),
            Self::RaspberryPi4 => (2.5, 17.0, 10.0, "Raspberry Pi 4 (2-4 Go)"),
            Self::RaspberryPi5 => (5.5, 34.0, 15.0, "Raspberry Pi 5 / RK3588 (8 Go)"),
            Self::JetsonOrinNano => (6.5, 68.0, 15.0, "Jetson Orin Nano (Edge)"),
            Self::MiniPcCpu => (12.0, 38.0, 25.0, "Mini PC N100 / CPU (8-16 Go)"),
            Self::Rtx4060_8G => (8.0, 272.0, 115.0, "GPU 8 Go VRAM (GDDR6 | 272 Go/s)"),
            Self::Rtx4070_12G => (12.0, 504.0, 200.0, "GPU 12 Go VRAM (GDDR6X | 504 Go/s)"),
            Self::Rtx4080_16G => (16.0, 717.0, 320.0, "GPU 16 Go VRAM (GDDR6X | 717 Go/s)"),
            Self::Rtx4090_24G => (24.0, 1008.0, 450.0, "GPU 24 Go VRAM (GDDR6X | 1008 Go/s)"),
            Self::Rtx5090_32G => (32.0, 1792.0, 600.0, "GPU 32 Go VRAM (GDDR7 | 1792 Go/s)"),
            Self::AppleM4_36G => (36.0, 273.0, 40.0, "Apple M4 Pro (36 Go Unifié | 273 Go/s)"),
            Self::AppleM4_128G => (48.0, 546.0, 60.0, "Workstation & Mac (48+ Go)"),
        }
    }

    pub fn label(&self) -> &'static str { self.specs().3 }
    pub fn vram_gb(&self) -> f32 { self.specs().0 }
    pub fn bandwidth_gbps(&self) -> f32 { self.specs().1 }
    pub fn tdp_watts(&self) -> f32 { self.specs().2 }

    pub fn is_embedded(&self) -> bool {
        matches!(
            self,
            Self::SmartphoneMid | Self::SmartphoneHigh | Self::SmartphonePro
                | Self::MicroIoT | Self::RaspberryPi4 | Self::RaspberryPi5
                | Self::JetsonOrinNano | Self::MiniPcCpu | Self::None
        )
    }

    pub fn from_platform(hw: HardwarePlatform) -> Self {
        match hw {
            HardwarePlatform::SmartphoneMid => Self::SmartphoneMid,
            HardwarePlatform::SmartphoneHigh => Self::SmartphoneHigh,
            HardwarePlatform::SmartphonePro => Self::SmartphonePro,
            HardwarePlatform::MicroIoT => Self::MicroIoT,
            HardwarePlatform::RaspberryPi4 => Self::RaspberryPi4,
            HardwarePlatform::RaspberryPi5 => Self::RaspberryPi5,
            HardwarePlatform::JetsonOrinNano => Self::JetsonOrinNano,
            HardwarePlatform::MiniPcCpu => Self::MiniPcCpu,
            HardwarePlatform::Gpu8Gb => Self::Rtx4060_8G,
            HardwarePlatform::Gpu12Gb => Self::Rtx4070_12G,
            HardwarePlatform::Gpu16Gb => Self::Rtx4080_16G,
            HardwarePlatform::Gpu24Gb => Self::Rtx4090_24G,
            HardwarePlatform::Gpu32Gb => Self::Rtx5090_32G,
            HardwarePlatform::Workstation => Self::AppleM4_128G,
            HardwarePlatform::All => Self::Rtx5090_32G,
        }
    }

    pub fn from_vram(vram_gb: f32) -> Self {
        if vram_gb <= 0.05 { Self::None }
        else if vram_gb <= 1.0 { Self::MicroIoT }
        else if vram_gb <= 2.6 { Self::RaspberryPi4 }
        else if vram_gb <= 5.6 { Self::RaspberryPi5 }
        else if vram_gb <= 6.8 { Self::JetsonOrinNano }
        else if vram_gb <= 10.0 { Self::Rtx4060_8G }
        else if vram_gb <= 14.0 { Self::Rtx4070_12G }
        else if vram_gb <= 20.0 { Self::Rtx4080_16G }
        else if vram_gb <= 28.0 { Self::Rtx4090_24G }
        else if vram_gb <= 40.0 { Self::Rtx5090_32G }
        else { Self::AppleM4_128G }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardwareRigConfig {
    pub mode: SimTargetMode,
    pub platform: HardwarePlatform,
    pub gpu: GpuTier,
    pub vram_gb: f32,
    pub ram_gb: f32,
    pub nas_web_ram_gb: f32,
    pub max_storage_gb: Option<f32>,
}

impl HardwareRigConfig {
    pub fn from_platform(hw: HardwarePlatform) -> Self {
        let gpu = GpuTier::from_platform(hw);
        let vram_gb = if matches!(hw, HardwarePlatform::MiniPcCpu) { 0.0 } else { gpu.vram_gb() };
        let ram = hw.max_usable_memory_gb().unwrap_or(64.0).max(8.0);
        Self {
            mode: if hw.is_embedded() { SimTargetMode::HomeServerNas } else { SimTargetMode::WorkstationPc },
            platform: hw,
            gpu,
            vram_gb,
            ram_gb: ram,
            nas_web_ram_gb: 4.0,
            max_storage_gb: None,
        }
    }

    pub fn sync_tier_from_sliders(&mut self) {
        self.vram_gb = self.vram_gb.clamp(0.0, 1024.0);
        self.ram_gb = self.ram_gb.clamp(0.0, 2048.0);
        self.gpu = GpuTier::from_vram(self.vram_gb);
        self.mode = SimTargetMode::WorkstationPc;
        self.platform = if self.vram_gb <= 0.05 { HardwarePlatform::MiniPcCpu }
            else if self.vram_gb <= 1.0 { HardwarePlatform::MicroIoT }
            else if self.vram_gb <= 2.6 { HardwarePlatform::RaspberryPi4 }
            else if self.vram_gb <= 5.6 { HardwarePlatform::RaspberryPi5 }
            else if self.vram_gb <= 6.8 { HardwarePlatform::JetsonOrinNano }
            else if self.vram_gb <= 10.0 { HardwarePlatform::Gpu8Gb }
            else if self.vram_gb <= 14.0 { HardwarePlatform::Gpu12Gb }
            else if self.vram_gb <= 20.0 { HardwarePlatform::Gpu16Gb }
            else if self.vram_gb <= 28.0 { HardwarePlatform::Gpu24Gb }
            else if self.vram_gb <= 40.0 { HardwarePlatform::Gpu32Gb }
            else { HardwarePlatform::Workstation };
    }
}

impl Default for HardwareRigConfig {
    fn default() -> Self {
        Self {
            mode: SimTargetMode::WorkstationPc,
            platform: HardwarePlatform::Gpu32Gb,
            gpu: GpuTier::Rtx5090_32G,
            vram_gb: 32.0,
            ram_gb: 64.0,
            nas_web_ram_gb: 4.0,
            max_storage_gb: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RigSimulationResult {
    pub usable_vram_gb: f32,
    pub usable_ram_gb: f32,
    pub total_ai_capacity_gb: f32,
    pub effective_bandwidth_gbps: f32,
    pub max_pure_vram_params_b: f32,
    pub max_offloaded_params_b: f32,
    pub projected_speed_tps: f32,
    pub ram_headroom_gb: f32,
    pub stability_percent: f32,
    pub stability_verdict: &'static str,
    pub total_power_watts: f32,
    pub cost_per_100_tasks_local_eur: f32,
    pub cost_per_100_tasks_cloud_eur: f32,
    pub savings_percent: f32,
}

impl HardwareRigConfig {
    pub fn simulate(&self) -> RigSimulationResult {
        let raw_ram = self.ram_gb.clamp(0.0, 2048.0);
        let raw_vram = if self.mode == SimTargetMode::HomeServerNas { 0.0 } else { self.vram_gb.clamp(0.0, 1024.0) };
        let is_embedded = raw_vram > 0.0 && raw_vram <= 6.8 && raw_ram <= 16.0;
        let (usable_vram, reserved_ram, effective_bandwidth, base_watts) = match self.mode {
            SimTargetMode::HomeServerNas => (0.0, 2.0 + self.nas_web_ram_gb, 38.0, 25.0),
            SimTargetMode::WorkstationPc => {
                if raw_vram <= 0.05 {
                    let res = if raw_ram >= 256.0 { 8.0 } else if raw_ram >= 10.0 { 3.5 } else if raw_ram >= 2.5 { 1.5 } else { 0.4 };
                    let bw = if raw_ram >= 512.0 { 420.0 } else if raw_ram >= 128.0 { 220.0 } else if raw_ram >= 64.0 { 95.0 } else { 45.0 };
                    (0.0, res, bw, 65.0)
                } else {
                    let usable_v = if is_embedded { raw_vram } else { (raw_vram - 0.6).max(0.0) };
                    let bw = crate::domain::simulator_ranker::interpolate_gpu_bandwidth(raw_vram, self.gpu);
                    let tdp = crate::domain::simulator_ranker::interpolate_gpu_tdp(raw_vram, self.gpu);
                    let watts = if is_embedded { tdp } else { 85.0 + tdp };
                    let res = if is_embedded { 1.5 } else if raw_ram >= 256.0 { 8.0 } else { 3.5 };
                    (usable_v, res, bw, watts)
                }
            }
        };

        let usable_ram = (raw_ram - reserved_ram).max(0.0);
        let mut total_capacity = if is_embedded { usable_vram.max(usable_ram) } else { usable_vram + usable_ram };
        if let Some(storage_limit) = self.max_storage_gb {
            total_capacity = total_capacity.min(storage_limit * 1.25);
        }

        let max_pure_vram_b = (usable_vram / 0.72).floor().max(0.0);
        let max_offloaded_b = (total_capacity / 0.75).floor().max(0.5);
        let ref_model_size_gb = if usable_vram >= 200.0 { 120.0 } else if usable_vram >= 64.0 { 40.0 } else if usable_vram >= 8.0 { 14.0 * 0.72 } else { 7.0 * 0.72 };
        let projected_speed_tps = ((effective_bandwidth / ref_model_size_gb) * 0.82).clamp(1.5, 450.0);

        let ram_headroom = usable_ram - (ref_model_size_gb * 0.35);
        let low_gpu_host_ram = raw_vram >= 8.0 && usable_ram < (usable_vram * 0.45).min(12.0);
        let (stability_percent, stability_verdict) = if usable_ram < 0.8 || ram_headroom < 0.2 {
            (25.0, "[!] Risque OOM Critique : Sature la RAM et risque de crasher !")
        } else if ram_headroom < 1.5 {
            (65.0, "[~] Marge Restreinte : Inférence fonctionnelle.")
        } else if low_gpu_host_ram {
            (72.0, "[~] RAM Hôte Limitée : Staging / Upload restreint.")
        } else if usable_vram >= 8.0 {
            (98.0, "[OK] Stabilité Maximale : Exécution 100% VRAM GPU isolée.")
        } else {
            (88.0, "[OK] Stable & Fluide : Marge RAM confortable pour l'OS.")
        };

        let duration_hours = (100.0 * 250.0 / projected_speed_tps) / 3600.0;
        let kwh = (base_watts * duration_hours) / 1000.0;
        let cost_local = kwh * 0.25;
        let cost_cloud = 0.60;
        let savings = ((cost_cloud - cost_local) / cost_cloud * 100.0).clamp(0.0, 99.9);

        RigSimulationResult {
            usable_vram_gb: usable_vram,
            usable_ram_gb: usable_ram,
            total_ai_capacity_gb: total_capacity,
            effective_bandwidth_gbps: effective_bandwidth,
            max_pure_vram_params_b: max_pure_vram_b,
            max_offloaded_params_b: max_offloaded_b,
            projected_speed_tps,
            ram_headroom_gb: ram_headroom,
            stability_percent,
            stability_verdict,
            total_power_watts: base_watts,
            cost_per_100_tasks_local_eur: cost_local,
            cost_per_100_tasks_cloud_eur: cost_cloud,
            savings_percent: savings,
        }
    }
}
