//! Ditado: máquina de estados do atalho, transcrição, polimento opcional e colagem.

use crate::prelude::*;
use isper_core::RawAudio;
use isper_core::dictation::Pieces;

pub(crate) fn on_pressed(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut phase = state.phase.lock_or_recover();
    match *phase {
        Phase::Idle => {
            *phase = Phase::Recording {
                started: Instant::now(),
                handsfree: false,
            };
            drop(phase);
            let _ = app.emit("isper-state", json!({"state": "recording"}));
            show_overlay(app);
            state.audio.start();
        }
        Phase::Recording { started, handsfree } => {
            // Segundo toque encerra o mãos-livres na hora. Só conta DEPOIS de
            // virar mãos-livres: o auto-repeat dispara Pressed repetido
            // enquanto a tecla está segurada no push-to-talk. A gravação tem
            // de ser do ditado: a da captura e a do assistente têm dono.
            if handsfree
                && started.elapsed() > Duration::from_millis(500)
                && *state.route.lock_or_recover() == AudioRoute::Dictation
            {
                *phase = Phase::Processing;
                drop(phase);
                state.audio.stop();
            }
        }
        Phase::Processing => {}
    }
}

pub(crate) fn on_released(app: &AppHandle) {
    let state = app.state::<AppState>();
    if *state.route.lock_or_recover() != AudioRoute::Dictation {
        return;
    }
    let mut phase = state.phase.lock_or_recover();
    if let Phase::Recording {
        started,
        handsfree: false,
    } = *phase
    {
        if started.elapsed() < TAP_THRESHOLD {
            *phase = Phase::Recording {
                started,
                handsfree: true,
            };
            drop(phase);
            state.audio.set_vad(true);
            let _ = app.emit("isper-state", json!({"state": "recording-handsfree"}));
        } else {
            *phase = Phase::Processing;
            drop(phase);
            state.audio.stop();
        }
    }
}

/// O que o Whisper ouviu, já com o dicionário pessoal e os comandos de voz.
pub(crate) struct Heard {
    /// O texto final (corrigido).
    pub(crate) text: String,
    /// Como saiu do Whisper.
    pub(crate) raw_text: String,
    pub(crate) audio_secs: f32,
    pub(crate) infer_secs: f32,
}

/// Um trecho do ditado fechou numa pausa enquanto a pessoa ainda fala:
/// transcreve já, para que ao soltar a tecla só falte a cauda. `pieces` vive
/// na thread do pipeline e recomeça a cada gravação. `behind` = já há outro
/// evento na fila: este trecho espera e vai junto com o próximo.
pub(crate) fn on_piece(
    app: &AppHandle,
    pieces: &mut Pieces,
    start: usize,
    audio: RawAudio,
    behind: bool,
) {
    let state = app.state::<AppState>();
    if *state.route.lock_or_recover() != AudioRoute::Dictation {
        return;
    }
    let Some(engine) = state.engine.lock_or_recover().clone() else {
        return;
    };
    let Some(piece) = pieces.ready(start, audio, behind) else {
        return;
    };
    let (lang, glossary) = {
        let cfg = state.config.lock_or_recover();
        (cfg.lang.clone(), cfg.initial_prompt())
    };
    if let Err(e) = pieces.add(&engine, piece, &lang, glossary.as_deref()) {
        tracing::warn!("trecho do ditado falhou ({e}) — o ditado sai inteiro num passe só");
        *pieces = Pieces::default();
    }
}

/// Transcreve e aplica o dicionário e os comandos de voz — a parte comum do
/// ditado e da captura de tarefas. `Ok(None)` = descartado por comando de voz
/// ("apagar isso"). `event` é o tipo da métrica local (ditado ou captura).
pub(crate) fn transcribe(
    app: &AppHandle,
    raw: RawAudio,
    event: &str,
) -> anyhow::Result<Option<Heard>> {
    transcribe_rest(app, raw, Pieces::default(), event)
}

/// Como [`transcribe`], partindo dos trechos que já foram transcritos
/// enquanto a pessoa falava: só a cauda vai ao Whisper agora.
fn transcribe_rest(
    app: &AppHandle,
    raw: RawAudio,
    pieces: Pieces,
    event: &str,
) -> anyhow::Result<Option<Heard>> {
    if raw.duration_secs() < 0.4 {
        anyhow::bail!(crate::i18n::tr(app, "errors.hold-shortcut"));
    }
    let state = app.state::<AppState>();
    let engine = {
        let guard = state.engine.lock_or_recover();
        guard
            .clone()
            .ok_or_else(|| anyhow::anyhow!(crate::i18n::tr(app, "errors.model-loading")))?
    };
    let (lang, prompt) = {
        let cfg = state.config.lock_or_recover();
        (cfg.lang.clone(), cfg.initial_prompt())
    };

    let audio_secs = raw.duration_secs();
    let ahead = pieces.covered > 0;
    let released = Instant::now();
    // Métrica local: inferência (tempo e fator de tempo real) e falhas do motor.
    let t = match pieces.finish(&engine, raw, &lang, prompt.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            record_event(event, false, None, Some(audio_secs));
            return Err(e.into());
        }
    };
    record_event(event, true, Some(t.infer_secs), Some(audio_secs));
    let raw_text = t.text.trim().to_string();
    if raw_text.is_empty() {
        anyhow::bail!(crate::i18n::tr(app, "errors.not-understood"));
    }
    tracing::info!(
        audio_secs,
        infer_secs = t.infer_secs,
        wait_secs = released.elapsed().as_secs_f32(),
        in_pieces = ahead,
        "transcrito: {raw_text}"
    );

    // Pós-processamento local: hesitações e gaguejos ("ãh", "o o"), dicionário
    // pessoal (grafia/acentos/caixa) e comandos de voz ("nova linha",
    // "ponto final", "apagar isso"…). O bruto segue em `raw_text` para o histórico.
    let (voice_commands, dictionary) = {
        let cfg = state.config.lock_or_recover();
        (cfg.voice_commands, cfg.dictionary.clone())
    };
    let cleaned = isper_core::text::remove_disfluencies(&raw_text);
    let corrected = isper_core::text::apply_dictionary(&cleaned, &dictionary);
    let cmd = if voice_commands {
        isper_core::text::apply_voice_commands(&corrected)
    } else {
        isper_core::text::CommandResult {
            text: corrected,
            discard: false,
        }
    };
    if cmd.discard {
        tracing::info!("fala descartada por comando de voz");
        return Ok(None);
    }
    if cmd.text.trim().is_empty() {
        anyhow::bail!(crate::i18n::tr(app, "errors.not-understood"));
    }
    Ok(Some(Heard {
        text: cmd.text,
        raw_text,
        audio_secs,
        infer_secs: t.infer_secs,
    }))
}

/// Guarda a fala no histórico de ditados (Fase 3) e a indexa para a busca
/// semântica. Falha aqui não pode travar o fluxo.
pub(crate) fn save_to_history(app: &AppHandle, text: &str, heard: &Heard) {
    if let Ok(store) = open_store() {
        let at = chrono::Local::now().format("%d/%m/%Y %H:%M:%S").to_string();
        let raw = (text != heard.raw_text).then_some(heard.raw_text.as_str());
        match store.save_dictation(&at, text, raw, heard.audio_secs, heard.infer_secs) {
            Ok(id) => index_dictation_background(app, id, text.to_string()),
            Err(e) => tracing::warn!("não consegui guardar o ditado no histórico: {e}"),
        }
    }
}

/// Transcreve, pós-processa e cola o ditado. `pieces` = os trechos que já
/// saíram enquanto a pessoa falava. `Ok(None)` = descartado por comando de
/// voz ("apagar isso"), sem colar nada.
pub(crate) fn dictate(
    app: &AppHandle,
    raw: RawAudio,
    pieces: Pieces,
) -> anyhow::Result<Option<String>> {
    let _ = app.emit("isper-state", json!({"state": "transcribing"}));
    let Some(heard) = transcribe_rest(app, raw, pieces, EVENT_DICTATION)? else {
        tracing::info!("ditado descartado por comando de voz");
        return Ok(None);
    };

    // Polimento opcional por IA (só o texto viaja). Qualquer falha cola o original.
    let text = polish_if_enabled(app, &heard.text);
    let pasted = paste_text(&text)?;

    // Histórico de ditados (Fase 3) — falha aqui não pode travar o fluxo.
    save_to_history(app, &text, &heard);
    if pasted == Pasted::Blocked {
        tracing::info!("janela de administrador: o ditado ficou na área de transferência");
        anyhow::bail!(crate::i18n::tr(app, "overlay.paste-blocked"));
    }
    Ok(Some(text))
}

/// Passa o ditado pelo provider de IA quando o polimento está ligado.
pub(crate) fn polish_if_enabled(app: &AppHandle, raw_text: &str) -> String {
    let (enabled, style) = {
        let state = app.state::<AppState>();
        let cfg = state.config.lock_or_recover();
        (cfg.polish, cfg.polish_style.clone())
    };
    if !enabled {
        return raw_text.to_string();
    }
    let settings = isper_llm::load_settings();
    match isper_llm::provider_from_settings(&settings) {
        Ok(provider) => {
            let _ = app.emit("isper-state", json!({"state": "polishing"}));
            let started = Instant::now();
            match isper_llm::polish_dictation(provider.as_ref(), raw_text, &style) {
                Ok(polished) => {
                    tracing::info!(
                        secs = started.elapsed().as_secs_f32(),
                        "ditado polido via {}",
                        provider.name()
                    );
                    polished
                }
                Err(e) => {
                    tracing::warn!("polimento falhou (colando o original): {e}");
                    raw_text.to_string()
                }
            }
        }
        Err(isper_llm::LlmError::NotConfigured) => {
            tracing::info!("polimento ligado sem provider de IA — colando o original");
            raw_text.to_string()
        }
        Err(e) => {
            tracing::warn!("polimento indisponível ({e}) — colando o original");
            raw_text.to_string()
        }
    }
}

/// Como o ditado chegou ao app focado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pasted {
    /// Colado com Ctrl+V.
    Yes,
    /// A janela focada roda como administrador: o Windows descarta as teclas
    /// que o ISPer manda a ela, então o texto fica na área de transferência
    /// para a pessoa colar.
    Blocked,
}

/// Cola `text` no app focado: salva o clipboard, injeta o texto, simula
/// Ctrl+V e restaura o clipboard anterior. Como o overlay não é focável,
/// o foco continua no app do usuário e o paste cai no lugar certo. O ditado
/// não entra no histórico do Win+V nem na nuvem.
pub(crate) fn paste_text(text: &str) -> anyhow::Result<Pasted> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};

    let mut clipboard = arboard::Clipboard::new()?;
    let previous = clipboard.get_text().ok();
    set_private(&mut clipboard, text)?;
    let ours = clipboard_sequence();
    if win::foreground_blocks_input() {
        return Ok(Pasted::Blocked);
    }
    std::thread::sleep(Duration::from_millis(60));

    let mut enigo = Enigo::new(&Settings::default())?;
    enigo.key(Key::Control, Direction::Press)?;
    enigo.key(Key::Unicode('v'), Direction::Click)?;
    enigo.key(Key::Control, Direction::Release)?;

    // Dá tempo do app alvo ler o clipboard antes de restaurá-lo.
    // shortcut: espera fixa, não a leitura do app (o Handy usa renderização
    // atrasada para saber); trocar se aparecer "colou o texto antigo".
    std::thread::sleep(Duration::from_millis(300));
    // Alguém copiou outra coisa nesse meio-tempo: o clipboard é dele agora.
    if let Some(old) = previous
        && clipboard_sequence() == ours
    {
        let _ = set_private(&mut clipboard, &old);
    }
    Ok(Pasted::Yes)
}

/// Põe `text` no clipboard fora do histórico do Win+V e da nuvem (a
/// restauração também: o texto antigo já está lá, não precisa de cópia).
fn set_private(clipboard: &mut arboard::Clipboard, text: &str) -> Result<(), arboard::Error> {
    #[cfg(windows)]
    {
        use arboard::SetExtWindows;
        clipboard
            .set()
            .exclude_from_history()
            .exclude_from_cloud()
            .text(text)
    }
    #[cfg(not(windows))]
    clipboard.set_text(text)
}

/// Muda a cada vez que alguém escreve no clipboard.
fn clipboard_sequence() -> u32 {
    #[cfg(windows)]
    // SAFETY: sem argumentos nem estado; só lê um contador do sistema.
    unsafe {
        windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber()
    }
    #[cfg(not(windows))]
    0
}

/// A janela focada recebe as teclas do ISPer? O Windows descarta a entrada
/// mandada a um processo de nível de integridade mais alto (um app aberto
/// "como administrador"), sem dizer nada ao `SendInput` (o Handy, #434).
mod win {
    /// Bloqueia só quando os dois níveis são conhecidos e o dela é maior:
    /// na dúvida, cola como sempre.
    pub(super) fn blocks(theirs: Option<u32>, ours: Option<u32>) -> bool {
        matches!((theirs, ours), (Some(t), Some(o)) if t > o)
    }

    #[cfg(windows)]
    pub(super) fn foreground_blocks_input() -> bool {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        // SAFETY: cada handle é conferido antes do uso, e o do processo é
        // fechado; o de GetCurrentProcess é um pseudo-handle sem fechar.
        let (theirs, ours) = unsafe {
            let ours = integrity(GetCurrentProcess());
            let window = GetForegroundWindow();
            let mut pid = 0u32;
            if window.is_null() || GetWindowThreadProcessId(window, &mut pid) == 0 {
                return false;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return false;
            }
            let theirs = integrity(process);
            CloseHandle(process);
            (theirs, ours)
        };
        blocks(theirs, ours)
    }

    #[cfg(not(windows))]
    pub(super) fn foreground_blocks_input() -> bool {
        false
    }

    /// O nível de integridade de um processo: 0x2000 num app comum, 0x3000
    /// num aberto como administrador.
    ///
    /// # Safety
    /// `process` precisa ser um handle válido com
    /// `PROCESS_QUERY_LIMITED_INFORMATION`.
    #[cfg(windows)]
    unsafe fn integrity(process: windows_sys::Win32::Foundation::HANDLE) -> Option<u32> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::Security::{
            GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
            TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
        };
        use windows_sys::Win32::System::Threading::OpenProcessToken;
        // SAFETY: o token é fechado antes de sair; o buffer (u64, alinhado
        // para a struct) cabe o rótulo e o SID dele (no máximo 68 bytes).
        unsafe {
            let mut token = std::ptr::null_mut();
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut buffer = [0u64; 16];
            let mut written = 0u32;
            let ok = GetTokenInformation(
                token,
                TokenIntegrityLevel,
                buffer.as_mut_ptr().cast(),
                size_of_val(&buffer) as u32,
                &mut written,
            );
            CloseHandle(token);
            if ok == 0 {
                return None;
            }
            let sid = (*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
            let count = u32::from(*GetSidSubAuthorityCount(sid));
            Some(*GetSidSubAuthority(sid, count.saturating_sub(1)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::win::blocks;

    #[test]
    fn so_uma_janela_acima_do_isper_bloqueia_a_colagem() {
        assert!(blocks(Some(0x3000), Some(0x2000)), "administrador");
        assert!(!blocks(Some(0x2000), Some(0x2000)), "app comum");
        assert!(
            !blocks(Some(0x3000), Some(0x3000)),
            "ISPer também como administrador"
        );
        assert!(!blocks(None, Some(0x2000)), "na dúvida, cola");
        assert!(!blocks(Some(0x3000), None), "na dúvida, cola");
    }
    /// Mexe na área de transferência de verdade (e devolve o que havia):
    /// `cargo test -p isper-app -- --ignored fora_do_historico`.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn o_ditado_vai_marcado_fora_do_historico_e_da_nuvem() {
        use windows_sys::Win32::System::DataExchange::{
            IsClipboardFormatAvailable, RegisterClipboardFormatW,
        };
        let format = |name: &str| {
            let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
            // SAFETY: string terminada em zero, viva durante a chamada.
            unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(wide.as_ptr())) != 0 }
        };
        let mut clipboard = arboard::Clipboard::new().expect("clipboard");
        let before = clipboard.get_text().ok();
        super::set_private(&mut clipboard, "ditado de teste").expect("set");
        let history = format("CanIncludeInClipboardHistory");
        let cloud = format("CanUploadToCloudClipboard");
        let text = clipboard.get_text().ok();
        if let Some(old) = before {
            let _ = super::set_private(&mut clipboard, &old);
        }
        assert!(history && cloud, "history {history}, cloud {cloud}");
        assert_eq!(text.as_deref(), Some("ditado de teste"));
    }
}
