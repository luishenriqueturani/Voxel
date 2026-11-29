use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use super::{Database, DbError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "pt-BR")]
    Portuguese,
    #[serde(rename = "en")]
    English,
}

impl Language {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Portuguese => "pt-BR",
            Self::English => "en",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pt-BR" => Some(Self::Portuguese),
            "en" => Some(Self::English),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum QueueFinish {
    #[default]
    None,
    Notify,
    Suspend,
    PowerOff,
}

impl QueueFinish {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Notify => "notify",
            Self::Suspend => "suspend",
            Self::PowerOff => "poweroff",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "notify" => Some(Self::Notify),
            "suspend" => Some(Self::Suspend),
            "poweroff" => Some(Self::PowerOff),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSettings {
    pub language: Option<Language>,
    pub theme: Option<Theme>,
    pub inhibit_sleep: bool,
    pub queue_finish: QueueFinish,
    pub models_dir: Option<String>,
    pub upscale_dir: Option<String>,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            language: None,
            theme: None,
            inhibit_sleep: true,
            queue_finish: QueueFinish::None,
            models_dir: None,
            upscale_dir: None,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsUpdate {
    pub language: Option<Language>,
    pub theme: Option<Theme>,
    pub inhibit_sleep: Option<bool>,
    pub queue_finish: Option<QueueFinish>,
    pub models_dir: Option<String>,
    pub upscale_dir: Option<String>,
}

impl Database {
    /// Lê as configurações gravadas. Valor ausente ou desconhecido vira `None`.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn settings(&self) -> Result<UserSettings, DbError> {
        Ok(UserSettings {
            language: self.get("language")?.as_deref().and_then(Language::parse),
            theme: self.get("theme")?.as_deref().and_then(Theme::parse),
            inhibit_sleep: self.get("inhibit_sleep")?.as_deref() != Some("0"),
            queue_finish: self
                .get("queue_finish")?
                .as_deref()
                .and_then(QueueFinish::parse)
                .unwrap_or(QueueFinish::None),
            models_dir: self.get("models_dir")?.filter(|value| !value.is_empty()),
            upscale_dir: self.get("upscale_dir")?.filter(|value| !value.is_empty()),
        })
    }

    /// Grava só os campos presentes e devolve o estado resultante.
    ///
    /// # Errors
    ///
    /// Falha se a escrita ou a leitura seguinte falhar.
    pub fn update_settings(&self, update: &SettingsUpdate) -> Result<UserSettings, DbError> {
        if let Some(language) = update.language {
            self.set("language", language.as_str())?;
        }
        if let Some(theme) = update.theme {
            self.set("theme", theme.as_str())?;
        }
        if let Some(inhibit) = update.inhibit_sleep {
            self.set("inhibit_sleep", if inhibit { "1" } else { "0" })?;
        }
        if let Some(finish) = update.queue_finish {
            self.set("queue_finish", finish.as_str())?;
        }
        if let Some(models_dir) = &update.models_dir {
            self.set_models_dir(if models_dir.is_empty() {
                None
            } else {
                Some(models_dir.as_str())
            })?;
        }
        if let Some(upscale_dir) = &update.upscale_dir {
            self.set_upscale_dir(if upscale_dir.is_empty() {
                None
            } else {
                Some(upscale_dir.as_str())
            })?;
        }
        self.settings()
    }

    /// Pasta de modelos escolhida, se não for a padrão.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn models_dir(&self) -> Result<Option<String>, DbError> {
        Ok(self.get("models_dir")?.filter(|value| !value.is_empty()))
    }

    /// Grava ou esquece a pasta de modelos.
    ///
    /// # Errors
    ///
    /// Falha se a escrita falhar.
    pub fn set_models_dir(&self, path: Option<&str>) -> Result<(), DbError> {
        self.set_optional_path("models_dir", path)
    }

    /// Pastas extras de modelos, além da principal.
    ///
    /// # Errors
    ///
    /// Falha se a leitura ou o JSON gravado for inválido.
    pub fn models_libraries(&self) -> Result<Vec<String>, DbError> {
        let raw = self.get("models_libraries")?;
        let Some(text) = raw.filter(|value| !value.is_empty()) else {
            return Ok(Vec::new());
        };
        serde_json::from_str(&text).map_err(|_| DbError::Invalid("bibliotecas inválidas"))
    }

    /// Grava as pastas extras. Lista vazia esquece a chave.
    ///
    /// # Errors
    ///
    /// Falha se a escrita falhar.
    pub fn set_models_libraries(&self, paths: &[String]) -> Result<(), DbError> {
        if paths.is_empty() {
            return self.set_optional_path("models_libraries", None);
        }
        let encoded =
            serde_json::to_string(paths).map_err(|_| DbError::Invalid("bibliotecas inválidas"))?;
        self.set("models_libraries", &encoded)
    }

    /// Última biblioteca escolhida para gravar um modelo.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn models_library_last(&self) -> Result<Option<String>, DbError> {
        Ok(self
            .get("models_library_last")?
            .filter(|value| !value.is_empty()))
    }

    /// Lembra a biblioteca usada no último download ou importação.
    ///
    /// # Errors
    ///
    /// Falha se a escrita falhar.
    pub fn set_models_library_last(&self, path: Option<&str>) -> Result<(), DbError> {
        self.set_optional_path("models_library_last", path)
    }

    fn set_upscale_dir(&self, path: Option<&str>) -> Result<(), DbError> {
        self.set_optional_path("upscale_dir", path)
    }

    fn set_optional_path(&self, key: &str, path: Option<&str>) -> Result<(), DbError> {
        if let Some(value) = path.map(str::trim).filter(|value| !value.is_empty()) {
            self.set(key, value)
        } else {
            let connection = self.lock()?;
            connection.execute("DELETE FROM settings WHERE key = ?1", [key])?;
            Ok(())
        }
    }

    /// Inibe suspensão enquanto a fila gera, salvo se o usuário desligou.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn inhibit_sleep(&self) -> Result<bool, DbError> {
        Ok(self.settings()?.inhibit_sleep)
    }

    /// Ação depois que a fila termina sozinha.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn queue_finish(&self) -> Result<QueueFinish, DbError> {
        Ok(self.settings()?.queue_finish)
    }

    /// Backend de imagem escolhido nas configurações, se o usuário tiver trocado.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn image_backend_override(&self) -> Result<Option<String>, DbError> {
        self.get("image_backend")
    }

    /// Grava ou apaga a escolha manual do backend de imagem.
    ///
    /// # Errors
    ///
    /// Falha se a escrita falhar.
    pub fn set_image_backend_override(&self, backend: Option<&str>) -> Result<(), DbError> {
        if let Some(value) = backend {
            self.set("image_backend", value)
        } else {
            let connection = self.lock()?;
            connection.execute("DELETE FROM settings WHERE key = ?1", ["image_backend"])?;
            Ok(())
        }
    }

    /// Informa se há um token do Hugging Face gravado, sem devolver o valor.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub fn hf_token_configured(&self) -> Result<bool, DbError> {
        Ok(self
            .hf_token()?
            .is_some_and(|value| !value.trim().is_empty()))
    }

    /// Lê o token só para o processo que vai baixar um modelo restrito.
    ///
    /// # Errors
    ///
    /// Falha se a leitura do banco falhar.
    pub(crate) fn hf_token(&self) -> Result<Option<String>, DbError> {
        self.get("hf_token")
    }

    /// Grava ou apaga o token do Hugging Face.
    ///
    /// # Errors
    ///
    /// Falha se a escrita falhar.
    pub fn set_hf_token(&self, token: Option<&str>) -> Result<(), DbError> {
        if let Some(value) = token.map(str::trim).filter(|value| !value.is_empty()) {
            self.set("hf_token", value)
        } else {
            let connection = self.lock()?;
            connection.execute("DELETE FROM settings WHERE key = ?1", ["hf_token"])?;
            Ok(())
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), DbError> {
        let connection = self.lock()?;
        connection.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            (key, value),
        )?;
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<String>, DbError> {
        let connection = self.lock()?;
        Ok(connection
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::{Language, QueueFinish, SettingsUpdate, Theme, UserSettings};
    use crate::db::migrated;

    #[test]
    fn migra_uma_vez_e_preserva_os_dados_na_segunda() {
        let database = migrated();
        database
            .update_settings(&SettingsUpdate {
                language: Some(Language::English),
                ..SettingsUpdate::default()
            })
            .unwrap();

        database.migrate().unwrap();

        assert_eq!(
            database.settings().unwrap(),
            UserSettings {
                language: Some(Language::English),
                ..UserSettings::default()
            }
        );
    }

    #[test]
    fn configuracoes_novas_sao_ausentes() {
        let settings = migrated().settings().unwrap();
        assert_eq!(settings, UserSettings::default());
        assert!(settings.inhibit_sleep);
        assert_eq!(settings.queue_finish, QueueFinish::None);
    }

    #[test]
    fn grava_e_rele_idioma_e_tema() {
        let database = migrated();
        let saved = database
            .update_settings(&SettingsUpdate {
                language: Some(Language::Portuguese),
                theme: Some(Theme::Dark),
                ..SettingsUpdate::default()
            })
            .unwrap();

        assert_eq!(saved.language, Some(Language::Portuguese));
        assert_eq!(saved.theme, Some(Theme::Dark));
        assert_eq!(database.settings().unwrap(), saved);
    }

    #[test]
    fn atualizacao_parcial_nao_apaga_o_outro_campo() {
        let database = migrated();
        database
            .update_settings(&SettingsUpdate {
                language: Some(Language::English),
                ..SettingsUpdate::default()
            })
            .unwrap();
        database
            .update_settings(&SettingsUpdate {
                theme: Some(Theme::Light),
                ..SettingsUpdate::default()
            })
            .unwrap();

        assert_eq!(
            database.settings().unwrap(),
            UserSettings {
                language: Some(Language::English),
                theme: Some(Theme::Light),
                ..UserSettings::default()
            }
        );
    }

    #[test]
    fn valor_desconhecido_e_ignorado_na_leitura() {
        let database = migrated();
        database.set("language", "klingon").unwrap();
        database.set("theme", "sepia").unwrap();

        assert_eq!(database.settings().unwrap(), UserSettings::default());
    }

    #[test]
    fn arquivo_reabre_com_os_mesmos_dados() {
        let directory = std::env::temp_dir().join(format!("voxel-db-{}", std::process::id()));
        let path = directory.join("voxel.db");
        let _ = std::fs::remove_dir_all(&directory);

        let database = crate::db::Database::open(&path).unwrap();
        database.migrate().unwrap();
        database
            .update_settings(&SettingsUpdate {
                theme: Some(Theme::Dark),
                ..SettingsUpdate::default()
            })
            .unwrap();
        drop(database);

        let reopened = crate::db::Database::open(&path).unwrap();
        reopened.migrate().unwrap();
        assert_eq!(reopened.settings().unwrap().theme, Some(Theme::Dark));
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn parse_de_idioma_e_tema() {
        assert_eq!(Language::parse("pt-BR"), Some(Language::Portuguese));
        assert_eq!(Language::parse("en"), Some(Language::English));
        assert_eq!(Language::parse("es"), None);
        assert_eq!(Language::Portuguese.as_str(), "pt-BR");
        assert_eq!(Theme::parse("dark"), Some(Theme::Dark));
        assert_eq!(Theme::parse("azul"), None);
        assert_eq!(Theme::Light.as_str(), "light");
    }

    #[test]
    fn a_escolha_manual_do_backend_sai_quando_e_apagada() {
        let database = migrated();
        assert_eq!(database.image_backend_override().unwrap(), None);
        database.set_image_backend_override(Some("cpu")).unwrap();
        assert_eq!(
            database.image_backend_override().unwrap().as_deref(),
            Some("cpu")
        );
        database.set_image_backend_override(None).unwrap();
        assert_eq!(database.image_backend_override().unwrap(), None);
    }

    #[test]
    fn o_token_fica_no_banco_e_fora_das_configuracoes_exportadas() {
        let database = migrated();
        assert!(!database.hf_token_configured().unwrap());
        database.set_hf_token(Some("hf_teste")).unwrap();
        assert!(database.hf_token_configured().unwrap());
        let exported = serde_json::to_string(&database.settings().unwrap()).unwrap();
        assert!(!exported.contains("hf_teste"));
        database.set_hf_token(Some("  ")).unwrap();
        assert!(!database.hf_token_configured().unwrap());
    }

    #[test]
    fn json_parcial_nao_exige_os_dois_campos() {
        let update: SettingsUpdate = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(update.language, None);
        assert_eq!(update.theme, Some(Theme::Light));
        assert_eq!(update.inhibit_sleep, None);
        assert_eq!(update.queue_finish, None);
        assert_eq!(update.upscale_dir, None);
    }

    #[test]
    fn grava_e_apaga_a_pasta_de_ampliacao() {
        let database = migrated();
        database
            .update_settings(&SettingsUpdate {
                upscale_dir: Some("/tmp/ampliar".to_owned()),
                ..SettingsUpdate::default()
            })
            .unwrap();
        assert_eq!(
            database.settings().unwrap().upscale_dir.as_deref(),
            Some("/tmp/ampliar")
        );
        database
            .update_settings(&SettingsUpdate {
                upscale_dir: Some(String::new()),
                ..SettingsUpdate::default()
            })
            .unwrap();
        assert_eq!(database.settings().unwrap().upscale_dir, None);
    }

    #[test]
    fn inibe_sono_e_acao_ao_terminar_gravam() {
        let database = migrated();
        database
            .update_settings(&SettingsUpdate {
                inhibit_sleep: Some(false),
                queue_finish: Some(QueueFinish::Suspend),
                ..SettingsUpdate::default()
            })
            .unwrap();
        assert!(!database.inhibit_sleep().unwrap());
        assert_eq!(database.queue_finish().unwrap(), QueueFinish::Suspend);
        assert_eq!(QueueFinish::parse("poweroff"), Some(QueueFinish::PowerOff));
        assert_eq!(QueueFinish::PowerOff.as_str(), "poweroff");
        assert_eq!(QueueFinish::parse("reboot"), None);
    }

    #[test]
    fn as_bibliotecas_extras_gravam_em_json() {
        let database = migrated();
        database
            .set_models_libraries(&["/mnt/qwen".to_owned(), "/mnt/flux".to_owned()])
            .unwrap();
        assert_eq!(
            database.models_libraries().unwrap(),
            vec!["/mnt/qwen".to_owned(), "/mnt/flux".to_owned()]
        );
        database.set_models_library_last(Some("/mnt/qwen")).unwrap();
        assert_eq!(
            database.models_library_last().unwrap().as_deref(),
            Some("/mnt/qwen")
        );
        database.set_models_libraries(&[]).unwrap();
        assert!(database.models_libraries().unwrap().is_empty());
    }
}
