//! Ditado em pedaços: o que a pessoa já disse é transcrito enquanto ela
//! continua falando; ao soltar a tecla, só falta a cauda.
//!
//! O gravador corta nas pausas ([`crate::chunk::DictationCutter`]); cada
//! pedaço vai ao Whisper com o fim do texto anterior como contexto — como as
//! janelas do passe final da reunião ([`crate::context::window_prompt`]) — e
//! os textos se juntam na ordem. Dicionário e comandos de voz ficam com quem
//! chama, aplicados ao texto unido, como num ditado de um pedaço só.

use crate::chunk::{self, ChunkOptions};
use crate::context::window_prompt;
use crate::engine::{TranscribeRequest, WhisperEngine};
use crate::profile::DecodeConfig;
use crate::{RawAudio, Result};

/// Quanto do fim do texto anterior vai de contexto ao pedaço seguinte — o
/// mesmo das janelas do passe final.
pub const CARRY_CHARS: usize = 240;

/// O que já saiu de um ditado em andamento.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Pieces {
    /// Até onde a gravação (amostras intercaladas, na taxa do microfone) já
    /// foi transcrita.
    pub covered: usize,
    /// O texto bruto dos pedaços, unidos por [`join`].
    pub text: String,
    /// Inferência somada de todos os pedaços.
    pub infer_secs: f32,
    /// Pedaços que fecharam com o Whisper ainda ocupado: vão juntos com o
    /// próximo (ou com a cauda), numa chamada só.
    waiting: Option<RawAudio>,
}

impl Pieces {
    /// O prompt do próximo pedaço: o glossário mais o fim do que já saiu.
    pub fn prompt(&self, glossary: Option<&str>) -> Option<String> {
        window_prompt(glossary, &self.text, CARRY_CHARS)
    }

    /// Junta o texto de mais um pedaço, que cobre `samples` amostras da gravação.
    pub fn push(&mut self, samples: usize, text: &str, infer_secs: f32) {
        self.covered += samples;
        self.infer_secs += infer_secs;
        self.text = join(&self.text, text);
    }

    /// Um pedaço fechou no gravador; `start` é onde ele começa na gravação.
    /// Devolve o áudio a transcrever agora — ele e os que esperavam —, ou
    /// `None` se ele fica para depois (`behind`: o Whisper ainda tem fila) ou
    /// se veio fora de sequência (um pedaço anterior falhou e a conta
    /// recomeçou: o resto vai inteiro no fim, por [`Pieces::finish`]).
    pub fn ready(&mut self, start: usize, piece: RawAudio, behind: bool) -> Option<RawAudio> {
        let waiting = self.waiting.as_ref().map_or(0, |w| w.samples.len());
        if start != self.covered + waiting {
            return None;
        }
        match &mut self.waiting {
            Some(w) => w.samples.extend(piece.samples),
            None => self.waiting = Some(piece),
        }
        if behind { None } else { self.waiting.take() }
    }

    /// Transcreve um pedaço que acabou de fechar e o junta.
    pub fn add(
        &mut self,
        engine: &WhisperEngine,
        piece: RawAudio,
        lang: &str,
        glossary: Option<&str>,
    ) -> Result<()> {
        let covers = piece.samples.len();
        let (text, secs) = self.transcribe(engine, piece, lang, glossary)?;
        self.push(covers, &text, secs);
        Ok(())
    }

    /// Fecha o ditado com a gravação inteira (`raw`): transcreve o que veio
    /// depois do último pedaço transcrito (os que esperavam inclusive) — a
    /// não ser que seja só pausa — e junta. Sem pedaço nenhum, é o ditado de
    /// sempre: a gravação inteira num passe.
    pub fn finish(
        mut self,
        engine: &WhisperEngine,
        mut raw: RawAudio,
        lang: &str,
        glossary: Option<&str>,
    ) -> Result<Self> {
        let covered = self.covered.min(raw.samples.len());
        let only_pause = covered > 0
            && chunk::is_pause(
                &raw.samples[covered..],
                &raw.samples,
                raw.sample_rate,
                usize::from(raw.channels),
                &ChunkOptions::dictation(),
            );
        raw.samples.drain(..covered);
        self.waiting = None;
        if !only_pause && !raw.samples.is_empty() {
            self.add(engine, raw, lang, glossary)?;
        }
        Ok(self)
    }

    fn transcribe(
        &self,
        engine: &WhisperEngine,
        audio: RawAudio,
        lang: &str,
        glossary: Option<&str>,
    ) -> Result<(String, f32)> {
        let samples = audio.into_whisper_input()?;
        let prompt = self.prompt(glossary);
        let t = engine.transcribe_with(
            &samples,
            TranscribeRequest {
                lang,
                decode: &DecodeConfig::live(),
                prompt: prompt.as_deref(),
                // O eco descartado é só o do glossário, nunca a fala anterior.
                glossary,
            },
        )?;
        Ok((t.text, t.infer_secs))
    }
}

/// Une o texto de um pedaço ao que já saiu: um espaço entre os dois, nada
/// mais. Pedaço vazio (só ruído filtrado) não deixa espaço sobrando.
pub fn join(before: &str, next: &str) -> String {
    match (before.trim(), next.trim()) {
        ("", n) => n.to_string(),
        (b, "") => b.to_string(),
        (b, n) => format!("{b} {n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn juntar_poe_um_espaco_e_ignora_pedaco_vazio() {
        assert_eq!(join("", " Oi, Fernanda. "), "Oi, Fernanda.");
        assert_eq!(join("Oi, Fernanda.", "  "), "Oi, Fernanda.");
        assert_eq!(
            join("Confirmei a reunião.", "Mando a pauta hoje."),
            "Confirmei a reunião. Mando a pauta hoje."
        );
    }

    #[test]
    fn cada_pedaco_leva_o_fim_do_anterior_de_contexto() {
        let mut p = Pieces::default();
        // O primeiro pedaço é o ditado de sempre: só o glossário.
        assert_eq!(
            p.prompt(Some("ISPer, OptTime")).as_deref(),
            Some("ISPer, OptTime")
        );
        assert_eq!(p.prompt(None), None);

        p.push(48_000, "O módulo entrou em homologação na terça.", 0.4);
        assert_eq!(
            p.prompt(Some("ISPer")).as_deref(),
            Some("ISPer O módulo entrou em homologação na terça.")
        );
        p.push(32_000, "Falta a resposta do fornecedor.", 0.3);
        assert_eq!(p.covered, 80_000);
        assert!((p.infer_secs - 0.7).abs() < 1e-6);
        assert_eq!(
            p.text,
            "O módulo entrou em homologação na terça. Falta a resposta do fornecedor."
        );
        // O contexto é o FIM do texto, limitado — não o ditado inteiro.
        let longo = "palavra ".repeat(200);
        p.push(1, &longo, 0.0);
        let prompt = p.prompt(None).expect("prompt");
        assert!(prompt.chars().count() <= CARRY_CHARS);
    }

    fn audio(samples: usize) -> RawAudio {
        RawAudio {
            samples: vec![0.1; samples],
            sample_rate: 16_000,
            channels: 1,
        }
    }

    #[test]
    fn pedaco_em_sequencia_vai_ja_e_com_fila_espera_o_proximo() {
        let mut p = Pieces::default();
        let a = p.ready(0, audio(100), false).expect("primeiro pedaço");
        assert_eq!(a.samples.len(), 100);
        p.push(100, "um", 0.1);

        // Whisper com fila: o pedaço espera e sai junto com o seguinte.
        assert!(p.ready(100, audio(50), true).is_none());
        let juntos = p.ready(150, audio(30), false).expect("os dois juntos");
        assert_eq!(juntos.samples.len(), 80);
        p.push(80, "dois", 0.1);
        assert_eq!(p.covered, 180);
    }

    #[test]
    fn pedaco_fora_de_sequencia_e_ignorado() {
        // Um pedaço falhou e a conta recomeçou do zero: os seguintes não se
        // encaixam mais e ficam para o passe único do fim.
        let mut p = Pieces::default();
        assert!(p.ready(4_000, audio(100), false).is_none());
        assert!(p.ready(4_100, audio(100), true).is_none());
        assert_eq!(p, Pieces::default(), "nada ficou na fila");
        // Um pedaço repetido também não entra duas vezes.
        let mut p = Pieces::default();
        assert!(p.ready(0, audio(100), true).is_none());
        assert!(p.ready(0, audio(100), false).is_none());
        assert_eq!(
            p.ready(100, audio(10), false).map(|a| a.samples.len()),
            Some(110)
        );
    }

    proptest! {
        /// A mesma sequência de pedaços dá sempre o mesmo texto, e ele é a
        /// junção dos pedaços não vazios, na ordem, com um espaço entre eles.
        #[test]
        fn juntar_e_deterministico_e_preserva_a_ordem(
            pedacos in proptest::collection::vec("[ a-zà-ú.,]{0,24}", 0..8),
        ) {
            let montar = || {
                let mut p = Pieces::default();
                for (i, t) in pedacos.iter().enumerate() {
                    p.push(i + 1, t, 0.1);
                }
                p
            };
            let a = montar();
            prop_assert_eq!(&a, &montar());
            let esperado = pedacos
                .iter()
                .map(|t| t.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            prop_assert_eq!(a.text, esperado);
            prop_assert_eq!(a.covered, (1..=pedacos.len()).sum::<usize>());
        }
    }
}
