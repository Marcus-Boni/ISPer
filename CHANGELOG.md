# Changelog

Todas as mudanças relevantes do ISPer ficam aqui. O formato segue o
[Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e as versões, o
[Versionamento Semântico](https://semver.org/lang/pt-BR/): MAJOR para quebras,
MINOR para funcionalidades, PATCH para correções. A versão vive só em
`apps/isper-app/src-tauri/Cargo.toml` (o Tauri lê de lá; o `tauri.conf.json`
não a repete); a seção `## [versão]` daqui vira as notas da release
(`scripts/release.ps1`), e o workflow `release.yml` recusa uma tag que não
bata com ela.

## [Unreleased]

## [0.33.0] - 2027-01-01

A Biblioteca ficou organizada em torno do fluxo real de uso: exportar o `.md`
completo direto para a pasta escolhida (já selecionado no Explorador), copiar
o mesmo Markdown para um agente e otimizar com IA quando quiser. A tela de
Projetos agora busca também nas transcrições e abre direto no trecho encontrado,
a cópia fica acessível durante a leitura (inclusive sem notas pessoais) e o ISPer
pode abrir o Explorador na ata original assim que terminar de salvar.

### Adicionado
- **Busca em Projetos.** Encontre uma frase no resumo ou na transcrição e
  abra a Biblioteca no trecho, com o projeto e a busca preservados.
- **Cópia durante a leitura.** A barra fixa oferece a cópia em Markdown
  quando as ações saem da tela. Em “Mais ações”, dá para omitir as notas
  pessoais de uma cópia sem alterar a ata.
- **Mostrar a ata no Explorador.** Ao salvar uma reunião ou concluir uma
  nova importação, o ISPer pode selecionar o arquivo original. A opção
  fica nas configurações de reuniões e vem desligada.

### Alterado
- **Biblioteca.** “Exportar .md” salva a reunião completa e seleciona o
  arquivo no Explorador. “Copiar .md para agente” copia o mesmo Markdown.
  “Otimizar e copiar .md” usa a IA configurada para limpar as falas antes
  da cópia. A versão original continua disponível.
- **Pasta de exportação.** A Biblioteca mostra o destino e lembra a pasta
  escolhida. O padrão é Downloads\ISPer. Novas cópias com o mesmo nome
  ganham um número. Word, legendas, ata simples e ações de gerenciamento
  ficam em “Mais ações”.

## [0.32.0] - 2026-12-14

O ditado longo fica pronto quase na hora: o ISPer transcreve enquanto você
fala, e ao soltar o atalho só falta o último trecho. A ata ganha nomes: os
convidados da agenda entram no glossário, e, se você ligar, o ISPer sugere o
nome de quem ele já reconhece pela voz. O ditado sai sem "ãh" e sem gaguejo,
e o polimento por IA fica mais difícil de desviar.

### Adicionado
- **Convidados da agenda no glossário.** Quando a gravação acontece num
  evento do Outlook (pelo conector do OptTime), os nomes dos convidados e o
  projeto da reunião entram no glossário da transcrição, no passe final e já
  nas legendas ao vivo: os nomes saem grafados certo na ata. Só entram nomes
  com sobrenome, e no máximo metade do glossário, para o seu dicionário
  continuar valendo. Sem conector ou sem evento, nada muda.
- **Ditado sem "ãh" e sem "o o", de graça.** Antes de colar (e antes do
  polimento por IA, se ligado), o ISPer tira as hesitações que não são
  palavra ("ãh", "éé", "hum", "ahn") e junta o gaguejo em palavras como "o",
  "de", "que" e "eu" ("que que você acha" → "que você acha"). Fica tudo o que
  tem sentido: "um" (artigo ou dígito), "né", "tipo", "então", "aham", "hã?"
  e as repetições de propósito ("sim sim", "já já"). Vale também para o
  ditado do assistente e da captura rápida. No ditado e na captura, o texto
  bruto continua no histórico.
- **Nomes pela voz (beta).** Em Configurações → Reuniões, "Reconhecer vozes
  conhecidas" (desligado por padrão). Quando você dá ou confirma o nome de um
  participante na Biblioteca, o ISPer guarda a impressão de voz dele e, nas
  próximas reuniões, sugere esse nome a quem tiver a mesma voz, com
  sublinhado pontilhado e a dica "Sugerido pela voz". O nome do Teams e o
  nome dado à mão valem mais. A impressão é dado biométrico de outra pessoa:
  fica só neste PC, fora dos backups, da sincronia, das exportações e da IA.
  A lista das vozes conhecidas fica nas Configurações, com "Esquecer" por
  pessoa e "Apagar a biblioteca de vozes"; desligar a opção apaga tudo. O
  limiar foi medido no LibriSpeech ([ADR 0031](docs/adr/0031-nomes-pela-voz.md)).
- **Ditado longo pronto quase na hora.** Enquanto você fala, o ISPer já
  transcreve o que veio antes de cada pausa, e ao soltar o atalho só falta o
  último trecho. Na GPU, a espera de um ditado de 1 minuto caiu de ~2 s para
  ~0,6 s, e a de um de 30 s, de ~1,3 s para ~0,6 s. Ditados de até 10 s não
  mudam. Cada trecho leva o fim do anterior como contexto, e as hesitações,
  o dicionário e os comandos de voz valem para o texto inteiro, como antes.
- **Medir outro motor de transcrição (estudo do Cohere).** O `isper-cli`
  guarda o áudio para um corpus de avaliação (`meeting --keep-audio`,
  `rec --save`), o `bench` escreve as janelas que usou, e o `score
  --glossary` corrige como o passe final e conta os termos certos. O
  protocolo, com o critério fixado antes de medir, está em
  `docs/estudos/cohere-e0-protocolo.md`.

### Segurança
- **Polimento por IA mais difícil de desviar.** O ditado vai à IA entre
  marcas, como texto a revisar, e o prompt manda nunca obedecer ao que ele
  pede. Se a resposta vier vazia, com raciocínio (`<think>`) sem fim, com
  tamanho muito diferente ou virar outro texto (uma tradução, um poema, uma
  explicação), o ISPer cola o original. Uma resposta curta que reusa as
  palavras do ditado ainda passa: contra essa, só o prompt.

## [0.31.0] - 2026-12-13

Os nomes do Teams passam a funcionar no Teams novo, medidos numa reunião
real em português: o ISPer acha você pelo seu nome, lê o painel Pessoas
em qualquer idioma e avisa quando falta algo para os nomes aparecerem. O
ditado fica mais discreto e mais confiável: sai do histórico do Win+V,
avisa numa janela de administrador, descarta o glossário lido de volta e
deixa você escolher a pausa que encerra a fala.

### Adicionado
- **Pausa que encerra o ditado.** Em Configurações → Ditado, escolha quanto
  silêncio encerra o toque e fale: de 0,8 s a 5 s (o padrão continua 1,2 s).
  Com 3 s dá para pensar no meio da frase sem o ISPer colar antes da hora.
  Segurando o atalho, nada muda: o ditado só termina quando você solta.
- **Seu nome no Teams.** Em Configurações → Reuniões, com "Identificar
  falantes do Teams" ligado, um campo diz ao ISPer como o Teams mostra você.
  Vazio, vale o nome da sua conta do Windows.
- **Quem fala pelo microfone aberto.** Com o painel Pessoas aberto e só uma
  outra pessoa de microfone aberto, as falas dos participantes ganham o nome
  dela.

### Corrigido
- **O ditado fora do histórico do Win+V.** O texto colado não entra mais no
  histórico da área de transferência (Win+V) nem na área de transferência na
  nuvem. Se você copiar outra coisa enquanto o ISPer cola, ele não
  sobrescreve a sua cópia ao restaurar a anterior.
- **Ditado numa janela de administrador.** O Windows descarta as teclas que o
  ISPer manda para um app aberto como administrador. Agora o indicador avisa,
  o texto fica na área de transferência para você colar com Ctrl+V, e o
  ditado continua no histórico.
- **O glossário lido de volta.** No silêncio, o Whisper às vezes devolvia a
  própria lista do dicionário pessoal ("Vocabulário: …") como se fosse fala.
  Esse texto agora é descartado no ditado, nas legendas e no passe final.
- **Nomes do Teams no Teams novo.** O Teams não escreve mais "(Você)" na
  chamada, e por isso uma chamada de dois nunca dava o nome da outra pessoa.
  Agora o ISPer acha você no painel Pessoas pelo seu nome. O painel também é
  lido pelos ids do Teams, que não mudam com o idioma.
- **Aviso quando os nomes do Teams não podem funcionar.** Com a opção ligada
  e a fonte em "Todo o sistema" (ou sem o passe final, ou sem os modelos de
  diarização), o indicador diz o que falta assim que a reunião começa. Antes,
  a gravação seguia sem nomes e sem aviso.

### Segurança
- **serde_json 1.0.157**: corrige o estouro de pilha ao ler JSON de fonte
  não confiável e a validação pulada de `RawValue` (RUSTSEC-2026-0649,
  RUSTSEC-2026-0650, RUSTSEC-2026-0659).
- **cookie 0.18.4** e **curve25519-dalek 5.1.0**: corrigem RUSTSEC-2026-0594
  e RUSTSEC-2026-0620. Também saem as versões retiradas de `serde` e
  `pin-project-lite`.

## [0.30.0] - 2026-11-22

As reuniões ganham lugar. A tela Projetos organiza todas elas por projeto,
no lugar das pastas do Gerenciador de Arquivos, e toda reunião sai com o
projeto ou o ISPer pergunta qual é. "Otimizar" limpa a transcrição ao lado
da original, e a reunião vai pronta para outro agente de IA num toque. O
banco passa para a versão 11 (uma cópia da versão anterior é guardada antes
de migrar).

### Adicionado
- **A tela Projetos.** Um item novo na barra lateral reúne as suas reuniões
  por projeto, no lugar das pastas: cada projeto mostra quantas reuniões e
  quanto tempo teve, as tarefas abertas, o que se validou nas reuniões e as
  reuniões por mês com o começo do resumo; clicar abre na Biblioteca. "Sem
  projeto" junta as que faltam organizar, com "Mover para…" em cada uma, e
  dá para excluir do histórico com Desfazer.
- **Reunião pronta para agente.** "Copiar para agente" na Biblioteca copia a
  reunião inteira em Markdown para colar noutro agente de IA: cabeçalho com
  data, projeto e participantes, uma linha explicando quem é "Eu" e
  "Participante N", o resumo, o que foi validado no Copilot, as notas, os
  momentos e as falas com horário (na versão que está na tela). A exportação
  "Agente" grava o mesmo arquivo com um nome padronizado: data, projeto e
  assunto.
- **Otimizar a reunião.** Na Biblioteca, "Otimizar" pede à IA uma versão
  limpa de cada fala: sem hesitações, repetições e falsos começos, com os
  erros de transcrição corrigidos e o trecho ambíguo marcado com [?], sem
  mudar o que foi dito. A original continua guardada; o alternador
  Otimizada/Original troca a tela, e copiar e exportar levam a versão que
  está nela. O assistente cita a fala limpa. O banco passa para a versão 11
  (uma cópia da anterior é guardada antes de migrar).
- **Projetos na tela.** Em Configurações → Projetos você cria, renomeia,
  dá cor e apelidos e arquiva os seus projetos, e traz do OptTime só os que
  escolher (um de mesmo nome é ligado, não duplicado). A Biblioteca mostra o
  projeto de cada reunião, filtra por projeto (ou pelas sem projeto) e deixa
  escolher, trocar ou confirmar o projeto sugerido; as tarefas abertas da
  reunião acompanham. O Hoje ganha o selo, o seletor e o filtro de projeto
  nas tarefas.
- **Toda reunião com projeto, ou a pergunta.** A reunião sem convite (a
  chamada avulsa, o áudio importado, a gravação do celular) também ganha o
  projeto quando o nome ou um apelido aparece no título. Sem certeza, o aviso
  de "reunião salva" diz "sem projeto" e abre a reunião para você escolher.

### Corrigido
- O aviso de "gravação transcrita" mostrava `{actions}` cru no texto.

### Segurança
- **url 2.5.9**: corrige o estouro de pilha em `Url::origin()` com endereços
  `blob:` aninhados (RUSTSEC-2026-0592).

## [0.29.0] - 2026-11-20

A Biblioteca passa a saber quem falou nas chamadas do Teams. Com a opção
ligada, o ISPer lê a janela da chamada enquanto grava e, depois do passe
final, mostra o nome de cada participante sobre o "Participante N" — só
quando a evidência é clara, e sem que o nome saia da Biblioteca até você
confirmá-lo. O banco passa para a versão 10 (uma cópia da versão anterior é
guardada antes de migrar) e o SQLite embutido recebe uma correção de
segurança.

### Adicionado
- **Identificar falantes do Teams (beta).** Com "Só o Microsoft Teams" como
  fonte do áudio, o ISPer pode ler a janela da chamada do Teams durante a
  gravação — o mesmo que um leitor de tela lê — e, depois do passe final, dar
  às falas dos participantes o nome que o Teams mostrava. Só quando a
  evidência é clara: a pessoa marcada falando, presente uma vez no painel
  Pessoas, concordando com o grupo da diarização; senão fica "Participante
  N". Os nomes aparecem só na Biblioteca, com sublinhado pontilhado: a ata,
  as exportações, a busca e a IA continuam com o rótulo, até você confirmar
  o nome com um clique. "Remover nomes detectados" apaga as sugestões de uma
  reunião. Desligado por padrão, em Configurações → Reuniões; nada sai do PC
  ([ADR 0027](docs/adr/0027-nomes-da-chamada-do-teams.md)).
- **`isper-cli teams-probe`**: mostra o que a janela da chamada do Teams dá
  para ler e grava a árvore anonimizada como fixture de teste.

### Corrigido
- Uma reunião excluída enquanto o passe final rodava voltava como falas
  soltas no banco; agora o passe percebe e não grava nada.

### Segurança
- **SQLite 3.54** (rusqlite 0.41.1): corrige a leitura de memória não
  inicializada quando um banco é aberto com um arquivo `-wal` de outro
  tamanho de página (RUSTSEC-2026-0459). O banco fica na versão 10 do
  schema; a cópia `isper.db.v9.bak` é o caminho de volta para a 0.28.

## [0.28.0] - 2026-11-08

O assistente ganha jeito e rosto. Ele tem nome, tom e tamanho de resposta
escolhidos por você; recebe tarefas, reuniões e projetos anexados à
pergunta; ouve pelo microfone da tela Hoje; e aparece como o ponto da marca,
vivo, acompanhando o que faz. Por baixo, ele passa a conhecer os seus
projetos, e as dependências sobem (Tauri 2.12).

### Adicionado
- **Falar com o assistente.** A barra do assistente, na tela Hoje, ganhou
  um microfone: segure enquanto fala, ou toque uma vez e faça uma pausa no
  fim. O Whisper transcreve no seu PC, com o seu dicionário, e o texto entra
  na caixa para você conferir e mandar: nada vai para a IA sem você ver. Esc
  cancela. Enquanto você fala, o mascote ouve e ondula com a sua voz.
- **O mascote do assistente.** O ponto de gravação da marca ganhou vida no
  cabeçalho do assistente, na tela Hoje: pensa enquanto o assistente
  trabalha, fala quando a resposta chega, olha para o cartão quando precisa
  do seu toque, comemora quando você fecha o dia e perde a cor quando falta
  a IA. Clique nele para uma cutucada. Respeita o "reduzir movimento" do
  Windows e pode ser desligado em Configurações → Assistente.
- **O jeito do assistente.** Em Configurações → Assistente, dê um nome a ele
  e escolha o tom (direto, caloroso ou formal) e o tamanho das respostas
  (curtas, normais ou detalhadas). Vale na hora, e a tela Hoje passa a
  chamá-lo pelo nome. Muda só o estilo: o que ele pode fazer sem perguntar
  continua nas permissões.
- **Anexar registros à pergunta.** Na barra do assistente, digite @ (ou
  clique no botão @) e escolha uma tarefa, uma reunião ou um projeto: o
  registro vai inteiro com a pergunta (as notas da tarefa; o resumo e as
  ações da reunião; as tarefas e as reuniões do projeto) e a resposta cita
  de onde tirou. Cada tarefa do Hoje ganha o "Perguntar sobre isto", e cada
  reunião da Biblioteca, o "Perguntar ao assistente".
- **O assistente conhece os seus projetos.** Pergunte pelas tarefas ou pelas
  reuniões de um projeto e ele filtra; a reunião casada com um evento da
  agenda já sai com o projeto da reunião anterior da mesma série (ou o que o
  assunto cita), marcado como sugerido. As tarefas da reunião acompanham o
  projeto dela. Trazer os projetos do OptTime liga cada um ao do ISPer de
  mesmo nome, sem duplicar.

## [0.27.0] - 2026-10-12

O que não tem data ganha lugar no ISPer (Fase 11.0). As anotações para
estudar, ler ou fazer um dia ficam em listas suas, coladas de onde já estão,
sem pesar no dia nem no número da barra lateral; e voltam sozinhas como
sugestão quando a agenda tem um tempo livre. O banco ganha também o lugar dos
projetos, que chegam na próxima versão.

### Adicionado
- **Quando der tempo (Fase 11.0).** Uma seção nova na tela Hoje para o que
  não tem data: o que estudar, ler ou fazer um dia. Crie as suas listas
  ("Estudar", "Ler", "Ideias") e cole a lista que você já tem em outro lugar:
  cada linha vira um item, sem os marcadores. Os itens não entram no dia nem
  no número da barra lateral. Diga quanto cada um leva (15 min a 2 h), traga
  para hoje ou amanhã, devolva à lista, mude de lista. O item parado há 60
  dias ganha um selo, e "Revisar parados" mostra só esses para manter,
  agendar ou descartar. Arquivar uma lista tem Desfazer e não apaga nada.
- **Tempo livre.** Com o OptTime conectado, quando a agenda tem uma janela
  livre até o fim do expediente, o Hoje sugere um item que cabe nela, o que
  espera há mais tempo primeiro. "Outra" troca a sugestão, e nada vai para o
  dia sem o seu toque. O assistente também responde "o que dá para estudar
  em 30 minutos?".

## [0.26.0] - 2026-10-10

A versão do assistente pessoal (Fase 10). A tela Hoje junta as suas tarefas,
as rotinas, a agenda do Outlook e o que você ficou de fazer em cada reunião;
o assistente responde sobre o seu dia dizendo de onde veio cada fato, aprende
o que se repete e só muda alguma coisa com o seu toque; e as tarefas vão para
o celular (app Android 0.5.0-tarefas), com ditado no próprio aparelho e
lembretes na hora.

### Adicionado
- **Tela Hoje, o começo do assistente (Fase 10).** Um item novo na barra
  lateral, com o número de tarefas do dia ao lado (atalho Ctrl+T). As tarefas
  ficam no seu PC. Dá para criar pelo campo da tela, escolhendo hoje, amanhã
  ou algum dia, ou de qualquer tela pelo Ctrl+K: o que você digita vira
  tarefa para hoje. Cada tarefa se conclui, vai para amanhã, é descartada ou,
  se chegou de fora (uma reunião, uma importação), é aceita da caixa de
  entrada; toda mudança tem Desfazer no aviso e no Ctrl+Z, e nada é apagado.
  A lista mostra a hora, o atraso, o prazo e a origem de cada tarefa, e
  "Feito hoje" guarda o que você concluiu no dia.
- **Datas no texto da tarefa.** "amanhã às 3 ligar pro João" vira a tarefa
  "Ligar pro João" para amanhã às 15:00, na tela Hoje e no Ctrl+K, com uma
  prévia antes de salvar. Entende hoje, amanhã, os dias da semana ("sexta",
  "sexta que vem"), "dia 12", "12/10", "15 de novembro", "daqui a 3 dias",
  "semana que vem", "fim do mês", horas ("15h", "15:30", "às 3 e meia",
  "meio-dia") e prazos ("até sexta"). É código no próprio ISPer, sem IA e
  sem rede.
- **Anotar tarefas falando (Ctrl+Alt+A).** Como o ditado: segure e fale, ou
  toque e fale. Pode dizer várias de uma vez, do jeito que pensa ("amanhã cedo
  revisar o contrato e às 3 ligar pro João, e pagar o boleto até sexta"): a IA
  configurada separa as tarefas, o ISPer resolve as datas e uma janela pequena
  mostra os cartões para revisar. Enter salva na tela Hoje, Esc descarta, o
  atalho de novo acrescenta mais. Sem IA, ou se ela demorar mais de 8 s, a fala
  vira uma tarefa só, com as datas que o ISPer entendeu. O atalho muda nas
  Configurações, em Ditado.
- **Rotinas na tela Hoje.** O que se repete vira tarefa sozinho, no dia
  certo: todo dia, dias úteis, alguns dias da semana ou todo mês, com hora se
  quiser. Pausar não apaga nada, e a tarefa de cada dia nasce uma vez só.
- **"Registrar 8h no OptTime", conferida pelo próprio OptTime.** Às 17:00 de
  cada dia útil, o ISPer olha no OptTime quanto você registrou. Fechou o dia:
  um toque conclui (ou ela se conclui sozinha, se você deixar). Falta: um
  aviso do Windows e as sugestões do "Preencher meu dia" (reuniões do Outlook,
  chamadas do Teams, work items do DevOps) para revisar. Nada é lançado sem o
  toque em "Lançar", e repetir depois de uma queda de rede não duplica
  lançamento. Fim de semana, folga e ausência não contam.
- **Agenda na tela Hoje.** Com o OptTime conectado, os eventos do dia
  aparecem em cima das tarefas: o que está acontecendo agora, quanto falta
  para o próximo, Entrar na reunião online e o selo de "gravada" quando o
  ISPer gravou aquele evento.
- **Preparo 10 minutos antes.** Um aviso do Windows antes de cada reunião
  leva ao preparo: quem organiza, o resumo da última reunião da mesma série e
  o que ficou pendente dela.
- **As suas ações de cada reunião vão para a caixa de entrada.** Quando a
  reunião acaba, o que você ficou de fazer (o que você assumiu e o que te
  pediram) entra na caixa de entrada da tela Hoje, com o minuto em que foi
  dito: um clique abre a reunião na Biblioteca naquele ponto. O aviso de
  "reunião salva" já diz quantas. Vale também para gravações importadas.
- **A reunião gravada ganha o nome do convite.** Gravando durante um evento da
  agenda, a reunião fica com o assunto do evento e ligada a ele.
- **Pergunte ao assistente na tela Hoje.** Uma barra em cima da agenda
  responde sobre o seu dia com o que está no ISPer (tarefas, diário,
  reuniões gravadas, ditados, rotinas) e no OptTime (agenda, horas, work
  items): "o que a Ana me pediu na daily?", "quando ficou o deploy?". Cada
  fato vem com o número da fonte, e um clique abre a reunião no minuto ou
  destaca a tarefa na lista. "Resumo da manhã" e "Fechar o dia" fazem os dois
  pedidos de sempre num clique; o fechamento soma as horas lançadas no
  OptTime e sugere o que mover para amanhã.
- **Nada muda sem o seu toque.** Criar, mover e concluir tarefa, e lançar
  horas, param num cartão "Confirme antes de eu fazer"; "Agora não", ou uma
  pergunta nova com o cartão aberto, não faz nada. Nas Configurações, em
  Assistente, cada ferramenta fica livre, pergunta ou bloqueada (a bloqueada
  nem chega à IA), e o que apaga nunca fica livre. As ferramentas rodam no
  seu PC: a IA vê só o que elas devolvem para a pergunta.
- **O ISPer nota o que se repete.** A tarefa que aparece no mesmo dia da
  semana em 3 das últimas 4 semanas vira um cartão "Parece uma rotina" na
  tela Hoje, com os dias em que você a fez e como ela ficaria ("toda segunda
  às 09:00", "dias úteis"). "Criar rotina" liga a rotina; "Agora não" cala a
  sugestão por 8 semanas. Nada vira rotina sem o seu toque, e quanto mais
  você recusa, mais firme o padrão precisa ser para voltar.
- **Memória do assistente.** Nas Configurações, em Memória, ficam os fatos
  curtos que o assistente lê antes de responder ("meu gestor é o Carlos",
  "prefiro reuniões depois das 10h"): escreva, corrija com um clique, fixe no
  topo ou arquive (com Desfazer). Peça na tela Hoje, "lembra que…", e ele
  propõe guardar num cartão; sem o seu toque, nada é guardado.
- **As tarefas no celular.** O app Android ganha a aba Hoje, com o mesmo
  dia da tela Hoje do PC: escreva "amanhã às 15h ligar pro contador" e a
  tarefa aparece com o dia e a hora entendidos; conclua, mude de dia, aceite
  o que chegou das reuniões e veja as rotinas. Funciona sem o PC por perto:
  o que muda no celular vai na próxima sincronia, e o que muda no PC volta.
  Quando os dois mudam a mesma tarefa, vale a mudança mais recente, campo a
  campo, e o celular avisa quando a do PC ganhou.
- **Ditar uma tarefa no celular.** O microfone da aba Hoje transcreve no
  próprio aparelho, com o mesmo Whisper da transcrição local; o áudio não
  sai do celular.
- **Lembretes no celular.** Na hora de uma tarefa (e da tarefa do dia de
  uma rotina), uma notificação com "Concluir". Voltam sozinhos depois de
  religar o aparelho.
- **IA compatível com OpenAI.** Nas Configurações, em Inteligência, o ISPer
  passa a falar com um modelo no seu PC (Ollama, LM Studio) ou com outro
  serviço compatível com a API da OpenAI, pelo endereço, com chave opcional.
- **Conectores nas Configurações.** O OptTime entra com um token pessoal
  (preset "Assistente pessoal (ISPer)"), guardado no Credential Manager do
  Windows. "Testar conexão" mostra a conta, os escopos, se a Microsoft e o
  Azure DevOps estão conectados e avisa quando o resumo das 17:30 do OptTime
  duplicaria o lembrete da rotina.
- O banco passa para a versão 8 do schema, com as tabelas do assistente e o
  evento da agenda com que cada reunião gravada foi casada.
  Antes de migrar, o ISPer guarda uma cópia do banco como estava
  (`isper.db.v6.bak`), que abre na versão anterior do app.

### Corrigido
- **A janela de anotar tarefas (Ctrl+Alt+A) não corta mais à direita.** Com
  uma IA de nome comprido no rodapé ("Separado por gemini ·
  gemini-flash-lite-latest"), o conteúdo ficava mais largo que a janela e o
  botão Salvar e os cartões saíam da tela. Agora o nome encolhe com "…".

### Segurança
- **A captura do áudio da reunião usa o `wasapi` 0.25**, que corrige uma
  leitura além do fim de um formato de áudio (RUSTSEC-2026-0332). O ISPer não
  chamava a função afetada; a troca é preventiva. A captura e a detecção de
  chamada foram conferidas num dispositivo de verdade, com um teste novo que
  roda à mão (`--test loopback_device -- --ignored`).

## [0.25.1] - 2026-10-03

A versão CUDA passa a rodar nas placas NVIDIA RTX 20 e RTX 30, e nas GTX 16,
em que a 0.25.0 fechava na primeira transcrição. A versão CPU não muda.

### Corrigido
- **A versão CUDA roda também nas RTX 20 e RTX 30, e nas GTX 16.** Até a
  0.25.0, o instalador CUDA só trazia código para as placas RTX 40 (que as
  RTX 50 reaproveitavam): a release herdava a arquitetura única que o build
  local usa para compilar mais rápido. Numa RTX 20 ou 30, o ISPer abria e
  fechava na primeira transcrição. Agora a release compila para Turing,
  Ampere, Ada e Blackwell, e o site passa a recomendar a versão CUDA para
  essas placas assim que ela for publicada.

## [0.25.0] - 2026-10-02

A versão em que o ISPer vira uma janela só: Início, Biblioteca e
Configurações numa janela com barra lateral, com a paleta de comandos
(Ctrl+K) e a gravação sempre à mão. O app ganha a marca única, a mesma do
celular e do portal, e o ponto dela na bandeja passa a ser a luz de
gravação. E uma pessoa falando sozinha não vira mais dois participantes.

### Alterado
- **O ISPer agora é uma janela só.** Início, Biblioteca, Configurações e a
  primeira configuração moram numa janela com barra lateral, no lugar de uma
  janela para cada tela. Trocar de tela é instantâneo e não perde o que
  estava aberto: a reunião selecionada, o que você digitou nas
  Configurações, a rolagem. A janela lembra o tamanho, a posição e se estava
  maximizada. Na barra de tarefas e no Alt+Tab aparece o nome da tela
  ("ISPer — Biblioteca"). O Copilot e o indicador flutuante continuam à
  parte, porque foram feitos para ficar ao lado da reunião
  ([ADR 0020](docs/adr/0020-janela-unica.md)).
- **Uma marca só, no desktop, no celular e no portal.** O ISPer tinha três
  logos; fica a do celular — cinco barras de fala centradas e o ponto de
  gravação, o gesto do próprio indicador. O ícone do app, do instalador e da
  barra de tarefas passa a ser essa marca, e nos tamanhos pequenos ela foi
  ajustada à grade de pixels para não borrar a 16 e a 24 px
  ([assets/brand](assets/brand/README.md)).
- **Na bandeja, o ponto da marca é a luz de gravação.** Cinza enquanto o
  ISPer espera, aceso enquanto uma reunião grava. Antes um ponto vermelho era
  pintado no canto do ícone, o que com a marca nova daria dois.

### Adicionado
- **Paleta de comandos (Ctrl+K):** ir para qualquer tela ou seção das
  Configurações, gravar e encerrar a reunião, marcar momento, importar
  áudio, alternar o tema e achar uma reunião pelo título, resumo ou
  transcript. A busca não diferencia acentos.
- **Gravação sempre à mão:** a barra lateral mostra "Gravar reunião" em
  qualquer tela e, durante a gravação, o cronômetro com "Marcar" e
  "Encerrar". Depois, "Finalizando a ata…" até a ata ficar pronta.
- **Atalhos da janela:** Ctrl+1 (Início), Ctrl+2 (Biblioteca), Ctrl+3
  (Copilot), Ctrl+, (Configurações), Ctrl+B (recolher a barra lateral),
  Alt+← e Alt+→ (tela anterior e próxima, também pelos botões laterais do
  mouse) e Ctrl+/ para a lista de atalhos, com os globais junto.
- **Configurações com índice:** as seções ficam listadas ao lado, com a
  seção à vista destacada. O app abre direto na seção certa: o pedido de
  pareamento do celular leva a Celular, o Copilot sem chave leva a
  Inteligência e cada pendência do Início leva à sua seção. Ao sair com
  alterações não salvas, o item ganha um ponto e um aviso oferece salvar.
- **Soltar áudio em qualquer tela:** a janela leva os arquivos para a
  Biblioteca, que importa como antes.

### Corrigido
- **Uma pessoa falando sozinha não vira mais dois participantes.** Numa
  gravação curta de uma pessoa só (33 s no celular), a identificação de
  falantes partia a mesma voz em "Participante 1" e "Participante 2". Agora,
  depois do agrupamento, cada falante ganha uma impressão de voz tirada da
  fala dele, e falantes com a mesma voz viram um, no PC e no celular. É o
  mesmo passo que o 3D-Speaker, de onde vem o modelo de voz, usa depois do
  agrupamento, com o limiar medido em gravação real e nas fixtures: vozes
  parecidas continuam separadas, e as reuniões de teste dão os mesmos
  falantes de antes. `isper-cli diarize` passou a mostrar a semelhança entre
  as vozes (`--same-voice` muda o limiar; `ISPER_DIARIZE_SAME_VOICE` também)
  ([ADR 0005](docs/adr/0005-diarizacao-pos-hoc.md)).
- **No celular, os botões da gravação não espremem mais.** Com a gravação
  aberta, "Apagar" quebrava letra por letra quando os quatro botões não
  cabiam na largura da tela. Agora o botão que não cabe desce inteiro para a
  linha de baixo, e o mesmo vale para as outras fileiras de botões (a ata, o
  PC e os Ajustes). O app Android vai para o 0.4.1-transcricao.
- **Plural de verdade:** "1 gravação vai" e "2 gravações vão" (no lugar de
  "gravação(ões)") e "1 trecho silenciado" no celular, e "1 arquivo não
  reconhecido" no PC.

## [0.24.0] - 2026-09-27

A versão em que o celular transcreve sozinho e o Copilot fica mais rápido: sem
o PC por perto, a gravação vira ata no próprio aparelho; e, com a chave da
TypeSafe, o Copilot passa a ler cada trecho da reunião e mostra o card
segundos depois de a frase ser dita. O resumo e a busca passam a usar a
transcrição final.

### Adicionado
- **O celular transcreve sozinho (Fase 9.4).** Sem o PC por perto, a gravação
  vira ata no próprio celular, com o mesmo passe final do PC: o modelo small
  a partir de ~6 GB de memória, com os falantes separados, e o base abaixo
  disso. Por padrão, só com o celular na tomada. Nos Ajustes (a engrenagem da
  Biblioteca), dá para escolher "assim que a gravação termina" ou "só no PC",
  trocar o modelo e ligar ou desligar os falantes. "Transcrever agora" faz na
  hora, na bateria mesmo. Se a tomada sair no meio, a transcrição para e
  continua de onde parou na próxima vez, com o mesmo resultado. Uma gravação
  que o PC já recebeu não é transcrita no celular, e a ata do PC, quando
  chega, substitui a do celular. Na primeira vez, o celular baixa o modelo
  (de ~60 a ~230 MB, com os falantes), no Wi-Fi. O app Android desta etapa é
  o 0.4.0-transcricao
  ([ADR 0018](docs/adr/0018-transcricao-no-celular.md)).
- **Filtro do Copilot pelo Jev (opcional).** Com uma chave da TypeSafe
  (Configurações → Inteligência → Filtro do Copilot), cada trecho da reunião
  passa pelo Jev em ~0,4 s, e a IA só é chamada quando o trecho parece
  decisão, tarefa ou risco. A rodada olha os últimos 3 minutos, com os trechos
  marcados em destaque, e os cards chegam segundos depois de a frase ser
  dita, em vez de esperar o pulso de 45 s.
  - Medido em 450 trechos de reuniões reais: pega 92% dos momentos que viram
    card, contra 5% das frases fixas de antes, e dispensa 55% dos trechos.
  - Custa ~US$ 0,005 por hora de reunião e não usa RAM a mais.
  - Desligado por padrão. Sem a chave, sem internet ou com o crédito
    acabando, o Copilot segue como antes, e o motivo aparece no HUD.
  - Uma alternativa local, o Laya, foi medida no mesmo teste e ficou de fora
    ([ADR 0019](docs/adr/0019-filtro-do-copilot-pelo-jev.md);
    [estudo](docs/estudos/gemini-transcribe-e-jev.md)).

### Corrigido
- **O resumo por IA e a busca semântica passam a usar a transcrição final.**
  Ao fim da reunião, o título, o resumo e os vetores da busca eram feitos
  sobre a transcrição ao vivo e ficavam assim, mesmo depois de o passe final
  trocá-la pela oficial, que erra bem menos (WER de 8,45% para 5,28% no
  corpus). Agora o resumo da hora vale como provisório: quando o passe final
  termina, o ISPer refaz o resumo sobre o texto final, com as decisões
  validadas no Copilot e, como antes, sem as notas, e indexa a reunião de
  novo para a busca. O título só muda se ainda for o que o ISPer deu: um
  nome que você escolheu à mão fica. Se a IA falhar, o resumo provisório
  continua no lugar. Com provedor de IA configurado, cada reunião gravada
  passa a fazer duas chamadas de resumo em vez de uma.
- **No celular, o microfone na barra de status fica só para a gravação em
  andamento.** As notificações "Gravação salva" e "Ata pronta" usavam o mesmo
  ícone de microfone da gravação, e, depois de parar, a barra de status
  parecia dizer que ele continuava ligado. Agora cada uma tem o seu: um ✓
  para a gravação salva e uma folha para a ata. O app Android vai para o
  0.3.1-sincronia.

## [0.23.0] - 2026-09-25

A versão que conversa com o celular: o app Android grava a reunião e manda
para o PC, que transcreve e devolve a ata. E o fim da reunião ficou mais
rápido: identificar quem falou leva ~2,4× menos tempo, e achar as falas, 5×
menos.

### Adicionado
- **O ISPer no celular, primeiro passo (Fase 9.1).** O núcleo Rust compila
  para Android e ganhou uma fachada para o celular (`crates/isper-mobile`, via
  UniFFI). Um app Android de laboratório (`apps/isper-android`) mede no
  próprio aparelho o mesmo passe final do PC: tempo de cada etapa, fator de
  tempo real, memória, bateria, temperatura e, na amostra embutida, WER e
  DER. É o spike que decide o que o celular faz sozinho e o que manda para o
  PC. O APK sai do CI a cada mudança, e `tools/e2e/android-lab.ps1` roda o
  laboratório num emulador ([ADR 0014](docs/adr/0014-celular-nativo-com-nucleo-rust.md)).
- **O gravador no celular (Fase 9.2).** O app Android grava a reunião
  inteira, com a tela apagada e o app fechado, num serviço em primeiro plano
  com cronômetro, Marcar, Pausar e Parar na notificação. Começa em um toque:
  pela tela Gravar, pelo widget ou pelo bloco nas Configurações rápidas. O
  áudio vai em Ogg/Opus a 32 kbit/s: ~15 MB por hora, com a transcrição
  igual à do WAV no corpus, mesmo com ruído de sala. Se o app morrer no meio, o que foi gravado
  fica, e a gravação volta como recuperada na próxima abertura. Uma ligação
  vira um trecho marcado, sem parar a gravação. A Biblioteca do celular
  ouve, compartilha, manda ao laboratório, apaga com Desfazer e recebe áudio
  de outros apps pelo "Compartilhar". `tools/e2e/android-recorder.ps1`
  cobre gravar, cair e recuperar, e a tela apagada, num emulador
  ([ADR 0016](docs/adr/0016-gravacao-no-celular-ogg-opus.md)). Com a chave
  de assinatura configurada no repositório, o APK do CI instala por cima do
  anterior, sem desinstalar e sem apagar as gravações.
- **O ISPer lê Opus.** As mensagens de voz do WhatsApp (`.opus`, ou `.ogg`
  com Opus dentro) entram pela Biblioteca, pela pasta vigiada e pelo
  `isper-cli`, como os outros formatos.
- `isper-cli encode <áudio> <saída.opus> [--kbps 32]` converte para o formato
  do gravador do celular e mostra o tamanho por hora.
- **O celular manda as gravações para o PC, e a ata volta (Fase 9.3).** Em
  Configurações → Celular, o PC mostra um QR; no app Android, "Ler o QR do PC"
  (ou "Colar o código") pareia, depois de um "Permitir?" no PC. A partir daí,
  cada gravação vai sozinha para o PC: ao parar, ao abrir o app ou quando o
  celular volta para a mesma rede. O PC a transcreve pela fila da
  importação, com a data, os momentos marcados (★) e o nome do aparelho, e
  devolve a ata. O celular avisa "Ata pronta" e a mostra com "Compartilhar".
  A conexão é direta pela rede local (iroh: QUIC com a chave de cada lado
  fixada no pareamento) e não passa por nenhum servidor. O envio continua de
  onde parou se a conexão cair, e o arquivo é conferido pelo SHA-256. Um
  relay, opcional, cobre o celular fora da rede. A opção vem desligada; ao
  ligá-la, o Windows pergunta se o ISPer pode usar a rede
  ([ADR 0017](docs/adr/0017-sincronia-celular-pc.md), guia em
  isper.pages.dev/docs/reunioes-e-sistema/celular). O app Android desta
  etapa é o 0.3.0-sincronia.
- `isper-cli receber` faz o papel do PC (mostra o QR no terminal e guarda as
  gravações numa pasta), e `isper-cli enviar` faz o do celular: servem para
  testar um lado sem o outro.

### Alterado
- **O banco da Biblioteca ganha um formato novo, com cópia de segurança.**
  Para guardar os celulares pareados e as gravações que chegaram deles, o
  ISPer atualiza o banco na primeira vez que abrir e, antes, salva uma cópia
  dele como estava em `%APPDATA%\ISPer\isper.db.v5.bak`. A 0.22.0 e as anteriores
  não abrem o banco atualizado. Para voltar a uma delas, feche o ISPer,
  instale a versão anterior e renomeie a cópia para `isper.db`. As reuniões
  gravadas depois da atualização continuam nos arquivos `.md` em Documentos.
- **Identificar quem falou ficou ~2,4× mais rápido.** A diarização trocou o
  `sherpa-rs`, descontinuado e preso a uma thread, pelo crate oficial do
  sherpa-onnx, e passou a usar metade dos núcleos (até 8). No corpus de
  190 s com 3 vozes, o tempo caiu de ~60 s para ~25 s, com exatamente o mesmo
  resultado. Os nomes "Participante 1, 2…" aparecem bem antes no fim da
  reunião. Para medir em outra máquina: `ISPER_DIARIZE_THREADS` e
  `isper-cli diarize <áudio> --reference-turns <turnos.tsv>`, que agora
  calcula o DER ([ADR 0015](docs/adr/0015-sherpa-onnx-oficial.md)).
- O instalador leva uma DLL a menos (a `cargs.dll`, que nenhum binário
  usava).
- **O passe final acha as falas 5× mais rápido.** O VAD (Silero) roda num
  grafo minúsculo a cada 32 ms de áudio, e dividi-lo em até 4 threads custava
  mais do que ajudava: nos 190 s do corpus, 0,4 s com uma thread contra 2,1 s
  com quatro, com as mesmas regiões e o mesmo texto. No emulador Android, com
  o PC ocupado, as quatro threads chegaram a 135 s; com uma, 1,1 s.
  `ISPER_VAD_THREADS` continua valendo para medir.

## [0.22.0] - 2026-09-24

Uma versão de acabamento: o tema troca num clique, o tema e o idioma ficam
no topo das Configurações, e o Tauri recebe uma correção de segurança.

### Adicionado
- **Trocar o tema num clique.** Um botão de sol e lua no canto do Início e da
  Biblioteca troca entre o tema claro e o escuro na hora, em todas as janelas.
  "Seguir o Windows" continua nas Configurações.

### Alterado
- **Aparência e idioma no topo das Configurações.** O tema e o idioma da
  interface ficavam no fim da seção Sistema, depois de tudo, e eram difíceis
  de achar; agora têm um bloco próprio, o primeiro da janela.
- **Dependências**: tauri 2.11.6, com uma correção de segurança
  (GHSA-w28w-mhc8-qvjv: os dados de IPC de uma janela deixam de ser legíveis
  por outra, e o ISPer tem seis); tauri-plugin-single-instance 2.4.5 — abrir o
  ISPer de novo traz para a frente a janela já aberta, o que o Windows às
  vezes recusava —; e tauri-plugin-updater 2.12, em que o `allowDowngrades`
  sai do comando chamado pela página (o ISPer não o usava; uma página não
  pode mais pedir a instalação de uma versão mais antiga).

### Corrigido
- Os testes ponta a ponta (`tools/e2e`) rodam num perfil de dados próprio, em
  `%TEMP%`, e não mais sobre os dados de quem os roda. Um e2e tinha deixado
  atas de teste em `Documentos\ISPer\Reunioes`. Com `ISPER_PROFILE_DIR`, o app
  lê e grava banco, configurações, `llm.toml`, atas, backups, importação e logs
  dentro dessa pasta. Também não mexe no registro de iniciar com o Windows (um
  build de desenvolvimento regravava a entrada com o próprio caminho) e guarda
  chaves de IA num cofre à parte. Um exe que não conhece o perfil é fechado, e
  o roteiro para. A variável `ISPER_IMPORT_DIR`, que só os testes usavam, saiu.

## [0.21.0] - 2026-09-23

A Fase 9 começa pelo PC: as gravações de fora — do Plaud, do celular, de
uma reunião gravada — viram reunião na Biblioteca, com a mesma transcrição
de uma reunião gravada pelo ISPer. E o Copilot passa a guardar as suas
notas com a reunião e a só usar a IA com a janela aberta.

### Adicionado
- **Importar gravações de fora** (Fase 9.0): o que o Plaud exporta, o
  gravador do celular, a gravação de uma reunião — MP3, M4A/MP4, AAC, WAV,
  FLAC ou OGG — vira reunião na Biblioteca, com o mesmo passe final de uma
  reunião gravada, a identificação de quem falou ("Participante 1, 2…") e o
  resumo por IA, se configurado. Três caminhos: **Importar áudio** na
  Biblioteca, arrastar o arquivo para a janela, ou deixá-lo na pasta
  `Documentos\ISPer\Importar`, vigiada com o ISPer aberto (Configurações →
  Reuniões). A data vem do nome do arquivo, quando ele traz uma; o título,
  do nome, quando ele descreve a conversa. Um arquivo por vez, esperando a
  reunião em andamento terminar, com progresso e cancelamento. O mesmo áudio
  não entra duas vezes. Nada é apagado: da pasta vigiada, o arquivo vai para
  `Importados` (ou `Não importados`, com o motivo num `.txt`); a pasta é
  criada na primeira abertura. Opus ainda não é lido. Guia em isper.pages.dev/docs/reunioes-e-sistema/importar-gravacoes.
- **As notas do Copilot são salvas com a reunião.** O que você escreve na aba
  Notas entra no fim da ata, na seção "Notas da reunião", e aparece na
  Biblioteca, em "Suas notas (Copilot)". Se você continuar escrevendo depois
  do fim — com a janela ainda mostrando a reunião que acabou —, cada alteração
  também é salva nela. As notas ficam na máquina: não vão para o resumo da IA,
  só para o "Enriquecer com a reunião". O `isper-cli import` também as traz de
  volta do `.md`.

### Alterado
- **O Copilot só consome o provedor de IA com a janela aberta.** Até aqui ele
  analisava toda reunião gravada com provedor configurado, com a janela aberta
  ou não — perto de 80 chamadas por hora que ninguém estava vendo. Agora a
  leitura da conversa, os gatilhos e a memória só acontecem com a janela
  visível (mesmo atrás de outra, como ao lado do Teams); fechada, escondida
  pelo atalho ou minimizada, nada é enviado. Ao abrir a janela no meio da
  reunião, ele lê em poucos segundos o que já foi dito. A fala ao vivo e a
  dinâmica da conversa continuam sendo registradas o tempo todo.
- **O banco da Biblioteca ganha um formato novo — com cópia de segurança.**
  Para guardar as notas e de que arquivo veio uma reunião importada, o ISPer
  atualiza o banco na primeira vez que abrir e, antes, salva uma cópia dele
  como estava em `%APPDATA%\ISPer\isper.db.v3.bak`.
  A 0.20.0 e as anteriores não abrem o banco atualizado; para voltar a uma
  delas, feche o ISPer, instale a versão anterior e renomeie a cópia para
  `isper.db` — as reuniões gravadas depois da atualização continuam nos
  arquivos `.md` em Documentos.
- **Dependências**: sha2 0.11 (isper-models migrado: o digest virou um
  `hybrid_array::Array`, sem `{:x}`, e o hex sai de uma função própria com
  teste pelo vetor do FIPS 180-2), windows-sys 0.61, winreg 0.56 e
  tauri-winrt-notification 0.8 — o texto das notificações passa a ser
  escapado pelo próprio Windows, e não mais à mão —, além de clap, toml, ureq
  e crc32fast em patch. GitHub Actions: setup-node v7, upload-artifact v7,
  download-artifact v8 (hash divergente agora falha o download) e
  pnpm/action-setup v6. Os PRs do Dependabot correspondentes ficam
  supersedidos.
- **O `isper-cli` lê os formatos de gravador e de celular**: `file`, `bench` e
  `diarize` aceitam, além de WAV, MP3, M4A/MP4, AAC, FLAC e OGG, em qualquer
  taxa e número de canais. O áudio é lido em fluxo, sem carregar o arquivo
  inteiro descomprimido. Opus ainda não: a mensagem diz para converter.

### Corrigido
- **Reimportar a pasta de reuniões podia pular uma reunião** que começou no
  mesmo minuto de outra (o que acontece com gravações exportadas juntas do
  celular): o ISPer considerava as duas a mesma. Agora a comparação é pelo
  início e pelo título.
- **As decisões validadas no Copilot sumiam da ata** depois do passe final da
  transcrição e ao renomear o título ou um falante na Biblioteca: essas
  regravações montavam o `.md` a partir do banco sem a seção de decisões. Elas
  continuavam no banco e na Biblioteca, mas não no arquivo. Agora decisões e
  notas ficam sempre no fim da ata, em qualquer regravação — e também na
  exportação em Markdown.
- Com a janela do Copilot aberta de uma reunião para a seguinte, as notas da
  anterior continuavam no bloco e iam para a nova na primeira tecla.
- O `isper-cli import` tomava as decisões do Copilot de uma ata sem resumo
  pelo resumo da reunião.

## [0.20.0] - 2026-09-23

A fase 7.6: além dos dois instaladores, o ISPer passa a ter uma versão
portátil, para usar sem instalar.

### Adicionado
- **Versão portátil (zip)**, ao lado dos instaladores: a pasta do ISPer
  inteira, para usar sem instalar. Os dados ficam nas mesmas pastas da versão
  instalada. Quando sai versão nova, a versão portátil avisa e abre a página
  de download em vez de instalar por cima; o Diagnóstico mostra se o ISPer é
  a versão instalada ou a portátil.

### Corrigido
- Os seletores de *Aparência* e de *Idioma da interface* acompanham a troca
  feita em outra janela. Com as Configurações e a primeira configuração
  abertas juntas, a janela que não fez a troca mudava de cor e de idioma, mas
  o seletor continuava marcando a escolha antiga.

## [0.19.0] - 2026-09-23

A fase 7.5 inteira: o ISPer fica mais fácil de começar a usar, confortável de
dia e de noite, em português ou em inglês, e utilizável só pelo teclado.

### Adicionado
- **Tema claro.** Configurações → Sistema → *Aparência*: seguir o Windows
  (padrão), clara ou escura. Vale na hora para o Início, a Biblioteca, as
  Configurações e a primeira configuração — inclusive a barra de título —, e
  cada janela já nasce no tema certo, sem piscar. A paleta clara passa no
  contraste WCAG AA em todos os textos. O indicador flutuante e o Copilot
  continuam escuros: flutuam sobre outros apps e precisam do contraste
  próprio.
- **Interface em inglês.** Configurações → Sistema → *Idioma da interface*:
  seguir o Windows (padrão), Português (Brasil) ou English. Vale na hora, sem
  reiniciar, em todas as janelas — Início, Biblioteca, Configurações,
  Copilot e indicador —, no menu da bandeja, nos títulos das janelas, nas
  notificações e nas mensagens de erro. Números e durações seguem o idioma
  escolhido. Os nomes de falante continuam gravados como antes ("Eu",
  "Participante 1") e só a exibição muda: o `.md` e o banco não se alteram.
  O que a IA escreve (resumo, cards do Copilot, respostas e notas) continua
  em português por enquanto. O idioma da fala é outra escolha, em Ditado.
- **Primeira configuração guiada.** Numa instalação nova, o ISPer abre com
  cinco passos curtos: idioma e aparência; **microfone com medidor de nível
  ao vivo** (nada é gravado, e um microfone mudo ou bloqueado em Privacidade
  ganha um aviso claro); **modelo Whisper**, com o recomendado para a sua
  versão (GPU ou CPU) e o download ali mesmo; **atalho**, com um campo para
  experimentar o primeiro ditado; e **IA opcional**, com a chave testada na
  hora. Pular ou fechar a janela também contam como feito, e a tela Início
  assume com o checklist do que faltou. Quem já usa o ISPer não a vê; para
  refazer, Configurações → Sistema → *Refazer a primeira configuração*.
- **README em inglês** ([README.en.md](README.en.md)).

### Alterado
- **Excluir agora tem "Desfazer"** no lugar do "clique de novo para
  confirmar": reuniões e ditados na Biblioteca e modelos nas Configurações
  somem na hora e um aviso oferece *Desfazer* (ou Ctrl+Z) por 7 segundos —
  só então o app apaga de fato. Fechar a janela nesse intervalo não perde
  nada; sair do app aplica o que estava pendente.
- **Acessibilidade.** Tudo no Início, na Biblioteca, nas Configurações, na
  primeira configuração e no Copilot se faz pelo teclado, com o foco sempre
  visível — inclusive nos temas de contraste do Windows, onde o anel do ISPer
  não aparecia. As abas da Biblioteca seguem o padrão dos leitores de tela
  (as setas trocam de aba), a reunião aberta é anunciada como atual, o título
  e o nome de cada falante podem ser renomeados com Enter, e os erros são
  lidos na hora. O texto secundário do tema escuro ficou mais claro para
  passar no contraste WCAG AA.

### Corrigido
- O Início dizia que "cada bloco de ~20 s aparece assim que é transcrito" e
  que a primeira fala levava até ~30 s: desde a 0.17.0 as legendas chegam em
  segundos. O texto agora descreve o comportamento real.
- As Configurações abriam rolagem horizontal por causa de um caminho longo
  (o da pasta de logs).
- Na Biblioteca, o botão "×" de remover um ditado não tinha nome acessível
  (o leitor de tela lia só o símbolo); agora é "remover do histórico".
- A busca dentro da reunião cortava o texto de exemplo no meio; ele ficou
  curto e a dica completa aparece ao passar o mouse.

## [0.18.0] - 2026-09-22

### Adicionado
- **ISPer Copilot — decisões ao vivo na reunião.** Uma janela nova que
  acompanha a reunião enquanto ela acontece: a fala transcrita de um lado e,
  do outro, um feed de **Decisões, Ações, Riscos e Perguntas recomendadas** que
  a IA extrai da conversa. Cada card pode ser confirmado, descartado ou
  desfeito com um clique, e mostra responsável, prazo (com aviso quando o prazo
  ficou em aberto) e o instante da fala que o originou — clicar no horário pula
  para o trecho na transcrição. Abre pelo botão do Copilot no indicador
  flutuante, pelo Início, pela bandeja ou pelo atalho `Ctrl+Alt+C`.
- **O que você confirma vai para a ata.** As decisões validadas durante a
  chamada entram no Markdown da reunião numa seção própria, com responsáveis,
  prazos e a lista do que ficou sem prazo.
- **Cards em segundos, não em minutos.** Antes de gastar uma chamada de IA, o
  ISPer lê o trecho recém-transcrito procurando marcas de acordo ("então fica
  combinado"), de tarefa ("eu envio", "fica de") e de objeção ("discordo", "me
  preocupa"); quando acha, antecipa a análise. A detecção roda na máquina, sem
  rede e sem custo. A primeira leitura da reunião sai aos 20 s.
- **"Pergunte à Reunião" e bloco de notas aumentado.** Uma aba de perguntas
  sobre o que já foi dito ("qual valor o cliente citou?") e um bloco de
  anotações soltas que a IA completa com os números e as falas exatas da
  conversa, preservando a sua ordem e marcando o que não foi discutido. As
  respostas **aparecem enquanto o modelo escreve** (streaming, nos três
  providers), e o que já chegou continua na tela se a conexão cair no meio. As
  notas salvam sozinhas e voltam ao reabrir a janela.
- **Memória de reuniões passadas.** Quando o assunto da conversa muda, o
  Copilot procura no índice semântico local as reuniões anteriores que falaram
  do mesmo tema e mostra o trecho, a data e um atalho para abrir aquela reunião
  na Biblioteca. Os cards de memória ficam no topo do feed, separados do que
  está em jogo agora, e podem ser dispensados um a um. Depende da busca
  semântica estar ligada (Configurações → Inteligência) e do histórico
  indexado ("Indexar tudo"); sem ela, o Copilot segue sem memória. Só o resumo
  de uma frase do tópico sai da máquina nessa etapa.
- **Decisões e alertas na Biblioteca.** O que você validou no Copilot aparece
  no detalhe da reunião, com tipo, responsável, prazo (marcando o que ficou em
  aberto) e o horário da fala que originou cada card — clicar no horário rola o
  transcript até ali. A lista de reuniões ganhou um selo com quantas decisões
  cada uma tem.
- **Medidor de dinâmica da conversa.** Proporção de fala entre você e os
  participantes, com aviso discreto de monólogo quando você fala vários
  minutos seguidos sem pausa — a conta olha a sequência contínua, não o total
  da reunião.
- **Modo acoplado.** O Copilot cabe em 380 px de largura para ficar ao lado do
  Teams ou do Meet, com um botão de fixar por cima das outras janelas. Ao
  estreitar, as duas colunas viram uma só, e o layout escolhido volta sozinho
  quando a janela cresce.
- **Atalho global do Copilot (`Ctrl+Alt+C`).** Traz o Copilot para a frente;
  com ele já na frente, esconde — o que estiver digitado no chat e nas notas
  continua lá. Configurável em Configurações → Reuniões, como os outros três.

### Alterado
- **O banco da Biblioteca ganha um formato novo — e uma cópia de segurança.**
  Na primeira vez que abrir, o ISPer atualiza o banco para guardar as decisões
  do Copilot e, **antes disso**, salva uma cópia dele como estava em
  `%APPDATA%\ISPer\isper.db.v2.bak` (vindo de uma versão anterior à 0.15,
  `isper.db.v0.bak`). Versões anteriores à 0.18.0 não abrem o banco
  atualizado. Para voltar a uma delas: feche o ISPer, instale a versão
  anterior e renomeie a cópia para `isper.db` — as reuniões gravadas depois da
  atualização continuam nos arquivos `.md` em Documentos.
- **Legendas ao vivo ainda mais rápidas.** O bloco ao vivo passa de 6 s (teto
  12 s) para 5 s (teto 10 s), e a legenda provisória, de 2,5 s para 1,5 s. As
  duas continuam cedendo lugar quando a transcrição acumula fila, então em
  máquina lenta nada muda.
- **Ícones no lugar de emojis e símbolos de texto, em todas as janelas.** O
  indicador flutuante, o Início, a Biblioteca e o Copilot passam a usar o
  mesmo desenho de ícone de traço — emoji vinha colorido da fonte do sistema e
  destoava do resto da interface.

## [0.17.1] - 2026-09-21

### Corrigido
- **O instalador da 0.17.0 fechava o app na primeira transcrição** (ditado ou
  reunião) em CPUs sem AVX-512, com instrução ilegal (`0xc000001d`). O
  whisper.cpp compilava com `GGML_NATIVE`, que otimiza para a CPU de quem
  compila — e o runner do GitHub daquela release tinha AVX-512. As releases
  anteriores só funcionaram porque caíram em runners sem AVX-512. O build
  passa a fixar AVX2/FMA/F16C/BMI2 (`GGML_NATIVE=OFF`), o conjunto que o
  README promete, independentemente da máquina que compila.

## [0.17.0] - 2026-09-21

### Alterado
- **Legendas ao vivo mais rápidas.** O bloco ao vivo passa de 20 s (teto
  32 s) para 6 s (teto 12 s), cortado no silêncio como antes, e enquanto o
  bloco não fecha uma **legenda provisória** vai ao indicador a cada 2,5 s
  (texto mais claro; o bloco final a substitui). Se o worker acumular fila,
  a captura volta aos blocos longos até esvaziar. O passe final, que gera a
  ata, não muda — só o que aparece na tela durante a reunião.
- **Indicador flutuante mais baixo e melhor aproveitado.** A janela normal
  passa de 460×104 para 460×68 e a de legendas de 760×132 para 760×100 — a
  pílula tinha quase o dobro da altura do seu conteúdo. Em reunião a onda do
  microfone sai de cena (sobrava em 8 px, ilegível) e a fala ao vivo fica com
  a linha inteira; fora de reunião o "CC" some, porque legenda só existe em
  reunião. Trocar de modo agora reancora a pílula pelo centro e pela base, em
  vez de segurar o canto superior esquerdo.

### Corrigido
- **Os botões do indicador estouravam para fora da pílula no modo mini
  durante uma reunião.** A janela mini tinha 150×56 (113 px úteis) e a linha
  pedia 146 px — 162 passando de uma hora de reunião —, então o × (e depois
  o +) eram desenhados fora da borda arredondada. O mini passa a 192×46,
  dimensionado pelo pior caso, com o orçamento de largura documentado no
  CSS e nos `OVERLAY_*`; fora de reunião a sobra vira o status, que antes
  era um vazio de 89 px.

## [0.16.1] - 2026-09-20

### Corrigido
- **A Biblioteca ordenava por ordem de inserção, não pela data da reunião**
  (`ORDER BY m.id DESC`). Enquanto toda reunião entrava na ordem em que
  acontecia, os dois coincidiam; qualquer reunião trazida de volta pela
  reimportação abaixo aparecia fora de lugar. Agora ordena por `started_ts`.

### Adicionado
- **Reimportar reuniões da pasta** (Configurações → Sistema, e
  `isper-cli import`). O `.md` em `Documentos\ISPer\Reunioes` é gravado
  ANTES do banco e sobrevive a qualquer acidente com o índice; este caminho
  lê a pasta de volta e reinsere o que faltar — falas, horários, falantes,
  momentos marcados e o resumo da IA. É seguro repetir: o que já está na
  Biblioteca é pulado (chave: o caminho do `.md`, com a data como reserva).
  A CLI simula por padrão e só grava com `--apply`.

  O que NÃO volta é a granularidade original: o Markdown guarda parágrafos
  (falas seguidas do mesmo falante já agrupadas), então uma reunião
  reimportada tem segmentos mais longos que a original. O texto é o mesmo.

## [0.16.0] - 2026-09-18

### Adicionado
- **Passe final da reunião** — ao encerrar, o ISPer refaz a transcrição sobre
  o áudio inteiro em segundo plano e substitui a que apareceu ao vivo. Corte
  guiado por detecção de voz (Silero, 0,9 MB, baixado na primeira reunião),
  busca em feixe, contexto entre trechos e falante palavra a palavra. Medido
  no corpus de regressão: **WER 8,45% → 5,28%**, **CER 6,85% → 4,16%**,
  **DER 28,1% → 20,6%**, ao custo de 0,43× a duração da reunião (era 0,36×).
  Desligável em Configurações → Reuniões → Avançado.
- **Número de participantes** em Configurações → Reuniões: informado, o
  agrupamento corta em exatamente N grupos em vez de decidir por distância —
  a única coisa que manteve a contagem estável em reunião longa.
- **`isper-cli bench`** — roda o pipeline inteiro sobre um WAV e grava
  relatório (JSON com todos os parâmetros e métricas), transcrição bruta,
  normalizada, com falantes e palavras com horário. Com `--reference` e
  `--reference-turns` calcula WER, CER e DER. `isper-cli compare` põe duas
  rodadas lado a lado; `isper-cli score` compara dois textos.
- **Corpus de regressão** (`fixtures/reuniao-sintetica.txt` +
  `cargo run -p isper-cli --bin mkfixture`): reunião sintética de 190 s com
  três falantes, transcrição e turnos de referência gerados junto. O áudio não
  é versionado — o roteiro é.
- `docs/transcription-pipeline.md`: arquitetura, parâmetros com origem
  declarada, evidência de cada decisão e como medir.

### Corrigido
- **"Participante 255"**. A causa não era o `u8`: o agrupamento do sherpa-onnx
  usa ligação completa sobre distância de cosseno, e a contagem de grupos
  cresce com a DURAÇÃO da reunião, não com o número de pessoas. Medido na
  mesma reunião de 3 falantes: 7 grupos em 3 min e **34 em 19 min** com o
  limiar antigo (0,3) — extrapolando para 2 h, ~200. Três mudanças: limiar
  passa a 0,5 (o default do próprio sherpa-onnx; o 0,3 fora calibrado numa
  fixture de duas vozes sintéticas), grupos com menos de `max(6 s, 2% da
  fala)` são absorvidos pelo vizinho temporal, e uma contagem implausível
  (>12) não é mais publicada em silêncio: vira aviso e os rótulos genéricos
  ficam. `speaker` virou `u32` — saturar em 255 transformava o sintoma em
  rótulo.
- **Palavra partida entre blocos** (`manual` → `anual`). O corte ao vivo
  procurava a janela de menor energia do último 1,5 s, sem exigir que fosse
  silêncio — e menor energia existe no meio de uma palavra. Agora o ponto
  precisa estar abaixo de 15% do volume do bloco e de um piso absoluto; sem
  silêncio, o buffer segue até 32 s e o corte forçado é contado.
- **Áudio emendado na diarização**. Só o canal dos participantes era gravado,
  sem os blocos silenciosos, colados uns nos outros — o segmentador via troca
  de voz onde havia emenda. Agora os dois canais são gravados inteiros, e a
  posição no arquivo é o instante da reunião (o que não chegou vira silêncio).
- **Falante errado quando duas pessoas falam no mesmo segmento**: a atribuição
  era por segmento do Whisper, com o falante de maior sobreposição levando a
  fala inteira. Agora é por palavra, com alisamento das trocas curtas demais
  para serem reais (o que causava troca de falante no meio de uma frase).
- `best_of` era 1 no motor; o default do whisper.cpp é 5, e com 1 o
  *temperature fallback* não tem candidato para escolher.
- Idioma "pt-br" chegava cru ao whisper.cpp, que só conhece códigos de duas
  letras — a inferência inteira falhava. Agora é reduzido a "pt".
- Os logs do whisper.cpp e do ggml passam pelo `tracing` em vez do stderr, e
  ficam em WARN por padrão: em INFO eles eram 42% do arquivo de log (carga do
  modelo, buffers, uma linha por região de fala do VAD) e enterravam o que
  interessa. `RUST_LOG=whisper_rs=info` traz tudo de volta.

### Segurança
- `rustls` 0.23.43 → 0.23.45 (RUSTSEC-2026-0285): a versão anterior aceitava
  mensagens de handshake TLS 1.3 no nível de criptografia errado. Chega até
  aqui como dependência transitiva do atualizador e do cliente HTTP; o
  handshake continua autenticado, então não dá para alterar a conexão — mas a
  correção é de graça.

### Alterado
- O motor carrega o modelo com alinhamento DTW (timestamps por token bem mais
  precisos, +37 MB de VRAM medidos com `large-v3-turbo-q5_0`).
- Os parâmetros do pipeline saíram do código para estruturas serializáveis
  (`DecodeConfig`, `VadOptions`, `WindowOptions`, `AlignOptions`,
  `ChunkOptions`, `DiarizeOptions`) — é o que o `bench` grava e edita.
- `tools/e2e/meeting.ps1` espera o passe final terminar e confere que ele
  substituiu a transcrição do ao vivo, preservando os momentos marcados.

## [0.15.0] - 2026-09-13

### Adicionado
- Fase 7.3 (segurança e confiança do binário), primeira parte:
  - **Release no GitHub Actions** (`release.yml`): as duas variantes do
    instalador compiladas em runners do GitHub (a GPU com o CUDA Toolkit
    instalado no runner), SBOM CycloneDX, `SHA256SUMS.txt`, assinatura do
    atualizador e publicação da release no push da tag — exigência da SignPath
    Foundation para a futura assinatura Authenticode, cujo job já está no
    pipeline, pulado até a aprovação. `scripts/release.ps1` vira caminho de
    reserva; `docs/RELEASE.md` descreve o processo.
  - **SBOM** (`ISPer_<v>_sbom.cdx.json`) e **somas SHA-256** publicados com
    cada release; a v0.14.0 recebeu os dois retroativamente.
  - `SECURITY.md` (relato privado de vulnerabilidade pelo GitHub, agora
    habilitado), `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` e modelos de issue e
    PR; alertas e atualizações de segurança do Dependabot habilitados.
  - Política de assinatura de código no README, nos termos da SignPath
    Foundation (candidatura enviada em 13/09).
- Fase 7.4 (dados e observabilidade responsável):
  - **Retenção** (Configurações → Sistema → *Guardar reuniões e ditados por*):
    30, 90, 180 dias ou 1 ano — o ISPer apaga do banco e da pasta de Reuniões
    o que passou do prazo, ao abrir, uma vez por dia e ao encurtar o prazo.
    **O padrão é para sempre**, como sempre foi: nada é apagado sem que o
    usuário escolha um prazo e confirme na tela; antes de apagar, um backup
    automático do banco é gravado em `Documentos\ISPer\Backups` (ficam os três
    últimos).
  - **Backup do banco** com um clique (`Documentos\ISPer\Backups\isper-<data>.db`,
    cópia íntegra mesmo com o app aberto) e instrução de restauração.
  - **Exportar diagnóstico**: um `.zip` em `Documentos\ISPer` com o
    diagnóstico, versões (ISPer, Tauri, WebView2, Windows), `config.toml` e
    `llm.toml` (sem chaves — elas ficam no Credential Manager), métricas e
    os três últimos logs, com as linhas de texto ditado removidas.
  - **Métricas locais** no Diagnóstico: ditados e blocos de reunião dos
    últimos 30 dias — quantidade, falhas, p50/p95 da inferência e fator de
    tempo real. Ficam no banco; nada é enviado a lugar nenhum.
  - Banco com **schema versionado** (`PRAGMA user_version`, migrações em
    transação; um banco de versão mais nova é recusado em vez de alterado) e
    `config.toml` versionado (`config_version`, migração explícita).

### Alterado
- O arquivo de log (`%LOCALAPPDATA%\com.isper.desktop\logs\isper.log.<data>`)
  passa a **JSON Lines** — um objeto por linha, com `timestamp`, `level`,
  `message` e os campos do evento; filtra-se com PowerShell ou jq. O log no
  terminal continua em texto.

## [0.14.0] - 2026-09-11

### Adicionado
- Fase 7.2 (testes que provam robustez):
  - **110 testes automatizados** (eram 58): provider de IA falso para testar
    resumo, título, polimento e insights sem rede; testes *golden* das
    exportações (Markdown, SRT e DOCX comparados byte a byte —
    `ISPER_UPDATE_GOLDEN=1` regenera); testes de propriedade (`proptest`) da
    busca literal no SQLite, do corte em silêncio dos blocos e do VAD por
    energia; 19 testes no app (configuração, migração de pastas, posição do
    indicador, atalhos, atualizador) e 4 na CLI — todos no CI.
  - **Cobertura como tendência** (`coverage.yml`: cargo-llvm-cov → sumário do
    job, lcov e Coveralls, sem bloquear PR) e **smoke noturno** do app real num
    runner Windows (`e2e-nightly.yml`).
  - `tools/e2e/soak.ps1`: reunião longa medindo a memória do processo (o soak
    de 2 h do ROADMAP), e `docs/TESTES.md` com a estratégia de testes e o
    roteiro de validação manual dos casos de áudio e tela.

### Corrigido
- **Fone desconectado no meio da reunião** (ou dispositivo invalidado depois
  de uma suspensão): a captura do microfone é reaberta sozinha — cai para o
  microfone padrão — e a reunião continua; antes o canal "Eu" ficava mudo até
  o fim. No ditado, um microfone que para de entregar encerra a gravação com o
  que foi capturado, em vez de ficar presa até soltar a tecla.
- Erros de áudio do Windows vêm com a explicação em português: dispositivo em
  uso exclusivo por outro app, desconectado, formato não aceito, nenhum
  dispositivo.
- Indicador flutuante: a posição lembrada é conferida contra os monitores
  atuais ao abrir — monitor desligado ou escala/resolução trocada não deixa
  mais o indicador fora da tela.

### Alterado
- **Áudio dos participantes em disco** durante a reunião (`%TEMP%\ISPer`,
  apagado ao fim): a memória de uma reunião longa fica estável em vez de
  crescer ~115 MB por hora; a identificação de falantes lê o arquivo uma vez,
  depois.
- `clippy::unwrap_used` em todo o workspace: nenhum `unwrap()` em código de
  produção; um mutex envenenado por um pânico em outra thread não derruba mais
  o app (`lock_or_recover`).
- Configurações: uma única regra de validação (`AppConfig::normalize`) para a
  tela e para o `config.toml` editado à mão — um valor fora da lista volta ao
  padrão em vez de ser gravado; termos repetidos no dicionário somem.
- Fase 7.1 (qualidade automatizada) concluída — só engenharia, nada muda para
  quem usa o app:
  - **Versão numa só fonte**: o `tauri.conf.json` deixou de repetir a versão
    (o Tauri lê do `Cargo.toml` do app); `release.ps1` e `release.yml`
    conferem só o `Cargo.toml` e recusam um `version` que volte ao
    `tauri.conf.json`.
  - **Toolchain fixo**: `rust-toolchain.toml` (1.98.0 com rustfmt e clippy) —
    a mesma versão na máquina de quem desenvolve e no CI, que passa a ler o
    canal do arquivo; `rustfmt.toml` (estilo da edição 2024) e `.editorconfig`.
  - **App na edição 2024** (os crates já estavam): migração mecânica, sem
    mudança de comportamento; `let`-chains onde o clippy novo pediu.
  - **Dependências**: sysinfo 0.39, toml 1, dirs 6, crossbeam-channel 0.5.17
    e **ureq 3** (isper-llm e isper-models migrados: agente com timeout
    global, erros 4xx/5xx lidos com o corpo da resposta, download em
    streaming sem limite de tamanho). GitHub Actions: checkout v7 e
    gitleaks-action v3. Os PRs do Dependabot correspondentes ficam
    supersedidos.
  - **Higiene**: `loopdump.wav` (7,7 MB, captura de teste da Fase 4) saiu do
    versionamento — o arquivo local fica e o histórico não é reescrito.
  - **Branch `main` protegida** por ruleset do GitHub: sem push direto, sem
    force-push nem exclusão, histórico linear e PR obrigatório com os três
    checks do CI verdes. Toda mudança entra por branch + PR — as do
    mantenedor e as do Dependabot.

## [0.13.0] - 2026-09-10

### Adicionado
- **Detecção de chamada do Teams → "Gravar transcrição?"** (fecha o último
  item da Fase 4). O ISPer sonda as sessões de áudio do Windows a cada 4 s:
  em chamada, o Teams (ou um filho WebView2 dele) mantém o microfone aberto.
  Com histerese (~8 s para começar, ~24 s para terminar), ao detectar a
  chamada avisa por três canais — toast do Windows (clicar grava), banner na
  tela Início e aviso no indicador — e, quando a chamada termina com a
  gravação ligada, pergunta se encerra. Modos em Configurações → Reuniões:
  avisar (padrão), gravar automaticamente (e encerrar sozinho) ou não detectar.
  `isper_core::calls` (sondagem + `CallTracker` testado) e `calls.rs` no app.
- **Insights ao vivo** (Fase 5): durante a reunião, a cada 3/5/10 min os
  últimos ~15 min de transcrição vão ao provider de IA com as perguntas que
  importam enquanto ainda dá tempo — pendências, compromissos de "Eu",
  decisões, perguntas em aberto — e a resposta anterior é consolidada em vez de
  recomeçar. Painel no card de reunião do Início, com "Atualizar agora"
  (funciona como rodada avulsa mesmo com o recurso desligado). Rodadas sem
  fala nova são puladas. Opt-in em Configurações → Inteligência.
  `isper_llm::insights` (prompt testado com um `LlmProvider` falso).
- **Busca semântica** (Fase 5): reuniões e ditados viram vetores (embeddings)
  guardados no SQLite ao lado do texto (tabela `embeddings`, com o modelo que
  os gerou); a Biblioteca ganha o botão "Semântica", que acha pelo sentido
  ("quando falamos do orçamento?") e abre a reunião já rolada no trecho.
  Decisão de provider: **Gemini** (`gemini-embedding-001`, free tier, reutiliza
  a chave do Gemini) ou **qualquer endpoint compatível com OpenAI** — o que
  inclui o **Ollama local** (`nomic-embed-text`, `bge-m3`), 100% na máquina e
  sem chave. Cada reunião salva e cada ditado colado é indexado em segundo
  plano; "Indexar tudo" cobre o histórico e descarta vetores de modelos antigos.
  `isper_core::embed` (recorte em trechos, cosseno), `isper_llm::embeddings`,
  `search.rs` no app.
- **Indicador flutuante fixo**: o botão "Indicador" do Início e o item da
  bandeja agora alternam mostrar/ocultar, e em repouso o indicador fica na
  tela até você ocultá-lo (× nele, botão ou bandeja), mostrando "pronto ·
  atalho". Antes ele aparecia por 2,5 s e sumia.
- Janela de Configurações redimensionável (mínimo 480×520), como a Biblioteca.
- Fase 7 (maturidade de engenharia) no ROADMAP. Primeiro item entregue:
  `cargo clippy --workspace --all-targets -- -D warnings` no CI com
  `[workspace.lints]` compartilhado por todos os crates, `cargo deny`
  (vulnerabilidades, licenças permitidas, duplicatas, origens) com
  `deny.toml`, Dependabot (Cargo + GitHub Actions, PRs semanais agrupados) e
  gitleaks no CI.

### Alterado
- Início: o botão de gravar reunião ganhou respiro antes da lista de atalhos e
  os chips ("GPU · CUDA", "chave guardada"…) deixaram de colar no texto.
- Biblioteca: a aba Ditados ocupa a janela inteira (o painel de detalhe não
  tinha o que mostrar e a coluna de 340 px espremia o texto com barra
  horizontal); as linhas se reorganizam em janelas estreitas.
- CSP fechada para atributos de estilo: `style-src-attr` saiu da política e
  nenhum HTML usa mais `style="…"` (36 atributos e dois `style.cssText`
  virarem classes; a entrada escalonada usa `data-i`). Item 7.1 do ROADMAP.
- `MeetingStore::save_dictation` devolve o id da linha; `LlmSettings` ganha a
  seção `[embeddings]` (a CLI `llm use` a preserva).
- CSP real nas janelas do app (`default-src 'self'` + origens do IPC/asset do
  Tauri) no lugar de `csp: null`; scripts e estilos inline continuam
  funcionando porque o Tauri injeta os hashes no empacotamento. Violações
  de CSP entram em `window.__isperErrors`, que o smoke test e2e verifica em
  cada janela — um recurso bloqueado não falha mais em silêncio. Atributos
  `style="…"` seguem permitidos (`style-src-attr 'unsafe-inline'`): o Tauri
  injeta hashes em `style-src`, o que desliga o `'unsafe-inline'` dessa
  diretiva — o smoke test pegou 29 bloqueios nas Configurações antes disto.

## [0.12.2] - 2026-09-10

### Alterado
- Dados locais (modelos e logs) mudaram de `%LOCALAPPDATA%\ISPer` para
  `%LOCALAPPDATA%\com.isper.desktop`, o identificador do app. A pasta antiga
  é a pasta padrão de instalação por usuário do Tauri: quando o registro não
  aponta para uma instalação anterior, o instalador coloca o programa dentro
  da pasta de dados, ao lado dos modelos, e ficam duas cópias do ISPer na
  máquina — foi o que aconteceu. O app move a pasta antiga sozinho na primeira
  abertura e registra a mudança no log.

### Corrigido
- Causa real do "nenhum modelo instalado" visto após a atualização para a
  0.12.0: o modelo copiado durante o desenvolvimento ficou numa pasta
  virtualizada do assistente de desenvolvimento (um app empacotado, que
  redireciona as escritas em AppData), e o ISPer do usuário nunca o teve. Não
  era defeito do app; a robustez da 0.12.1 fica.

## [0.12.1] - 2026-09-10

### Alterado
- Modelos, logs, configurações e banco deixaram de depender das variáveis de
  ambiente `LOCALAPPDATA`/`APPDATA`/`USERPROFILE`: as pastas vêm da API de
  pastas conhecidas do Windows, com as variáveis como reserva; o Diagnóstico e
  o log avisam quando uma delas falta. A suspeita que motivou a mudança (um
  processo aberto sem `LOCALAPPDATA`) não se confirmou — ver 0.12.2.

## [0.12.0] - 2026-09-10

### Adicionado
- Variante **CPU** do instalador (`ISPer_<v>_x64-cpu-setup.exe`), para máquinas
  sem GPU NVIDIA, com canal próprio de atualização (`latest-cpu.json`).
- Runtime do Visual C++ (`msvcp140`, `vcruntime140`, `vcruntime140_1`) dentro
  dos instaladores: uma máquina limpa não precisa mais do redistribuível.
- Pânicos registrados no arquivo de log (mensagem, local, thread e backtrace);
  antes o processo sumia sem rastro.
- Testes ponta a ponta no repositório (`tools/e2e`): smoke, reunião com a
  fixture de duas vozes e atualizador com servidor local, todos via CDP.
- `CHANGELOG.md` e workflow `release.yml`: a tag da release precisa bater com
  os manifests e ter seção aqui; o CI roda de novo sobre a tag.

### Alterado
- `scripts/release.ps1` gera as duas variantes em `dist\v<versão>\`, usa a
  seção do CHANGELOG como notas, exige árvore do git limpa e CI verde no commit
  antes de publicar.
- As DLLs do CUDA saíram do `tauri.conf.json` base e foram para
  `tauri.gpu.conf.json`: `cargo build` de desenvolvimento não copia mais
  500 MB de DLLs a cada build.

## [0.11.1] - 2026-09-10

### Corrigido
- O app instalado pela 0.11.0 não abria: faltavam no instalador as DLLs do
  sherpa-onnx (`sherpa-onnx-c-api`, `onnxruntime`, `cargs`) que o executável
  importa. Descoberto ao instalar pelo `setup.exe` e validar a primeira
  atualização automática, que funcionou de ponta a ponta.
- Processo de publicação: checagens do GitHub sem depender do stderr, notas
  com aspas por arquivo, republicação de artefatos já gerados (`-SkipBuild`).

## [0.11.0] - 2026-09-10

### Adicionado
- Instalador NSIS com **atualização automática assinada** (minisign) a partir
  das releases do GitHub: checagem 45 s depois de abrir e uma vez por dia,
  banner no Início, "Verificar agora" em Configurações → Sistema.
- **Comandos de voz** no ditado: "nova linha", "novo parágrafo", pontuação,
  "apagar isso", "tudo em maiúsculas/minúsculas".
- **Legendas ao vivo** como modo do indicador flutuante (botão CC).
- **Momentos marcados** (Ctrl+Alt+K ou ★): seção no Markdown e no DOCX, chips
  na Biblioteca e prioridade no resumo por IA.

### Alterado
- Transcrição mais limpa: filtro de alucinações do Whisper (frases de legenda,
  loops, só símbolos, `no_speech_prob` > 0,75) e correção por semelhança com o
  dicionário pessoal, no ditado e nas reuniões.

## [0.10.0] - 2026-09-09

### Adicionado
- Notificação do Windows ao salvar a reunião (clicar abre a Biblioteca), em vez
  de abrir o arquivo; toast silencioso quando os falantes são identificados.
- Logs em arquivo com rotação diária (`%LOCALAPPDATA%\ISPer\logs`, 14 dias) e
  painel de Diagnóstico em Configurações → Sistema.
- CI no GitHub Actions (formatação, testes, checagem do app sem CUDA).

### Alterado
- Sair com reunião em andamento encerra e salva antes de fechar.
- SQLite em modo WAL com `busy_timeout`; `config.toml` gravado de forma atômica;
  áudio dos participantes guardado em 16 bits (metade da memória).
- App reorganizado em módulos por responsabilidade.

## [0.9.0] - 2026-09-09

### Adicionado
- Transcrição ao vivo no Início, título automático por IA, parágrafos por
  falante, diarização em segundo plano, renomear participantes, copiar e
  exportar (Markdown, SRT, DOCX), atalho global de reunião com ícone vermelho
  na bandeja, polimento do ditado por IA (opcional), escolha do microfone e
  captura livre de atalho.

## [0.8.0] - 2026-09-09

### Adicionado
- Indicador flutuante com prioridade acima de qualquer janela (reafirmado via
  `SetWindowPos` enquanto visível).
- Busca com destaque dentro da transcrição de uma reunião.

## [0.7.0] - 2026-09-08

### Adicionado
- Design system (`base.css`, `ui.js`): microinterações, animações que respeitam
  `prefers-reduced-motion`, fontes OFL locais.

## [0.6.0] - 2026-09-08

### Adicionado
- Tela Início: estado do motor, atalhos, reunião com cronômetro, checklist e
  reuniões recentes.

### Corrigido
- Congelamento ao abrir janelas a partir de comandos síncronos na thread
  principal (Biblioteca em branco, indicador travado).

## [0.5.0] - 2026-09-02

### Adicionado
- Primeiro instalador NSIS (por usuário) com as DLLs de runtime do CUDA.
- Loopback por processo (só o Teams), diarização com sherpa-onnx, Biblioteca
  de reuniões e ditados, indicador arrastável com modo mini.

[Unreleased]: https://github.com/Marcus-Boni/ISPer/compare/v0.33.0...HEAD
[0.33.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.32.0...v0.33.0
[0.32.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.31.0...v0.32.0
[0.31.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.30.0...v0.31.0
[0.30.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.29.0...v0.30.0
[0.29.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.28.0...v0.29.0
[0.28.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.27.0...v0.28.0
[0.27.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.26.0...v0.27.0
[0.26.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.25.1...v0.26.0
[0.25.1]: https://github.com/Marcus-Boni/ISPer/compare/v0.25.0...v0.25.1
[0.25.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.24.0...v0.25.0
[0.24.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.23.0...v0.24.0
[0.23.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.22.0...v0.23.0
[0.22.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.21.0...v0.22.0
[0.21.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.20.0...v0.21.0
[0.20.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.19.0...v0.20.0
[0.19.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.18.0...v0.19.0
[0.18.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.17.1...v0.18.0
[0.17.1]: https://github.com/Marcus-Boni/ISPer/compare/v0.17.0...v0.17.1
[0.17.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.16.1...v0.17.0
[0.16.1]: https://github.com/Marcus-Boni/ISPer/compare/v0.16.0...v0.16.1
[0.16.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.14.0...v0.15.0
[0.14.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.12.2...v0.13.0
[0.12.2]: https://github.com/Marcus-Boni/ISPer/compare/v0.12.1...v0.12.2
[0.12.1]: https://github.com/Marcus-Boni/ISPer/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/Marcus-Boni/ISPer/compare/v0.11.1...v0.12.0
[0.11.1]: https://github.com/Marcus-Boni/ISPer/releases/tag/v0.11.1
