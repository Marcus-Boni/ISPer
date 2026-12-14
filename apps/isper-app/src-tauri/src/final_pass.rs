//! Passe final da reunião: a transcrição oficial, feita depois que a reunião
//! acaba.
//!
//! Durante a reunião o ISPer transcreve em blocos para dar retorno na hora —
//! e paga por isso: decodificação rápida, sem contexto entre blocos, sem
//! falante. Quando a gravação encerra, o áudio inteiro dos dois canais está
//! em disco ([`isper_core::meeting::ChannelAudio`]), e aí vale a pena refazer
//! tudo com calma:
//!
//! ```text
//! canal "Eu"            canal "Participantes"
//!      │                        │
//!      └──── VAD → ASR ─────────┘
//!            (beam search, contexto, palavras com timestamp)
//!                 │              │
//!                 │         diarização
//!                 │              │
//!                 │      falante por palavra
//!                 └──────┬───────┘
//!                  falas em ordem
//!                        │
//!               substitui a transcrição
//! ```
//!
//! O que sai daqui é o que a Biblioteca, o `.md`, a busca e o resumo por IA
//! passam a usar: o resumo e os vetores feitos na hora, sobre o ao vivo, são
//! provisórios e são refeitos quando a transcrição final entra. Se qualquer
//! etapa falhar, a transcrição ao vivo continua no lugar: o passe final só
//! substitui quando termina inteiro.

use crate::prelude::*;
use isper_core::align::SpeakerTurn;
use isper_core::context::MeetingContext;
use isper_core::meeting;
use isper_core::meeting::MeetingResult;
use isper_core::pipeline::{self, Diarizer, DiarizerOutput, FinalConfig, FinalTranscript};
use isper_core::store::FinalPublish;

/// Uma fala pronta para o banco: falante, início, fim, texto.
pub(crate) type Row = (String, f32, f32, String);

/// Liga o `isper-diarize` ao pipeline do core (que não conhece o sherpa).
struct SherpaDiarizer {
    opts: isper_diarize::DiarizeOptions,
}

impl Diarizer for SherpaDiarizer {
    fn diarize(&self, samples_16k: &[f32]) -> Result<DiarizerOutput, String> {
        let out =
            isper_diarize::diarize_with(samples_16k, &self.opts).map_err(|e| e.to_string())?;
        Ok(DiarizerOutput {
            turns: out
                .turns
                .iter()
                .map(|t| SpeakerTurn {
                    start_secs: t.start,
                    end_secs: t.end,
                    speaker: t.speaker,
                })
                .collect(),
            stats: isper_core::metrics::DiarizeStats {
                raw_clusters: out.metrics.raw_clusters,
                raw_turns: out.metrics.raw_turns,
                speakers: out.metrics.speakers,
                turns: out.metrics.turns,
                absorbed_clusters: out.metrics.absorbed_clusters,
                merged_same_voice: out.metrics.merged_same_voice,
                median_turn_secs: out.metrics.median_turn_secs,
                very_short_turns: out.metrics.very_short_turns,
                warnings: Vec::new(),
            },
            warnings: out.warnings,
            prints: out
                .prints
                .into_iter()
                .map(|p| pipeline::SpeakerPrint {
                    speaker: p.speaker,
                    secs: p.secs,
                    vector: p.vector,
                })
                .collect(),
        })
    }
}

/// Opções do passe final montadas a partir da configuração do app.
struct Options {
    lang: String,
    context: MeetingContext,
    speakers: Option<u32>,
    diarize_threshold: Option<f32>,
    /// Nomes pela voz (ADR 0031): a diarização devolve as impressões.
    voice_names: bool,
}

fn options(app: &AppHandle, meeting_id: i64) -> Options {
    let cfg = app.state::<AppState>().config.lock_or_recover().clone();
    Options {
        lang: cfg.lang.clone(),
        context: crate::agenda::final_context(&cfg.dictionary, meeting_id),
        speakers: (cfg.meeting_speakers > 0).then_some(cfg.meeting_speakers),
        diarize_threshold: (cfg.diarize_threshold > 0.0).then_some(cfg.diarize_threshold),
        voice_names: cfg.voice_names,
    }
}

/// Roda o passe final numa thread e, ao terminar, substitui a transcrição da
/// reunião no banco, regrava o Markdown e refaz sobre ela o resumo e a busca
/// ([`refresh_derived`]). Avisa as janelas nas duas pontas.
///
/// `app_title` é o título que o app deu à reunião — o padrão, com a data, ou
/// o do resumo provisório. Só ele pode dar lugar ao título do resumo final;
/// `None` (o assunto da agenda) não é trocado.
pub(crate) fn run_in_background(
    app: AppHandle,
    meeting_id: i64,
    result: MeetingResult,
    app_title: Option<String>,
    names: Option<crate::teams_names::FinalNames>,
) {
    {
        let state = app.state::<AppState>();
        *state.diarizing.lock_or_recover() = Some(meeting_id);
    }
    notify_status(&app);
    let _ = app.emit("isper-state", json!({"state": "meeting-final"}));

    std::thread::spawn(move || {
        let started = Instant::now();
        let published = match run(&app, meeting_id, &result, names) {
            Ok(Outcome::Published(n)) => {
                tracing::info!(
                    meeting_id,
                    falas = n,
                    secs = started.elapsed().as_secs_f32(),
                    "transcrição final publicada"
                );
                true
            }
            Ok(Outcome::Disabled) => {
                tracing::info!(meeting_id, "passe final desligado na configuração");
                false
            }
            Ok(Outcome::Superseded) => {
                tracing::info!(
                    meeting_id,
                    "um falante foi renomeado durante o passe final — a transcrição salva, com a edição, ficou"
                );
                false
            }
            Ok(Outcome::Missing) => {
                tracing::info!(meeting_id, "a reunião foi excluída durante o passe final");
                false
            }
            Err(e) => {
                tracing::warn!(
                    meeting_id,
                    "passe final falhou ({e}) — a transcrição ao vivo foi mantida"
                );
                false
            }
        };
        {
            let state = app.state::<AppState>();
            let mut d = state.diarizing.lock_or_recover();
            if *d == Some(meeting_id) {
                *d = None;
            }
        }
        notify_status(&app);
        let _ = app.emit("isper-state", json!({"state": "meeting-done"}));

        // O Whisper já está livre (uma importação na fila pode seguir); daqui
        // em diante é só rede. Sem evento para o indicador: ele já disse
        // "pronto" e pode estar mostrando outra reunião.
        if published {
            refresh_derived(&app, meeting_id, app_title.as_deref());
            notify_status(&app);
        }
    });
}

/// A transcrição oficial mudou: o que tinha sido feito sobre a do ao vivo é
/// refeito sobre ela.
///
/// - **Resumo e título por IA**, se houver provedor: o resumo final
///   substitui o provisório, com as decisões validadas e sem as notas
///   ([`summary_input`]); o título só muda se o usuário não tiver renomeado a
///   reunião nesse meio-tempo. Se a IA falhar, o provisório fica.
/// - **Busca semântica**: `replace_segments` já descartou os vetores do ao
///   vivo; a reunião é indexada de novo, agora com o resumo final.
fn refresh_derived(app: &AppHandle, meeting_id: i64, app_title: Option<&str>) {
    // Excluída há instantes (janela do Desfazer aberta): não vale mandar o
    // texto para a IA de uma reunião que está saindo.
    if crate::undo::hidden_meetings().contains(&meeting_id) {
        return;
    }
    let store = match open_store() {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!(meeting_id, "resumo e busca ficaram os do ao vivo: {e}");
            return;
        }
    };
    match store.get_meeting(meeting_id) {
        Ok(Some(detail)) => {
            let text = summary_input(&detail);
            let title = summarize_saved(&store, meeting_id, &text, app_title, || {
                tracing::info!(meeting_id, "refazendo o resumo sobre a transcrição final");
            });
            // O título novo da IA pode dizer o projeto que o provisório não dizia.
            if let Some(t) = title {
                crate::projects::suggest_from_title(app, meeting_id, &t);
            }
        }
        // Excluída enquanto o passe final rodava.
        Ok(None) => return,
        Err(e) => tracing::warn!(meeting_id, "resumo ficou o do ao vivo: {e}"),
    }
    index_meeting_background(app, meeting_id);
}

/// O motor Whisper carregado, ou um erro que diz por quê.
pub(crate) fn loaded_engine(app: &AppHandle) -> anyhow::Result<Arc<isper_core::WhisperEngine>> {
    app.state::<AppState>()
        .engine
        .lock_or_recover()
        .clone()
        .ok_or_else(|| anyhow::anyhow!("o modelo Whisper não está carregado"))
}

/// O modelo de VAD (0,9 MB), baixado na primeira vez que for preciso.
pub(crate) fn vad_model() -> anyhow::Result<PathBuf> {
    let path = isper_models::vad_path()?;
    if !path.exists() {
        tracing::info!(
            "baixando o modelo de VAD ({} MB)",
            isper_models::VAD_APPROX_MB
        );
        isper_models::download_vad(&mut |_, _| {})?;
    }
    Ok(path)
}

/// Transcreve uma trilha onde várias pessoas falam — o canal dos
/// participantes de uma reunião, ou uma gravação importada (Fase 9.0) —
/// com o passe final e diarização, se os modelos existirem. Cada fala sai
/// como "Participante N", ou "Participantes" quando o agrupamento é
/// implausível.
///
/// `meeting_id` só entra no log (0 numa gravação importada, que ainda não tem
/// id); `progress` e `cancel` vão direto para o [`pipeline::run_cancellable`].
pub(crate) fn transcribe_mixed(
    app: &AppHandle,
    engine: &isper_core::WhisperEngine,
    vad_model: &Path,
    samples: &[f32],
    meeting_id: i64,
    progress: Option<pipeline::Progress<'_>>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> anyhow::Result<Vec<Row>> {
    Ok(transcribe_mixed_with_voices(
        app, engine, vad_model, samples, meeting_id, progress, cancel,
    )?
    .0)
}

/// Como [`transcribe_mixed`], com a impressão de voz de cada "Participante N"
/// quando a opção de nomes pela voz está ligada (ADR 0031).
fn transcribe_mixed_with_voices(
    app: &AppHandle,
    engine: &isper_core::WhisperEngine,
    vad_model: &Path,
    samples: &[f32],
    meeting_id: i64,
    progress: Option<pipeline::Progress<'_>>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> anyhow::Result<(Vec<Row>, Vec<isper_core::store::MeetingVoice>)> {
    let opts = options(app, meeting_id);
    let diarizer = isper_diarize::models_installed().then(|| SherpaDiarizer {
        opts: isper_diarize::DiarizeOptions {
            num_speakers: opts.speakers,
            threshold: opts
                .diarize_threshold
                .unwrap_or(isper_diarize::DEFAULT_THRESHOLD),
            keep_prints: opts.voice_names,
            ..isper_diarize::DiarizeOptions::default()
        },
    });
    let cfg = FinalConfig {
        name: "participantes".into(),
        lang: opts.lang.clone(),
        ..FinalConfig::meeting_final(vad_model.to_path_buf())
    };
    let out = pipeline::run_cancellable(
        engine,
        samples,
        &cfg,
        &opts.context,
        diarizer.as_ref().map(|d| d as &dyn Diarizer),
        progress,
        cancel,
    )?;
    log_report(meeting_id, "participantes", &out);
    // Agrupamento implausível: publicamos o texto, não os falantes. A regra
    // mora no núcleo (`speaker_rows`), a mesma do celular.
    if out
        .report
        .diarization
        .as_ref()
        .is_some_and(|d| !d.warnings.is_empty())
    {
        tracing::warn!(
            meeting_id,
            "diarização implausível — as falas ficam como \"Participantes\""
        );
    }
    Ok((out.speaker_rows(), out.voice_prints()))
}

/// Como terminou um passe final que não falhou.
enum Outcome {
    /// Desligado na configuração.
    Disabled,
    /// Publicado; quantas falas.
    Published(usize),
    /// Alguém editou os falantes durante o passe: ficou a transcrição salva.
    Superseded,
    /// A reunião foi excluída durante o passe.
    Missing,
}

fn run(
    app: &AppHandle,
    meeting_id: i64,
    result: &MeetingResult,
    names: Option<crate::teams_names::FinalNames>,
) -> anyhow::Result<Outcome> {
    let opts = options(app, meeting_id);
    if !app.state::<AppState>().config.lock_or_recover().final_pass {
        return Ok(Outcome::Disabled);
    }
    let engine = loaded_engine(app)?;
    // O modelo de VAD tem 0,9 MB e é baixado na primeira reunião.
    let vad_model = vad_model()?;

    let mut rows: Vec<Row> = Vec::new();

    // Canal dos participantes: com diarização, se os modelos existirem.
    let mut prints = Vec::new();
    let others = result.others_audio_f32()?;
    if !others.is_empty() {
        let (others_rows, others_prints) = transcribe_mixed_with_voices(
            app, &engine, &vad_model, &others, meeting_id, None, None,
        )?;
        rows.extend(others_rows);
        prints = others_prints;
    }

    // Canal do microfone: quem falou já se sabe, então nada de diarizar.
    let me = result.me_audio_f32()?;
    if !me.is_empty() {
        let cfg = FinalConfig {
            name: "eu".into(),
            lang: opts.lang.clone(),
            ..FinalConfig::meeting_final(vad_model)
        };
        let out = pipeline::run(&engine, &me, &cfg, &opts.context, None, None)?;
        log_report(meeting_id, "eu", &out);
        let eu = meeting::Speaker::Me.label();
        rows.extend(
            out.utterances
                .iter()
                .map(|u| (eu.clone(), u.start_secs, u.end_secs, u.text.clone())),
        );
    }

    anyhow::ensure!(
        !rows.is_empty(),
        "o passe final não produziu nenhuma fala (áudio sem voz?)"
    );
    rows.sort_by(|a, b| a.1.total_cmp(&b.1));

    // Nomes da chamada do Teams (ADR 0027): cruzados com as falas finais,
    // na ordem delas. Com a opção ligada nesta gravação, a publicação também
    // confere a revisão das edições — mesmo que nenhum nome tenha saído.
    let (detected, expected_rev) = match &names {
        Some(n) => (
            crate::teams_names::names_for_rows(app, meeting_id, &rows, &n.evidence),
            Some(n.expected_rev),
        ),
        None => (Vec::new(), None),
    };
    let store = open_store()?;
    // Nomes pela voz (ADR 0031): só com a opção ligada nesta gravação nada
    // de voz é guardado.
    let voices = opts
        .voice_names
        .then(|| crate::voice_names::prepare(&store, meeting_id, &rows, &detected, prints));
    let voices_final = voices.as_ref().map(|v| v.as_final());
    match store.publish_final_segments(
        meeting_id,
        &rows,
        &detected,
        expected_rev,
        voices_final.as_ref(),
    )? {
        FinalPublish::Published(n) => {
            rewrite_markdown(&store, meeting_id);
            Ok(Outcome::Published(n))
        }
        FinalPublish::Superseded => Ok(Outcome::Superseded),
        FinalPublish::Missing => Ok(Outcome::Missing),
    }
}

fn log_report(meeting_id: i64, canal: &str, out: &FinalTranscript) {
    let r = &out.report;
    tracing::info!(
        meeting_id,
        canal,
        audio_secs = r.audio_secs,
        rtf = r.realtime_factor,
        vad_secs = r.timings.vad_secs,
        asr_secs = r.timings.asr_secs,
        diarize_secs = r.timings.diarize_secs,
        janelas = r.vad.windows,
        fala_secs = r.vad.speech_secs,
        silencio_secs = r.vad.discarded_silence_secs,
        segmentos = r.asr.segments,
        palavras = r.asr.words,
        logprob = r.asr.avg_logprob,
        falantes = r.speakers.speakers,
        trocas = r.speakers.switches,
        "passe final do canal"
    );
    if let Some(d) = &r.diarization {
        tracing::info!(
            meeting_id,
            canal,
            grupos_brutos = d.raw_clusters,
            falantes = d.speakers,
            absorvidos = d.absorbed_clusters,
            mesma_voz = d.merged_same_voice,
            turnos = d.turns,
            turnos_curtos = d.very_short_turns,
            "diarização do canal"
        );
        for w in &d.warnings {
            tracing::warn!(meeting_id, canal, "diarização: {w}");
        }
    }
}
