# Verifique a compatibilidade

Clique em **Analisar** depois de carregar os arquivos. O Rustodin compara o firmware com o aparelho e explica cada resultado.

| Resultado | Significado |
|---|---|
| 🟢 COMPATÍVEL | Nenhuma incompatibilidade conhecida foi encontrada |
| 🟡 ATENÇÃO | Pode continuar, mas há algo para ler antes |
| 🔴 INCOMPATÍVEL | Bloqueado, porque pode danificar o aparelho |
| ⚪ NÃO VERIFICADO | Falta informação essencial. Não quer dizer seguro |

## Como transformar "não verificado" em resposta

- Conecte o aparelho com ADB antes de entrar em Download Mode.
- Leia a tabela de partições em **PIT > Ler do aparelho**.
- Carregue o conjunto completo de arquivos, e não um só.

## O que a análise não tem como saber

- Se a assinatura das imagens é válida. O bootloader decide isso durante a gravação.
- Se o hardware tem defeito.
- Se a operadora bloqueou o aparelho.

Verde é a melhor resposta que um programa pode dar antes de gravar. Não é uma promessa de que nada vai falhar.
