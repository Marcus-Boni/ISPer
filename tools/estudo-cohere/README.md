# estudo-cohere

Ferramenta da etapa E0 do estudo do Cohere Transcribe 2
([protocolo](../../docs/estudos/cohere-e0-protocolo.md)). Não faz parte do
app nem do instalador.

- `src/main.rs`: transcreve um WAV com o Cohere pelo crate
  [`transcribe-cpp`](https://crates.io/crates/transcribe-cpp) 0.6.0. Pode
  usar as mesmas janelas do VAD que o `isper-cli bench` usou.
- `medir.ps1`: roda o Whisper do ISPer e o Cohere no corpus, pontua tudo e
  escreve o placar.

## Por que fica fora do workspace

O `transcribe-cpp` embute o seu próprio ggml, e o `whisper-rs-sys` do app
embute outro. Ainda não se sabe se os dois convivem no mesmo binário: essa é a
pergunta da etapa E1. Por isso o `Cargo.toml` daqui tem `[workspace]` próprio,
e o `cargo` do repositório nunca o compila.

## Compilar

Use uma pasta de build curta e um `LOCALAPPDATA` em Temp:

```powershell
$env:CARGO_TARGET_DIR = "$env:TEMP\istc"
$env:LOCALAPPDATA = "$env:TEMP"
cargo build --release --manifest-path tools\estudo-cohere\Cargo.toml
```

A primeira compilação leva uns 13 min, porque compila o transcribe.cpp com o
CMake. Por que o `LOCALAPPDATA`: o build do `transcribe-cpp-sys` cria uma
junção em `%LOCALAPPDATA%\tcs\` para encurtar os caminhos. Dentro de um app
empacotado (MSIX), como o Claude, essa pasta é virtualizada, e o MSBuild não
enxerga o projeto que o CMake gerou ali (erro MSB1009). Num terminal comum, o
padrão funciona.

`--features cuda` liga a GPU. Compilar com CUDA no Windows faz parte da E1;
a E0 mede a qualidade na CPU.

O `medir.ps1` também usa o `isper-cli`. Para medir o Whisper na GPU, como no
app, compile-o com CUDA: `cargo build --release -p isper-cli`, no mesmo
`CARGO_TARGET_DIR` curto que o resto do repositório usa.
