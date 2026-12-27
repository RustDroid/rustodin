# Problemas de driver

O driver é o que permite a um programa acessar o aparelho. Cada sistema trata disso de um jeito.

## Windows

1. Desconecte o aparelho.
2. Instale o [driver USB oficial da Samsung](https://developer.samsung.com/android-usb-driver).
3. Reinicie o computador.
4. Conecte o aparelho em Download Mode e espere o reconhecimento.

No Gerenciador de Dispositivos, o aparelho deve aparecer como um modem Samsung ou como uma porta COM. Se uma ferramenta como o Zadig trocou o driver, remova esse dispositivo junto com o driver e instale o oficial.

## Linux

1. Copie a regra do pacote para a pasta do udev. Os pacotes DEB e RPM fazem isso por você.
2. Recarregue as regras com `sudo udevadm control --reload`.
3. Desconecte e conecte o cabo de novo.

## macOS

Não há driver para instalar. Se o acesso falhar, feche programas como Smart Switch e Android File Transfer.

> [!TIP]
> Não execute o Rustodin como administrador para resolver um problema de permissão. A regra ou o driver certo resolve.
