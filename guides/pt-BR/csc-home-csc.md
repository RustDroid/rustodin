# CSC ou HOME_CSC

Os dois arquivos instalam os ajustes de região e operadora. A diferença é o que acontece com os seus dados.

```mermaid
flowchart TD
  q["Quer manter os dados?"] -->|sim| home["Use HOME_CSC"]
  q -->|não| csc["Use CSC"]
  home --> r1["Mantém aplicativos e arquivos na maioria dos casos"]
  csc --> r2["Apaga o aparelho inteiro"]
```

- **HOME_CSC** serve para atualizar na mesma região e manter aplicativos e arquivos.
- **CSC** serve para uma instalação limpa, uma troca de região ou um aparelho com problemas.

Quando os dois estão na pasta, o Rustodin escolhe o HOME_CSC e guarda o outro como alternativa. Você pode trocar no menu do campo.

> [!WARNING]
> HOME_CSC não é garantia. Troca de região, salto de versão ou um problema anterior ainda podem apagar tudo. Faça [backup](backup.md) em todos os casos.
