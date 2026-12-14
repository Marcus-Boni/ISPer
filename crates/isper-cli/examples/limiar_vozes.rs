//! Mede o limiar da biblioteca de vozes (ADR 0031): quão parecida fica a
//! MESMA voz em gravações de dias diferentes, e quão parecidas ficam vozes
//! DIFERENTES, com as impressões calculadas como o passe final calcula
//! ([`isper_diarize::group_prints`]) e comparadas como a sugestão compara
//! ([`isper_core::speaker_names::voices`]).
//!
//! Corpus: o LibriSpeech test-clean (OpenSLR 12, CC BY 4.0), fora do repo:
//! `<pasta>/<voz>/<capítulo>/*.flac`. Cada capítulo foi gravado num dia; até
//! [`PARTS`] trechos dele viram impressões. Tudo é medido limpo e passado
//! pelo Opus do ISPer a [`OPUS_BITRATE`], com 5, 10 e 20 s de fala.
//!
//! ```text
//! cargo run --release --no-default-features -p isper-cli --example limiar_vozes -- <LibriSpeech/test-clean>
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use isper_core::speaker_names::voices::{centroid, cosine};
use isper_diarize::SpeakerTurn;

/// Trechos por capítulo.
const PARTS: usize = 4;
/// Fala de cada trecho (o máximo que o passe final usa).
const PART_SECS: f32 = 20.0;
/// Taxa do Opus: baixa de propósito, perto de uma chamada ruim.
const OPUS_BITRATE: i32 = 16_000;
const RATE: f32 = 16_000.0;

struct Part {
    voice: usize,
    chapter: usize,
    audio: Vec<f32>,
}

fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or_else(|| anyhow::anyhow!("uso: limiar_vozes <LibriSpeech/test-clean>"))?,
    );
    let (_, embedding) = isper_diarize::model_paths_in(&isper_diarize::models_dir()?);
    let parts = load(&root)?;
    let voices = parts.iter().map(|p| p.voice).max().map_or(0, |v| v + 1);
    println!(
        "{} trechos de {voices} vozes ({} capítulos)",
        parts.len(),
        parts
            .iter()
            .map(|p| (p.voice, p.chapter))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    );
    let tmp = std::env::temp_dir().join(format!("limiar-vozes-{}", std::process::id()));
    std::fs::create_dir_all(&tmp)?;
    for opus in [false, true] {
        for secs in [5.0f32, 10.0, 20.0] {
            let prints = prints(&parts, secs, opus, &embedding, &tmp)?;
            let codec = if opus { "Opus 16 kbps" } else { "limpo" };
            println!(
                "\n=== {codec}, {secs:.0} s de fala ({} impressões)",
                prints.len()
            );
            verification(&parts, &prints);
            identification(&parts, &prints);
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

/// Os trechos: até [`PARTS`] por capítulo, cada um com [`PART_SECS`] de fala
/// emendada (o LibriSpeech já vem cortado em frases, sem silêncio longo).
fn load(root: &Path) -> anyhow::Result<Vec<Part>> {
    let mut out = Vec::new();
    for (voice, vdir) in sorted_dirs(root)?.into_iter().enumerate() {
        for (chapter, cdir) in sorted_dirs(&vdir)?.into_iter().enumerate() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&cdir)?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "flac"))
                .collect();
            files.sort();
            let mut audio = Vec::new();
            let mut made = 0;
            for f in files {
                audio.extend(isper_core::decode::decode_to_16k(&f, None, None)?.samples_16k);
                if audio.len() as f32 >= PART_SECS * RATE {
                    audio.truncate((PART_SECS * RATE) as usize);
                    out.push(Part {
                        voice,
                        chapter,
                        audio: std::mem::take(&mut audio),
                    });
                    made += 1;
                    if made == PARTS {
                        break;
                    }
                }
            }
        }
    }
    Ok(out)
}

fn sorted_dirs(dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut d: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    d.sort();
    Ok(d)
}

/// Uma impressão por trecho, com os primeiros `secs` de fala dele. Todos os
/// trechos vão num áudio só, separados por silêncio, um turno cada — o mesmo
/// caminho do passe final. Com `opus`, o áudio inteiro passa pelo codec antes.
fn prints(
    parts: &[Part],
    secs: f32,
    opus: bool,
    embedding: &Path,
    tmp: &Path,
) -> anyhow::Result<Vec<Option<Vec<f32>>>> {
    let gap = vec![0.0f32; (0.5 * RATE) as usize];
    let mut audio: Vec<f32> = Vec::new();
    let mut turns = Vec::new();
    for (i, p) in parts.iter().enumerate() {
        audio.extend_from_slice(&gap);
        let start = audio.len() as f32 / RATE;
        audio.extend_from_slice(&p.audio[..((secs * RATE) as usize).min(p.audio.len())]);
        turns.push(SpeakerTurn {
            start,
            end: audio.len() as f32 / RATE,
            speaker: i as u32,
        });
    }
    audio.extend_from_slice(&gap);
    if opus {
        let path = tmp.join(format!("t{secs}.opus"));
        let _ = std::fs::remove_file(&path);
        let mut w = isper_core::ogg_opus::OggOpusWriter::create(&path, 16_000, OPUS_BITRATE)?;
        let pcm: Vec<i16> = audio
            .iter()
            .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)
            .collect();
        w.write(&pcm)?;
        w.finish()?;
        audio = isper_core::decode::decode_to_16k(&path, None, None)?.samples_16k;
    }
    let got = isper_diarize::group_prints(embedding, &audio, &turns, 8)?;
    let mut out = vec![None; parts.len()];
    for g in got {
        out[g.speaker as usize] = Some(g.vector);
    }
    Ok(out)
}

/// Pares: a mesma voz em capítulos diferentes contra vozes diferentes.
fn verification(parts: &[Part], prints: &[Option<Vec<f32>>]) {
    let mut same = Vec::new();
    let mut diff = Vec::new();
    for i in 0..parts.len() {
        for j in i + 1..parts.len() {
            let (Some(a), Some(b)) = (&prints[i], &prints[j]) else {
                continue;
            };
            let s = cosine(a, b);
            if parts[i].voice != parts[j].voice {
                diff.push(s);
            } else if parts[i].chapter != parts[j].chapter {
                same.push(s);
            }
        }
    }
    same.sort_by(f32::total_cmp);
    diff.sort_by(f32::total_cmp);
    let q = |v: &[f32], p: f32| v[((v.len() - 1) as f32 * p).round() as usize];
    if same.is_empty() || diff.is_empty() {
        return;
    }
    println!(
        "mesma voz, outro dia ({} pares): mín {:.3} · p1 {:.3} · p5 {:.3} · mediana {:.3}",
        same.len(),
        same[0],
        q(&same, 0.01),
        q(&same, 0.05),
        q(&same, 0.5)
    );
    println!(
        "vozes diferentes ({} pares): mediana {:.3} · p99 {:.3} · p99,9 {:.3} · máx {:.3}",
        diff.len(),
        q(&diff, 0.5),
        q(&diff, 0.99),
        q(&diff, 0.999),
        diff[diff.len() - 1]
    );
    print!("limiar → perde (mesma voz abaixo) / aceita errado:");
    for t in [0.4f32, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7] {
        let lost = same.iter().filter(|s| **s < t).count() as f32 / same.len() as f32;
        let wrong = diff.iter().filter(|s| **s >= t).count();
        print!("  {t:.2}: {:.0}% / {wrong}", lost * 100.0);
    }
    println!();
}

/// Como a biblioteca: metade das vozes com mais de um capítulo é "conhecida"
/// (o centroide dos trechos do primeiro capítulo); os trechos dos outros
/// capítulos delas e todos os das vozes desconhecidas são reuniões novas.
fn identification(parts: &[Part], prints: &[Option<Vec<f32>>]) {
    let mut chapters: BTreeMap<usize, std::collections::BTreeSet<usize>> = BTreeMap::new();
    for p in parts {
        chapters.entry(p.voice).or_default().insert(p.chapter);
    }
    let multi: Vec<usize> = chapters
        .iter()
        .filter(|(_, c)| c.len() > 1)
        .map(|(v, _)| *v)
        .collect();
    let known: Vec<usize> = multi.iter().copied().step_by(2).collect();
    let library: Vec<(usize, Vec<f32>)> = known
        .iter()
        .filter_map(|v| {
            let first = *chapters[v].iter().next()?;
            let enrol: Vec<&Vec<f32>> = parts
                .iter()
                .zip(prints)
                .filter(|(p, _)| p.voice == *v && p.chapter == first)
                .filter_map(|(_, e)| e.as_ref())
                .collect();
            Some((*v, centroid(&enrol)?))
        })
        .collect();
    // (é uma voz conhecida, a mais parecida é a certa, melhor, segunda)
    let mut tests: Vec<(bool, bool, f32, f32)> = Vec::new();
    for (p, e) in parts.iter().zip(prints) {
        let Some(e) = e else { continue };
        let is_known = known.contains(&p.voice);
        if is_known && Some(&p.chapter) == chapters[&p.voice].iter().next() {
            continue; // trecho da matrícula
        }
        let mut s: Vec<(f32, usize)> = library.iter().map(|(v, c)| (cosine(e, c), *v)).collect();
        s.sort_by(|a, b| b.0.total_cmp(&a.0));
        tests.push((
            is_known,
            s[0].1 == p.voice,
            s[0].0,
            s.get(1).map_or(-1.0, |x| x.0),
        ));
    }
    let genuine = tests.iter().filter(|t| t.0).count();
    let strangers = tests.len() - genuine;
    println!(
        "biblioteca de {} vozes: {genuine} trechos de vozes conhecidas, {strangers} de desconhecidas",
        library.len()
    );
    println!("  limiar margem | certo   errado-conhecida  errado-desconhecida");
    for t in [0.5f32, 0.55, 0.6, 0.65, 0.7] {
        for m in [0.0f32, 0.05, 0.1, 0.15] {
            let pass = |x: &(bool, bool, f32, f32)| x.2 >= t && x.2 - x.3 >= m;
            let right = tests.iter().filter(|x| x.0 && x.1 && pass(x)).count();
            let wrong_known = tests.iter().filter(|x| x.0 && !x.1 && pass(x)).count();
            let wrong_stranger = tests.iter().filter(|x| !x.0 && pass(x)).count();
            println!(
                "  {t:.2}   {m:.2}   | {:>5.1}%  {wrong_known:>4}              {wrong_stranger:>4}",
                right as f32 * 100.0 / genuine.max(1) as f32
            );
        }
    }
}
