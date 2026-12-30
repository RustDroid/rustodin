# Ative a depuração USB

A depuração USB permite que um computador aprovado por você converse com o Android. O Rustodin a usa para identificar e reiniciar o aparelho.

1. Abra **Configurações > Sobre o telefone > Informações do software**.
2. Toque sete vezes em **Número de compilação** e digite o PIN.
3. Volte a **Configurações** e abra **Opções do desenvolvedor**.
4. Ative **Depuração USB**.
5. Conecte o cabo e desbloqueie a tela.
6. Leia a mensagem sobre o computador e toque em **Permitir**.

## Se a mensagem não aparecer

- Desbloqueie a tela e reconecte o cabo.
- Escolha transferência de arquivos na notificação de USB.
- Nas opções do desenvolvedor, use **Revogar autorizações de depuração USB** e tente de novo.
- Confira se o cabo transmite dados. Muitos só carregam.

## O programa ADB

O Rustodin conversa com o servidor ADB, que faz parte do Android platform-tools. Quando um Samsung com depuração USB, ou no recovery, está conectado e não há um servidor rodando, o Rustodin inicia o que existe no computador.

Se o ADB não estiver no computador, use **Aparelho > Baixar ADB**. O Rustodin mostra a versão, o endereço no site do Google e os termos antes de baixar, e só usa o arquivo se ele for idêntico ao esperado. No Linux em ARM64, instale o pacote da distribuição.

> [!TIP]
> Desative a depuração USB quando terminar. Nunca aprove um computador que não é seu.
