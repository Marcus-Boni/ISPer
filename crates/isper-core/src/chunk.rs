//! Onde cortar o áudio ao vivo — sem partir palavra.
//!
//! A transcrição AO VIVO não pode esperar o fim da reunião para rodar um VAD
//! sobre o arquivo inteiro (é o que faz [`crate::vad`], no passe final). Ela
//! precisa decidir, com o buffer na mão, se já dá para mandar um pedaço ao
//! Whisper.
//!
//! O jeito antigo era: ao chegar a 20 s, corte na janela de 100 ms de MENOR
//! energia dentro do último 1,5 s. O problema é que "menor energia" existe
//! sempre — inclusive no meio de uma palavra, na oclusão de um /t/ ou /p/.
//! Numa fala corrida, o corte caía dentro de "manual", o bloco seguinte
//! começava em "nual" e o modelo, sem contexto, escrevia "anual".
//!
//! Aqui o corte só vale se o ponto for silêncio DE VERDADE: energia bem
//! abaixo da do próprio bloco (critério relativo, porque o volume do loopback
//! varia) e abaixo de um piso absoluto. Sem silêncio à vista, o buffer
//! continua enchendo até um teto — e só aí cortamos onde for menos ruim,
//! avisando que foi um corte forçado.

use serde::{Deserialize, Serialize};

/// Regras do corte ao vivo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkOptions {
    /// A partir daqui já procuramos um lugar para cortar.
    pub target_secs: f32,
    /// Teto: chegando aqui, corta mesmo sem silêncio (latência tem limite).
    pub max_secs: f32,
    /// Quanto do fim do buffer entra na busca pelo silêncio.
    pub search_secs: f32,
    /// Tamanho da janela de energia, em milissegundos.
    pub window_ms: u32,
    /// O ponto candidato precisa ter RMS menor que esta fração do RMS do
    /// bloco todo. 0,15 = quinze por cento do volume médio.
    pub silence_ratio: f32,
    /// …e também abaixo deste piso absoluto, para o critério relativo não
    /// achar "silêncio" dentro de um bloco que é todo alto.
    pub silence_floor: f32,
}

impl Default for ChunkOptions {
    fn default() -> Self {
        Self {
            target_secs: 20.0,
            max_secs: 32.0,
            search_secs: 4.0,
            window_ms: 100,
            silence_ratio: 0.15,
            silence_floor: 0.02,
        }
    }
}

impl ChunkOptions {
    /// Perfil das legendas ao vivo: blocos curtos. O atraso de uma legenda é o
    /// tamanho do bloco mais a inferência, então 20 s de alvo eram 20 s de
    /// espera. O passe final refaz tudo com o VAD sobre o arquivo inteiro —
    /// o corte curto não custa qualidade na ata, só no ao vivo, onde chegar
    /// cedo vale mais.
    pub fn live() -> Self {
        Self {
            target_secs: 5.0,
            max_secs: 10.0,
            search_secs: 2.5,
            ..Self::default()
        }
    }

    /// Perfil de folga, usado quando o worker está atrasado: cada inferência
    /// tem um custo fixo, então blocos maiores custam menos por segundo de
    /// áudio e a fila volta a esvaziar.
    pub fn relaxed() -> Self {
        Self::default()
    }

    /// Perfil do ditado em pedaços ([`DictationCutter`]). Diferente do ao
    /// vivo, aqui o corte é definitivo (não há passe final que refaça), então:
    ///
    /// - só corta numa pausa de verdade — a janela de 300 ms é maior que a
    ///   oclusão de um /t/ ou /p/ (até ~150 ms), e o corte cai no meio dela;
    /// - nunca força: sem pausa, o pedaço segue até a pessoa soltar a tecla,
    ///   como era antes (`max_secs` fica fora de alcance);
    /// - alvo de 10 s: cada chamada ao Whisper tem um custo fixo (~0,5 s na
    ///   GPU), então o ditado curto segue inteiro, num passe só, como sempre.
    ///   Medido com `isper-cli ditado`: com 8 s os cortes já caíam no meio da
    ///   frase; com 15 s o pedaço ainda na fila ao soltar custava ~1,7 s.
    pub fn dictation() -> Self {
        Self {
            target_secs: 10.0,
            max_secs: f32::MAX,
            search_secs: 2.0,
            window_ms: 300,
            ..Self::default()
        }
    }
}

/// Por que o corte aconteceu naquele ponto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutReason {
    /// Achamos silêncio de verdade: ninguém foi cortado no meio.
    Silence,
    /// Estourou o teto sem silêncio à vista — cortamos no ponto mais quieto
    /// que havia. É o único caso em que uma palavra pode ser partida, e ele
    /// é contado nas métricas.
    Forced,
}

/// Onde cortar (índice em AMOSTRAS INTERCALADAS, múltiplo de `channels`) e
/// por quê. `None` = ainda não é hora.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// Índice do corte, em amostras intercaladas (múltiplo de `channels`).
    pub at: usize,
    /// Por que o corte aconteceu ali.
    pub reason: CutReason,
}

/// Decide se o buffer já deve ser cortado, e onde.
pub fn plan_cut(
    buf: &[f32],
    sample_rate: u32,
    channels: usize,
    opts: &ChunkOptions,
) -> Option<Cut> {
    let ch = channels.max(1);
    let frames = buf.len() / ch;
    if frames == 0 || sample_rate == 0 {
        return None;
    }
    let secs = frames as f32 / sample_rate as f32;
    if secs < opts.target_secs {
        return None;
    }
    let win = ((sample_rate as f32 * opts.window_ms as f32 / 1000.0) as usize).max(1);
    let search = ((sample_rate as f32 * opts.search_secs) as usize).min(frames);
    if search < win * 2 {
        // Buffer curto demais para procurar: só o teto manda.
        return (secs >= opts.max_secs).then_some(Cut {
            at: buf.len(),
            reason: CutReason::Forced,
        });
    }

    let overall = rms(buf);
    let limite = (overall * opts.silence_ratio).min(opts.silence_floor);
    let start = frames - search;
    let mut best_frame = frames;
    let mut best_rms = f32::MAX;
    let mut f = start;
    while f + win <= frames {
        let r = rms_frames(buf, ch, f, win);
        if r < best_rms {
            best_rms = r;
            best_frame = f + win / 2;
        }
        f += win / 2; // passos de meia janela
    }

    if best_rms <= limite {
        return Some(Cut {
            at: best_frame * ch,
            reason: CutReason::Silence,
        });
    }
    // Sem silêncio: só corta se o teto obrigar, e no ponto mais quieto.
    (secs >= opts.max_secs).then_some(Cut {
        at: best_frame * ch,
        reason: CutReason::Forced,
    })
}

/// De quanto em quanto áudio o ditado reavalia o corte (em amostras, não no
/// relógio: o mesmo áudio dá sempre os mesmos cortes, venha em pacotes do
/// tamanho que vier).
const DICTATION_CHECK_SECS: f32 = 0.4;

/// Corta o ditado em pedaços enquanto a pessoa ainda fala, só em pausas de
/// verdade ([`ChunkOptions::dictation`]). Recebe o buffer da gravação inteira
/// (amostras intercaladas, na taxa do microfone) e diz quando o próximo
/// pedaço fechou.
#[derive(Debug, Clone)]
pub struct DictationCutter {
    opts: ChunkOptions,
    rate: u32,
    channels: usize,
    /// Onde começa o pedaço aberto.
    start: usize,
    /// Próximo ponto do buffer em que o corte é reavaliado.
    next_check: usize,
    step: usize,
}

impl DictationCutter {
    /// Cortador com o perfil do ditado.
    pub fn new(sample_rate: u32, channels: u16) -> Self {
        Self::with_options(sample_rate, channels, ChunkOptions::dictation())
    }

    /// Cortador com outras regras (o laboratório compara alvos).
    pub fn with_options(sample_rate: u32, channels: u16, opts: ChunkOptions) -> Self {
        let channels = usize::from(channels.max(1));
        let step = ((sample_rate as f32 * DICTATION_CHECK_SECS) as usize).max(1) * channels;
        Self {
            opts,
            rate: sample_rate,
            channels,
            start: 0,
            next_check: step,
            step,
        }
    }

    /// Onde termina o último pedaço cortado (amostras intercaladas).
    pub fn cut_so_far(&self) -> usize {
        self.start
    }

    /// `buf` é a gravação desde o começo. Devolve o próximo pedaço fechado,
    /// se já houver um; chame de novo até dar `None` (um pacote grande pode
    /// fechar mais de um).
    pub fn poll(&mut self, buf: &[f32]) -> Option<std::ops::Range<usize>> {
        while self.next_check <= buf.len() {
            let upto = self.next_check;
            self.next_check += self.step;
            let Some(Cut {
                at,
                reason: CutReason::Silence,
            }) = plan_cut(&buf[self.start..upto], self.rate, self.channels, &self.opts)
            else {
                continue; // sem pausa (um corte forçado não vale no ditado)
            };
            let piece = self.start..self.start + at;
            self.start = piece.end;
            return Some(piece);
        }
        None
    }
}

/// `tail` é só pausa — nenhuma janela dele passa do limite que o corte usa
/// para chamar uma janela de silêncio, medido contra a gravação inteira
/// (`whole`)? É o fim do ditado depois do último pedaço: transcrever silêncio
/// sozinho é pedir ao Whisper que invente ("Obrigado.").
pub fn is_pause(
    tail: &[f32],
    whole: &[f32],
    sample_rate: u32,
    channels: usize,
    opts: &ChunkOptions,
) -> bool {
    let ch = channels.max(1);
    let frames = tail.len() / ch;
    let limite = (rms(whole) * opts.silence_ratio).min(opts.silence_floor);
    let win = ((sample_rate as f32 * opts.window_ms as f32 / 1000.0) as usize).max(1);
    if frames < win {
        return rms(tail) <= limite;
    }
    let mut f = 0;
    while f + win <= frames {
        if rms_frames(tail, ch, f, win) > limite {
            return false;
        }
        f += (win / 2).max(1);
    }
    // O pedaço final que sobra depois da última janela inteira também conta.
    rms_frames(tail, ch, frames - win, win) <= limite
}

/// RMS de `win` frames a partir de `from`, misturando os canais.
fn rms_frames(buf: &[f32], ch: usize, from: usize, win: usize) -> f32 {
    let mut e = 0.0f32;
    for fr in from..from + win {
        let mut s = 0.0f32;
        for c in 0..ch {
            s += buf[fr * ch + c];
        }
        let m = s / ch as f32;
        e += m * m;
    }
    (e / win as f32).sqrt()
}

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    (buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 16_000;

    /// Fala sintética: senoide de 200 Hz com a amplitude pedida.
    fn fala(secs: f32, amp: f32) -> Vec<f32> {
        let n = (SR as f32 * secs) as usize;
        (0..n)
            .map(|i| (i as f32 * 200.0 * std::f32::consts::TAU / SR as f32).sin() * amp)
            .collect()
    }

    fn silencio(secs: f32) -> Vec<f32> {
        vec![0.0; (SR as f32 * secs) as usize]
    }

    #[test]
    fn nao_corta_antes_do_alvo() {
        let buf = fala(10.0, 0.3);
        assert_eq!(plan_cut(&buf, SR, 1, &ChunkOptions::default()), None);
    }

    #[test]
    fn corta_no_silencio_quando_existe_um() {
        // 21 s de fala, 0,5 s de silêncio, mais 1 s de fala.
        let mut buf = fala(21.0, 0.3);
        buf.extend(silencio(0.5));
        buf.extend(fala(1.0, 0.3));
        let cut = plan_cut(&buf, SR, 1, &ChunkOptions::default()).expect("deveria cortar");
        assert_eq!(cut.reason, CutReason::Silence);
        let at_secs = cut.at as f32 / SR as f32;
        assert!(
            (21.0..=21.5).contains(&at_secs),
            "cortou em {at_secs:.2}s, fora do silêncio"
        );
    }

    #[test]
    fn fala_corrida_nao_e_cortada_no_alvo() {
        // É o caso do "ma|nual": 25 s sem uma única pausa. Antes, o corte
        // saía assim mesmo; agora o buffer continua até o teto.
        let buf = fala(25.0, 0.3);
        assert_eq!(
            plan_cut(&buf, SR, 1, &ChunkOptions::default()),
            None,
            "não havia silêncio — não devia cortar"
        );
    }

    #[test]
    fn teto_forca_o_corte_e_avisa() {
        let buf = fala(35.0, 0.3);
        let cut = plan_cut(&buf, SR, 1, &ChunkOptions::default()).expect("teto");
        assert_eq!(cut.reason, CutReason::Forced);
        assert!(cut.at > 0 && cut.at <= buf.len());
    }

    #[test]
    fn corte_cai_em_fronteira_de_frame_no_stereo() {
        let mono = {
            let mut b = fala(21.0, 0.3);
            b.extend(silencio(0.5));
            b.extend(fala(1.0, 0.3));
            b
        };
        // Intercala o mesmo sinal nos dois canais.
        let stereo: Vec<f32> = mono.iter().flat_map(|s| [*s, *s]).collect();
        let cut = plan_cut(&stereo, SR, 2, &ChunkOptions::default()).expect("deveria cortar");
        assert_eq!(cut.at % 2, 0, "corte no meio de um frame");
        assert!(cut.at <= stereo.len());
        let at_secs = cut.at as f32 / 2.0 / SR as f32;
        assert!((21.0..=21.5).contains(&at_secs), "{at_secs:.2}s");
    }

    #[test]
    fn bloco_alto_nao_inventa_silencio_pelo_criterio_relativo() {
        // Sinal forte o tempo todo com um "vale" que é 10% do volume: o
        // critério relativo aceitaria, o piso absoluto não — e é aí que
        // palavra era partida.
        let mut buf = fala(21.0, 0.8);
        buf.extend(fala(0.3, 0.08)); // vale a 10% de 0,8
        buf.extend(fala(1.0, 0.8));
        let cut = plan_cut(&buf, SR, 1, &ChunkOptions::default());
        assert_eq!(cut, None, "0,08 de amplitude ainda é fala");
    }

    #[test]
    fn buffer_vazio_ou_taxa_zero_nao_quebram() {
        assert_eq!(plan_cut(&[], SR, 1, &ChunkOptions::default()), None);
        assert_eq!(
            plan_cut(&fala(30.0, 0.3), 0, 1, &ChunkOptions::default()),
            None
        );
    }

    // Opções compactas: os testes de propriedade rodam centenas de buffers, e
    // 20 s de áudio por caso seria minuto de CPU sem ganho de cobertura.
    #[test]
    fn perfil_ao_vivo_corta_no_silencio_bem_antes_do_padrao() {
        // 7 s de fala com 0,3 s de silêncio a 0,5 s do fim: o perfil ao vivo
        // (alvo 6 s) corta; o padrão (alvo 20 s) ainda espera.
        let mut buf = fala(7.0, 0.3);
        let frames = buf.len();
        let silence_start = frames - (SR as usize) / 2;
        for v in &mut buf[silence_start..silence_start + (SR as usize) * 3 / 10] {
            *v = 0.0;
        }
        let live = plan_cut(&buf, SR, 1, &ChunkOptions::live()).expect("perfil ao vivo corta");
        assert_eq!(live.reason, CutReason::Silence);
        assert!(live.at >= silence_start && live.at <= silence_start + (SR as usize) * 3 / 10);
        assert_eq!(plan_cut(&buf, SR, 1, &ChunkOptions::default()), None);
        assert!(ChunkOptions::live().max_secs < ChunkOptions::relaxed().target_secs);
    }

    fn curtas() -> ChunkOptions {
        ChunkOptions {
            target_secs: 2.0,
            max_secs: 4.0,
            search_secs: 1.5,
            ..ChunkOptions::default()
        }
    }

    use proptest::prelude::*;

    /// xorshift: ruído e sorteios reprodutíveis a partir de uma semente.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn range(&mut self, lo: u32, hi: u32) -> u32 {
            lo + (self.next() % u64::from(hi - lo)) as u32
        }
        fn unit(&mut self) -> f32 {
            (self.next() % 10_000) as f32 / 10_000.0
        }
    }

    fn ruido(rng: &mut Rng, out: &mut Vec<f32>, frames: usize, amp: f32) {
        out.extend((0..frames).map(|_| (rng.unit() * 2.0 - 1.0) * amp));
    }

    /// Ditado sintético, mono: palavras de 1 a 4 sílabas (100–250 ms, com
    /// oclusões de até 100 ms entre elas, como o /t/ de "manual") separadas
    /// por espaços curtos e, às vezes, por pausas de 350 ms a 1,5 s, sobre um
    /// ruído de fundo. Voz em volume normal de microfone (RMS de 0,05 a 0,3);
    /// fala abaixo do piso de silêncio (0,02) não é distinguível de pausa
    /// para um detector por energia. Devolve o áudio e onde está cada palavra.
    fn ditado(seed: u64, rate: u32, secs: f32) -> (Vec<f32>, Vec<std::ops::Range<usize>>) {
        let mut rng = Rng(seed | 1);
        let ms = |v: u32| v as usize * rate as usize / 1000;
        let total = (secs * rate as f32) as usize;
        let fundo = 0.0005 + rng.unit() * 0.0035;
        let mut out = Vec::with_capacity(total + rate as usize * 2);
        let mut palavras = Vec::new();
        while out.len() < total {
            let espaco = if rng.range(0, 10) < 3 {
                rng.range(350, 1500)
            } else {
                rng.range(0, 200)
            };
            ruido(&mut rng, &mut out, ms(espaco), fundo);
            let inicio = out.len();
            let amp = 0.08 + rng.unit() * 0.42;
            for s in 0..rng.range(1, 5) {
                if s > 0 {
                    let oclusao = rng.range(0, 100);
                    ruido(&mut rng, &mut out, ms(oclusao), fundo);
                }
                let silaba = rng.range(100, 250);
                ruido(&mut rng, &mut out, ms(silaba), amp);
            }
            palavras.push(inicio..out.len());
        }
        ruido(&mut rng, &mut out, ms(400), fundo);
        (out, palavras)
    }

    fn intercalar(mono: &[f32], ch: usize) -> Vec<f32> {
        mono.iter()
            .flat_map(|s| std::iter::repeat_n(*s, ch))
            .collect()
    }

    /// Alimenta o cortador como o gravador: pacotes de `pacote(i)` frames,
    /// com o buffer crescendo. Devolve onde cada pedaço terminou.
    fn cortes(
        buf: &[f32],
        rate: u32,
        ch: usize,
        opts: &ChunkOptions,
        mut pacote: impl FnMut() -> usize,
    ) -> Vec<usize> {
        let mut cutter = DictationCutter::with_options(rate, ch as u16, opts.clone());
        let mut out = Vec::new();
        let mut lido = 0;
        while lido < buf.len() {
            lido = (lido + pacote().max(1) * ch).min(buf.len());
            while let Some(p) = cutter.poll(&buf[..lido]) {
                out.push(p.end);
            }
        }
        out
    }

    /// Alvo curto: mais cortes por caso, mesmo critério de pausa.
    fn ditado_curto() -> ChunkOptions {
        ChunkOptions {
            target_secs: 2.0,
            ..ChunkOptions::dictation()
        }
    }

    #[test]
    fn ditado_curto_segue_inteiro() {
        // 8 s, com pausas: abaixo do alvo, nada é cortado — o ditado curto
        // vai ao Whisper num passe só, como sempre foi.
        let (buf, _) = ditado(7, SR, 8.0);
        assert!(buf.len() < (SR as f32 * ChunkOptions::dictation().target_secs) as usize);
        assert!(cortes(&buf, SR, 1, &ChunkOptions::dictation(), || 160).is_empty());
    }

    #[test]
    fn ditado_longo_e_cortado_nas_pausas() {
        let (buf, palavras) = ditado(42, SR, 60.0);
        let cuts = cortes(&buf, SR, 1, &ChunkOptions::dictation(), || 160);
        assert!(
            cuts.len() >= 2,
            "60 s com pausas e só {} corte(s)",
            cuts.len()
        );
        for c in cuts {
            assert!(
                palavras.iter().all(|w| !w.contains(&c)),
                "cortou dentro de uma palavra em {:.2} s",
                c as f32 / SR as f32
            );
        }
    }

    #[test]
    fn fala_corrida_no_ditado_nunca_e_cortada() {
        // Sem pausa nenhuma, nem passando muito do alvo: o corte forçado do
        // ao vivo não vale no ditado.
        let buf = fala(40.0, 0.3);
        assert!(cortes(&buf, SR, 1, &ChunkOptions::dictation(), || 160).is_empty());
    }

    #[test]
    fn cauda_so_de_pausa_e_reconhecida() {
        let mut whole = fala(16.0, 0.3);
        let antes = whole.len();
        let mut rng = Rng(9);
        ruido(&mut rng, &mut whole, SR as usize, 0.003);
        let opts = ChunkOptions::dictation();
        assert!(is_pause(&whole[antes..], &whole, SR, 1, &opts));
        // Mais curta que a janela também.
        assert!(is_pause(&whole[whole.len() - 800..], &whole, SR, 1, &opts));

        // Um "ok" de 200 ms, baixo perto do resto, ainda é fala.
        let mut com_fala = whole.clone();
        com_fala.extend(fala(0.2, 0.05));
        ruido(&mut rng, &mut com_fala, SR as usize / 2, 0.003);
        assert!(!is_pause(&com_fala[antes..], &com_fala, SR, 1, &opts));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        /// O ditado nunca é cortado dentro de uma palavra (nem na oclusão
        /// entre sílabas), sempre com folga de 50 ms até a fala mais
        /// próxima, e o mesmo áudio dá sempre os mesmos cortes, em pacotes de
        /// qualquer tamanho.
        #[test]
        fn ditado_nunca_e_cortado_dentro_da_fala(
            seed in any::<u64>(),
            rate in prop_oneof![Just(16_000u32), Just(48_000)],
            ch in 1usize..=2,
            pacote_max in 1usize..4_000,
        ) {
            let (mono, palavras) = ditado(seed, rate, 10.0);
            let buf = intercalar(&mono, ch);
            let opts = ditado_curto();
            let mut rng = Rng(seed ^ 0x5eed);
            let cuts = cortes(&buf, rate, ch, &opts, || rng.range(1, pacote_max as u32 + 1) as usize);

            let folga = rate as usize * 50 / 1000;
            let mut anterior = 0;
            for &c in &cuts {
                prop_assert!(c > anterior && c <= buf.len() && c % ch == 0);
                anterior = c;
                let f = c / ch;
                for w in &palavras {
                    prop_assert!(
                        f + folga <= w.start || f >= w.end + folga,
                        "corte em {} perto/dentro da palavra {:?}", f, w
                    );
                }
            }
            // Determinismo: o buffer inteiro de uma vez dá os mesmos cortes.
            prop_assert_eq!(cuts, cortes(&buf, rate, ch, &opts, || usize::MAX / 4));
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        /// O corte nunca passa do buffer e sempre cai numa fronteira de frame,
        /// dentro da janela de busca. Buffer abaixo do alvo não é cortado.
        #[test]
        fn corte_fica_no_buffer_e_em_fronteira_de_frame(
            samples in proptest::collection::vec(-1.0f32..1.0, 0..160_000),
            rate in prop_oneof![Just(8_000u32), Just(16_000), Just(48_000)],
            ch in 1usize..=2,
        ) {
            let opts = curtas();
            let Some(cut) = plan_cut(&samples, rate, ch, &opts) else {
                // Sem corte: ou o buffer é curto, ou não havia silêncio e o
                // teto ainda não estourou.
                let secs = (samples.len() / ch) as f32 / rate as f32;
                prop_assert!(secs < opts.max_secs);
                return Ok(());
            };
            prop_assert!(cut.at <= samples.len());
            prop_assert_eq!(cut.at % ch, 0);
            let frames = samples.len() / ch;
            let search = ((rate as f32 * opts.search_secs) as usize).min(frames);
            prop_assert!(cut.at / ch >= frames - search);
        }

        /// Um trecho de silêncio (300 ms) dentro da janela de busca é onde o
        /// corte cai, qualquer que seja o ruído em volta.
        #[test]
        fn corte_cai_no_silencio(
            rate in prop_oneof![Just(16_000u32), Just(48_000)],
            ch in 1usize..=2,
            secs in 2.5f32..3.5,
            // Onde o silêncio começa, contado do fim (dentro da busca).
            from_end_ms in 400u32..1_400,
            seed in any::<u64>(),
        ) {
            let frames = (secs * rate as f32) as usize;
            let silence_len = rate as usize * 3 / 10;
            let silence_start = frames - from_end_ms as usize * rate as usize / 1000;
            let mut state = seed | 1;
            let mut buf = Vec::with_capacity(frames * ch);
            for f in 0..frames {
                let v = if (silence_start..silence_start + silence_len).contains(&f) {
                    0.0
                } else {
                    // Ruído alto (módulo entre 0,2 e 1,0), sinal por xorshift.
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    let mag = 0.2 + (state % 800) as f32 / 1000.0;
                    if state & 2 == 0 { mag } else { -mag }
                };
                buf.extend(std::iter::repeat_n(v, ch));
            }
            let cut = plan_cut(&buf, rate, ch, &curtas()).expect("havia silêncio de sobra");
            prop_assert_eq!(cut.reason, CutReason::Silence);
            let cut_frame = cut.at / ch;
            prop_assert!(
                (silence_start..=silence_start + silence_len).contains(&cut_frame),
                "corte em {}, silêncio em {}..{}",
                cut_frame,
                silence_start,
                silence_start + silence_len
            );
        }
    }
}
