//! Nomes pela voz (ADR 0031): a ponte entre o passe final, o banco e as
//! Configurações. A regra mora em `isper_core::speaker_names::voices`; quem
//! guarda as impressões e as acompanha nas renomeações é o `MeetingStore`.
//!
//! No log, só números: nenhum nome, nenhuma semelhança ligada a um nome.

use crate::prelude::*;
use isper_core::speaker_names::voices;
use isper_core::store::{FinalVoices, KnownVoiceEntry, MeetingStore, MeetingVoice};

/// O modelo que calcula as impressões: só se comparam as do mesmo modelo.
const MODEL: &str = isper_diarize::EMBEDDING_FILE;

/// A impressão de um grupo que ninguém nomeou sai depois disto (30 dias).
const UNNAMED_KEEP_SECS: i64 = 30 * 86_400;

/// O que o passe final guarda e sugere numa reunião.
pub(crate) struct Prepared {
    prints: Vec<MeetingVoice>,
    suggested: Vec<(String, String)>,
    now_ts: i64,
}

impl Prepared {
    pub(crate) fn as_final(&self) -> FinalVoices<'_> {
        FinalVoices {
            model: MODEL,
            prints: &self.prints,
            suggested: &self.suggested,
            now_ts: self.now_ts,
        }
    }
}

/// As impressões que valem guardar (fala bastante) e o nome sugerido a cada
/// grupo que o Teams não nomeou. `rows` são as falas do passe final e
/// `detected[i]` o nome que o Teams deu à fala `i`.
pub(crate) fn prepare(
    store: &MeetingStore,
    meeting_id: i64,
    rows: &[final_pass::Row],
    detected: &[Option<String>],
    prints: Vec<MeetingVoice>,
) -> Prepared {
    let rules = voices::Rules::from_env();
    let prints: Vec<MeetingVoice> = prints
        .into_iter()
        .filter(|p| p.secs >= rules.min_secs)
        .collect();
    let known = match store.known_voice_prints(MODEL) {
        Ok(k) => voices::known_voices(&k),
        Err(e) => {
            tracing::warn!(
                meeting_id,
                "nomes pela voz: não li as vozes conhecidas ({e})"
            );
            Vec::new()
        }
    };
    let pairs: Vec<(&str, Option<&str>)> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.0.as_str(), detected.get(i).and_then(|d| d.as_deref())))
        .collect();
    let (teams_labels, teams_names) = voices::teams_context(&pairs);
    let groups: Vec<voices::Group<'_>> = prints
        .iter()
        .filter(|p| !teams_labels.contains(p.speaker.as_str()))
        .map(|p| voices::Group {
            label: &p.speaker,
            vector: &p.vector,
            secs: p.secs,
        })
        .collect();
    let (suggested, report) = voices::suggest(&groups, &known, &teams_names, &rules);
    tracing::info!(
        meeting_id,
        conhecidas = report.known,
        grupos = report.groups,
        guardadas = prints.len(),
        sugeridas = report.suggested,
        disputadas = report.disputed,
        abaixo = report.below,
        "nomes pela voz"
    );
    Prepared {
        prints,
        suggested,
        now_ts: local_now_ts(),
    }
}

/// Apaga a biblioteca inteira (a opção foi desligada).
pub(crate) fn forget_all() {
    match open_store().and_then(|s| Ok(s.clear_voices()?)) {
        Ok(n) => tracing::info!(impressoes = n, "biblioteca de vozes apagada"),
        Err(e) => tracing::warn!("não consegui apagar a biblioteca de vozes: {e}"),
    }
}

/// Tira as impressões que ninguém nomeou em [`UNNAMED_KEEP_SECS`]. Roda com a
/// varredura diária da retenção, com a opção ligada ou não.
pub(crate) fn purge_unnamed(store: &MeetingStore) {
    match store.purge_unnamed_voices(local_now_ts() - UNNAMED_KEEP_SECS) {
        Ok(0) => {}
        Ok(n) => tracing::info!(impressoes = n, "impressões de voz sem nome expiradas"),
        Err(e) => tracing::warn!("não consegui expirar as impressões de voz sem nome: {e}"),
    }
}

/// As vozes conhecidas, para as Configurações.
#[tauri::command]
pub(crate) fn list_known_voices() -> Result<Vec<KnownVoiceEntry>, String> {
    open_store()
        .map_err(|e| e.to_string())?
        .voice_library()
        .map_err(|e| e.to_string())
}

/// "Esquecer": apaga as impressões de uma pessoa em todas as reuniões.
#[tauri::command]
pub(crate) fn forget_voice(name: String) -> Result<usize, String> {
    let n = open_store()
        .map_err(|e| e.to_string())?
        .forget_voice(&name)
        .map_err(|e| e.to_string())?;
    tracing::info!(impressoes = n, "uma voz foi esquecida");
    Ok(n)
}

/// "Apagar a biblioteca de vozes", com a opção ligada.
#[tauri::command]
pub(crate) fn clear_voice_library() -> Result<usize, String> {
    let n = open_store()
        .map_err(|e| e.to_string())?
        .clear_voices()
        .map_err(|e| e.to_string())?;
    tracing::info!(impressoes = n, "biblioteca de vozes apagada");
    Ok(n)
}
