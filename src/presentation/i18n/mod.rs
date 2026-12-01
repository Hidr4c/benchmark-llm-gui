pub mod en;
pub mod fr;
pub mod language;
pub mod locale;
pub mod sub_translations;
pub mod sub_translations_comp_guide;
pub mod sub_translations_ecosystem;
pub mod sub_translations_features;
pub mod sub_translations_issue;
pub mod sub_translations_tools;
pub mod sub_translations_tutorial;

pub use language::Language;
pub use locale::Translations;
pub use sub_translations::{
    AdvFilterTranslations, ComparatorTranslations, ConfidenceTranslations, DockTranslations,
    UpdateTranslations,
};
pub use sub_translations_comp_guide::{
    localized_modality_name, CompGuideTranslations, EN_COMP_GUIDE, FR_COMP_GUIDE,
};
pub use sub_translations_ecosystem::EcosystemTranslations;
pub use sub_translations_features::{
    ColumnModeTranslations, RoiTranslations, RunnerTranslations,
};
pub use sub_translations_issue::{ContactTranslations, SyncErrorTranslations};
pub use sub_translations_tools::{LocalToolsTranslations, ToolCardData, TOOLS_LIST};
pub use sub_translations_tutorial::TutorialGuideTranslations;
