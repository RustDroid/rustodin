# Acompanhe o progresso

Durante a gravação, a janela mostra o que está sendo gravado e quanto falta. O log ao lado guarda todas as etapas.

- O cartão no alto mostra a porcentagem da operação inteira, a etapa atual, o tempo decorrido e uma estimativa do que falta. Ele aparece em todas as páginas.
- A página **Flash** mostra a partição, a velocidade e um gráfico pequeno.

## As etapas

```mermaid
flowchart LR
  v["Verificando"] --> p["Preparando"]
  p --> f["Gravando"]
  f --> c["Conferindo"]
  c --> d["Concluído"]
```

1. **Verificando** lê os arquivos. Cancelar aqui é seguro.
2. **Preparando** confere cada imagem com a tabela de partições do aparelho.
3. **Gravando** envia as imagens. Não existe botão de cancelar, de propósito.
4. **Conferindo** encerra a sessão e reinicia o aparelho, se essa opção estiver ligada.

A velocidade cai nas partições pequenas e no fim das grandes, quando o aparelho está salvando o que recebeu. Isso é normal.

> [!CAUTION]
> Não feche o programa, não desconecte o cabo e não deixe o computador suspender durante a gravação.
