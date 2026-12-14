//! `isper-cli ditado`: o ditado em pedaços contra o de um passe só, sobre um
//! arquivo — quanto se espera entre soltar a tecla e ter o texto.
//!
//! Reproduz o app sem microfone: o áudio passa pelo mesmo cortador do
//! gravador ([`DictationCutter`]) em pacotes de 10 ms, e cada pedaço vai ao
//! Whisper assim que fecha, numa fila só (como a thread do pipeline). "Soltar
//! a tecla" é o fim do arquivo; a espera sai dos tempos reais de cada
//! inferência, sem tocar o áudio em tempo real.

use std::path::Path;
use std::time::Instant;

use anyhow::Context;
use isper_core::chunk::{ChunkOptions, DictationCutter};
use isper_core::dictation::Pieces;
use isper_core::metrics::{self, Normalization};
use isper_core::{RawAudio, WHISPER_SAMPLE_RATE, WhisperEngine};

pub fn run(
    engine: &WhisperEngine,
    path: &Path,
    lang: &str,
    reference: Option<&Path>,
    target_secs: Option<f32>,
) -> anyhow::Result<()> {
    let decoded = isper_core::decode::decode_to_16k(path, None, None)
        .with_context(|| format!("falha ao ler {}", path.display()))?;
    let rate = WHISPER_SAMPLE_RATE;
    let raw = RawAudio {
        samples: decoded.samples_16k,
        sample_rate: rate,
        channels: 1,
    };
    let secs = raw.duration_secs();
    let at = |s: usize| s as f32 / rate as f32;

    // No app o modelo fica carregado e já transcreveu antes: a primeira
    // inferência do processo (inicialização da GPU) não entra na conta.
    let t = Instant::now();
    engine.transcribe(&vec![0.0; rate as usize], lang, None)?;
    println!(
        "1ª inferência do processo: {:.2} s",
        t.elapsed().as_secs_f32()
    );
    let t = Instant::now();
    engine.transcribe(
        &raw.samples[..raw.samples.len().min(rate as usize * 2)],
        lang,
        None,
    )?;
    let short_call = t.elapsed().as_secs_f32();
    println!("chamada curta (2 s): {short_call:.2} s");

    let t = Instant::now();
    let whole = Pieces::default().finish(engine, raw.clone(), lang, None)?;
    let wait_whole = t.elapsed().as_secs_f32();

    let opts = ChunkOptions {
        target_secs: target_secs.unwrap_or(ChunkOptions::dictation().target_secs),
        ..ChunkOptions::dictation()
    };
    let mut cutter = DictationCutter::with_options(rate, 1, opts);
    let mut pieces = Pieces::default();
    // Quando a fila do Whisper fica livre, no relógio da gravação.
    let mut free_at = 0.0f32;
    let mut last_cost = 0.0f32;
    let packet = rate as usize / 100;
    let mut read = 0;
    while read < raw.samples.len() {
        read = (read + packet).min(raw.samples.len());
        while let Some(p) = cutter.poll(&raw.samples[..read]) {
            let before = pieces.text.len();
            let piece = RawAudio {
                samples: raw.samples[p.clone()].to_vec(),
                ..raw.clone()
            };
            let t = Instant::now();
            pieces.add(engine, piece, lang, None)?;
            last_cost = t.elapsed().as_secs_f32();
            free_at = free_at.max(at(read)) + last_cost;
            println!(
                "  pedaço {:>5.1}–{:>5.1} s (fechou em {:>5.1} s): {last_cost:.2} s  «{}»",
                at(p.start),
                at(p.end),
                at(read),
                pieces.text[before..].trim()
            );
        }
    }
    let ahead = pieces.covered;
    let t = Instant::now();
    let chunked = pieces.finish(engine, raw, lang, None)?;
    let tail_cost = t.elapsed().as_secs_f32();
    let wait_chunked = (free_at - secs).max(0.0) + tail_cost;

    println!();
    println!("áudio {secs:.1} s");
    println!("um passe só:  espera {wait_whole:.2} s depois de soltar");
    if ahead == 0 {
        println!("em pedaços:   nenhum corte — é o mesmo passe só");
    } else {
        println!(
            "em pedaços:   espera {wait_chunked:.2} s (cauda de {:.1} s: {tail_cost:.2} s; fila livre {:.2} s depois do fim)",
            secs - at(ahead),
            (free_at - secs).max(0.0)
        );
        // Soltar logo depois de um corte, com fala na cauda: o pedaço ainda
        // na fila mais uma chamada curta.
        println!("              pior caso ≈ {:.2} s", last_cost + short_call);
    }
    println!();
    println!("um passe só: {}", whole.text);
    println!("em pedaços:  {}", chunked.text);
    if let Some(r) = reference {
        let r =
            std::fs::read_to_string(r).with_context(|| format!("falha ao ler {}", r.display()))?;
        let n = Normalization::default();
        for (name, text) in [("um passe só", &whole.text), ("em pedaços", &chunked.text)] {
            let w = metrics::wer(&r, text, &n);
            println!(
                "WER {name}: {:.2}% ({} sub · {} del · {} ins em {} palavras)",
                w.rate * 100.0,
                w.substitutions,
                w.deletions,
                w.insertions,
                w.reference_len
            );
        }
    }
    Ok(())
}
