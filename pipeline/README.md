# pipeline

Utilitários determinísticos (sem LLM). A rota `data/route.json` é escrita à mão;
as notas de pesquisa ficam em `pipeline/state/facts/act-N.json` (lista de
`{id, statement, kind, area, urls}`), e toda URL citada num passo deve aparecer nelas.

- `poe2route areas [--dry-run]`: baixa o RePoE e grava `data/areas.json`.
- `poe2route validate [--offline] [--acts 1,2]`: valida a rota (schema, cobertura, recompensas, marcações, fontes, cópia literal).
- `poe2route sources [--out ARQ] [--mark-seen [--from ARQ]]`: confere as datas de edição das páginas do
  poe2wiki e do Maxroll citadas pela rota (o poe2db fica de fora) e lista o que mudou desde a última
  revisão, registrada em `state/sources-seen.json`. Falha de rede aparece como `falha DOMÍNIO` e não conta
  como mudança. Para revisar: `--out ARQ` antes de reler as páginas e, depois, `--mark-seen --from ARQ`,
  para que uma edição feita durante a revisão volte a aparecer.

## Códigos de saída

- 0: sucesso (avisos não falham).
- 1: erros de validação, ou `data/route.json` ausente.
- 2: falha de coleta (rede, resposta inválida) ou argumento inválido; em `sources`, falha em qualquer domínio.
