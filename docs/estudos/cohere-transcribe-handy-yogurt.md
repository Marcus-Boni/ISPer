# Estudo — Cohere Transcribe 2, Handy e Yogurt no ISPer

- **Status:** estudo. Nada foi implementado, e nenhuma decisão foi tomada.
- **Data:** 13/12/2026
- **Base:** `main` em `72ea117` (v0.30.0). Os links para ADRs apontam para
  arquivos que existem na `main`.
- **Perguntas:**
  1. Por que os nomes do Teams não apareceram nas reuniões gravadas?
  2. Vale trocar (ou complementar) o Whisper pelo Cohere Transcribe 2? Como
     fazer a transição sem quebrar o que depende do Whisper?
  3. O que o Handy e o Yogurt fazem melhor, e o que vale trazer?

> **Como ler os números.** [C] = número publicado pela Cohere. [I] = medido
> por terceiros. Nada foi rodado na RTX 4050 nem em áudio real do ISPer;
> isso é a etapa E0 (§2.6).

---

## Resumo

1. **Nomes do Teams: o problema tem duas camadas.**
   - **Provado pelo log:** nas 9 gravações de dezembro o leitor do Teams nem
     abriu. A opção está ligada, mas a fonte do áudio é "Todo o sistema", e
     a [ADR 0027](../adr/0027-nomes-da-chamada-do-teams.md) exige "Só o
     Microsoft Teams".
   - **Provável pela leitura do código (não medido):** mesmo com a fonte
     certa, o ISPer só reconhece quem fala por **texto** ("falando", "is
     speaking"). O Teams novo não escreve isso: marca quem fala com uma
     **classe CSS no bloco de vídeo**, que o Yogurt mediu numa chamada real.
     A calibração com chamada real (N1 do `docs/TESTES.md`) nunca foi feita;
     todas as fixtures são sintéticas.
   - **O painel Pessoas** é, hoje, praticamente obrigatório. Com os sinais do
     Yogurt deixaria de ser.
2. **Cohere Transcribe 2 é bom e livre, mas não é uma troca direta.**
   Apache-2.0, sem cadastro no Hugging Face, 14 idiomas com português,
   timestamps por palavra. Em português (FLEURS, medido pelo transcribe.cpp,
   Q8_0): **Cohere 2 3,54 % · Large v3 3,88 % · Nano 4,16 % · seu Large v3
   Turbo 4,17 %**. O ganho do modelo grande sobre o que você usa é de ~0,6
   ponto em fala lida: real, mas modesto. Em troca, ele perde o prompt (o
   glossário), a confiança por trecho e a parada de repetição, e todos os
   ports têm menos de 10 dias.
3. **Recomendação: adicionar, não substituir, e medir antes.** A etapa E0
   não toca no produto: roda o Cohere 2 e o Nano sobre reuniões reais suas e
   compara com o `isper-cli score`. Dois candidatos: o **Nano** (528 MB,
   mesma precisão do Turbo em fala lida, bem mais rápido) para ditado e
   legenda, e o **2B** para o passe final. A E0 decide: no único número sobre
   fala que mistura idiomas, o seu caso no ditado, o 2B vai muito melhor que
   o Nano (§2.4).
4. **Do Handy**, o que mais vale: o **motor num processo separado** com
   recaída da GPU para a CPU (é também o jeito de ter Whisper e Cohere no
   mesmo app), o **filtro de eco do glossário** e a **colagem que não deixa
   o ditado no histórico do Win+V**.
5. **Do Yogurt**, o que mais vale: os **sinais do Teams que não dependem do
   idioma** (§1.4) e os **nomes por voz** depois da reunião (§4, com cuidado
   de LGPD).

---

## 1. Nomes do Teams

### 1.1 Provado: a fonte do áudio parou o leitor

O log real (`%LOCALAPPDATA%\com.isper.desktop\logs`) registra, nas 9
gravações de 02, 03 e 12/12 (a última às 21:42 de 12/12, horário local):

```text
nomes do Teams: não vou ler a chamada (a fonte do áudio não é "Só o Microsoft Teams")
```

E o `config.toml` real:

```toml
meeting_source = "system"        # "Todo o sistema (padrão)"
final_pass = true
teams_speaker_names = true       # a opção está ligada
```

A ADR exige "Só o Teams" porque, com o áudio do sistema inteiro, a tela não
prova de onde veio o som. As Configurações avisam ("Para funcionar, falta:
…"), mas numa linha de dica fácil de não ver, e a reunião não diz nada.

### 1.2 Provável: mesmo com a fonte certa, ninguém seria marcado falando

> **Medido em 13/12/2026**, numa reunião real em pt-BR (só o organizador,
> conta pessoal), pela sonda: com o painel Pessoas aberto e já desenhado, o
> leitor lê a linha pelas palavras ("Nome, Organizador, Mudo ativado"); lido
> cedo demais, o painel ainda não está na árvore. **Não existe "(Você)"** em
> lugar nenhum. A janela tem `hangup-button`, e cada linha tem
> `calling-roster-item-`, `roster-avatar-img-` (o nome) e
> `roster-mic-button-` (o microfone). A classe de quem fala não pôde ser
> vista: sozinho na reunião, não há bloco de vídeo. A branch
> `feat/teams-sinais-reais` acha você pelo nome, lê o painel pelos ids,
> deduz quem fala pelo microfone aberto e avisa na gravação quando falta um
> pré-requisito.

Isto vem da leitura do código das duas bases, **não de uma medição**:

| | ISPer hoje | Yogurt |
|---|---|---|
| Achar a janela da chamada | rótulos "Sair" + "microfone", por texto (`teams.rs:224-259`) | AutomationId `hangup-button`, em qualquer idioma (`yogurt-system/src/call.rs:27, 41-60`) |
| Quem está na chamada | lista do painel Pessoas, com nome exato da lista e palavra de status exata (`teams.rs:48-86, 178-206`) | ids `calling-roster-item-` e `roster-avatar-img-` (`parse.ts:315-328`); o painel é opcional |
| **Quem fala** | só texto: "falando", "orador ativo", " está falando" (`teams.rs:138-173`) | **classe `vdi-frame-occlusion`** no bloco de vídeo de quem fala (`parse.ts:357-361`), medida numa chamada real de 8 pessoas |
| Quem é "eu" | marca "(Você)" na lista (`teams.rs:176, 367-388`) | o seu nome, das configurações ou da conta (`myNames`); as linhas medidas do Teams novo **não têm** "(Você)" |
| Inferência por mudo | não | uma única outra pessoa sem mudo = quem fala (`parse.ts:506-515`) |

O próprio cabeçalho do `teams.rs` admite: o anel de quem fala "não vira texto
na árvore". Com 3 ou mais pessoas, sem marca de quem fala, a atribuição
devolve "ninguém" (`attribute.rs:205-208`). O caminho da chamada a dois
depende do "(Você)", que o Teams novo parece não mostrar.

Ressalvas: o Yogurt mediu esses sinais no Teams em inglês, alemão e
holandês, não em pt-BR. E o Teams pode trocar nomes de classe CSS em
qualquer atualização.

### 1.3 O próximo teste: uma sonda, não outra reunião

1. **Primeiro, a sonda (N1) numa chamada real em pt-BR**, de 3 ou mais
   pessoas que concordaram (com `--names` os nomes reais aparecem no
   terminal), uma vez com o painel Pessoas aberto e outra com ele fechado. A
   sonda lê a janela do Teams sozinha: não depende da fonte do áudio.

   O `isper-cli` **não vem no instalador**, e a checkout atual
   (`fix/portal-pos-download-cursor`) é anterior à 0.29, sem a sonda. Rode a
   partir de um worktree da `main`, com o `target` num caminho curto (o
   `whisper-rs-sys` quebra em caminho longo). A primeira compilação demora:

   ```powershell
   git worktree add ..\isper-main origin/main
   ```

   ```powershell
   cd ..\isper-main; $env:CARGO_TARGET_DIR = "$env:TEMP\isper-t"; cargo run --release -p isper-cli -- teams-probe --seconds 300 --names
   ```

   A sonda mostra, a cada leitura, quantas pessoas o painel lista, quantas o
   Teams marca falando e se "(Você)" foi reconhecido. **Se "falando" ficar
   sempre em 0, a camada 1.2 está confirmada.** Com
   `--fixture fixtures\teams\real-ptbr-3p.json`, a árvore sai anonimizada e
   vira teste. É essa árvore que permite corrigir o leitor com dado real.
2. **Depois, Configurações → Reuniões → áudio dos participantes: "Só o
   Microsoft Teams".** Isso resolve a camada provada, mas, se a 1.2 se
   confirmar, **sozinho ainda deve dar "Participante N"**. No primeiro minuto
   da próxima reunião, confira que a legenda dos participantes aparece: é a
   prova de que o "Só o Teams" pega o áudio da chamada (T5).
3. **Onde olhar o resultado:** os nomes aparecem **só na Biblioteca**, como
   sugestão ao lado de "Participante N". A ata, as exportações, a busca e a
   IA continuam com "Participante N" até você confirmar. No log, a linha
   `nomes do Teams: atribuição` traz `decisivas`, `com_evidencia`,
   `nomeadas` e `cobertura`.

### 1.4 Proposta de correção (pede revisão da ADR 0027)

Propostas, não decisões. Todas dependem da árvore real do passo 1.3.

- **T1. Sinais que não dependem do idioma.** `hangup-button` para achar a
  chamada, `calling-roster-item-`/`roster-avatar-img-` para a lista e a
  classe `vdi-frame-occlusion` para quem fala. O `uia.rs` já captura
  `automation_id` e `classes` (`uia.rs:211-214`); hoje eles só servem para
  anonimizar. O texto em português continua como reserva.
- **T2. "Eu" pelo nome, não pela marca.** O nome vem das configurações, da
  conta do Windows ou do OptTime (o `Whoami` do `isper-mcp` já traz o nome).
- **T3. Inferência por mudo**, como o Yogurt: com uma só outra pessoa sem
  mudo, ela é quem fala.
- **T4. Requisito visível.** Com a opção ligada e a fonte errada, avisar no
  indicador ao começar a gravar e na reunião salva, ou oferecer trocar a fonte
  num clique. Hoje o motivo só aparece no log.
- **T5. A conferir:** o Yogurt grava o sistema inteiro porque o process
  loopback "perdia o Teams" (issue #35 deles) e também grava o dispositivo
  de **comunicação** quando ele é diferente do padrão, que é onde o Teams toca
  a chamada (`app/native/yogurt-audio-win/src/main.rs:1-4`). Vale confirmar que o "Só o
  Teams" do ISPer pega o áudio da chamada quando o fone é o dispositivo de
  comunicação.

O que a ADR 0027 acertou e deve ficar: o nome só na Biblioteca até a pessoa
confirmar, o consenso no grupo da diarização e o log sem nenhum nome. O
Yogurt escreve o nome direto no rótulo, sem consenso. É mais simples, mas um
erro vira ata.

---

## 2. Motor de transcrição: do Whisper ao Cohere Transcribe 2

### 2.1 O que o ISPer usa hoje

- **Modelo em uso na sua máquina:** `ggml-large-v3-turbo-q5_0.bin` (Large v3
  **Turbo**, quantizado q5), idioma fixo `pt`. Não é o Large v3 cheio. O
  Turbo tem 4 camadas no decodificador em vez de 32: troca um pouco de
  precisão por ~8× de velocidade. O ranking da imagem compara o Cohere com o
  Large v3 cheio, e em inglês.
- **Motor:** whisper.cpp via `whisper-rs`, CUDA na RTX 4050.

### 2.2 O que depende do Whisper (e quebra numa troca ingênua)

O Whisper não é só "áudio entra, texto sai" no ISPer. O pipeline usa sinais
que são dele:

| O que | Onde | Para quê | O Cohere 2 tem? |
|---|---|---|---|
| Timestamps por palavra (+ DTW) | `engine.rs`, `pipeline.rs` | falante **por palavra** (`align.rs`) | **sim**, 10 ms; não validado em português [C] |
| `no_speech_prob` | `engine.rs` | filtro de alucinação | não; resta o VAD (e o 2B quase não inventa texto em silêncio [C]) |
| `avg_logprob` | `pipeline.rs` | decide se a janela anterior vira contexto; métricas | não (nenhuma confiança publicada) |
| `initial_prompt` | `context.rs`, `pipeline.rs` | glossário e continuidade entre janelas | **não**: o prompt é ignorado com aviso |
| Glossário depois do ASR | `pipeline.rs:517-522` | corrige a grafia no texto | independe do motor: continua |
| VAD Silero **do whisper.cpp** | `vad.rs` (`WhisperVadContext`) | regiões de fala do passe final | precisa de outro VAD (o transcribe.cpp traz Silero v6.2) |
| Janelas de até 30 s | `vad.rs` (`max_window_secs`) | ASR do passe final | cabe: o Cohere pede pedaços de até 35 s |
| `WhisperEngine` direto | `meeting.rs`, `final_pass.rs`, `state.rs`, `settings.rs`, `isper-mobile`, `isper-cli bench` | todos os caminhos | precisa de uma interface de motor |
| Catálogo GGML | `isper-models` | download com SHA-256 do HF | GGUF; o mesmo esquema serve |

Duas consequências:

- **O VAD sai junto se o whisper.cpp sair.** Trocar o ASR pede antes um VAD
  independente.
- **O Whisper fica no whisper-rs.** No transcribe.cpp, o Whisper só tem
  timestamps por segmento, e o `align.rs` precisa de palavra.

### 2.3 Ficha do Cohere Transcribe 2

| | 2B | Nano |
|---|---|---|
| Licença | Apache-2.0, sem cadastro (`gated: false`) | igual |
| Parâmetros | 2,1 bi | 456 mi |
| GGUF (transcribe.cpp) | Q8_0 2,35 GB · Q5_K_M 1,66 GB · Q4_K_M 1,40 GB | Q8_0 528 MB · Q5_K_M 386 MB |
| Idiomas | 14, com `pt` (um código só, sem separar pt-BR de pt-PT) | igual |
| Saída | pontuação e maiúsculas sempre; estilo literal ou "limpo" (tira hesitações) | igual |
| Timestamps | por palavra, 10 ms; por segmento, grosseiro | igual |
| Prompt / vocabulário | não suporta | não suporta |
| Detecção de idioma | sim, mas não diz qual detectou; pior em áudio < 4 s [C] | idem, pior |
| Áudio longo | o chamador corta em pedaços ≤ 35 s; acima de ~50 s degenera [I] | igual |
| Repetição | sem parada: um trecho em laço vai até 512 tokens e volta truncado | igual |
| Streaming | não | não |
| VRAM | sem número oficial; Q8_0/Q5 devem caber em 6 GB (estimativa) | folgado |

Problemas conhecidos: deslocamento de timestamps depois de silêncio longo no
Nano (um relato, HF #4); nada específico de português encontrado.

### 2.4 Números em português: quatro medições, não misturar

| Fonte | Cohere 2 | Nano | Large v3 | Large v3 Turbo |
|---|---:|---:|---:|---:|
| Cohere, FLEURS [C] | 2,57 | 3,55 | 3,37 | — |
| Blog da Cohere [C] | 2,57 | 3,83 | 4,21 | — |
| transcribe.cpp / Handy, FLEURS Q8_0 [I] | **3,54** | **4,16** | **3,88** | **4,17** |

A linha do transcribe.cpp é a única que põe os quatro no mesmo pipeline, mas
**não é o pipeline do ISPer**: lá o Whisper roda Q8_0, sem beam search, sem
VAD e sem glossário. O ISPer usa q5_0, beam 5 e contexto. FLEURS é fala
lida e limpa; reunião do Teams é áudio comprimido, com sobreposição e
termos técnicos em inglês. Por isso a E0 existe.

**Fala que mistura idiomas** (SwitchLingua, WER) [C]: Cohere 2 **7,05** ·
Nano 14,91 · Whisper Large v3 36,63. É o único número sobre o caso do seu
ditado (pt-BR com inglês técnico) e favorece o 2B com folga. Não achei se o
português está entre os 8 idiomas desse conjunto.

### 2.5 Como rodar no ISPer (Rust, Windows)

| Caminho | Situação | Para o ISPer |
|---|---|---|
| **`transcribe-cpp`** (crates.io 0.6.0, MIT, de 07/12/2026; repo `handy-computer/transcribe.cpp`) | o que o Handy usa; features `cuda`, `vulkan`, `dynamic-backends`; validado número a número contra a referência da Cohere | **o candidato**. CUDA no Windows não está documentado (só Linux), e há um crash de CUDA aberto (#320) |
| CrispASR | binário pronto com CUDA para Windows; tem hotwords para o Cohere 2 | alternativa se o CUDA do transcribe.cpp falhar; VRAM crescendo a cada arquivo (#664) |
| llama.cpp (GGUF do ggml-org) | transcreve | **sem timestamps por palavra**: não serve ao passe final |
| sherpa-onnx | oficial só para a v1; a v2 só por reempacotamento da comunidade, sem timestamps | **Android fora de escopo** por ora |
| transcribe-rs (cjpais) | só a v1, sem timestamps | não |

### 2.6 A transição, por etapas

Princípios, os mesmos do [estudo do Gemini](gemini-transcribe-e-jev.md):
medir antes de decidir; **adicionar, não substituir**; o Whisper fica de
reserva; a escolha é **por tarefa** (ditado, legenda, passe final).

- **E0 — Medir, sem código de produto.** Protocolo, critério e placar em
  [cohere-e0-protocolo.md](cohere-e0-protocolo.md) (o critério foi fixado
  em 13/12/2026, antes de medir).
  - Corpus: 3 a 5 trechos de 5–10 min de reuniões reais suas, com a
    transcrição corrigida à mão, mais 20 ditados com termos técnicos em
    inglês. O corpus sintético (`mkfixture`) serve só para regressão.
  - Rodar o `transcribe-cli` do transcribe.cpp (ou o modo
    `--transcribe-file --json` do Handy) com o 2B e o Nano em Q8_0 e Q5,
    sobre os mesmos WAVs; o ISPer atual pelo `isper-cli bench`. Pontuar
    tudo com `isper-cli score`.
  - Medir: WER e CER; acerto dos termos do glossário; tempo na 4050; VRAM;
    e a qualidade dos timestamps por palavra, que decide o falante (DER com
    os turnos de referência).
  - **Escrever o critério antes de rodar.** Por exemplo: o Cohere entra no
    passe final se cair ≥ 1 ponto de WER em reunião real, sem piorar o DER
    nem os termos do glossário.
- **E1 — Spike técnico** (só se a E0 passar): o `transcribe-cpp` com a
  feature `cuda` compila e roda no Windows? Ele convive no mesmo binário com
  o `whisper-rs-sys`? Os dois embutem o ggml, e duas cópias podem colidir na
  linkagem. Se colidirem, a saída é a do Handy: **o motor num processo
  filho**.
- **E2 — Interface de motor.** Um trait com capacidades declaradas
  (palavra, prompt, confiança, idioma), como o Handy faz com os recursos que
  lê do GGUF (`policy.rs`). O pipeline decide pelo recurso, não pelo nome do
  modelo. O `WhisperEngine` vira uma implementação, e o VAD passa a não
  depender do whisper.cpp.
- **E3 — O Cohere como opção no catálogo.** GGUF de
  `handy-computer/cohere-transcribe-2.0(-nano)-gguf`, com revisão fixa e
  SHA-256 pela API do HF, como o `isper-models` já faz. Adaptações:
  - o glossário só pela correção depois do ASR;
  - a resposta truncada (laço) refaz aquela janela com o Whisper;
  - o filtro de alucinação passa a depender só do VAD;
  - idioma sempre explícito (`pt`), nunca o automático.
- **E4 — Lado a lado.** Numa amostra de reuniões, o passe final roda com os
  dois motores e você compara. O Cohere vira padrão por tarefa só depois
  disso.
- **Decisão registrada:** uma ADR nova ("mais de um motor de transcrição"),
  revendo a [0002](../adr/0002-rust-tauri-whisper-cpp.md).

### 2.7 Riscos

- **Maturidade.** Os pesos saíram em 04/12/2026, e a versão do
  `transcribe-cpp` que roda o Cohere 2 (0.6.0) tem 6 dias. O projeto em si é
  de abril/2026 e é o motor do Handy.
- **Português.** Os timestamps por palavra não foram validados em português
  [C]. Se escorregarem, a diarização por palavra piora mesmo com WER melhor.
- **Termos técnicos em inglês.** Sem prompt, o glossário perde a metade que
  age durante a decodificação. Pode piorar justamente o ditado misto.
- **Custo de manutenção.** Dois motores, dois catálogos e duas cópias do ggml
  no instalador.

---

## 3. Handy — o que trazer

O Handy (cjpais/handy, v0.10.3) é um app de ditado em Tauri + Rust, sem modo
reunião, sem loopback e sem diarização. Ele trocou tudo para o
`transcribe-cpp` e tem um catálogo de ~15 famílias de modelos. Arquivos em
`src-tauri/src/`.

| # | Ideia | Onde no Handy | Por que importa ao ISPer |
|---|---|---|---|
| H1 | **Motor num processo filho**, com recaída para a CPU se a GPU cair e VRAM liberada ao descarregar | `engine_supervisor/*` | passe final numa GPU de 6 GB; e é o caminho para Whisper e Cohere juntos (E1) |
| H2 | Motor guiado por capacidades | `managers/transcription/policy.rs` | o molde da E2 |
| H3 | **Filtro de eco do glossário**: descarta a saída que é só a lista de termos lida de volta | `managers/transcription.rs:1625-1651` | o ISPer usa o glossário como `initial_prompt` e corre o mesmo risco no silêncio; barato |
| H4 | Limpeza sem IA: hesitações por idioma (mantém "um" em português), repetições, e se der erro devolve o texto bruto | `audio_toolkit/text.rs:303-480` | antes do polimento por LLM, de graça. Atenção: o corretor aproximado dele só entende ASCII; não copiar para pt-BR |
| H5 | **Colagem confiável**: restaura a área de transferência só depois que o app leu, tira o ditado do histórico do Win+V e da nuvem, e avisa quando a janela é de administrador | `paste_tx/windows.rs`, `clipboard.rs:906-918` | privacidade (ditado fora do Win+V) e o "colou o texto antigo" |
| H6 | Cortar o ditado longo enquanto a pessoa fala | `audio_toolkit/chunking.rs` | ditado de 1 min pronto no tempo de um pedaço |
| H7 | Partida rápida: carrega o modelo ao apertar a tecla e só toca o som quando o mic já entrega áudio | `actions.rs:521-669` | latência do ditado |
| H8 | Polimento por LLM endurecido: saída estruturada, tira `<think>`, prompt à prova de injeção | `actions.rs:142-440`, `llm_client.rs` | robustez do polimento |

Também vale copiar: o catálogo com revisão fixa e resultado por idioma por
modelo, e o modo sem janela `--transcribe-file --json --repeat` para medir.

---

## 4. Yogurt — o que trazer

O Yogurt (FrigadeHQ/yogurt) é um app de atas em Electron, para macOS,
Windows e Linux. Usa Whisper Large v3 Turbo q5 e Parakeet TDT v3; **não usa
o Cohere**. Arquivos em `app/src/main/`.

| # | Ideia | Onde no Yogurt | Observação |
|---|---|---|---|
| Y1 | **Sinais do Teams que não dependem do idioma** | `callNames/parse.ts`, `app/native/yogurt-system/src/wincalls.rs` | §1.4 (T1–T3) |
| Y2 | **Nomes por voz depois da reunião**: embeddings de voz + quem estava sem mudo nomeiam as vozes que a tela não nomeou | `voices/*` | o ISPer já tem embeddings (sherpa-onnx). **Impressão de voz é dado biométrico, sensível na LGPD**: só com opt-in explícito e guardada localmente |
| Y3 | Nomes dos convidados e da empresa como vocabulário do ASR | `vocab.ts` | o conector Microsoft do ISPer já lê a agenda; com o Cohere, só pela correção depois do ASR |
| Y4 | Filtro de linhas inventadas e detecção de eco do alto-falante | `asr/hallucination.ts`, `asr/echoDetect.ts` | comparar com o filtro atual do ISPer |
| Y5 | Lembrete para gravar quando o app da chamada abre o microfone, e parada quando a janela da chamada fecha | `detect.ts:121-167`, `recordingReminder.ts` | o ISPer já detecta a chamada do Teams desde a v0.13; comparar a parada |
| Y6 | Gravar também o dispositivo de comunicação | `app/native/yogurt-audio-win` | §1.4, T5 |

---

## 5. Ordem sugerida

1. **Agora, sem código (você):** a sonda N1 numa chamada real e, depois, a
   fonte "Só o Microsoft Teams" (§1.3).
2. **Correção do leitor do Teams** (T1–T4), com a árvore real da sonda como
   fixture e a ADR 0027 revista.
3. **E0 do Cohere**, sem código de produto.
4. **Ganhos rápidos do Handy**, independentes do resto: H3 (eco do glossário)
   e H5 (colagem fora do histórico).
5. **E1–E4**, só se a E0 passar no critério combinado.

---

## Fontes

- Cohere Transcribe 2: <https://huggingface.co/CohereLabs/cohere-transcribe-2.0>,
  <https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano>,
  <https://cohere.com/blog/transcribe-2>
- transcribe.cpp e o crate: <https://github.com/handy-computer/transcribe.cpp>
  (`docs/models/cohere-v2.md`, `docs/models/cohere-transcribe-2.0.md`),
  <https://crates.io/crates/transcribe-cpp>
- CrispASR: <https://github.com/CrispStrobe/CrispASR>
- sherpa-onnx (v1): <https://k2-fsa.github.io/sherpa/onnx/cohere_transcribe/pretrained.html>
- Handy: <https://github.com/cjpais/handy> (commit `da0efb5`; números por
  idioma em `src-tauri/src/catalog/catalog.json`)
- Yogurt: <https://github.com/FrigadeHQ/yogurt> (commit `0bf8e18`)
