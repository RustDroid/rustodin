# Instale um pacote com ADB Sideload

No ADB Sideload, o recovery do aparelho instala um arquivo `.zip` que fica no computador. Serve para atualizações oficiais em `.zip`, sistemas de outros projetos e complementos.

Não confunda com o firmware do Odin, que vem em arquivos BL, AP, CP e CSC e usa o Download Mode. Esse vai na página **Flash**.

## O que cada recovery aceita

- O recovery original da Samsung só instala pacotes assinados por ela, para o modelo exato.
- Um custom recovery, como o TWRP, aceita pacotes de outros projetos. Veja [os requisitos](recovery-compatibility.md).

Quem confere a assinatura é o recovery. O Rustodin não muda nem contorna isso.

## Passo a passo

1. Faça um [backup](backup.md) e carregue a bateria acima de 50%.
2. Conecte o aparelho com a [depuração USB](usb-debugging.md) ativada, ou já no recovery. Em um custom recovery, serve tanto o menu quanto a tela de ADB Sideload.
3. Abra a página **Sideload** e escolha o arquivo.
4. Confira o arquivo e o aparelho, e confirme uma vez.

Se o pacote disser por dentro que é de [outro aparelho](model-mismatch.md), o Rustodin não o aceita.

O resto é automático: o Rustodin reinicia o aparelho no sideload, envia o pacote e salva os logs.

Se o recovery mostrar um menu, use os botões de volume para escolher **Apply update from ADB** e o botão de energia para confirmar. O Rustodin espera por cinco minutos.

> [!WARNING]
> Não desconecte o cabo nem reinicie o aparelho durante a instalação.

## Se o aparelho está no recovery e não é reconhecido

O Rustodin conversa com o recovery pelo ADB, um programa do Google. A página **Sideload** diz o que falta.

- **Falta o ADB neste computador**: clique em **Baixar ADB**. Só é preciso uma vez.
- **Esperando o ADB ver o aparelho**: espere alguns segundos e reconecte o cabo. Feche programas que usam o aparelho, como o Smart Switch.
- **Android sem depuração USB**, com o recovery aberto: escolha **Apply update from ADB** no menu dele. No TWRP e no OrangeFox, é ADB Sideload.

No Windows, o recovery pode precisar de um driver que o Android não precisa. Se o aparelho aparece com um sinal amarelo no Gerenciador de Dispositivos, instale para ele o [driver ADB do Google](https://developer.android.com/studio/run/win-usb), com **Atualizar driver** e **Procurar drivers no meu computador**.

## Como saber se deu certo

O sideload não informa o resultado: o recovery se despede do mesmo jeito quando a instalação falha. O Rustodin procura a resposta no log do recovery.

- **PASS**: o log diz que a instalação deu certo.
- **SENT**: o pacote foi enviado, mas o resultado só aparece na tela do aparelho.
- **FAIL**: o log diz que falhou, ou a conexão caiu no meio.

## Os logs de instalação

Eles ficam na pasta `logs`, cada instalação em uma pasta própria, sem o número de série. Você pode desligar isso na página **Sideload**.

O recovery original da Samsung não deixa copiar os logs dele. Nesse caso, só o log do Rustodin é salvo.

## Por que ele desliga no Download Mode

O Download Mode é parte do bootloader, e o ADB não existe nele. O Rustodin desliga o sideload enquanto o aparelho está assim, para uma função não atrapalhar a outra.
