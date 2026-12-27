# Requisitos de um custom recovery

Um recovery é feito para um modelo e, às vezes, para uma versão do Android. Se algum destes pontos falhar, não instale.

- O projeto lista o seu modelo exato, como `SM-S918B`, e não só o nome comercial.
- O bootloader pode ser desbloqueado e você já o desbloqueou.
- O recovery é compatível com a versão do Android que você tem.
- O projeto documenta a instalação para o seu modelo.
- Você tem o firmware oficial completo guardado, caso precise voltar.

## Como o Rustodin ajuda

- A análise mostra se a imagem tem o bloco de assinatura da Samsung.
- Com o bootloader bloqueado, uma imagem sem assinatura aparece como incompatível.
- Com o estado do bloqueio desconhecido, o resultado é não verificado.

Veja [o que o desbloqueio exige](unlock-requirements.md).
