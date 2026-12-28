# pipeline

Utilitários determinísticos (sem LLM). A rota `data/route.json` é escrita à mão;
as notas de pesquisa ficam em `pipeline/state/facts/act-N.json` (lista de
`{id, statement, kind, area, urls}`), e toda URL citada num passo deve aparecer nelas.

- `poe2route areas [--dry-run]`: baixa o RePoE e grava `data/areas.json`.
- `poe2route validate [--offline] [--acts 1,2]`: valida a rota (schema, cobertura, recompensas, marcações, fontes, cópia literal).
  Só online, confere também se os arquivos de `layouts` existem no commit fixo de cada fonte (falha do
  GitHub é aviso, não erro).
- `poe2route sources [--out ARQ] [--mark-seen [--from ARQ]]`: confere as datas de edição das páginas do
  poe2wiki e do Maxroll citadas pela rota (o poe2db fica de fora) e lista o que mudou desde a última
  revisão, registrada em `state/sources-seen.json`. Falha de rede aparece como `falha DOMÍNIO` e não conta
  como mudança. Para revisar: `--out ARQ` antes de reler as páginas e, depois, `--mark-seen --from ARQ`,
  para que uma edição feita durante a revisão volte a aparecer.
- `poe2route check --state ARQ [--issue --assignee LOGIN]`: confere áreas, rota e datas das páginas, lê e
  regrava o estado em ARQ e imprime o relatório. Uma fonte só vira aviso por falha depois de 3
  conferências seguidas sem resposta útil. Com `--issue` (exige o `gh` autenticado) mantém uma única
  issue com a etiqueta `guias-em-dia`: cria, atualiza, reabre ou fecha. Sai com 0 mesmo com mudanças ou
  falhas de rede; erro do `gh` ou do programa derruba a execução.

O workflow `guides-check.yml` roda o `check --issue` todo dia às 9h17 UTC (6h17 em Brasília), guardando
o estado num artefato.

## Códigos de saída

- 0: sucesso (avisos não falham).
- 1: erros de validação, ou `data/route.json` ausente.
- 2: falha de coleta (rede, resposta inválida) ou argumento inválido; em `sources`, falha em qualquer domínio.
