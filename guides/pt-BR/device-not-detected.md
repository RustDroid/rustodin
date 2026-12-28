# Aparelho não detectado

O ID:COM fica cinza quando o computador não enxerga um aparelho Samsung. A causa costuma ser o cabo, a porta ou o driver.

```mermaid
flowchart TD
  a["O telefone carrega?"] -->|não| b["Troque o cabo ou a porta"]
  a -->|sim| c["O computador vê um dispositivo USB?"]
  c -->|não| d["O cabo pode ser só de carga"]
  c -->|sim| e["Confira o driver ou a permissão"]
```

1. Tente outro cabo, um que você sabe que transfere dados.
2. Conecte em outra porta, sem hub.
3. Confira o modo: a tela precisa mostrar o Download Mode ou o Android com a tela desbloqueada.
4. Feche outros programas que usam o aparelho.
5. Reinicie o computador e o aparelho.

## O Rustodin diz que o aparelho é de outra marca

Ele só funciona com aparelhos Samsung Galaxy e não envia nada aos outros. Se o seu é um Samsung, outro celular está conectado ao mesmo tempo, ou o aparelho não é original.

## Por sistema

- **Windows:** instale o driver oficial. Veja [problemas de driver](driver.md).
- **Linux:** instale a regra udev e reconecte o cabo.
- **macOS:** procure o aparelho em Informações do Sistema > USB.

A página **Aparelho** tem uma verificação de conexão que mostra o que o computador enxerga naquele momento.
