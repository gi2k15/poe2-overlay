# Chefes e loot nos guias

## Intenção
Em cada mapa o jogador vê quais chefes existem, inclusive os opcionais, e o que cada um dá, para decidir se vale o desvio e não sair sem pegar o loot.

## Objetivos
- Todo chefe de área da rota tem um passo próprio; os puláveis são `optional: true`.
- O loot do chefe vai no campo `reward` do passo (o app já o mostra como "Recompensa:" no overlay e no F11).
- **Garantido:** item de quest, gemas, livros, bônus permanente.
- **Pode cair:** únicos, só quando uma fonte afirmar que aquele chefe os derruba, escritos como "pode cair {…}".
- Chefe sem loot documentado fica sem `reward`. Nada é deduzido.

## Fora do escopo
Loot comum ou aleatório, tabelas completas de drop, mecânicas de luta, mudanças no app, no schema da rota e no validador.

## Restrições
- Segue as regras atuais da rota: ao menos 2 domínios por passo, URLs presentes em `pipeline/state/facts/act-N.json`, texto próprio (sem cópia).
- A marcação `{buff:}` continua restrita a recompensas permanentes, que o validador confere com a wiki.
- O poe2wiki bloqueia leitura de página (Anubis); a API (`api.php`) responde.
- Não há fonte estruturada de "qual chefe derruba qual único" (campos `drop_monsters` vazios na wiki). A lista de "pode cair" será curta e pode ficar vazia.

## Abordagens
- **A. Bloco "Chefes" por mapa:** passos mais limpos e validador conferindo chefe faltando; exige mudar app, schema e validador.
- **B. Texto nos passos (escolhida pelo Bruno):** nenhum código; o overlay fica um pouco mais longo.
- **C. Gerar da wiki:** automático, mas cobre pouco além de nome, área e item de quest.

## Como fazer
- Levantar os chefes por área a partir das páginas de chefe da wiki (campo `location`), cruzando com Maxroll e poe2db, e comparar com a rota.
- Atos 1–4 primeiro; depois 5 e 6 no que as fontes permitirem (hoje são esqueleto).
- Terminar com `poe2route validate` sem erros e um relatório do que ficou sem fonte.

## Efeito conhecido
O progresso é gravado pelo índice do passo dentro da visita. Inserir um passo no meio de uma visita desloca as marcas daquela visita num personagem em andamento; o clique no F11 corrige. A implementação não trata disso.

## Níveis no cabeçalho (pedido do Bruno na aprovação)
Ao lado do nome do mapa no overlay: `(X/Y)`, X = nível do mapa, Y = nível do personagem. Y **verde** se menor que X, cor normal se igual, **vermelho** se maior. Substitui a linha "Nível da área · você". Feito à parte, antes do conteúdo dos chefes.
