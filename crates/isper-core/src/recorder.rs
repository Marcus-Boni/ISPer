//! Gravador controlável por comandos — push-to-talk e mãos-livres (Fase 2).
//!
//! O `cpal::Stream` não é `Send`: ele precisa viver inteiro numa única
//! thread. Por isso este módulo sobe uma *thread de áudio* dedicada, dona do
//! stream, e conversa com o resto do app só por canais:
//!
//! - `start()` / `stop()` / `set_vad()` / `set_pause()` chegam por um canal
//!   de comandos;
//! - gravações concluídas saem como [`RecorderEvent::Finished`] — tanto as
//!   paradas manualmente quanto as encerradas pelo VAD;
//! - durante a gravação, cada trecho que termina numa pausa de verdade sai
//!   como [`RecorderEvent::Piece`], para o ditado ir sendo transcrito enquanto
//!   a pessoa fala ([`crate::dictation`]);
//! - o nível do microfone (RMS) sai continuamente por um canal de níveis,
//!   que a UI usa para desenhar o waveform.
//!
//! O VAD aqui é por **energia** (RMS com piso de ruído adaptativo) — simples
//! e suficiente para detectar "parou de falar" em ambiente normal. Um VAD
//! neural (Silero) entra na Fase 4, onde reuniões pedem mais precisão.

use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, bounded, unbounded};

use crate::chunk::DictationCutter;
use crate::{RawAudio, Result, audio};

/// Silêncio contínuo (depois de ter ouvido fala) que encerra o mãos-livres,
/// até a pessoa escolher outro ([`AudioHandle::set_pause`]).
pub const DEFAULT_PAUSE: Duration = Duration::from_millis(1200);
/// Sem NENHUMA fala por esse tempo, o mãos-livres desiste sozinho.
const VAD_NO_SPEECH_TIMEOUT: Duration = Duration::from_secs(15);
/// Trava de segurança: nenhuma gravação passa disso.
const MAX_RECORDING: Duration = Duration::from_secs(120);

enum Command {
    Start,
    Stop,
    SetVad(bool),
    /// Silêncio que encerra o mãos-livres nas próximas gravações.
    SetPause(Duration),
    /// Microfone a usar nas próximas gravações (`None` = padrão do sistema).
    SetDevice(Option<String>),
}

/// O que a thread de áudio avisa a quem a controla.
pub enum RecorderEvent {
    /// Um trecho da gravação em andamento fechou numa pausa. Os trechos vêm
    /// em ordem e sem buracos: `start` é onde este começa (amostras
    /// intercaladas desde o início da gravação). Quem não os usa os ignora:
    /// o [`RecorderEvent::Finished`] traz a gravação inteira de qualquer jeito.
    Piece {
        /// Onde o trecho começa na gravação (amostras intercaladas).
        start: usize,
        /// O áudio do trecho.
        audio: RawAudio,
    },
    /// A gravação terminou (Stop manual, VAD ou trava de tempo) — o áudio
    /// completo vem aqui. Erros de captura também chegam por este evento.
    Finished(Result<RawAudio>),
}

/// Alça para a thread de áudio. `Send + Sync` — pode viver no estado do Tauri.
pub struct AudioHandle {
    cmd_tx: Sender<Command>,
    event_rx: Receiver<RecorderEvent>,
    level_rx: Receiver<f32>,
}

impl AudioHandle {
    /// Começa a gravar (não bloqueia). Se já estiver gravando, é ignorado.
    pub fn start(&self) {
        let _ = self.cmd_tx.send(Command::Start);
    }

    /// Para de gravar; o áudio chega depois como [`RecorderEvent::Finished`].
    pub fn stop(&self) {
        let _ = self.cmd_tx.send(Command::Stop);
    }

    /// Liga/desliga o auto-stop por silêncio (modo mãos-livres).
    pub fn set_vad(&self, on: bool) {
        let _ = self.cmd_tx.send(Command::SetVad(on));
    }

    /// Quanto silêncio, depois da fala, encerra o mãos-livres. Vale a partir
    /// do próximo `start()`, como o microfone.
    pub fn set_pause(&self, pause: Duration) {
        let _ = self.cmd_tx.send(Command::SetPause(pause));
    }

    /// Escolhe o microfone das próximas gravações (`None` = padrão do sistema).
    /// Vale a partir do próximo `start()`; uma gravação em andamento não muda.
    pub fn set_device(&self, name: Option<String>) {
        let _ = self.cmd_tx.send(Command::SetDevice(name));
    }

    /// Canal de gravações concluídas — consuma numa thread própria.
    pub fn events(&self) -> Receiver<RecorderEvent> {
        self.event_rx.clone()
    }

    /// Canal com o nível RMS do microfone (~100 leituras/s durante a gravação).
    pub fn levels(&self) -> Receiver<f32> {
        self.level_rx.clone()
    }
}

/// Sobe a thread de áudio e devolve a alça de controle.
pub fn spawn() -> AudioHandle {
    let (cmd_tx, cmd_rx) = unbounded();
    let (event_tx, event_rx) = unbounded();
    // Bounded + try_send: se a UI não consumir os níveis a tempo, descartamos
    // leituras em vez de acumular memória.
    let (level_tx, level_rx) = bounded(64);
    std::thread::spawn(move || run(cmd_rx, event_tx, level_tx));
    AudioHandle {
        cmd_tx,
        event_rx,
        level_rx,
    }
}

/// Detector de fim de fala por energia. O relógio entra por parâmetro
/// (`now`), nunca por `Instant::now()` aqui dentro: assim os testes simulam
/// minutos de áudio em milissegundos, bloco a bloco, com tempo determinístico.
struct Vad {
    enabled: bool,
    noise_floor: f32,
    voiced_run: u32,
    heard_speech: bool,
    /// Quando a gravação começou (base do timeout sem fala).
    started: Instant,
    last_voice: Instant,
    /// Silêncio depois da fala que encerra a gravação.
    pause: Duration,
}

impl Vad {
    fn new(started: Instant, pause: Duration) -> Self {
        Self {
            pause,
            enabled: false,
            noise_floor: 0.0,
            voiced_run: 0,
            heard_speech: false,
            started,
            last_voice: started,
        }
    }

    /// Processa o RMS de um bloco (~10 ms) recebido no instante `now`.
    /// Devolve `true` quando é hora de encerrar a gravação.
    fn should_stop(&mut self, rms: f32, now: Instant) -> bool {
        if !self.enabled {
            return false;
        }
        // Piso de ruído adaptativo: desce na hora, sobe bem devagar (assim a
        // própria fala não infla o piso).
        if self.noise_floor == 0.0 || rms < self.noise_floor {
            self.noise_floor = rms.max(1e-4);
        } else {
            self.noise_floor += (rms - self.noise_floor) * 0.002;
        }
        let threshold = (self.noise_floor * 3.0).max(0.010);

        if rms > threshold {
            self.voiced_run += 1;
            // ~80 ms de voz contínua = começou a falar de verdade (e não foi
            // só um clique ou batida no teclado).
            if self.voiced_run >= 8 {
                self.heard_speech = true;
            }
            self.last_voice = now;
        } else {
            self.voiced_run = 0;
        }

        (self.heard_speech && now.saturating_duration_since(self.last_voice) >= self.pause)
            || (!self.heard_speech
                && now.saturating_duration_since(self.started) >= VAD_NO_SPEECH_TIMEOUT)
    }
}

/// Encerra a gravação atual: derruba o stream, drena o que sobrou no canal
/// e emite o áudio completo como evento.
fn finish(
    stream: &mut Option<cpal::Stream>,
    data_rx: &mut Option<Receiver<Vec<f32>>>,
    samples: &mut Vec<f32>,
    sample_rate: u32,
    channels: u16,
    event_tx: &Sender<RecorderEvent>,
) {
    drop(stream.take()); // o callback (e o lado tx do canal) morre junto
    std::thread::sleep(Duration::from_millis(30));
    if let Some(rx) = data_rx.take() {
        for chunk in rx.try_iter() {
            samples.extend(chunk);
        }
    }
    let audio = RawAudio {
        samples: std::mem::take(samples),
        sample_rate,
        channels,
    };
    let _ = event_tx.send(RecorderEvent::Finished(Ok(audio)));
}

fn run(cmd_rx: Receiver<Command>, event_tx: Sender<RecorderEvent>, level_tx: Sender<f32>) {
    use cpal::traits::StreamTrait;

    let mut stream: Option<cpal::Stream> = None;
    let mut data_rx: Option<Receiver<Vec<f32>>> = None;
    let mut samples: Vec<f32> = Vec::new();
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut started = Instant::now();
    // Quando a tecla pediu a gravação (antes de abrir o microfone).
    let mut requested = Instant::now();
    let mut pause = DEFAULT_PAUSE;
    let mut vad = Vad::new(started, pause);
    let mut cutter = DictationCutter::new(1, 1);
    let mut device: Option<String> = None;

    loop {
        if let Some(rx) = data_rx.clone() {
            // Gravando: escuta comandos E dados ao mesmo tempo. Sem pacote
            // algum por `stall`, o microfone morreu (fone desconectado,
            // suspensão): a gravação termina com o que foi capturado, em vez
            // de ficar presa até a pessoa soltar a tecla sem entender.
            let stall = if samples.is_empty() {
                audio::MIC_FIRST_PACKET
            } else {
                audio::MIC_STALL
            };
            crossbeam_channel::select! {
                recv(cmd_rx) -> cmd => match cmd {
                    Ok(Command::Stop) => {
                        finish(&mut stream, &mut data_rx, &mut samples, sample_rate, channels, &event_tx);
                    }
                    Ok(Command::SetVad(on)) => vad.enabled = on,
                    Ok(Command::SetPause(p)) => pause = p,
                    Ok(Command::SetDevice(name)) => device = name,
                    Ok(Command::Start) => {} // já gravando — ignora
                    Err(_) => return,        // app encerrou
                },
                recv(rx) -> chunk => if let Ok(chunk) = chunk {
                    let rms = (chunk.iter().map(|s| s * s).sum::<f32>()
                        / chunk.len().max(1) as f32)
                        .sqrt();
                    let _ = level_tx.try_send(rms);
                    if samples.is_empty() {
                        // O que se fala antes disto se perde: é a espera do microfone.
                        tracing::info!(
                            ms = requested.elapsed().as_millis() as u64,
                            "microfone entregou o primeiro áudio"
                        );
                    }
                    samples.extend(chunk);
                    while let Some(piece) = cutter.poll(&samples) {
                        let _ = event_tx.send(RecorderEvent::Piece {
                            start: piece.start,
                            audio: RawAudio {
                                samples: samples[piece].to_vec(),
                                sample_rate,
                                channels,
                            },
                        });
                    }
                    let now = Instant::now();
                    if vad.should_stop(rms, now) || now.duration_since(started) >= MAX_RECORDING {
                        tracing::info!("VAD encerrou a gravação");
                        finish(&mut stream, &mut data_rx, &mut samples, sample_rate, channels, &event_tx);
                    }
                },
                default(stall) => {
                    tracing::warn!(
                        "microfone sem áudio por {:.0} s — encerrando a gravação com o que foi capturado",
                        stall.as_secs_f32()
                    );
                    finish(&mut stream, &mut data_rx, &mut samples, sample_rate, channels, &event_tx);
                },
            }
        } else {
            // Parado: só espera comando.
            match cmd_rx.recv() {
                Ok(Command::SetDevice(name)) => device = name,
                Ok(Command::Start) => {
                    requested = Instant::now();
                    let (tx, rx) = unbounded();
                    match audio::open_input_stream_on(device.as_deref(), tx) {
                        Ok((s, rate, ch)) => {
                            if let Err(e) = s.play() {
                                let _ = event_tx
                                    .send(RecorderEvent::Finished(Err(audio::audio_err(e))));
                                continue;
                            }
                            sample_rate = rate;
                            channels = ch;
                            samples.clear();
                            started = Instant::now();
                            vad = Vad::new(started, pause);
                            cutter = DictationCutter::new(rate, ch);
                            stream = Some(s);
                            data_rx = Some(rx);
                        }
                        Err(e) => {
                            let _ = event_tx.send(RecorderEvent::Finished(Err(e)));
                        }
                    }
                }
                Ok(Command::SetVad(on)) => vad.enabled = on,
                Ok(Command::SetPause(p)) => pause = p,
                Ok(Command::Stop) => {} // não estava gravando — ignora
                Err(_) => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Um bloco de áudio por leitura, como o stream real entrega (~10 ms).
    const FRAME: Duration = Duration::from_millis(10);

    fn frames(secs: f32) -> usize {
        (secs * 100.0).round() as usize
    }

    /// Alimenta o VAD com uma sequência de níveis RMS num relógio sintético e
    /// devolve o índice do bloco em que ele pediu para parar (se pediu).
    fn run_vad(enabled: bool, levels: impl IntoIterator<Item = f32>) -> Option<usize> {
        run_vad_with(enabled, DEFAULT_PAUSE, levels)
    }

    fn run_vad_with(
        enabled: bool,
        pause: Duration,
        levels: impl IntoIterator<Item = f32>,
    ) -> Option<usize> {
        let started = Instant::now();
        let mut vad = Vad::new(started, pause);
        vad.enabled = enabled;
        levels
            .into_iter()
            .enumerate()
            .find(|(i, rms)| vad.should_stop(*rms, started + FRAME * (*i as u32 + 1)))
            .map(|(i, _)| i)
    }

    /// Fala "de verdade" para o detector: sílabas de 80 ms acima do piso com
    /// vales de 20 ms entre elas (como a energia da voz oscila) — um tom
    /// contínuo de amplitude constante é, por definição, ruído de fundo.
    fn speech(syllables: usize, level: f32, dip: f32) -> impl Iterator<Item = f32> {
        (0..syllables)
            .flat_map(move |_| std::iter::repeat_n(level, 8).chain(std::iter::repeat_n(dip, 2)))
    }

    proptest! {
        /// Desligado (push-to-talk), o VAD nunca encerra — só a tecla ou a trava de tempo.
        #[test]
        fn desligado_nunca_para(levels in proptest::collection::vec(0.0f32..1.0, 1..3_000)) {
            prop_assert_eq!(run_vad(false, levels), None);
        }

        /// Ruído de fundo constante, em qualquer nível, nunca vira "fala": o
        /// piso adapta e o mãos-livres desiste no timeout sem fala — nem antes.
        #[test]
        fn ruido_constante_nao_e_fala_e_desiste_no_timeout(level in 0.0f32..0.5) {
            let stop = run_vad(true, std::iter::repeat_n(level, frames(20.0)));
            prop_assert_eq!(stop, Some(frames(VAD_NO_SPEECH_TIMEOUT.as_secs_f32()) - 1));
        }

        /// Fala seguida de silêncio: encerra exatamente quando o silêncio
        /// completa a pausa escolhida depois do último bloco de voz.
        #[test]
        fn fala_e_silencio_para_no_fim_do_silencio(
            pause_ms in prop::sample::select(vec![800u64, 1200, 2000, 3000, 5000]),
            lead in 5usize..100,
            syllables in 1usize..40,
            level in 0.05f32..1.0,
            dip in 0.0f32..0.01,
            silence in 0.0f32..0.003,
        ) {
            let levels = std::iter::repeat_n(silence, lead)
                .chain(speech(syllables, level, dip))
                .chain(std::iter::repeat_n(silence, frames(6.0)));
            let pause = Duration::from_millis(pause_ms);
            let stop = run_vad_with(true, pause, levels);
            // Último bloco de voz: fim da última sílaba (antes do vale de 20 ms).
            let last_voice = lead + syllables * 10 - 3;
            prop_assert_eq!(stop, Some(last_voice + frames(pause.as_secs_f32())));
        }

        /// Enquanto a pessoa fala (com as oscilações naturais), o VAD não
        /// interrompe — a trava de tempo máximo é de quem chama.
        #[test]
        fn fala_continua_nao_para(
            syllables in 10usize..300,
            level in 0.05f32..1.0,
            dip in 0.0f32..0.01,
        ) {
            let levels = std::iter::repeat_n(0.001, 20).chain(speech(syllables, level, dip));
            prop_assert_eq!(run_vad(true, levels), None);
        }

        /// Um estalo (menos de 80 ms de energia) não conta como fala: sem voz
        /// reconhecida, só o timeout sem fala encerraria — e ele não chega.
        #[test]
        fn estalo_curto_nao_e_fala(click in 1usize..8, level in 0.1f32..1.0) {
            let levels = std::iter::repeat_n(0.0, 50)
                .chain(std::iter::repeat_n(level, click))
                .chain(std::iter::repeat_n(0.0, frames(3.0)));
            prop_assert_eq!(run_vad(true, levels), None);
        }
    }
}
