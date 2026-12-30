# Bootloader incompatível e downgrade

O firmware tem uma revisão de bootloader menor que a do aparelho. O aparelho recusaria, então o Rustodin bloqueia antes de começar.

Essa proteção existe para impedir a instalação de uma versão antiga com falhas de segurança conhecidas. O contador fica gravado no hardware e não diminui.

| Instalada | Firmware | Resultado |
|---|---|---|
| 3 | 3 | Aceito |
| 3 | 4 | Aceito, e o aparelho passa para 4 |
| 4 | 3 | Recusado |

## O que dá para fazer

1. Encontre um firmware com a mesma [revisão](bootloader-revision.md) ou uma maior.
2. Voltar para um Android mais antigo só é possível quando aquela versão tem a mesma revisão.
3. Um downgrade normalmente exige apagar todos os dados.

## Um recovery custom ou um vbmeta modificado

Essas imagens guardam a versão do firmware em que foram feitas, que muitas vezes é mais antigo que o seu. O bloqueio pode então ser um falso positivo, e o Rustodin não tem como saber.

Quando só há imagens assim na seleção, um botão logo abaixo de **INCOMPATÍVEL** desbloqueia o flash, depois dos avisos, de três confirmações e do modelo do aparelho. Firmware oficial nunca tem esse botão.

> [!CAUTION]
> Se não era um falso positivo, o aparelho pode não ligar mais. Tenha antes o firmware oficial em mãos.

> [!CAUTION]
> Não tente gravar só o AP para escapar da verificação. Misturar um sistema antigo com um bootloader novo é uma causa comum de aparelho que não inicia.
