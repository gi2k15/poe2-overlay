# Guias em dia: o GitHub confere, o autor atualiza, o app avisa

Data: 2026-12-24 · **Status: aguardando aprovação do Bruno**

## Por quê

O Bruno pode ficar muito tempo sem jogar, e a rota envelheceria sem que ele nem os outros jogadores soubessem.

## Objetivos

- O Bruno recebe um aviso quando o jogo ou os guias usados como fonte mudam, sem precisar rodar nada.
- Atualizar continua sendo um comando no PC dele (`scripts/update-guides`), seguido de revisão, commit e push.
- O jogador vê quando a rota pode estar desatualizada e recebe a nova com um clique.

## Não-objetivos

- IA no GitHub, API paga ou login guardado lá; systemd; publicar texto sem revisão.
- Geração da rota no PC do jogador (considerada e descartada: exige IA em cada máquina).

## Abordagens consideradas

- **GitHub confere e avisa o autor (escolhida pelo Bruno):** sem custo e com revisão; o texto só muda quando ele rodar o script.
- **Mais um botão para o jogador gerar a própria rota:** ajuda só quem tem o Claude Code; pode vir depois.
- **IA no GitHub publicando sozinha:** exige API paga ou login guardado, e um erro iria direto para todos.

## Design

1. **Conferência diária no GitHub Actions**, só com o código determinístico do `pipeline/`. Compara:
   - as áreas do jogo (RePoE) com `data/areas.json`;
   - a rota com o validador online (recompensas da wiki incluídas);
   - a data de edição das páginas citadas (wiki e Maxroll) com a última revisão feita pelo Bruno, guardada em `pipeline/state/sources-seen.json`. O poe2db não informa data e fica de fora.
2. **Aviso ao autor:** uma única issue no repositório, atribuída ao Bruno (o GitHub notifica), com o que mudou e o comando a rodar. É atualizada enquanto houver pendência e fechada sozinha quando tudo voltar a conferir. Só a versão do jogo mudar não gera aviso.
3. **Atualização:** `scripts/update-guides` passa a incluir no relatório as fontes mudadas e a gravar `sources-seen.json` quando a rota termina válida. O resto não muda.
4. **Situação para o app:** a conferência grava `status.json` (data, versão do jogo conferida, zonas afetadas, situação) numa branch separada, `status`. A `main` só recebe commits do Bruno, sem conflito com os dele.
5. **No app, ao abrir:**
   - **Rota nova publicada:** aviso no overlay e botão "Atualizar guias" no guia completo e na bandeja. O clique baixa e aplica sem reiniciar, mantendo o progresso. Substitui o download automático de hoje.
   - **Conferência com pendência:** aviso discreto de que a rota pode estar desatualizada na versão X do jogo, com as zonas afetadas quando conhecidas.
   - **Última conferência com mais de 14 dias:** aviso de que a rota não é conferida desde a data Y. Cobre a conferência parada.
   - **Sem rede:** nada aparece.

## Riscos

- O GitHub desativa agendamentos em repositório público após 60 dias sem atividade. Não sei se os commits na branch `status` contam. O aviso dos 14 dias cobre o jogador se ela parar.
- A wiki ou o Maxroll podem recusar acessos vindos do GitHub. **Primeira tarefa do plano:** testar isso num workflow manual. Falha de rede nunca conta como mudança; várias seguidas viram aviso ao Bruno.
- Uma página pode mudar sem afetar a rota. O Bruno roda o script e o aviso fecha.

## Decisões minhas (para o Bruno corrigir)

- Conferência diária; 14 dias para o aviso de conferência antiga.
- Fonte editada, sozinha, avisa só o Bruno; o jogador só é avisado de áreas ou recompensas mudadas.
- `auto_update_data = false` desliga também essas consultas do app.
