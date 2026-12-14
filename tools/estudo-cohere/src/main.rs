//! Estudo E0: transcreve um WAV com o Cohere Transcribe 2 (transcribe.cpp)
//! para comparar com o Whisper do ISPer no mesmo áudio.
//!
//! ```text
//! estudo-cohere <modelo.gguf> <audio.wav> <saida.txt> [--janelas final.windows.json] [--idioma pt]
//! ```
//!
//! Sem `--janelas`, o áudio vai inteiro e o próprio transcribe.cpp corta (o
//! fatiador por energia de referência do Cohere). Com `--janelas`, cada
//! janela que o `isper-cli bench` usou vira uma chamada, para os dois motores
//! ouvirem exatamente os mesmos trechos.
//!
//! A saída é o texto cru, uma janela por linha; `isper-cli score` normaliza.

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, bail};
use transcribe_cpp::{Model, RunOptions};

const TAXA: u32 = 16_000;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(modelo), Some(audio), Some(saida)) = (args.next(), args.next(), args.next()) else {
        bail!(
            "uso: estudo-cohere <modelo.gguf> <audio.wav> <saida.txt> [--janelas arquivo.json] [--idioma pt]"
        );
    };
    let (mut janelas, mut idioma) = (None::<PathBuf>, "pt".to_string());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--janelas" => janelas = args.next().map(PathBuf::from),
            "--idioma" => idioma = args.next().context("--idioma sem valor")?,
            outro => bail!("opção desconhecida: {outro}"),
        }
    }

    let pcm = ler_wav(&audio)?;
    let duracao = pcm.len() as f64 / f64::from(TAXA);
    let trechos: Vec<(usize, usize)> = match &janelas {
        Some(p) => {
            let lista: Vec<[f32; 2]> = serde_json::from_str(&std::fs::read_to_string(p)?)
                .with_context(|| format!("janelas inválidas em {}", p.display()))?;
            lista
                .iter()
                .map(|[a, b]| (amostra(*a, pcm.len()), amostra(*b, pcm.len())))
                .filter(|(a, b)| b > a)
                .collect()
        }
        None => vec![(0, pcm.len())],
    };

    let t0 = Instant::now();
    let model = Model::load(&modelo).with_context(|| format!("falha ao carregar {modelo}"))?;
    let mut sessao = model.session()?;
    let carga = t0.elapsed().as_secs_f64();

    let opcoes = RunOptions {
        language: Some(idioma),
        ..Default::default()
    };
    let t1 = Instant::now();
    let mut linhas = Vec::with_capacity(trechos.len());
    for (a, b) in &trechos {
        let r = sessao.run(&pcm[*a..*b], &opcoes)?;
        linhas.push(r.text.trim().to_string());
    }
    let asr = t1.elapsed().as_secs_f64();

    std::fs::write(&saida, linhas.join("\n") + "\n")?;
    eprintln!(
        "áudio {duracao:.1} s · {} trecho(s) · carga {carga:.1} s · transcrição {asr:.1} s · RTF {:.3}",
        trechos.len(),
        asr / duracao.max(1e-9)
    );
    Ok(())
}

/// WAV 16 kHz mono, inteiro de 16 bits ou float, como o `isper-cli` grava.
fn ler_wav(path: &str) -> anyhow::Result<Vec<f32>> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("falha ao abrir {path}"))?;
    let spec = r.spec();
    if spec.sample_rate != TAXA || spec.channels != 1 {
        bail!(
            "{path}: precisa ser 16 kHz mono (é {} Hz, {} canal(is)) — converta com `isper-cli encode` ou ffmpeg",
            spec.sample_rate,
            spec.channels
        );
    }
    Ok(match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let escala = f32::from(i16::MAX);
            r.samples::<i16>()
                .map(|s| s.map(|v| f32::from(v) / escala))
                .collect::<Result<_, _>>()?
        }
    })
}

fn amostra(secs: f32, total: usize) -> usize {
    ((f64::from(secs) * f64::from(TAXA)).round() as usize).min(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amostra_nunca_passa_do_fim() {
        assert_eq!(amostra(1.5, 100_000), 24_000);
        assert_eq!(amostra(99.0, 1_000), 1_000, "nunca além do fim");
    }
}
