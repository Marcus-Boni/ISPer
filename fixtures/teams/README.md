# Fixtures do Teams

Árvores de acessibilidade de janelas de chamada do Microsoft Teams, no
formato de `isper_core::speaker_names::tree` (`r` papel, `t` nome, `d` ajuda,
`i` AutomationId, `c` classes, `k` filhos). Os testes de
`crates/isper-core/src/speaker_names/teams.rs` leem estes arquivos.

As `real-ptbr-*` são de uma reunião de verdade no Teams novo em pt-BR (13/12/2026,
só o organizador, conta pessoal), gravadas pela sonda e anonimizadas: sem o
painel Pessoas, com ele aberto, e com o microfone no mudo. As outras são
sintéticas: montadas a partir do vocabulário do painel ("Nome, Papel, Estado
do microfone", "(Você)") e das medições publicadas pelo Yogurt para o
inglês. Nenhuma tem nome, chat ou título de reunião de verdade.

Para trazer uma árvore real, use a sonda com a chamada aberta e o painel
Pessoas visível (espere ele desenhar: lido cedo demais, ele ainda não está
na árvore):

```powershell
isper-cli teams-probe --fixture fixtures\teams\real-ptbr-<cenário>.json
```

O arquivo sai **anonimizado** (`speaker_names::teams::anonymize`): os nomes
viram "Pessoa A", "Pessoa B"…, o vocabulário do Teams fica, e qualquer outro
texto (título, chat, legenda) vira só o tamanho dele (`‹23›`). Um id com cara
de pessoa sai; os prefixos do painel ficam, com uma marca por pessoa
(`calling-roster-item-‹id1›`). Confira o arquivo antes de fazer commit.
