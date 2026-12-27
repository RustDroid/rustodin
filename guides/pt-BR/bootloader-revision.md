# Descubra a revisão do bootloader

A revisão do bootloader é um contador que só aumenta. O aparelho recusa firmware com número menor que o instalado.

## Onde ela fica

Veja a versão da compilação, por exemplo `S918BXXU3BWK5`. A revisão é o **quinto caractere a partir do fim**.

| Parte | Exemplo | Significado |
|---|---|---|
| Modelo | `S918B` | SM-S918B |
| Região e tipo | `XXU` | Grupo do firmware |
| Revisão | `3` | Revisão do bootloader |
| Lançamento | `BWK5` | Versão principal, ano, mês e compilação |

Depois do 9, o contador continua com letras: `A` vem depois de `9`.

## O que comparar

```mermaid
flowchart TD
  a["Compare as revisões"] -->|firmware é maior| b["Aceito, e não dá para desfazer"]
  a -->|igual| c["Aceito"]
  a -->|firmware é menor| d["Recusado pelo aparelho"]
```

O Rustodin faz essa comparação por você. Quando não conhece a versão instalada, o resultado é **Não verificado** e a gravação continua bloqueada.

Não existe um jeito seguro de contornar o contador. Veja [bootloader incompatível](bootloader-incompatible.md).
