
## Códigos de saída de `poe2route run`

- 0: sucesso (inclui o caso de haver mudança com alguns atos falhos; o PR registra as falhas).
- 1: erros de validação da rota.
- 2: falha de coleta (rede, resposta inválida, índice do RePoE inesperado).
- 3: houve atos com falha e nenhuma mudança foi gerada (sem PR); o job fica vermelho.
