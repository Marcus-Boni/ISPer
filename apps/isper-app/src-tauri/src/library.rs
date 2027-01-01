//! Biblioteca: leitura, renomear, exportar (MD/SRT/DOCX) e regravação do Markdown a partir do banco.

use crate::prelude::*;
use isper_core::agent_doc;
use isper_core::meeting::{self, SegmentRef};
use isper_core::store::{MeetingDetail, MeetingRow, MeetingStore, StoredSegment};

#[tauri::command]
pub(crate) fn list_meetings(query: Option<String>) -> Result<Vec<MeetingRow>, String> {
    let store = open_store().map_err(|e| e.to_string())?;
    let mut rows = match query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        Some(q) => store.search_meetings(q),
        None => store.list_meetings(),
    }
    .map_err(|e| e.to_string())?;
    // Excluída há instantes (janela do Desfazer aberta): já não aparece.
    let hidden = crate::undo::hidden_meetings();
    rows.retain(|r| !hidden.contains(&r.id));
    Ok(rows)
}

/// A reunião como a Biblioteca mostra: com os nomes detectados na chamada do
/// Teams ao lado dos rótulos (ADR 0027). É a única saída desses nomes — a
/// ata, as exportações, a busca, o resumo e a sincronia leem o rótulo.
#[tauri::command]
pub(crate) fn get_meeting(id: i64) -> Result<Option<MeetingDetail>, String> {
    open_store()
        .map_err(|e| e.to_string())?
        .get_meeting_for_library(id)
        .map_err(|e| e.to_string())
}

/// "Remover nomes detectados": apaga as sugestões da chamada do Teams desta
/// reunião, sem tocar nas falas nem nos nomes dados à mão. Devolve quantas
/// falas perderam o nome. A ata não muda: ela nunca teve esses nomes.
#[tauri::command]
pub(crate) fn remove_detected_speakers(app: AppHandle, id: i64) -> Result<usize, String> {
    let store = open_store().map_err(|e| e.to_string())?;
    let n = store
        .clear_detected_speakers(id)
        .map_err(|e| e.to_string())?;
    tracing::info!(
        meeting_id = id,
        falas = n,
        "nomes do Teams removidos da reunião"
    );
    notify_status(&app);
    Ok(n)
}

#[tauri::command]
pub(crate) fn rename_meeting(app: AppHandle, id: i64, title: String) -> Result<(), String> {
    if title.trim().is_empty() {
        return Err("título vazio".into());
    }
    let store = open_store().map_err(|e| e.to_string())?;
    store
        .rename_meeting(id, &title)
        .map_err(|e| e.to_string())?;
    rewrite_markdown(&store, id);
    notify_status(&app);
    Ok(())
}

/// Renomeia um falante nesta reunião ("Participante 1" → "Tatiana") em todos
/// os segmentos, e regrava o `.md` para acompanhar.
#[tauri::command]
pub(crate) fn rename_speaker(
    app: AppHandle,
    id: i64,
    from: String,
    to: String,
) -> Result<usize, String> {
    let to = to.trim();
    if to.is_empty() {
        return Err("nome vazio".into());
    }
    if to.chars().count() > 40 {
        return Err("nome longo demais (máx. 40 caracteres)".into());
    }
    let store = open_store().map_err(|e| e.to_string())?;
    let n = store
        .rename_speaker(id, &from, to)
        .map_err(|e| e.to_string())?;
    rewrite_markdown(&store, id);
    notify_status(&app);
    Ok(n)
}

/// Segmentos do banco como referências para os renderizadores do core.
pub(crate) fn segment_refs(detail: &MeetingDetail) -> Vec<SegmentRef<'_>> {
    detail
        .segments
        .iter()
        .map(|s| SegmentRef {
            speaker: &s.speaker,
            start_secs: s.start_secs,
            end_secs: s.end_secs,
            text: &s.text,
        })
        .collect()
}

/// A transcrição na versão do "Otimizar": a fala limpa no lugar da original,
/// e a que era só hesitação sai. As sem versão limpa ficam como estão.
pub(crate) fn use_clean_text(segments: &mut Vec<StoredSegment>) {
    segments.retain(|s| s.clean_text.as_deref() != Some(""));
    for s in segments.iter_mut() {
        if let Some(c) = s.clean_text.take() {
            s.text = c;
        }
    }
}

/// Uma regravação de `.md` por vez.
///
/// Várias partes do app regravam a ata a partir do banco — o fim da reunião
/// com o resumo, o passe final, renomear, e agora cada edição das notas do
/// Copilot. Cada uma lê o banco e escreve o arquivo; sem esta trava, uma
/// leitura antiga podia chegar ao disco depois de uma mais nova e desfazer
/// a edição de alguém.
static MARKDOWN_WRITE: Mutex<()> = Mutex::new(());

/// A ata inteira a partir do banco: falas, momentos, resumo e, no fim, as
/// seções do Copilot — decisões validadas e notas. Uma reunião importada de
/// um arquivo de áudio (Fase 9.0) ganha, no cabeçalho, a linha que diz de
/// qual arquivo ela veio.
///
/// `summary` troca o resumo guardado: o fim da reunião usa para acrescentar
/// a linha de qual provedor gerou o resumo, que não fica no banco.
pub(crate) fn meeting_markdown(detail: &MeetingDetail, summary: Option<&str>) -> String {
    let mut md = meeting::render_markdown(
        &detail.meeting.title,
        &detail.meeting.started_at,
        detail.meeting.duration_secs,
        &segment_refs(detail),
        summary.or(detail.summary.as_deref()),
        &detail.moments,
    );
    if let Some(source) = detail.meeting.source_name.as_deref() {
        meeting::insert_source_line(&mut md, source);
    }
    meeting::append_copilot_sections(
        &mut md,
        decisions_markdown(&detail.decisions).as_deref(),
        detail.notes.as_deref(),
    );
    md
}

/// O texto que vai ao provedor do resumo, a partir do banco: falas, momentos
/// e decisões validadas — o mesmo que o fim da reunião manda. Sem o resumo
/// anterior, que era de outro texto, e sem as notas: elas são rascunho do
/// usuário e só saem da máquina quando ele pede.
pub(crate) fn summary_input(detail: &MeetingDetail) -> String {
    let mut md = meeting::render_markdown(
        &detail.meeting.title,
        &detail.meeting.started_at,
        detail.meeting.duration_secs,
        &segment_refs(detail),
        None,
        &detail.moments,
    );
    meeting::append_copilot_sections(
        &mut md,
        decisions_markdown(&detail.decisions).as_deref(),
        None,
    );
    md
}

/// Regrava o Markdown da reunião a partir do banco (fonte única): título,
/// falantes, resumo, decisões e notas sempre iguais aos da Biblioteca. Falha
/// só vai ao log — o banco já está certo.
pub(crate) fn rewrite_markdown(store: &MeetingStore, id: i64) {
    rewrite_markdown_with_summary(store, id, None);
}

/// [`rewrite_markdown`] com o resumo dado no lugar do guardado.
pub(crate) fn rewrite_markdown_with_summary(store: &MeetingStore, id: i64, summary: Option<&str>) {
    let _uma_por_vez = MARKDOWN_WRITE.lock_or_recover();
    let Ok(Some(detail)) = store.get_meeting(id) else {
        return;
    };
    let Some(path) = detail.meeting.md_path.as_deref() else {
        return;
    };
    if let Err(e) = std::fs::write(path, meeting_markdown(&detail, summary)) {
        tracing::warn!("não consegui regravar {path}: {e}");
    }
}

/// Uma pasta para todos os formatos. O perfil de teste nunca usa os Downloads reais.
#[tauri::command]
pub(crate) fn meeting_export_folder(app: AppHandle) -> Result<PathBuf, String> {
    let state = app.state::<AppState>();
    if let Some(dir) = state.config.lock_or_recover().meeting_export_dir.clone() {
        return Ok(dir);
    }
    crate::paths::profile_dir()
        .map(|p| p.join("Downloads"))
        .or_else(dirs::download_dir)
        .or_else(|| crate::paths::home_dir().map(|p| p.join("Downloads")))
        .map(|p| p.join("ISPer"))
        .ok_or_else(|| crate::i18n::tr(&app, "library.folder.unavailable"))
}

#[tauri::command]
pub(crate) async fn choose_meeting_export_folder(
    app: AppHandle,
) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app
        .dialog()
        .file()
        .set_title(crate::i18n::tr(&app, "library.folder.choose"));
    if let Ok(dir) = meeting_export_folder(app.clone()) {
        dialog = dialog.set_directory(dir);
    }
    if let Some(parent) = app.get_webview_window(MAIN) {
        dialog = dialog.set_parent(&parent);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    let Some(picked) = picked else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let state = app.state::<AppState>();
    let mut config = state.config.lock_or_recover();
    let mut next = config.clone();
    next.meeting_export_dir = Some(path.clone());
    config::save(&next).map_err(|e| e.to_string())?;
    *config = next;
    Ok(Some(path))
}

/// Só usa nomes validados do banco, nunca as sugestões de falante da tela.
fn export_detail(
    id: i64,
    clean: Option<bool>,
) -> Result<(MeetingDetail, Option<String>, bool), String> {
    let store = open_store().map_err(|e| e.to_string())?;
    let mut detail = store
        .get_meeting(id)
        .map_err(|e| e.to_string())?
        .ok_or("reunião não encontrada")?;
    let clean = clean.unwrap_or(false) && detail.segments.iter().any(|s| s.clean_text.is_some());
    if clean {
        use_clean_text(&mut detail.segments);
    }
    let project = meeting_project_name(&store, &detail);
    Ok((detail, project, clean))
}

/// Cria uma cópia sem substituir uma exportação anterior ou a ata original.
fn write_export(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    for i in 1..=9999 {
        let name = if i == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let path = dir.join(name);
        let mut file = match std::fs::File::create_new(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            result => result?,
        };
        if let Err(e) = file.write_all(bytes) {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
        return Ok(path);
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

fn export_copy(
    dir: &Path,
    detail: &MeetingDetail,
    project: Option<&str>,
    clean: bool,
    format: &str,
) -> Result<PathBuf, String> {
    let m = &detail.meeting;
    let (ext, bytes) = match format {
        "srt" => (
            "srt",
            isper_core::export::to_srt(&segment_refs(detail)).into_bytes(),
        ),
        "docx" => (
            "docx",
            isper_core::export::to_docx(
                &m.title,
                &m.started_at,
                m.duration_secs,
                &segment_refs(detail),
                detail.summary.as_deref(),
                &detail.moments,
            ),
        ),
        "md" => ("md", meeting_markdown(detail, None).into_bytes()),
        "agente" => (
            "md",
            agent_doc::to_agent_markdown(detail, project, clean).into_bytes(),
        ),
        other => return Err(format!("formato desconhecido: {other}")),
    };
    let name = agent_doc::agent_file_name(detail, project);
    let mut stem = name.strip_suffix(".md").unwrap_or(&name).to_string();
    if format == "md" {
        stem.push_str(" - Ata");
    }
    if clean && format != "agente" {
        stem.push_str("-otimizada");
    }
    write_export(dir, &stem, ext, &bytes).map_err(|e| format!("{} — {e}", dir.display()))
}

/// O arquivo já existe quando pedimos ao Explorador para selecioná-lo.
/// A interface distingue falha ao gravar de falha ao abrir a pasta.
#[tauri::command]
pub(crate) async fn export_meeting(
    app: AppHandle,
    id: i64,
    format: String,
    clean: Option<bool>,
) -> Result<String, serde_json::Value> {
    let dir = meeting_export_folder(app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (detail, project, clean) = export_detail(id, clean)?;
        let out = export_copy(
            &dir,
            &detail,
            project.as_deref(),
            clean,
            &format.to_lowercase(),
        )?;
        reveal(&out).map_err(|e| json!({ "saved": out, "error": e.to_string() }))?;
        Ok(out.display().to_string())
    })
    .await
    .map_err(|e| json!(e.to_string()))?
}

/// O nome do projeto da reunião, quando ela tem um que ainda existe.
fn meeting_project_name(store: &MeetingStore, detail: &MeetingDetail) -> Option<String> {
    let id = detail.meeting.project_id.as_deref()?;
    store.project_name(id).unwrap_or_else(|e| {
        tracing::warn!("não consegui ler o nome do projeto: {e}");
        None
    })
}

/// Omite apenas a seção de notas na cópia solicitada. O banco e as
/// exportações continuam com a ata completa.
fn clipboard_markdown(
    mut detail: MeetingDetail,
    project: Option<&str>,
    clean: bool,
    omit_notes: bool,
) -> String {
    if omit_notes {
        detail.notes = None;
    }
    agent_doc::to_agent_markdown(&detail, project, clean)
}

#[tauri::command]
pub(crate) fn meeting_agent_markdown(
    id: i64,
    clean: Option<bool>,
    omit_notes: Option<bool>,
) -> Result<String, String> {
    let (detail, project, clean) = export_detail(id, clean)?;
    Ok(clipboard_markdown(
        detail,
        project.as_deref(),
        clean,
        omit_notes.unwrap_or(false),
    ))
}

#[tauri::command]
pub(crate) fn copy_agent_markdown(
    id: i64,
    clean: Option<bool>,
    omit_notes: Option<bool>,
) -> Result<(), String> {
    let text = meeting_agent_markdown(id, clean, omit_notes)?;
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    clipboard.set_text(text).map_err(|e| e.to_string())
}

/// Evento do progresso do "Otimizar": `{ id, done, total }` em lotes.
pub(crate) const OPTIMIZE_EVENT: &str = "isper-optimize";

/// "Otimizar" (Fase 11.3): a IA limpa cada fala (hesitações, repetições,
/// falsos começos, erro de transcrição) e a versão limpa fica ao lado da
/// original. Só o texto das falas sai da máquina. Devolve quantas falas
/// ganharam versão limpa.
#[tauri::command]
pub(crate) async fn optimize_meeting(app: AppHandle, id: i64) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let provider = isper_llm::provider_from_settings(&isper_llm::load_settings()).map_err(
            |e| match e {
                isper_llm::LlmError::NotConfigured => {
                    crate::i18n::tr(&app, "library.optimize.no-ai")
                }
                e => e.to_string(),
            },
        )?;
        let store = open_store().map_err(|e| e.to_string())?;
        let lines: Vec<isper_llm::CleanInput> = store
            .segments_for_cleanup(id)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, speaker, text)| isper_llm::CleanInput { id, speaker, text })
            .collect();
        if lines.is_empty() {
            return Err(crate::i18n::tr(&app, "library.no-transcript"));
        }
        let clean = isper_llm::clean_transcript(provider.as_ref(), &lines, |done, total| {
            let _ = app.emit(
                OPTIMIZE_EVENT,
                json!({ "id": id, "done": done, "total": total }),
            );
        })
        .map_err(|e| e.to_string())?;
        let n = store
            .set_clean_texts(id, &clean)
            .map_err(|e| e.to_string())?;
        tracing::info!(
            meeting_id = id,
            falas = n,
            via = provider.name(),
            "reunião otimizada"
        );
        Ok(n)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Remove do histórico; o arquivo .md continua na pasta (decisão do usuário).
#[tauri::command]
pub(crate) fn delete_meeting(id: i64) -> crate::undo::Scheduled {
    crate::undo::schedule(crate::undo::Doomed::Meeting(id))
}

#[tauri::command]
pub(crate) fn open_meeting_file(id: i64) -> Result<(), String> {
    let store = open_store().map_err(|e| e.to_string())?;
    let detail = store
        .get_meeting(id)
        .map_err(|e| e.to_string())?
        .ok_or("reunião não encontrada")?;
    let path = detail
        .meeting
        .md_path
        .ok_or("esta reunião não tem arquivo .md registrado")?;
    if !Path::new(&path).exists() {
        return Err(format!("arquivo não encontrado: {path}"));
    }
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &path])
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub(crate) fn open_meetings_folder() -> Result<(), String> {
    let dir = meetings_dir().map_err(|e| e.to_string())?;
    std::process::Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub(crate) fn list_dictations(
    query: Option<String>,
) -> Result<Vec<isper_core::store::DictationRow>, String> {
    let mut rows = open_store()
        .map_err(|e| e.to_string())?
        .list_dictations(query.as_deref(), 300)
        .map_err(|e| e.to_string())?;
    let hidden = crate::undo::hidden_dictations();
    rows.retain(|r| !hidden.contains(&r.id));
    Ok(rows)
}

#[tauri::command]
pub(crate) fn delete_dictation(id: i64) -> crate::undo::Scheduled {
    crate::undo::schedule(crate::undo::Doomed::Dictation(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use isper_core::store::{StoredDecision, StoredSegment};

    fn detalhe(summary: Option<&str>, notes: Option<&str>) -> MeetingDetail {
        MeetingDetail {
            meeting: MeetingRow {
                id: 1,
                title: "Negociação".into(),
                started_at: "23/09/2026 10:00".into(),
                duration_secs: 120.0,
                segments: 1,
                participants: 1,
                has_summary: summary.is_some(),
                md_path: None,
                moments: 0,
                decisions: 1,
                source_name: None,
                project_id: None,
            },
            summary: summary.map(Into::into),
            segments: vec![StoredSegment {
                speaker: "Participante 1".into(),
                start_secs: 4.0,
                end_secs: 9.0,
                text: "Fechamos em quarenta mil.".into(),
                detected_speaker: None,
                detected_by: None,
                clean_text: None,
            }],
            moments: Vec::new(),
            decisions: vec![StoredDecision {
                kind: "decision".into(),
                title: "Preço de 40 mil".into(),
                description: "Aprovado pelo cliente".into(),
                owner: None,
                due_date: None,
                urgency: "high".into(),
                at_secs: 4.0,
            }],
            notes: notes.map(Into::into),
            event: None,
        }
    }

    #[test]
    fn copiar_sem_notas_preserva_todo_o_resto_nas_duas_versoes() {
        for clean in [false, true] {
            let mut d = detalhe(Some("Resumo de teste"), Some("Nota só minha"));
            d.moments.push(4.0);
            d.segments[0].clean_text = Some("Fechamos.".into());
            if clean {
                use_clean_text(&mut d.segments);
            }
            let full = agent_doc::to_agent_markdown(&d, Some("Portal"), clean);
            let expected = full.replace("\n## Notas de quem gravou\n\nNota só minha\n", "");
            assert!(!expected.contains("Nota só minha"));
            assert_eq!(
                clipboard_markdown(d.clone(), Some("Portal"), clean, true),
                expected
            );
            assert_eq!(clipboard_markdown(d, Some("Portal"), clean, false), full);
        }
    }

    #[test]
    fn exportacao_nao_sobrescreve_ata_ou_copia_e_mantem_markdown_para_agente() {
        let dir = std::env::temp_dir().join(format!("ISPer, exportação {}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut d = detalhe(Some("## Resumo\nFechado."), Some("Conferir prazo"));
        d.meeting.title = "Negociação: custo / prazo?".into();
        d.segments[0].clean_text = Some("Fechamos.".into());
        let original = dir.join("2026-09-23 10h00 - Op. 1 - Negociação custo prazo.md");
        std::fs::write(&original, "nota manual").unwrap();
        d.meeting.md_path = Some(original.display().to_string());
        use_clean_text(&mut d.segments);
        let project = Some("Op. 1");
        let path = export_copy(&dir, &d, project, true, "agente").unwrap();
        assert_eq!(
            path,
            original.with_file_name("2026-09-23 10h00 - Op. 1 - Negociação custo prazo (2).md")
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            agent_doc::to_agent_markdown(&d, project, true)
        );
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "nota manual");
        d.meeting.md_path = None;
        for format in ["srt", "docx", "md"] {
            let p = export_copy(&dir, &d, project, true, format).unwrap();
            assert_eq!(p.parent(), Some(dir.as_path()));
            assert_eq!(p.extension().unwrap(), format);
            assert!(p.metadata().unwrap().len() > 0);
            std::fs::remove_file(p).unwrap();
        }
        assert!(export_copy(&dir, &d, project, false, "exe").is_err());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(original).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn ata_regravada_pelo_banco_mantem_decisoes_e_notas() {
        // Era o que se perdia: o passe final e o renomear regravam a ata pelo
        // banco, e a regravação não conhecia as decisões.
        let md = meeting_markdown(
            &detalhe(Some("## Resumo\nFechado."), Some("- mandar contrato")),
            None,
        );
        assert!(md.contains(meeting::COPILOT_DECISIONS_HEADING));
        assert!(md.contains("**Preço de 40 mil**"));
        assert!(md.contains(meeting::NOTES_HEADING));
        assert!(md.trim_end().ends_with("- mandar contrato"));

        // E o caminho de volta: reimportar dá o mesmo resumo e as mesmas notas.
        let m = isper_core::import::parse_markdown("r.md", &md).expect("importa");
        assert_eq!(m.summary.as_deref(), Some("## Resumo\nFechado."));
        assert_eq!(m.notes.as_deref(), Some("- mandar contrato"));
    }

    #[test]
    fn ata_regravada_de_um_audio_importado_mantem_a_origem() {
        // A mesma armadilha das decisões: toda regravação passa por aqui, e a
        // linha da origem precisa vir do banco para não sumir na primeira.
        let mut d = detalhe(None, None);
        d.meeting.source_name = Some("Com fornecedor.m4a".into());
        let md = meeting_markdown(&d, None);
        assert!(md.contains("> Importada do arquivo `Com fornecedor.m4a`."));
        let m = isper_core::import::parse_markdown("r.md", &md).expect("importa");
        assert_eq!(m.source_name.as_deref(), Some("Com fornecedor.m4a"));
        assert!(!meeting_markdown(&detalhe(None, None), None).contains("Importada do arquivo"));
    }

    #[test]
    fn texto_do_resumo_leva_as_decisoes_mas_nao_as_notas_nem_o_resumo_anterior() {
        let texto = summary_input(&detalhe(
            Some("## Resumo\nDo ao vivo."),
            Some("- ligar para o jurídico"),
        ));
        assert!(texto.contains("Fechamos em quarenta mil."));
        assert!(texto.contains(meeting::COPILOT_DECISIONS_HEADING));
        assert!(texto.contains("**Preço de 40 mil**"));
        assert!(!texto.contains(meeting::NOTES_HEADING));
        assert!(!texto.contains("ligar para o jurídico"));
        assert!(!texto.contains("Do ao vivo."));
    }

    #[test]
    fn nome_detectado_na_chamada_nao_entra_na_ata_nem_no_resumo() {
        // Mesmo que a leitura da Biblioteca chegue até aqui com o nome que o
        // Teams mostrava, a ata, o "Copiar ata" e o texto do resumo usam o
        // rótulo guardado (ADR 0027).
        let mut d = detalhe(Some("## Resumo\nFechado."), None);
        d.segments[0].detected_speaker = Some("Zuleika Sintética".into());
        let md = meeting_markdown(&d, None);
        assert!(md.contains("Participante 1"), "{md}");
        assert!(!md.contains("Zuleika"), "{md}");
        assert!(!summary_input(&d).contains("Zuleika"));
    }

    #[test]
    fn resumo_dado_substitui_o_guardado_so_nesta_gravacao() {
        let d = detalhe(Some("## Resumo\nFechado."), None);
        let assinado = "## Resumo\nFechado.\n\n_Resumo gerado via groq (llama)._";
        let md = meeting_markdown(&d, Some(assinado));
        assert!(md.contains("_Resumo gerado via groq (llama)._"));
        assert!(!meeting_markdown(&d, None).contains("Resumo gerado via"));
    }
}
