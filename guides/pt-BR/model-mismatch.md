# O modelo não corresponde

O firmware foi feito para outro aparelho. O Rustodin bloqueia, porque o bootloader e as partições podem ser diferentes mesmo com o mesmo nome comercial.

- Compare os dois códigos do relatório, caractere por caractere.
- Consiga o pacote do modelo do seu aparelho.
- Se a informação do aparelho parecer errada, confira o [modelo](check-model.md) na etiqueta.

## Quando o aparelho informa outro modelo

- A placa pode ter sido trocada.
- O sistema pode ter sido modificado.
- O aparelho pode ser uma cópia.

Nesses casos, confie no que o Download Mode mostra e procure um técnico se ele não bater com a etiqueta.

## Se você tem certeza de que o firmware serve

O Rustodin oferece **Gravar mesmo assim** só quando o firmware parece oficial e está íntegro:

- todos os pacotes têm o MD5 conferido e a versão da Samsung no nome;
- as imagens de inicialização têm o bloco de assinatura da Samsung;
- o modelo ou a revisão do bootloader é o único problema.

Nesse caso ele mostra os riscos e pede várias confirmações. Um arquivo danificado, um bootloader mais antigo ou uma imagem sem partição continuam bloqueados, sem exceção.

> [!CAUTION]
> O firmware de outro modelo pode fazer o aparelho nunca mais ligar. O Rustodin não confere a assinatura da Samsung. Quem decide é o bootloader do aparelho.
