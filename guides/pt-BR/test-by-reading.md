# Teste seu aparelho só lendo

Este teste mostra se o Rustodin conversa com o seu aparelho. Todos os passos só leem: nada é gravado e nenhum dado é apagado.

> [!NOTE]
> O Rustodin foi testado em um único aparelho real até agora. Qualquer resultado ajuda, inclusive um erro.

## Antes de começar

- Use um cabo que transfere dados, conectado direto no computador.
- No Windows, instale o [driver USB da Samsung](driver.md).
- Feche Odin, Smart Switch e programas parecidos.
- Deixe a bateria acima de 50%.

## Com o Android ligado

1. Ative a [depuração USB](usb-debugging.md) e conecte o cabo.
2. Abra a página **Aparelho**. Se o Rustodin pedir o ADB, clique em **Baixar ADB**.
3. Autorize o computador na tela do aparelho.
4. Compare o modelo, a versão e o CSC com **Configurações > Sobre o telefone**.

## No Download Mode

1. Clique em **Reiniciar > Download Mode**. Também dá para [entrar pelos botões](download-mode.md).
2. Se aparecer uma tela de aviso, aperte Volume + para continuar.
3. Abra a página **Aparelho**. O Rustodin pergunta o modelo ao aparelho uma vez, sozinho, então o modelo deve aparecer ali. Alguns aparelhos não respondem. Nesse caso, clique em **Consultar Download Mode** antes do próximo passo.
4. Na aba **PIT**, clique em **Ler do aparelho**. A lista deve ter nomes como BOOT e RECOVERY.
5. Para sair, segure Volume − e Ligar por mais de sete segundos.

## Conte o resultado

Na página **Aparelho**, clique em **Relatório de suporte** e salve o arquivo antes de fechar o programa. Ele não leva número de série nem IMEI. Leia antes de enviar e diga em qual passo parou, se algo falhou.

> [!CAUTION]
> Não use o botão **Iniciar** neste teste. A gravação em aparelhos reais é experimental e vem desligada.
