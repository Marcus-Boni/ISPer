# 0031 — Nomes pela voz: uma biblioteca de vozes opcional, só neste PC

- **Status:** aceita (desenho aprovado e limiar medido em 13/12/2026)
- **Data:** 13/12/2026

## Contexto

A [0027](0027-nomes-da-chamada-do-teams.md) dá nome a um falante só quando a
janela do Teams prova quem falou. Na prática, muitas reuniões saem sem nome:
o painel Pessoas fechado, a fonte do áudio que não é "Só o Teams", o Teams
que não marca quem fala. E as mesmas pessoas voltam reunião após reunião (a
equipe, o cliente da semana).

A diarização ([0005](0005-diarizacao-pos-hoc.md)) já calcula uma impressão
de voz por grupo (`voice_prints`: até 20 s da fala do grupo, pelo modelo de
impressão de voz que vem com os modelos de diarização) para a conferência da
voz, e a joga fora em seguida.

O Yogurt (o Y2 do estudo de 13/12) usa as vozes **só dentro da reunião**: as
falas que a tela nomeou ensinam a voz de cada pessoa, e as outras falas
daquela voz ganham o nome. Ele não guarda nada depois. A biblioteca entre
reuniões é desenho do ISPer. Do Yogurt vêm três regras: a margem sobre o
segundo colocado, o mínimo de fala para uma voz valer e "só preencher o que
não tem nome".

Quatro riscos moldaram a decisão:

1. **Impressão de voz é dado biométrico**, dado pessoal sensível na LGPD
   (art. 5º, II), e a lei pede consentimento específico e destacado para ele
   (art. 11, I). E são vozes **de outras pessoas**, que não clicaram em nada.
2. **Nome errado é pior que nome nenhum** (a mesma regra da 0027).
3. **O áudio não existe mais quando a pessoa confirma o nome.** O áudio dos
   participantes é um arquivo temporário apagado ao fim do passe final
   (`ChannelAudio`). A confirmação na Biblioteca vem depois, às vezes dias
   depois.
4. **O limiar da conferência (0,6) não serve.** Ele compara metade contra
   metade da mesma gravação. Entre reuniões mudam o dia, o microfone e o
   codec da chamada, e a semelhança da mesma pessoa cai.

## Decisão

- **Desligado por padrão**, em Configurações → Reuniões: "Reconhecer vozes
  conhecidas (beta)". O texto da opção diz o que fica guardado, de quem e
  onde: "impressões de voz das pessoas que você nomear, guardadas só neste
  PC; use com o conhecimento delas". Precisa do passe final e da diarização
  diarização (a tela diz o que falta). Não depende da opção do Teams nem da
  fonte do áudio. Vale a partir da próxima gravação
  ([0011](0011-opcional-e-configuracao-nao-feature-flag.md)).
- **O que fica guardado.** Uma tabela `voices` (schema v12) com
  `(meeting_id, speaker, print, speech_secs, model, created_ts)`: a
  impressão de cada grupo da diarização do canal dos participantes, gravada
  pelo passe final **só com a opção ligada**. Não é áudio: é um vetor de
  números do qual não se reconstrói a fala. Os grupos **ainda sem nome**
  também entram, porque é o único jeito de "confirmar depois" funcionar (o
  risco 3).
  - Não ganham impressão: o canal "Eu" (a sua voz de microfone nunca entra),
    o grupo com menos de 10 s de fala (o mínimo medido) e a diarização
    implausível (as falas que ficam como "Participantes").
  - `speaker` acompanha o rótulo: `rename_speaker` atualiza as impressões da
    reunião na mesma transação. Uma **voz conhecida** é uma impressão cujo
    rótulo não é genérico ("Participante N", "Participantes"), ou seja, um
    nome que você deu ou confirmou. Corrigir um erro de digitação corrige.
    Voltar para "Participante N" tira a voz da biblioteca. Juntar dois grupos
    sob um nome guarda as duas impressões com ele.
  - Nome detectado, do Teams ou da voz, não ensina nada até você confirmar.
- **A sugestão** (função pura `speaker_names::voices::suggest`, com
  impressões injetáveis). No passe final, com a opção ligada, cada grupo é
  comparado com cada nome conhecido: o centroide normalizado das impressões
  mais recentes daquele nome (até 5). O grupo ganha o nome quando, ao mesmo
  tempo:
  1. a semelhança passa do limiar L = 0,65;
  2. ela supera a do segundo nome mais parecido por uma margem M = 0,10;
  3. nenhum outro grupo da reunião reivindica o mesmo nome (nome disputado
     não fica com ninguém, como na 0027);
  4. o grupo não tem nome da chamada do Teams, e esse nome não foi dado pela
     chamada a outro grupo nesta reunião. O Teams vale mais que a voz, e o
     nome dado à mão vale mais que os dois.

  O nome vai para `segments.detected_speaker` de todas as falas do grupo,
  com `segments.detected_by = 'voice'`. A coluna é nova; nas linhas antigas,
  vazia, quer dizer Teams.
- **Na Biblioteca**, a sugestão aparece como o nome do Teams: com sublinhado
  pontilhado, e só ali. A ata, as exportações, a busca, a IA e a sincronia
  continuam com "Participante N". A dica diz a fonte ("Sugerido pela voz:
  soa como a de alguém que você nomeou Ana em outra reunião" ou "Nome lido da
  chamada do Teams"), e um nome de cada fonte vira um bloco próprio.
  Clicar confirma, e a confirmação ensina de novo. "Remover nomes
  detectados" tira os dois tipos.
- **Nas Configurações**, a lista das vozes conhecidas: o nome, em quantas
  reuniões e a última. Cada uma tem "Esquecer", e o bloco tem "Apagar a
  biblioteca de vozes" (dois cliques, como "Remover nomes detectados").
  Esquecer uma pessoa apaga as impressões dela em todas as reuniões.
  **Desligar a opção apaga tudo**; antes, a tela diz quantas vozes saem.
- **Prazo.** A impressão de um grupo que ninguém nomeou sai em 30 dias (na
  varredura de retenção, que roda ao abrir o app). Excluir a reunião
  (passado o Desfazer) ou a limpeza por retenção apagam as impressões dela.
- **Apagar de verdade.** O banco inteiro abre com `secure_delete` (o que sai
  é sobrescrito no arquivo, não só marcado livre), e as exclusões de
  impressões terminam com `wal_checkpoint(TRUNCATE)`. Toda cópia do
  banco feita por `VACUUM INTO` sai **sem** as impressões: a de antes de
  migrar, a de segurança da limpeza por retenção e o "Fazer backup".
  Restaurar uma cópia não traz de volta uma voz apagada; o preço é
  reconfirmar os nomes.
- **Nada sai do PC.** A tabela fica fora da sincronia com o celular, do
  pacote de diagnóstico, das exportações, do MCP, do Markdown para agente e
  da IA. O celular não usa a biblioteca (fica para outra etapa).
- **O modelo junto da impressão.** Com outro modelo de impressão de voz, as
  impressões antigas são ignoradas: não se comparam vetores de modelos
  diferentes.
- **No log, só números**: vozes conhecidas, grupos com impressão, sugeridos,
  disputados e abaixo do limiar. Nenhum nome, e nenhuma semelhança ligada a
  um nome.

## O limiar: medido

L, M e o mínimo de fala saíram de uma medição com dado público, nunca com
voz real no repositório. A ferramenta fica no repo
(`crates/isper-cli/examples/limiar_vozes.rs`) e roda de novo quando o modelo
mudar:

```text
cargo run --release --no-default-features -p isper-cli --example limiar_vozes -- <LibriSpeech/test-clean>
```

- **Corpus:** LibriSpeech test-clean (OpenSLR 12, CC BY 4.0, 346,7 MB):
  40 vozes, 20 de mulheres e 20 de homens, cada uma lida em vários
  capítulos, gravados em dias diferentes. É inglês lido de audiolivro: não é
  voz de chamada nem português. Fica fora do repositório.
- **Impressões** como o passe final faz: o mesmo modelo, turnos de 1,5 s ou
  mais, com 5, 10 e 20 s de fala por impressão (334 impressões de 86
  capítulos). Cada condição limpa e passada pelo Opus do próprio ISPer a
  16 kbps, que aproxima o codec da chamada sem reproduzi-lo.
- **Pares:** 937 da mesma voz em capítulos diferentes (a "outra reunião") e
  54.181 de vozes diferentes.
- **Identificação:** uma biblioteca de 15 vozes (o centroide do primeiro
  capítulo de cada uma), 85 trechos delas em outros capítulos e 189 trechos
  de 25 vozes que a biblioteca não conhece.

Com margem 0,10, a fração dos trechos conhecidos que recebe o nome certo e
quantos dos desconhecidos ganham um nome (errado, por definição):

```text
                  L = 0,60                 L = 0,65
                  certo  estranho aceito   certo  estranho aceito
limpo, 5 s        85,9%   0                62,4%   0
limpo, 10 s       96,5%   0                87,1%   0
limpo, 20 s      100,0%   0                98,8%   0
Opus 16k, 5 s     80,0%   1                55,3%   0
Opus 16k, 10 s    94,1%   3                90,6%   0
Opus 16k, 20 s   100,0%   5                97,6%   0
```

Nenhum trecho conhecido recebeu o nome de outra pessoa conhecida em nenhuma
combinação: o risco é a voz de fora. Nos pares, a mesma voz tem mediana de
0,69 a 0,77 com 10 a 20 s, e a pior entre vozes diferentes chega a 0,73
(Opus, 20 s), mas 99,9% delas ficam abaixo de 0,63.

- **L = 0,65:** nenhuma voz desconhecida ganhou nome em nenhuma condição com
  10 s ou mais, e o acerto fica entre 87% e 99%. A 0,60 a voz comprimida já
  aceita estranhos; a 0,70 o acerto cai para 71% a 92%.
- **Uma impressão só.** A biblioteca medida tinha até 4 impressões por voz.
  Logo depois do primeiro nome, a voz conhecida é uma impressão, e valem os
  pares: a 0,65, de 8 (limpo, 10 s) a 20 (Opus, 20 s) dos 54.181 pares de
  vozes diferentes passam, até 0,04%. Com 10 nomes guardados, uma voz de
  fora tem perto de 0,4% de chance de passar de algum, antes da margem. A
  voz conhecida melhora a cada reunião em que o nome é confirmado.
- **M = 0,10:** quase não decide no LibriSpeech, onde as vozes são bem
  distintas. Fica pela voz parecida de verdade (irmãos, sotaque igual) e
  custa no máximo um ponto de acerto.
- **Mínimo de 10 s:** com 5 s o acerto a 0,65 cai para 62% (limpo) e 55%
  (comprimido).

Os três ficam em `speaker_names::voices` (`THRESHOLD`, `MARGIN`,
`MIN_SECS`). Para a rodada beta, `ISPER_VOICE_THRESHOLD` e
`ISPER_VOICE_MARGIN` trocam L e M sem recompilar, e o log do passe final
("nomes pela voz") mostra quantos grupos foram sugeridos, disputados e
ficaram abaixo do limiar.

## Consequências

- Uma pessoa que volta ganha nome sem painel Pessoas, com qualquer fonte de
  áudio, depois da primeira vez que você a nomeia.
- O passe final calcula uma impressão a mais por grupo, também com um grupo
  só (hoje a conferência roda só com dois ou mais).
- O banco passa a guardar dado biométrico de outras pessoas, sem
  criptografia (o SQLCipher foi adiado, Fase 7.4). Quem liga precisa saber,
  e é isso que o texto da opção diz.
- Um ambiente diferente do medido (outro codec, sala com eco) pode errar a
  sugestão. Ela continua sendo só sugestão, como na 0027, e o log mostra.
- Um downgrade para antes do schema v12 precisa do `isper.db.v11.bak`.

## Alternativas consideradas

- **Só dentro da reunião, como o Yogurt** (nada guardado). Sem dado sensível
  novo, mas só ajuda quando a tela já nomeou alguém, e não resolve a reunião
  em que o Teams não deu nome nenhum, que é o caso de hoje. Pode virar uma
  etapa à parte: estender o nome do Teams às falas da mesma voz.
- **Aprender sozinho dos nomes do Teams.** Um nome errado da tela iria para
  todas as reuniões seguintes. Só o nome confirmado ensina.
- **Matrícula** ("grave 10 s da voz da Ana"). Exige a pessoa presente e mais
  uma tela. Confirmar na Biblioteca já é o gesto que existe.
- **Guardar só as impressões dos grupos nomeados**, calculando na hora de
  confirmar. Na hora de confirmar o áudio já não existe.
- **Guardar o áudio.** Muito mais sensível e muito maior que a impressão.
- **Escrever o nome direto no rótulo.** O mesmo motivo da 0027: um erro
  viraria ata.
- **Ligado por padrão.** É dado sensível de terceiros: só por escolha.

## Onde vive

`crates/isper-diarize` (impressões dos grupos finais),
`crates/isper-core/src/speaker_names/voices.rs` (a sugestão),
`crates/isper-core/src/store.rs` (schema v12, `voices`,
`segments.detected_by`, cópias sem impressões),
`apps/isper-app/src-tauri/src/voice_names.rs` (a ponte e os comandos das
Configurações), `final_pass.rs`, `settings.rs`, `config.rs`, `data.rs` (o
prazo), `ui/library.html`, `ui/settings.html` e
`crates/isper-cli/examples/limiar_vozes.rs`.
