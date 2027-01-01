//! ISPer — ditado por voz e notetaker de reuniões, 100% local.
//!
//! Ditado (Fase 2): segurar o atalho = push-to-talk; toque rápido =
//! mãos-livres (VAD encerra no silêncio). O texto é colado no app focado.
//! Reuniões (Fase 4): mic + loopback → transcript com "Eu"/"Participantes".
//! IA (Fase 5): resumo pós-reunião via provider de nuvem configurável.
//! Configurações (Fase 3): janela própria — atalho, idioma, dicionário,
//! IA e autostart — persistidas em %APPDATA%\ISPer\config.toml.
//! Início: janela central com o estado do sistema, atalhos para tudo e as
//! reuniões recentes — abre com o app (nunca no autostart), no clique
//! esquerdo do ícone da bandeja e no segundo clique do atalho.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agenda;
mod assistant;
mod assistant_voice;
mod audio_import;
mod calls;
mod capture;
mod config;
mod connectors;
mod copilot;
mod copilot_filter;
mod data;
mod dictation;
mod final_pass;
mod home;
mod i18n;
mod insights;
mod library;
mod lists;
mod meeting_inbox;
mod meetings;
mod memory;
mod notify;
mod onboarding;
mod overlay;
mod paths;
mod phone_sync;
mod prelude;
mod projects;
mod routines;
mod search;
mod settings;
mod shortcuts;
mod state;
mod teams_names;
mod today;
mod tray;
mod ui;
mod undo;
mod updater;
mod views;
mod voice_names;

use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::ShortcutState;

use isper_core::recorder::{self, RecorderEvent};

use crate::prelude::*;

/// Logs em arquivo com mais de tantos dias são apagados ao iniciar.
const LOG_KEEP_DAYS: u64 = 14;

/// Log no stdout (útil no terminal) E em arquivo com rotação diária: o exe é
/// `windows_subsystem`, então sem o arquivo ninguém vê um aviso sequer. O
/// arquivo sai em JSON Lines (um objeto por linha, campos no nível de cima:
/// `timestamp`, `level`, `message` e os campos estruturados do evento) — dá
/// para filtrar com PowerShell ou jq e é o que vai no pacote de diagnóstico.
/// O guard devolvido precisa viver até o fim do `main` (descarrega o buffer).
pub(crate) fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    use tracing_subscriber::EnvFilter;
    use tracing_subscriber::prelude::*;
    // `info` por padrão; `RUST_LOG=debug` (ou `isper_core=trace`) para investigar.
    //
    // O whisper.cpp e o ggml falam pelo `tracing` (ver `isper_core::engine`),
    // e falam MUITO: carga do modelo, buffers, uma linha por região de fala do
    // VAD. Numa reunião de duas horas isso enterra o que interessa, então eles
    // ficam em WARN — `RUST_LOG=whisper_rs=info` traz tudo de volta. O rmcp
    // (conector do OptTime) descreve o servidor inteiro a cada conexão: WARN.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,whisper_rs=warn,rmcp=warn"));
    let stdout = tracing_subscriber::fmt::layer()
        .with_target(false)
        .compact();
    let Some(dir) = logs_dir() else {
        tracing_subscriber::registry()
            .with(filter)
            .with(stdout)
            .init();
        return None;
    };
    // Retenção: apaga logs com mais de LOG_KEEP_DAYS dias.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let cutoff = std::time::SystemTime::now() - Duration::from_secs(LOG_KEEP_DAYS * 24 * 3600);
        for e in entries.flatten() {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .map(|t| t < cutoff)
                .unwrap_or(false);
            if old && e.file_name().to_string_lossy().starts_with("isper.log") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let file = tracing_appender::rolling::daily(&dir, "isper.log");
    let (writer, guard) = tracing_appender::non_blocking(file);
    let file_layer = tracing_subscriber::fmt::layer()
        .json()
        .flatten_event(true)
        .with_current_span(false)
        .with_span_list(false)
        .with_target(false)
        .with_ansi(false)
        .with_writer(writer);
    tracing_subscriber::registry()
        .with(filter)
        .with(stdout)
        .with(file_layer)
        .init();
    Some(guard)
}

fn main() {
    // O leitor da chamada do Teams é este mesmo exe, num subprocesso (ver
    // teams_names.rs). Ele sai antes de tudo: não abre log, não migra pastas,
    // não sobe o Tauri nem a instância única.
    if let Some(code) = teams_names::run_reader_if_requested() {
        std::process::exit(code);
    }
    // Dados locais mudaram de pasta na 0.12.2: move antes de o log abrir.
    let migrated = paths::migrate_legacy_local();
    let _log_guard = init_logging();
    // Pânicos vão para o log (o exe não tem stderr): mensagem, local, thread e backtrace.
    isper_core::panics::install_hook(|text| tracing::error!("{text}"));
    if !migrated.is_empty() {
        tracing::info!(
            "dados locais movidos de %LOCALAPPDATA%\\ISPer para %LOCALAPPDATA%\\{}: {}",
            isper_models::APP_ID,
            migrated.join(", ")
        );
    }
    let missing_env = paths::missing_env_vars();
    if !missing_env.is_empty() {
        tracing::warn!(
            "variáveis de ambiente ausentes neste processo: {} — pastas resolvidas pela API do Windows",
            missing_env.join(", ")
        );
    }
    tracing::info!("ISPer {} iniciando", env!("CARGO_PKG_VERSION"));
    if let Some(profile) = paths::profile_dir() {
        tracing::warn!(
            pasta = %profile.display(),
            "perfil de dados de teste ({}): banco, configurações, atas e logs ficam nele",
            paths::PROFILE_ENV
        );
    }
    if let Err(e) = notify::ensure_registered() {
        tracing::warn!("não consegui registrar o ISPer para notificações: {e}");
    }

    tauri::Builder::default()
        // Instância única: um segundo clique no atalho não abre outro ISPer —
        // o pedido é encaminhado ao já aberto, que traz a janela principal
        // como ela estava (ou a abre no Início / na primeira configuração).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|a| a == AUTOSTART_FLAG) {
                return;
            }
            show_main(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_FLAG]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    let (is_meeting, is_mark, is_copilot, is_capture) = {
                        let st = app.state::<AppState>();
                        let is_meeting =
                            st.meeting_shortcut.lock_or_recover().as_ref() == Some(shortcut);
                        let is_mark = st.mark_shortcut.lock_or_recover().as_ref() == Some(shortcut);
                        let is_copilot =
                            st.copilot_shortcut.lock_or_recover().as_ref() == Some(shortcut);
                        let is_capture =
                            st.capture_shortcut.lock_or_recover().as_ref() == Some(shortcut);
                        (is_meeting, is_mark, is_copilot, is_capture)
                    };
                    if is_capture {
                        match event.state {
                            ShortcutState::Pressed => capture::on_pressed(app),
                            ShortcutState::Released => capture::on_released(app),
                        }
                        return;
                    }
                    if is_copilot {
                        if event.state == ShortcutState::Pressed {
                            toggle_copilot(app);
                        }
                        return;
                    }
                    if is_mark {
                        if event.state == ShortcutState::Pressed {
                            let _ = mark_moment(app);
                        }
                        return;
                    }
                    if is_meeting {
                        if event.state == ShortcutState::Pressed {
                            on_meeting_hotkey(app);
                        }
                        return;
                    }
                    match event.state {
                        ShortcutState::Pressed => on_pressed(app),
                        ShortcutState::Released => on_released(app),
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            phone_sync::phone_sync_status,
            phone_sync::phone_sync_set_enabled,
            phone_sync::phone_sync_set_relay,
            phone_sync::phone_sync_start_pairing,
            phone_sync::phone_sync_cancel_pairing,
            phone_sync::phone_sync_answer,
            phone_sync::phone_sync_forget,
            phone_sync::open_phone_folder,
            get_settings,
            apply_settings,
            set_llm_key,
            test_llm,
            test_typesafe,
            list_llm_models,
            models_status,
            download_model,
            delete_model,
            diarize_status,
            download_diarize_models,
            list_meetings,
            get_meeting,
            rename_meeting,
            delete_meeting,
            open_meeting_file,
            open_meetings_folder,
            list_dictations,
            delete_dictation,
            overlay_prefs,
            overlay_set_mode,
            overlay_hide,
            mark_moment_cmd,
            overlay_moved,
            list_input_devices,
            live_transcript,
            rename_speaker,
            remove_detected_speakers,
            voice_names::list_known_voices,
            voice_names::forget_voice,
            voice_names::clear_voice_library,
            meeting_export_folder,
            choose_meeting_export_folder,
            export_meeting,
            meeting_agent_markdown,
            copy_agent_markdown,
            open_logs_folder,
            diagnostics,
            export_diagnostics,
            backup_database,
            reimport_meetings,
            notify_test,
            home_status,
            toggle_meeting_cmd,
            open_library_window,
            take_pending_meeting,
            open_settings_window,
            open_home_window,
            today::open_today_window,
            capture::capture_state,
            capture::capture_save,
            capture::capture_discard,
            capture::capture_text,
            assistant_voice::assistant_listen,
            assistant_voice::assistant_listen_stop,
            connectors::opttime_status,
            connectors::opttime_set_token,
            connectors::opttime_clear_token,
            connectors::opttime_set_url,
            connectors::opttime_check,
            routines::routines_list,
            routines::routine_create,
            routines::routine_update,
            routines::routine_set_active,
            routines::routine_check,
            routines::opttime_day_suggestions,
            routines::opttime_day_apply,
            routines::routine_suggestion_accept,
            routines::routine_suggestion_decline,
            memory::memory_list,
            memory::memory_add,
            memory::memory_update,
            memory::memory_archive,
            memory::memory_restore,
            agenda::agenda_today,
            agenda::agenda_prep,
            agenda::open_link,
            assistant::assistant_ask,
            assistant::assistant_brief,
            assistant::assistant_confirm,
            assistant::assistant_reset,
            assistant::assistant_tools,
            assistant::assistant_set_permission,
            assistant::assistant_persona,
            assistant::assistant_set_persona,
            open_meeting_at,
            today::today_load,
            today::today_badge,
            today::task_add,
            today::task_add_text,
            today::task_parse,
            today::task_update,
            today::task_set_status,
            today::task_accept,
            today::task_undo,
            lists::list_create,
            lists::list_rename,
            lists::list_set_archived,
            lists::list_add,
            lists::list_keep,
            lists::spare_suggest,
            optimize_meeting,
            projects::projects_list,
            projects::project_create,
            projects::project_update,
            projects::project_set_archived,
            projects::opttime_projects,
            projects::projects_link,
            projects::meeting_project_get,
            projects::meeting_project_set,
            projects::projects_overview,
            projects::project_page,
            projects::open_projects_window,
            shell_ready,
            shell_view,
            shell_status,
            set_sidebar_collapsed,
            show_indicator_cmd,
            overlay_toggle_pin,
            check_update,
            install_update,
            open_download_page,
            set_show_home,
            ui::set_ui_theme,
            ui::set_ui_lang,
            ui::ui_prefs,
            undo::undo_delete,
            dismiss_call_prompt,
            record_call_cmd,
            live_insights_state,
            insights_now,
            embeddings_status,
            semantic_search,
            index_all,
            set_embeddings_key,
            test_embeddings,
            open_copilot_window,
            copilot_get_state,
            copilot_analyze_now,
            copilot_card_action,
            copilot_save_scratchpad,
            copilot_query,
            copilot_enrich_notes,
            copilot_set_always_on_top,
            copilot_dismiss_memory,
            onboarding::onboarding_state,
            onboarding::mic_test_start,
            onboarding::mic_test_stop,
            onboarding::onboarding_set_mic,
            onboarding::onboarding_set_shortcut,
            onboarding::onboarding_set_model,
            onboarding::onboarding_set_provider,
            onboarding::onboarding_finish,
            onboarding::open_onboarding_window,
            audio_import::import_pick_files,
            audio_import::import_audio_files,
            audio_import::import_status,
            audio_import::import_cancel,
            audio_import::open_import_folder
        ])
        .setup(|app| {
            let cfg = config::load();
            let overlay = app.get_webview_window("overlay").expect("janela overlay");
            app.manage(AppState {
                engine: Mutex::new(None),
                engine_status: Mutex::new(EngineStatus::Loading),
                audio: recorder::spawn(),
                phase: Mutex::new(Phase::Idle),
                config: Mutex::new(cfg.clone()),
                active_shortcut: Mutex::new(String::new()),
                meeting: Mutex::new(None),
                meeting_started: Mutex::new(None),
                pending_meeting: Mutex::new(None),
                meeting_item: Mutex::new(None),
                hint_item: Mutex::new(None),
                overlay_hwnd: overlay_hwnd(&overlay),
                dictation_shortcut: Mutex::new(None),
                meeting_shortcut: Mutex::new(None),
                active_meeting_shortcut: Mutex::new(String::new()),
                last_meeting_toggle: Mutex::new(None),
                mark_shortcut: Mutex::new(None),
                active_mark_shortcut: Mutex::new(String::new()),
                copilot_shortcut: Mutex::new(None),
                active_copilot_shortcut: Mutex::new(String::new()),
                capture_shortcut: Mutex::new(None),
                active_capture_shortcut: Mutex::new(String::new()),
                route: Mutex::new(AudioRoute::default()),
                capture_view: Mutex::new(capture::CaptureView::default()),
                moments: Mutex::new(Vec::new()),
                live: Mutex::new(Vec::new()),
                diarizing: Mutex::new(None),
                tray: Mutex::new(None),
                tray_icons: Mutex::new(None),
                update_available: Mutex::new(None),
                call: Mutex::new(CallState::default()),
                insights: Mutex::new(InsightsState::default()),
                copilot: Mutex::new(CopilotAppState::default()),
                indexing: Mutex::new(None),
                indicator_item: Mutex::new(None),
                imports: audio_import::ImportQueue::default(),
                phone: phone_sync::PhoneSync::default(),
            });
            // Fase 9.0: a fila de importação e a pasta vigiada.
            audio_import::spawn_worker(app.handle().clone());
            audio_import::spawn_watcher(app.handle().clone());
            // Fase 9.3: o que chegou do celular e não virou reunião volta
            // para a fila; a sincronia liga se estiver ligada.
            phone_sync::startup(app.handle());
            app.state::<AppState>()
                .audio
                .set_device(cfg.input_device.clone());
            app.state::<AppState>()
                .audio
                .set_pause(dictation_pause(&cfg));

            // Overlay: nunca focável; tamanho (mini/normal) e posição lembrados.
            overlay.set_focusable(false)?;
            if cfg.overlay_mini || cfg.overlay_captions {
                let (w, h) = overlay_size(&cfg);
                let _ = overlay.set_size(tauri::LogicalSize::new(w, h));
            }
            // A posição lembrada só vale se ainda cai num monitor ligado: um
            // monitor removido ou uma troca de resolução/escala deixaria o
            // indicador (não focável) fora da tela, sem volta.
            let win = overlay.outer_size()?;
            let monitors: Vec<MonitorRect> = overlay
                .available_monitors()?
                .iter()
                .map(MonitorRect::from)
                .collect();
            let remembered = cfg
                .overlay_pos
                .and_then(|pos| clamp_to_monitors(pos, (win.width, win.height), &monitors));
            if cfg.overlay_pos.is_some() && remembered.is_none() {
                tracing::info!(
                    "posição lembrada do indicador está fora dos monitores atuais — usando a padrão"
                );
            }
            match remembered {
                Some((x, y)) => overlay.set_position(tauri::PhysicalPosition::new(x, y))?,
                None => {
                    if let Some(monitor) = overlay.primary_monitor()? {
                        let mon_size = monitor.size();
                        let mon_pos = monitor.position();
                        let win = overlay.outer_size()?;
                        let x = mon_pos.x + (mon_size.width as i32 - win.width as i32) / 2;
                        let y = mon_pos.y + mon_size.height as i32 - win.height as i32 - 96;
                        overlay.set_position(tauri::PhysicalPosition::new(x, y))?;
                    }
                }
            }

            // Atalhos globais: os preferidos das configurações, senão os primeiros livres.
            let (_label, _meeting_label, _mark_label, _copilot_label) =
                register_shortcuts(app.handle(), &cfg);

            // Ícone na bandeja: clique esquerdo abre o Início; direito, o menu.
            // O menu mora em tray.rs: é remontado quando o idioma muda.
            let menu = build_menu(app.handle(), cfg.overlay_pinned)?;
            // Duas versões da marca: com o ponto apagado e com ele aceso, de gravação.
            let (base_icon, rec_icon) = brand_tray_icons();
            let tray = TrayIconBuilder::new()
                .icon(base_icon.clone())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip(tray_tooltip(app.handle(), false))
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "quit" => quit_app(app),
                    "home" => open_home(app),
                    "copilot" => open_copilot(app),
                    "meeting" => {
                        let _ = toggle_meeting(app);
                    }
                    "indicator" => {
                        toggle_indicator(app);
                    }
                    "library" => open_library(app),
                    "settings" => open_settings(app),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main(tray.app_handle());
                    }
                })
                .build(app)?;
            {
                let state = app.state::<AppState>();
                *state.tray.lock_or_recover() = Some(tray);
                *state.tray_icons.lock_or_recover() = Some((base_icon, rec_icon));
            }

            // Autostart ligado numa versão anterior não passava a flag — reaplica
            // o registro para que o próximo login também nasça quieto na bandeja.
            let autostarted = std::env::args().skip(1).any(|a| a == AUTOSTART_FLAG);
            if paths::manages_autostart() && app.autolaunch().is_enabled().unwrap_or(false) {
                let _ = app.autolaunch().enable();
            }

            // Primeira execução: a janela principal na configuração guiada;
            // depois, no Início — só no lançamento manual (e se o usuário não
            // o desligou). Vem ANTES do carregamento do modelo: sem modelo, é
            // uma dessas telas quem orienta o download — as Configurações só
            // abrem sozinhas se a janela não existir.
            // (No setup a criação direta é segura; fora dele, ver `navigate`.)
            let first_window = match onboarding::launch_window(&cfg, autostarted) {
                Some(view) => build_main(app.handle(), &Route::to(view)).map(drop),
                None => Ok(()),
            };
            if let Err(e) = first_window {
                tracing::error!("não consegui abrir a primeira janela: {e}");
            }

            // O modelo (~0,5 GB) carrega em background p/ não travar o startup.
            load_engine_in_background(app.handle().clone());

            // Versão nova? Só consulta (e só se o usuário deixou); instalar é um clique.
            schedule_background_checks(app.handle());

            // Retenção (LGPD): apaga o que passou do prazo escolhido — ao abrir e uma vez por dia.
            schedule_retention(app.handle());

            // Chamada do Teams em andamento? → "Gravar transcrição?" (ou grava sozinho).
            start_call_watcher(app.handle().clone());

            // Rotinas (Fase 10.2): o checklist do dia e o verificador do OptTime.
            routines::start(app.handle().clone());
            // Agenda (Fase 10.3): o aviso de preparo antes de cada reunião.
            agenda::start_prep_watch(app.handle().clone());

            // Indicador fixo: quem o deixou visível em repouso o encontra onde estava.
            if cfg.overlay_pinned {
                show_overlay(app.handle());
            }

            // Enquanto o indicador estiver visível, reafirma o topo a cada 1,5 s:
            // um SetWindowPos barato que devolve a prioridade sobre qualquer
            // janela "sempre no topo" ativada depois dele (Teams, players…).
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(Duration::from_millis(1500));
                        let visible = handle
                            .get_webview_window("overlay")
                            .and_then(|o| o.is_visible().ok())
                            .unwrap_or(false);
                        if visible {
                            assert_topmost(&handle);
                        }
                    }
                });
            }

            // Pipeline: toda gravação de ditado concluída chega aqui.
            let events = app.state::<AppState>().audio.events();
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                // O que o ditado em andamento já transcreveu enquanto a pessoa fala.
                let mut pieces = isper_core::dictation::Pieces::default();
                for event in events.iter() {
                    let result = match event {
                        RecorderEvent::Piece { start, audio } => {
                            let behind = !events.is_empty();
                            on_piece(&handle, &mut pieces, start, audio, behind);
                            continue;
                        }
                        RecorderEvent::Finished(result) => result,
                    };
                    // A gravação acabou: os trechos dela vão com ela, e só ela.
                    let spoken = std::mem::take(&mut pieces);
                    *handle.state::<AppState>().phase.lock_or_recover() = Phase::Processing;

                    // Quem pediu a gravação: o atalho de anotar vira cartões e
                    // o microfone do assistente vai para a caixa do Hoje; só o
                    // ditado é colado.
                    let route =
                        std::mem::take(&mut *handle.state::<AppState>().route.lock_or_recover());
                    let result = match route {
                        AudioRoute::Dictation => result,
                        AudioRoute::Capture => {
                            capture::process(&handle, result);
                            back_to_idle(&handle);
                            continue;
                        }
                        AudioRoute::Assistant { cancelled } => {
                            assistant_voice::process(&handle, result, cancelled);
                            back_to_idle(&handle);
                            continue;
                        }
                    };

                    let outcome = result
                        .map_err(anyhow::Error::from)
                        .and_then(|raw| dictate(&handle, raw, spoken));
                    match outcome {
                        Ok(Some(text)) => {
                            let _ =
                                handle.emit("isper-state", json!({"state": "done", "text": text}));
                        }
                        Ok(None) => {
                            let _ = handle.emit("isper-state", json!({"state": "discarded"}));
                        }
                        Err(e) => {
                            tracing::warn!("ditado falhou: {e}");
                            let _ = handle.emit_to(
                                "overlay",
                                "isper-state",
                                json!({"state": "error", "message": e.to_string()}),
                            );
                        }
                    }

                    std::thread::sleep(Duration::from_millis(1200));
                    {
                        let state = handle.state::<AppState>();
                        let mut phase = state.phase.lock_or_recover();
                        if matches!(*phase, Phase::Processing) {
                            *phase = Phase::Idle;
                        }
                    }
                    maybe_restore_overlay(&handle);
                }
            });

            // Encaminha o nível do microfone para o waveform da UI.
            let levels = app.state::<AppState>().audio.levels();
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                for level in levels.iter() {
                    // A janela principal só recebe enquanto o assistente ouve:
                    // ~100 leituras/s do ditado comum seriam ruído para o Hoje.
                    let to_assistant = handle
                        .state::<AppState>()
                        .route
                        .lock_or_recover()
                        .is_assistant();
                    if to_assistant {
                        let _ = handle.emit_to(MAIN, "isper-level", level);
                        continue;
                    }
                    let _ = handle.emit_to("overlay", "isper-level", level);
                    let _ = handle.emit_to(capture::LABEL, "isper-level", level);
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("erro ao iniciar o ISPer")
        .run(|_app, event| {
            // Exclusões com o "Desfazer" ainda aberto: o usuário pediu para
            // apagar — aplica antes de sair (sair pela bandeja, atualizar…).
            if let tauri::RunEvent::Exit = event {
                undo::flush_all();
            }
        });
}

/// Depois de uma gravação que não é ditado (captura, assistente): libera o
/// microfone para a próxima. Um novo toque pode já ter mudado a fase.
fn back_to_idle(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut phase = state.phase.lock_or_recover();
    if matches!(*phase, Phase::Processing) {
        *phase = Phase::Idle;
    }
}
