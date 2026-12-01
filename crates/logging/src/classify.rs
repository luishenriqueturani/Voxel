/// Interpretação de uma falha a partir da saída do worker e do sinal do processo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Classification {
    pub kind: ErrorKind,
    pub action: SuggestedAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    IncompatibleKernel,
    OutOfMemory,
    NativeCrash,
    Network,
    Unknown,
}

impl ErrorKind {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::IncompatibleKernel => "incompatible-kernel",
            Self::OutOfMemory => "out-of-memory",
            Self::NativeCrash => "native-crash",
            Self::Network => "network",
            Self::Unknown => "unknown",
        }
    }

    /// Interpreta o identificador gravado no arquivo de log.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim() {
            "incompatible-kernel" => Some(Self::IncompatibleKernel),
            "out-of-memory" => Some(Self::OutOfMemory),
            "native-crash" => Some(Self::NativeCrash),
            "network" => Some(Self::Network),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }

    /// Chave do i18next com o resumo em linguagem simples.
    #[must_use]
    pub const fn summary_key(self) -> &'static str {
        match self {
            Self::IncompatibleKernel => "error.summary.incompatibleKernel",
            Self::OutOfMemory => "error.summary.outOfMemory",
            Self::NativeCrash => "error.summary.nativeCrash",
            Self::Network => "error.summary.network",
            Self::Unknown => "error.summary.unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestedAction {
    RetryWithoutMiopen,
    RetryLighter,
    RestartWithFallback,
    ResumeDownload,
    None,
}

impl SuggestedAction {
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::RetryWithoutMiopen => "retry-without-miopen",
            Self::RetryLighter => "retry-lighter",
            Self::RestartWithFallback => "restart-with-fallback",
            Self::ResumeDownload => "resume-download",
            Self::None => "none",
        }
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim() {
            "retry-without-miopen" => Some(Self::RetryWithoutMiopen),
            "retry-lighter" => Some(Self::RetryLighter),
            "restart-with-fallback" => Some(Self::RestartWithFallback),
            "resume-download" => Some(Self::ResumeDownload),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RetryWithoutMiopen => "repetir sem os kernels assembly da MIOpen",
            Self::RetryLighter => "repetir com uma configuração mais leve",
            Self::RestartWithFallback => "reiniciar o worker e aplicar o fallback",
            Self::ResumeDownload => "retomar o download depois",
            Self::None => "nenhuma",
        }
    }

    #[must_use]
    pub const fn can_retry(self) -> bool {
        matches!(
            self,
            Self::RetryWithoutMiopen | Self::RetryLighter | Self::RestartWithFallback
        )
    }
}

struct Rule {
    kind: ErrorKind,
    action: SuggestedAction,
    contains_all: &'static [&'static str],
    contains_any: &'static [&'static str],
    signals: &'static [i32],
}

impl Rule {
    fn matches(&self, haystack: &str, signal: Option<i32>) -> bool {
        let needs_text = !self.contains_all.is_empty() || !self.contains_any.is_empty();
        if needs_text {
            let all = self
                .contains_all
                .iter()
                .all(|needle| haystack.contains(needle));
            let any = self.contains_any.is_empty()
                || self
                    .contains_any
                    .iter()
                    .any(|needle| haystack.contains(needle));
            if !all || !any {
                return false;
            }
        }
        if !self.signals.is_empty() && !signal.is_some_and(|value| self.signals.contains(&value)) {
            return false;
        }
        needs_text || !self.signals.is_empty()
    }
}

/// Tabela de padrões conhecidos. A primeira regra que casar vence.
const RULES: &[Rule] = &[
    Rule {
        kind: ErrorKind::IncompatibleKernel,
        action: SuggestedAction::RetryWithoutMiopen,
        contains_all: &["hsa_status_error_invalid_isa", "miopen", "asm"],
        contains_any: &[],
        signals: &[],
    },
    Rule {
        kind: ErrorKind::OutOfMemory,
        action: SuggestedAction::RetryLighter,
        contains_all: &[],
        contains_any: &[
            "out of memory",
            "outofmemory",
            "hiperroroutofmemory",
            "cuda out of memory",
            "cannot make enough memory available",
            "failed during weight preparation",
        ],
        signals: &[],
    },
    Rule {
        kind: ErrorKind::Network,
        action: SuggestedAction::ResumeDownload,
        contains_all: &[],
        contains_any: &[
            "failed to download",
            "download failed",
            "could not resolve host",
            "connection reset",
            "network is unreachable",
            "temporary failure in name resolution",
            "failed to fetch",
        ],
        signals: &[],
    },
    Rule {
        kind: ErrorKind::NativeCrash,
        action: SuggestedAction::RestartWithFallback,
        contains_all: &[],
        contains_any: &[],
        signals: &[6, 11],
    },
];

/// Reconhece um padrão conhecido na saída do worker.
///
/// `signal` é o sinal do processo, quando ele morreu por sinal. Texto mais específico
/// ganha de um sinal genérico: um `SIGABRT` no meio do caso da `MIOpen` continua sendo
/// kernel incompatível.
#[must_use]
pub fn classify(output: &str, signal: Option<i32>) -> Classification {
    let haystack = output.to_lowercase();
    for rule in RULES {
        if rule.matches(&haystack, signal) {
            return Classification {
                kind: rule.kind,
                action: rule.action,
            };
        }
    }
    Classification {
        kind: ErrorKind::Unknown,
        action: SuggestedAction::None,
    }
}

/// Lê a linha `Classificação:` do log; se faltar, classifica o texto de novo.
#[must_use]
pub fn kind_from_log(text: &str) -> ErrorKind {
    for line in text.lines() {
        if let Some(id) = line.strip_prefix("Classificação: ")
            && let Some(kind) = ErrorKind::from_id(id)
        {
            return kind;
        }
    }
    classify(text, signal_from_log(text)).kind
}

/// Lê a linha `Ação:` do log; se faltar, usa a classificação.
#[must_use]
pub fn action_from_log(text: &str) -> SuggestedAction {
    for line in text.lines() {
        if let Some(id) = line.strip_prefix("Ação: ")
            && let Some(action) = SuggestedAction::from_id(id)
        {
            return action;
        }
    }
    classify(text, signal_from_log(text)).action
}

fn signal_from_log(text: &str) -> Option<i32> {
    text.lines()
        .find_map(|line| line.strip_prefix("Sinal: ")?.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_do_invokeai_na_rx_7600_e_kernel_incompativel() {
        let log = include_str!("../fixtures/invokeai_rx7600.log");
        let classification = classify(log, Some(6));

        assert_eq!(classification.kind, ErrorKind::IncompatibleKernel);
        assert_eq!(classification.action, SuggestedAction::RetryWithoutMiopen);
        assert_eq!(
            classification.kind.summary_key(),
            "error.summary.incompatibleKernel"
        );
    }

    #[test]
    fn o_texto_do_caso_basta_sem_o_sinal_do_processo() {
        let log = include_str!("../fixtures/invokeai_rx7600.log");
        assert_eq!(classify(log, None).kind, ErrorKind::IncompatibleKernel);
    }

    #[test]
    fn isa_sem_kernel_miopen_cai_no_sinal() {
        let classification = classify("HSA_STATUS_ERROR_INVALID_ISA", Some(6));
        assert_eq!(classification.kind, ErrorKind::NativeCrash);
    }

    #[test]
    fn falta_de_memoria_ignora_maiusculas_e_vence_o_sinal() {
        assert_eq!(
            classify("CUDA out of memory", Some(6)).action,
            SuggestedAction::RetryLighter
        );
        assert_eq!(
            classify("hipErrorOutOfMemory", None).kind,
            ErrorKind::OutOfMemory
        );
        assert_eq!(classify("Out of Memory", None).kind, ErrorKind::OutOfMemory);
        assert_eq!(
            classify("torch.cuda.OutOfMemoryError", None).kind,
            ErrorKind::OutOfMemory
        );
        assert_eq!(
            classify(
                "model manager cannot make enough memory available on Vulkan0",
                None,
            )
            .kind,
            ErrorKind::OutOfMemory
        );
        assert_eq!(
            classify(
                "[E] qwen_image_2_1 segment 3/34 failed during weight preparation",
                None,
            )
            .action,
            SuggestedAction::RetryLighter
        );
    }

    #[test]
    fn falha_de_rede() {
        assert_eq!(
            classify("Could not resolve host: huggingface.co", None).action,
            SuggestedAction::ResumeDownload
        );
        assert_eq!(
            classify("connection reset by peer", Some(6)).kind,
            ErrorKind::Network
        );
    }

    #[test]
    fn sinais_6_e_11_sao_crash_nativo() {
        assert_eq!(classify("morreu", Some(6)).kind, ErrorKind::NativeCrash);
        assert_eq!(classify("morreu", Some(11)).kind, ErrorKind::NativeCrash);
        assert_eq!(classify("morreu", Some(9)).kind, ErrorKind::Unknown);
        assert_eq!(ErrorKind::NativeCrash.id(), "native-crash");
        assert_eq!(
            SuggestedAction::RestartWithFallback.as_str(),
            "reiniciar o worker e aplicar o fallback"
        );
        assert_eq!(
            SuggestedAction::RestartWithFallback.id(),
            "restart-with-fallback"
        );
        assert!(SuggestedAction::RetryLighter.can_retry());
        assert!(!SuggestedAction::ResumeDownload.can_retry());
    }

    #[test]
    fn saida_desconhecida_nao_sugere_acao() {
        let classification = classify("algo inesperado", None);
        assert_eq!(classification.kind, ErrorKind::Unknown);
        assert_eq!(classification.action, SuggestedAction::None);
        assert_eq!(classification.kind.summary_key(), "error.summary.unknown");
    }

    #[test]
    fn a_tabela_tem_os_quatro_casos_do_planejamento() {
        assert_eq!(RULES.len(), 4);
    }

    #[test]
    fn a_linha_de_classificacao_do_arquivo_vira_a_tag() {
        let log = "Voxel — log de erro\nClassificação: out-of-memory\nSinal: 6\n";
        assert_eq!(kind_from_log(log), ErrorKind::OutOfMemory);
        assert_eq!(
            ErrorKind::from_id("native-crash"),
            Some(ErrorKind::NativeCrash)
        );
        assert_eq!(ErrorKind::from_id("não existe"), None);
    }

    #[test]
    fn sem_linha_de_classificacao_volta_a_classificar_o_texto() {
        assert_eq!(kind_from_log("Sinal: 11\nmorreu\n"), ErrorKind::NativeCrash);
        assert_eq!(
            action_from_log("Ação: retry-lighter\nSinal: 6\n"),
            SuggestedAction::RetryLighter
        );
    }
}
