use serde::{Deserialize, Serialize};

/// All 13 languages supported by AsciiLive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    En,
    De,
    Tr,
    Es,
    Fr,
    It,
    Pt,
    Nl,
    Pl,
    Ru,
    Ja,
    Ko,
    Zh,
}

impl Lang {
    pub const ALL: &'static [Lang] = &[
        Self::En,
        Self::De,
        Self::Tr,
        Self::Es,
        Self::Fr,
        Self::It,
        Self::Pt,
        Self::Nl,
        Self::Pl,
        Self::Ru,
        Self::Ja,
        Self::Ko,
        Self::Zh,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::De => "de",
            Self::Tr => "tr",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::It => "it",
            Self::Pt => "pt",
            Self::Nl => "nl",
            Self::Pl => "pl",
            Self::Ru => "ru",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Zh => "zh",
        }
    }

    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::De => "Deutsch",
            Self::Tr => "Türkçe",
            Self::Es => "Español",
            Self::Fr => "Français",
            Self::It => "Italiano",
            Self::Pt => "Português",
            Self::Nl => "Nederlands",
            Self::Pl => "Polski",
            Self::Ru => "Русский",
            Self::Ja => "日本語",
            Self::Ko => "한국어",
            Self::Zh => "简体中文",
        }
    }

    pub fn from_code(s: &str) -> Self {
        let lower = s.trim().to_ascii_lowercase();
        if lower.starts_with("de") {
            Self::De
        } else if lower.starts_with("tr") {
            Self::Tr
        } else if lower.starts_with("es") {
            Self::Es
        } else if lower.starts_with("fr") {
            Self::Fr
        } else if lower.starts_with("it") {
            Self::It
        } else if lower.starts_with("pt") {
            Self::Pt
        } else if lower.starts_with("nl") {
            Self::Nl
        } else if lower.starts_with("pl") {
            Self::Pl
        } else if lower.starts_with("ru") {
            Self::Ru
        } else if lower.starts_with("ja") {
            Self::Ja
        } else if lower.starts_with("ko") {
            Self::Ko
        } else if lower.starts_with("zh") {
            Self::Zh
        } else {
            Self::En
        }
    }
}

/// Core UI localization keys across all 13 languages.
#[derive(Debug, Clone, Copy)]
pub enum UiKey {
    Library,
    Editor,
    Settings,
    Community,
    Apply,
    Pause,
    Resume,
    Stop,
    Search,
    All,
    ImportPhoto,
    ExportGif,
    ExportLayout,
    ImportLayout,
    Performance,
    Theme,
    Language,
}

pub fn tr(lang: Lang, key: UiKey) -> &'static str {
    match (lang, key) {
        (Lang::De, UiKey::Library) => "Bibliothek",
        (Lang::De, UiKey::Editor) => "Editor",
        (Lang::De, UiKey::Settings) => "Einstellungen",
        (Lang::De, UiKey::Community) => "Community",
        (Lang::De, UiKey::Apply) => "Anwenden",
        (Lang::De, UiKey::Pause) => "Pause",
        (Lang::De, UiKey::Resume) => "Fortsetzen",
        (Lang::De, UiKey::Stop) => "Stopp",
        (Lang::De, UiKey::Search) => "Suchen...",
        (Lang::De, UiKey::All) => "Alle",
        (Lang::De, UiKey::ImportPhoto) => "Foto importieren",
        (Lang::De, UiKey::ExportGif) => "GIF exportieren",
        (Lang::De, UiKey::ExportLayout) => "Layout exportieren",
        (Lang::De, UiKey::ImportLayout) => "Layout importieren",
        (Lang::De, UiKey::Performance) => "Leistung",
        (Lang::De, UiKey::Theme) => "Farbthema",
        (Lang::De, UiKey::Language) => "Sprache",

        (Lang::Tr, UiKey::Library) => "Kitaplık",
        (Lang::Tr, UiKey::Settings) => "Ayarlar",
        (Lang::Tr, UiKey::Apply) => "Uygula",
        (Lang::Tr, UiKey::Pause) => "Duraklat",
        (Lang::Tr, UiKey::Resume) => "Devam",
        (Lang::Tr, UiKey::Stop) => "Durdur",
        (Lang::Tr, UiKey::Search) => "Ara...",
        (Lang::Tr, UiKey::All) => "Tümü",

        (Lang::Es, UiKey::Library) => "Biblioteca",
        (Lang::Es, UiKey::Settings) => "Ajustes",
        (Lang::Es, UiKey::Apply) => "Aplicar",
        (Lang::Es, UiKey::Pause) => "Pausar",
        (Lang::Es, UiKey::Resume) => "Reanudar",
        (Lang::Es, UiKey::Stop) => "Detener",
        (Lang::Es, UiKey::Search) => "Buscar...",
        (Lang::Es, UiKey::All) => "Todo",

        (Lang::Fr, UiKey::Library) => "Bibliothèque",
        (Lang::Fr, UiKey::Settings) => "Paramètres",
        (Lang::Fr, UiKey::Apply) => "Appliquer",
        (Lang::Fr, UiKey::Pause) => "Pause",
        (Lang::Fr, UiKey::Resume) => "Reprendre",
        (Lang::Fr, UiKey::Stop) => "Arrêter",
        (Lang::Fr, UiKey::Search) => "Rechercher...",
        (Lang::Fr, UiKey::All) => "Tout",

        (Lang::It, UiKey::Library) => "Libreria",
        (Lang::It, UiKey::Settings) => "Impostazioni",
        (Lang::It, UiKey::Apply) => "Applica",

        (Lang::Pt, UiKey::Library) => "Biblioteca",
        (Lang::Pt, UiKey::Settings) => "Configurações",
        (Lang::Pt, UiKey::Apply) => "Aplicar",

        (Lang::Nl, UiKey::Library) => "Bibliotheek",
        (Lang::Nl, UiKey::Settings) => "Instellingen",
        (Lang::Nl, UiKey::Apply) => "Toepassen",

        (Lang::Pl, UiKey::Library) => "Biblioteka",
        (Lang::Pl, UiKey::Settings) => "Ustawienia",
        (Lang::Pl, UiKey::Apply) => "Zastosuj",

        (Lang::Ru, UiKey::Library) => "Библиотека",
        (Lang::Ru, UiKey::Settings) => "Настройки",
        (Lang::Ru, UiKey::Apply) => "Применить",

        (Lang::Ja, UiKey::Library) => "ライブラリ",
        (Lang::Ja, UiKey::Settings) => "設定",
        (Lang::Ja, UiKey::Apply) => "適用",

        (Lang::Ko, UiKey::Library) => "라이브러리",
        (Lang::Ko, UiKey::Settings) => "설정",
        (Lang::Ko, UiKey::Apply) => "적용",

        (Lang::Zh, UiKey::Library) => "图库",
        (Lang::Zh, UiKey::Settings) => "设置",
        (Lang::Zh, UiKey::Apply) => "应用",

        (_, UiKey::Library) => "Library",
        (_, UiKey::Editor) => "Editor",
        (_, UiKey::Settings) => "Settings",
        (_, UiKey::Community) => "Community",
        (_, UiKey::Apply) => "Apply",
        (_, UiKey::Pause) => "Pause",
        (_, UiKey::Resume) => "Resume",
        (_, UiKey::Stop) => "Stop",
        (_, UiKey::Search) => "Search...",
        (_, UiKey::All) => "All",
        (_, UiKey::ImportPhoto) => "Import Photo",
        (_, UiKey::ExportGif) => "Export GIF",
        (_, UiKey::ExportLayout) => "Export Layout",
        (_, UiKey::ImportLayout) => "Import Layout",
        (_, UiKey::Performance) => "Performance",
        (_, UiKey::Theme) => "Color Theme",
        (_, UiKey::Language) => "Language",
    }
}
