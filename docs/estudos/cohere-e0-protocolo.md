# E0 do Cohere Transcribe 2 — protocolo e critério

Etapa E0 do [estudo](cohere-transcribe-handy-yogurt.md#26-a-transição-por-etapas).
Escrito em 13/12/2026, **antes de medir áudio real**. O critério não muda
depois de ver os números; se mudar, a mudança fica registrada aqui com o
motivo.

## A pergunta

O Cohere Transcribe 2 transcreve reuniões e ditados em português melhor que
o Whisper que o ISPer usa hoje, a ponto de valer um segundo motor?

## Os concorrentes

| Nome | Modelo | Como roda |
|---|---|---|
| turbo | Whisper large-v3-turbo q5_0 (o de hoje) | `isper-cli bench --config final`: VAD, beam 5, contexto, glossário no prompt |
| large | Whisper large-v3 q5_0 | o mesmo |
| cohere-2b | Cohere Transcribe 2, Q5_K_M (`handy-computer/cohere-transcribe-2.0-gguf`, revisão `c5ee570b`) | `tools/estudo-cohere` nas **mesmas janelas** do turbo |
| cohere-nano | Nano Q8_0 (`…-nano-gguf`, revisão `e964315c`) | o mesmo |
| cohere-2b-inteiro | 2B, com o fatiador de referência do próprio Cohere | o áudio inteiro |

Os GGUF foram baixados com a revisão fixa e conferidos pelo SHA-256 que a API
do Hugging Face publica. Ficam em `Documents\ISPer\Estudo-Cohere\modelos\`,
fora do instalador e do repositório.

O **large** está aqui de propósito: se ele ganhar do turbo mais do que o
Cohere ganha, o passo mais barato é trocar o modelo do passe final, sem motor
novo.

## O corpus

Fica em `Documents\ISPer\Estudo-Cohere\corpus\` e **nunca** vai para o
repositório.

**Reuniões.** 3 reuniões reais do Teams, gravadas com o aviso aos
participantes:

```powershell
isper-cli meeting 3600 --source teams --keep-audio "$env:USERPROFILE\Documents\ISPer\Estudo-Cohere\gravacoes"
```

`Enter` encerra antes da hora. O comando grava `reuniao-<data>-eu.wav` e
`reuniao-<data>-participantes.wav` (16 kHz mono) e não sobrescreve nada.

- De cada reunião entram 10 min do canal **participantes**, num trecho com
  conversa: `ffmpeg -ss 00:10:00 -t 600 -i …-participantes.wav reuniao-1.wav`.
  É o caso difícil: o áudio passou pelo Teams, tem várias vozes e é nele que
  a diarização trabalha. O seu microfone se parece com o ditado, que tem
  corpus próprio.
- A referência `reuniao-1.ref.txt` parte do texto do turbo
  (`resultados\turbo\reuniao-1\final.raw.txt`), **corrigido ouvindo o trecho
  inteiro**, frase a frase. Partir do turbo favorece o turbo, que é o modelo
  de hoje. Por isso uma vitória do Cohere é conservadora, e um empate não
  conclui nada.
- Na referência vai o que foi dito, não o que deveria ter sido dito:
  - números do jeito que você escreveria na ata, sempre do mesmo jeito;
  - sem "é…", "hã";
  - um trecho que não dá para entender sai da referência, com uma nota.

**Ditados.** São 20 frases com termos técnicos.

- Escreva antes as frases em `ditados.txt`, uma por linha.
- Leia cada uma com `isper-cli rec 15 --save ditado-01.wav` (depois `ditado-02.wav`, e assim por diante).
- A referência é o texto escrito, então não há viés.

**Glossário.** `glossario.txt` é o seu dicionário pessoal do ISPer, um termo
por linha.

## As regras de justiça

- **Mesmo áudio:** 16 kHz mono, idioma `pt` explícito nos dois motores.
- **Mesmas janelas:** o Cohere recebe as janelas do VAD que o turbo usou
  (`final.windows.json`, que o `bench` agora escreve). O modo "inteiro" é
  secundário e não entra no critério.
- **Glossário:** o Whisper o recebe no prompt, como no app. O Cohere não
  aceita prompt. Os dois passam pela mesma correção depois do ASR
  (`isper-cli score --glossary`), e o placar mostra o resultado com e sem
  ela.
- **Pontuação:** `isper-cli score` compara em minúsculas e sem pontuação, e
  os acentos contam. O WER do corpus é somado (todos os erros sobre todas as
  palavras), não a média das médias.
- **Velocidade:** é medida, mas fica fora do critério de qualidade. O Cohere
  roda na CPU, porque o crate com CUDA no Windows é a E1. O placar diz em
  que máquina cada um rodou.
- **Falantes:** DER e timestamps por palavra ficam fora da E0. Só se o WER
  passar.

## O critério (fixado antes)

**Para o passe final**, o Cohere (2B ou Nano) passa a E0 se, nas reuniões e
com a correção do glossário, cumprir as quatro condições:

1. WER somado **pelo menos 1,0 ponto abaixo** do turbo;
2. em nenhuma das 3 reuniões, mais de 1,0 ponto pior que o turbo;
3. pelo menos tantos termos do glossário certos quanto o turbo;
4. nenhum laço (a mesma frase repetida em sequência) e nenhum texto
   inventado num trecho sem fala além dos que o turbo já tem.

**Para o ditado**, valem as condições 1 e 3 nos 20 ditados.

1 ponto de WER em 30 min de reunião (cerca de 4.500 palavras) são umas 45
palavras, acima do ruído de uma referência corrigida à mão.

**O que acontece em cada resultado:**

- **O Cohere passou:** segue para a E1 (CUDA no Windows e convivência com o
  `whisper-rs` no mesmo binário).
- **O large ganhou mais que o Cohere:** o passo mais barato é usar o large
  no passe final. O Cohere volta à E0 só se o large ficar lento demais.
- **Menos de 1 ponto de diferença:** fica o Whisper. Os números ficam
  registrados aqui e o estudo fecha.

## Como rodar

```powershell
.\tools\estudo-cohere\medir.ps1 -Corpus "$env:USERPROFILE\Documents\ISPer\Estudo-Cohere\corpus"
```

O script roda os cinco concorrentes, pontua tudo e escreve
`resultados\resumo.md`. Para compilar os executáveis, veja o
[README](../../tools/estudo-cohere/README.md).

## Resultados

*Vazio até o corpus real existir.*

O teste de fumaça de 13/12 não decide nada: o áudio é sintético (vozes do
Windows, `fixtures/reuniao-sintetica`, 190 s, 284 palavras). Ele só provou que
a cadeia funciona de ponta a ponta. Todos rodaram na CPU.

| motor | WER | WER com glossário | termos | RTF |
|---|---|---|---|---|
| turbo | 6,69% | 5,99% | 22/22 | 1,86 |
| cohere-2b | 5,99% | 4,58% | 22/22 | 0,18 |
| cohere-nano | 7,39% | 5,99% | 22/22 | 0,16 |
| cohere-2b-inteiro | 7,04% | 5,99% | 21/22 | 0,18 |

O dado que já vale guardar é a velocidade: na CPU, o Cohere rodou umas 10×
mais rápido que o turbo. Na GPU, o turbo fica abaixo de 0,1.
