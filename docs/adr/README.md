# Registros de decisão de arquitetura (ADRs)

Cada arquivo aqui registra **uma** decisão que molda o ISPer: o problema, o
que foi escolhido, o que isso custa e o que ficou de fora. O objetivo é que
quem chega ao projeto — inclusive o próprio mantenedor daqui a um ano —
entenda *por que* o código é como é antes de mudá-lo.

| # | Decisão | Status | Data |
|---|---|---|---|
| [0001](0001-registrar-decisoes.md) | Registrar as decisões de arquitetura em ADRs | aceita | 23/09/2026 |
| [0002](0002-rust-tauri-whisper-cpp.md) | Rust + Tauri 2 + whisper.cpp, tudo local | aceita | 25/08/2026 |
| [0003](0003-llm-na-nuvem-so-texto.md) | IA de linguagem na nuvem, só com o texto | aceita | 26/08/2026 |
| [0004](0004-loopback-wasapi-com-keepalive.md) | Loopback pelo WASAPI com keepalive, drenagem e watchdog | aceita | 02/09/2026 |
| [0005](0005-diarizacao-pos-hoc.md) | Diarização depois da reunião, sobre o áudio contínuo | aceita | 01/09/2026 · revista 18/09/2026 e 27/09/2026 |
| [0006](0006-dois-modos-ao-vivo-e-passe-final.md) | Dois modos de transcrição: ao vivo e passe final | aceita | 18/09/2026 |
| [0007](0007-interface-sem-build-step.md) | Interface em HTML/CSS/JS sem build step, com tudo embutido | aceita | 26/08/2026 · ampliada 23/09/2026 |
| [0008](0008-release-em-runners-do-github.md) | Releases compiladas em runners do GitHub, em duas variantes | aceita | 14/09/2026 |
| [0009](0009-nada-some-sem-o-usuario-pedir.md) | Nada some sem o usuário pedir: retenção "para sempre" e Desfazer | aceita | 14/09/2026 · ampliada 23/09/2026 |
| [0010](0010-criptografia-em-repouso-adiada.md) | Criptografia do banco em repouso adiada | aceita | 13/09/2026 |
| [0011](0011-opcional-e-configuracao-nao-feature-flag.md) | O que é opcional vira configuração, não feature flag de compilação | aceita | 23/09/2026 |
| [0012](0012-distribuicao-portatil-e-winget.md) | Distribuição além do instalador: zip portátil e um pacote no winget | aceita | 23/09/2026 |
| [0013](0013-importar-audio-de-fora.md) | Importar áudio de fora: decodificação local, o mesmo passe final e a origem no banco | aceita | 23/09/2026 |
| [0014](0014-celular-nativo-com-nucleo-rust.md) | Celular: app nativo, com o núcleo Rust exposto pelo UniFFI | aceita | 24/09/2026 |
| [0015](0015-sherpa-onnx-oficial.md) | O crate oficial do sherpa-onnx no lugar do sherpa-rs, com threads | aceita | 24/09/2026 |
| [0016](0016-gravacao-no-celular-ogg-opus.md) | Gravação no celular: Ogg/Opus a 32 kbit/s, em páginas de 1 s, com um manifesto ao lado | aceita | 24/09/2026 |
| [0017](0017-sincronia-celular-pc.md) | Sincronia celular → PC: iroh com a chave do PC no QR e um protocolo pequeno e retomável | aceita | 25/09/2026 |
| [0018](0018-transcricao-no-celular.md) | Transcrição no celular: o passe final do PC, retomável, com o modelo pela memória | aceita | 26/09/2026 |
| [0019](0019-filtro-do-copilot-pelo-jev.md) | Filtro do Copilot pelo Jev, na nuvem, e não um classificador local | aceita | 27/09/2026 |
| [0020](0020-janela-unica.md) | Uma janela principal com barra lateral, e as telas em iframes vivos | aceita | 02/10/2026 |
| [0021](0021-assistente-pessoal-no-isper.md) | O assistente pessoal mora no ISPer, com tarefas, rotinas, memória e diário locais | aceita | 07/10/2026 · revista 08/10/2026 |
| [0022](0022-conectores-mcp-e-opttime.md) | Conectores por MCP, com o OptTime como porta corporativa | aceita | 07/10/2026 |
| [0023](0023-escada-de-confianca.md) | Escada de confiança: ler é livre, escrever pede um toque, automático só com verificador | aceita | 07/10/2026 |
| [0024](0024-tarefas-no-bolso.md) | Tarefas no bolso: o PC é a fonte, o celular manda mudanças com a hora | aceita | 10/10/2026 |
| [0025](0025-quando-der-tempo-e-projetos-locais.md) | "Quando der tempo" e projetos locais: listas sem data, e o projeto como lente que não depende do OptTime | aceita | 12/10/2026 |
| [0026](0026-mascote-do-assistente.md) | O mascote do assistente é o ponto da marca, vivo, em WebGL com o three.js embutido | aceita | 05/11/2026 |
| [0027](0027-nomes-da-chamada-do-teams.md) | Nomes dos falantes lidos da janela do Teams, só na Biblioteca e só com evidência | aceita (piloto) | 20/11/2026 |
| [0028](0028-otimizar-a-transcricao.md) | "Otimizar": versão limpa de cada fala ao lado da original, limpeza fiel, só no botão | aceita | 22/11/2026 |
| [0029](0029-reuniao-pronta-para-agente.md) | A reunião pronta para agente: Markdown à parte com cabeçalho e contexto, nome padronizado, sem mexer na ata | aceita | 22/11/2026 |
| [0030](0030-tela-projetos.md) | A tela Projetos: as reuniões organizadas por projeto, com "Sem projeto" para arrumar, no lugar das pastas | aceita | 22/11/2026 |
| [0031](0031-nomes-pela-voz.md) | Nomes pela voz: uma biblioteca de vozes opcional, só neste PC, que sugere o nome de quem você já nomeou | proposta | 13/12/2026 |

## Como escrever um ADR

1. Copie o modelo abaixo para `NNNN-titulo-curto.md`, com o próximo número.
2. Escreva no passado o que já aconteceu e no presente o que vale agora.
   Números medidos valem mais que adjetivos; aponte o arquivo ou o PR onde a
   decisão vive no código.
3. Um ADR aceito **não é editado para mudar de ideia**: escreva um novo que o
   substitua e marque o antigo como `substituída por NNNN`. Correções de fato
   (um link, um número errado) podem ser feitas no próprio arquivo.

```markdown
# NNNN — Título da decisão

- **Status:** proposta | aceita | substituída por NNNN | descartada
- **Data:** DD/MM/AAAA

## Contexto
O problema, as restrições e o que foi medido.

## Decisão
O que foi escolhido, em uma frase, e os detalhes que importam.

## Consequências
O que fica melhor, o que fica pior e o que passa a ser obrigatório.

## Alternativas consideradas
Cada uma com o motivo de ter ficado de fora.

## Onde vive
Arquivos, módulos, PRs.
```
