# O que é o Download Mode

Download Mode é uma tela do bootloader em que o aparelho recebe firmware pelo cabo USB. Nesse momento, o Android não está em execução.

```mermaid
flowchart LR
  on["Android ligado"] --> off["Desligado"]
  off --> dl["Download Mode"]
  dl --> back["De volta ao Android"]
```

## Como entrar

Os botões dependem da geração do aparelho. Estas são as combinações mais comuns.

| Aparelho | Com o aparelho desligado |
|---|---|
| Sem botão Home ou Bixby | Segure Volume + e Volume − e conecte o cabo ao computador |
| Com botão Bixby | Segure Volume − e Bixby e conecte o cabo |
| Com botão Home físico | Segure Volume −, Home e Ligar |

Primeiro aparece uma tela de aviso. Leia e aperte Volume + para continuar.

Se o Android estiver ligado e a depuração USB estiver autorizada, a página **Aparelho** do Rustodin reinicia direto em Download Mode.

## Como sair

Segure Volume − e Ligar por mais de sete segundos. O aparelho reinicia normalmente, desde que nada estivesse sendo gravado.

> [!CAUTION]
> Nunca force a reinicialização durante uma gravação. Uma gravação interrompida pode deixar o aparelho sem iniciar.

Versões mais novas do sistema da Samsung podem restringir ou mudar esse modo. Se a combinação não funcionar, procure as instruções do seu modelo exato.
