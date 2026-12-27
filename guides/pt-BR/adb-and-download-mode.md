# ADB e Download Mode são diferentes

O ADB conversa com o Android ligado. O Download Mode conversa com o bootloader quando o Android não está em execução. Um aparelho nunca está nos dois ao mesmo tempo.

| | ADB | Download Mode |
|---|---|---|
| Android em execução | Sim | Não |
| Precisa de depuração USB | Sim | Não |
| Precisa de aprovação na tela | Sim | Sim, com Volume + |
| O que o Rustodin faz com ele | Lê informações e reinicia o aparelho | Lê a tabela de partições e grava firmware |

## Por que o Rustodin usa os dois

Em Download Mode, o aparelho informa muito pouco sobre si. Pelo ADB, ele informa o modelo, a versão instalada e o bootloader. É isso que torna a análise de compatibilidade confiável.

```mermaid
flowchart LR
  adb["Conecte com ADB"] --> read["O Rustodin aprende o modelo"]
  read --> dl["Reinicie em Download Mode"]
  dl --> check["A análise usa os dois"]
```

1. Ative a [depuração USB](usb-debugging.md) e conecte o aparelho.
2. Espere as informações do aparelho aparecerem.
3. Use **Aparelho > Reiniciar em Download Mode**.

O Rustodin guarda o que aprendeu e marca a informação como lembrada, porque não tem como provar que o mesmo aparelho voltou.
