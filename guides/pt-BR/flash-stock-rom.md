# Instale o firmware oficial passo a passo

Este é o caminho completo, da primeira conferência à primeira inicialização. Não pule a análise.

> [!WARNING]
> A gravação em aparelhos físicos é experimental no Rustodin e vem desativada. Ela não foi validada em hardware real. Use o simulador para aprender as etapas.

```mermaid
flowchart TD
  prep["Faça backup e carregue"] --> id["Identifique o aparelho"]
  id --> load["Carregue o firmware"]
  load --> an["Analise"]
  an -->|bloqueado| stop["Pare e leia o motivo"]
  an -->|liberado| dry["Simule"]
  dry --> go["Inicie"]
  go --> first["Espere a primeira inicialização"]
```

1. Faça [backup](backup.md) e carregue o aparelho até pelo menos 50%.
2. Conecte com [depuração USB](usb-debugging.md) e espere o modelo aparecer.
3. Arraste a pasta do firmware para a janela. Cada arquivo vai para o seu campo.
4. Escolha entre [CSC e HOME_CSC](csc-home-csc.md).
5. Clique em **Analisar** e leia todos os pontos que não estiverem verdes.
6. Reinicie em [Download Mode](download-mode.md).
7. Clique em **Simular**. Essa etapa lê a tabela de partições e não grava nada.
8. Clique em **Iniciar** e confirme o resumo.
9. Não toque no cabo até aparecer PASS ou FAIL.

A primeira inicialização depois da gravação pode levar vários minutos. Veja [depois da instalação](after-install.md).
