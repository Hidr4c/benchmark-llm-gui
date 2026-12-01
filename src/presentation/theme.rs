use eframe::egui::Color32;
use crate::domain::harness_theme::HarnessTheme;
use crate::domain::modality::ModelModality;
use crate::domain::simulator_ecosystem::RuntimeSimFit;

pub struct ThemeTokens;

impl ThemeTokens {
    // Background tokens
    pub const BG_APP: Color32 = Color32::from_rgb(15, 20, 28);
    pub const BG_PANEL: Color32 = Color32::from_rgb(22, 28, 40);
    pub const BG_CARD: Color32 = Color32::from_rgb(28, 36, 52);

    // Text tokens
    pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 244, 252);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(160, 178, 204);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(110, 130, 155);

    // Accents & Statuses
    pub const PRIMARY: Color32 = Color32::from_rgb(90, 165, 255);
    pub const SUCCESS: Color32 = Color32::from_rgb(46, 204, 113);
    pub const WARNING: Color32 = Color32::from_rgb(243, 156, 18);
    pub const WARNING_BG: Color32 = Color32::from_rgb(42, 30, 14);
    pub const BORDER_MUTED: Color32 = Color32::from_rgb(45, 65, 95);
    pub const DANGER: Color32 = Color32::from_rgb(235, 87, 87);
    pub const CYAN_EDGE: Color32 = Color32::from_rgb(0, 200, 230);
    #[allow(dead_code)]
    pub const PURPLE_ACCENT: Color32 = Color32::from_rgb(175, 110, 245);
    #[allow(dead_code)]
    pub const GOLD_5090: Color32 = Color32::from_rgb(255, 180, 50);

    pub fn harness_theme_color(theme: HarnessTheme) -> Color32 {
        match theme {
            HarnessTheme::DevCoding => Self::CYAN_EDGE,
            HarnessTheme::LlmAgents => Self::PRIMARY,
            HarnessTheme::Image => Color32::from_rgb(255, 115, 185),
            HarnessTheme::Video => Self::PURPLE_ACCENT,
            HarnessTheme::ThreeD => Self::GOLD_5090,
            HarnessTheme::Audio => Self::SUCCESS,
            HarnessTheme::Multimodal => Self::WARNING,
        }
    }

    pub fn sim_runtime_fit_color(fit: RuntimeSimFit) -> Color32 {
        match fit {
            RuntimeSimFit::Optimal => Self::SUCCESS,
            RuntimeSimFit::Compatible => Self::CYAN_EDGE,
            RuntimeSimFit::Limited => Self::WARNING,
        }
    }

    pub fn modality_color(modality: ModelModality) -> Color32 {
        match modality {
            ModelModality::Text => Self::PRIMARY,
            ModelModality::Multimodal => Self::WARNING,
            ModelModality::ImageGen => Color32::from_rgb(255, 115, 185),
            ModelModality::VideoGen => Self::PURPLE_ACCENT,
            ModelModality::AudioSpeech => Self::CYAN_EDGE,
            ModelModality::MusicGen => Color32::from_rgb(255, 130, 195),
            ModelModality::ThreeDGen => Self::GOLD_5090,
            ModelModality::Embedding => Self::SUCCESS,
        }
    }
}
