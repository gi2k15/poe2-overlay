# Guias em dia: o GitHub confere, o autor atualiza, o app oferece a versão nova

Data: 2026-12-24 · **Status: aguardando aprovação do Bruno**

## Por quê

O Bruno pode ficar muito tempo sem jogar, e a rota envelheceria sem que ele nem os outros jogadores soubessem.

## Objetivos

- O Bruno recebe um aviso quando o jogo ou os guias usados como fonte mudam, sem precisar rodar nada.
- Atualizar continua sendo um comando no PC dele (`scripts/update-guides`), seguido de revisão, commit e push.
- O jogador só recebe um aviso: quando há uma versão nova da rota publicada no GitHub. Um clique a aplica.

## Não-objetivos

- IA no GitHub, API paga ou login guardado lá; systemd; publicar texto sem revisão.
- Avisar o jogador de que o jogo ou as fontes mudaram: isso vai só para o Bruno. O app só consulta a rota publicada.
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
4. **No app, ao abrir:** compara a rota em uso com a publicada na `main`, em segundo plano.
   - **Diferente:** aviso no overlay e botão "Atualizar guias" no guia completo e na bandeja. O clique baixa e aplica sem reiniciar, mantendo o progresso. Substitui o download automático de hoje.
   - **Igual ou sem rede:** nada aparece.

## Riscos

- O GitHub desativa agendamentos em repositório público após 60 dias sem atividade, justamente o caso de o Bruno ficar longe. O plano precisa testar uma forma de a própria conferência se manter ativa; se não houver, dizer isso ao Bruno antes de seguir.
- A wiki ou o Maxroll podem recusar acessos vindos do GitHub. **Primeira tarefa do plano:** testar isso num workflow manual. Falha de rede nunca conta como mudança; várias seguidas viram aviso ao Bruno.
- Uma página pode mudar sem afetar a rota. O Bruno roda o script e o aviso fecha.

## Decisões minhas (para o Bruno corrigir)

- Conferência diária.
- Se o Bruno demorar a atualizar, o jogador não é avisado de que a rota pode estar velha (consequência do aviso único, pedido por ele em 24/12).
- `auto_update_data = false` desliga também a consulta do app.
