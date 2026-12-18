# pipeline

Utilitários determinísticos (sem LLM). A rota `data/route.json` é escrita à mão;
as notas de pesquisa ficam em `pipeline/state/facts/act-N.json` (lista de
`{id, statement, kind, area, urls}`), e toda URL citada num passo deve aparecer nelas.

- `poe2route areas [--dry-run]`: baixa o RePoE e grava `data/areas.json`.
- `poe2route validate [--offline] [--acts 1,2]`: valida a rota (schema, cobertura, recompensas, marcações, fontes, cópia literal).

## Códigos de saída

- 0: sucesso (avisos não falham).
- 1: erros de validação, ou `data/route.json` ausente.
- 2: falha de coleta (rede, resposta inválida) ou argumento inválido.
