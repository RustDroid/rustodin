# O que é firmware

Firmware é o software de sistema que a Samsung instala no aparelho. Ele contém o Android e a One UI, e também as camadas mais baixas, que ligam o telefone e controlam o modem.

O Rustodin trabalha com pacotes de firmware oficiais. Um pacote completo costuma ter quatro arquivos, e cada um cuida de uma parte do aparelho.

```mermaid
flowchart LR
  bl["BL: bootloader"] --> ap["AP: Android e recovery"]
  ap --> cp["CP: modem"]
  cp --> csc["CSC: região e operadora"]
```

## Por que ele é dividido

- **BL** liga o aparelho e confere tudo o que vem depois.
- **AP** é o maior arquivo. Tem o Android, a One UI, o kernel e o recovery.
- **CP** faz funcionar ligações, mensagens e dados móveis. Aparelhos sem modem não têm esse arquivo.
- **CSC** adapta o sistema ao país e à operadora.

## O que ele não é

Firmware não é um aplicativo nem um backup. Instalá-lo substitui o sistema. Dependendo dos arquivos, também apaga tudo o que está no aparelho.

A seguir: [o que vai em BL, AP, CP e CSC](firmware-files.md).
