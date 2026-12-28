# O modelo não corresponde

O firmware foi feito para outro aparelho. O Rustodin bloqueia, porque o bootloader e as partições podem ser diferentes mesmo com o mesmo nome comercial.

- Compare os dois códigos do relatório, caractere por caractere.
- Consiga o pacote do modelo do seu aparelho.
- Se a informação do aparelho parecer errada, confira o [modelo](check-model.md) na etiqueta.

## Quando o arquivo nem é carregado

O Rustodin procura dentro do arquivo o codinome do aparelho para o qual ele foi feito, como `r8q` ou `r9q`. Isso vale para recovery, vbmeta, firmware oficial e pacotes do ADB Sideload.

- **Dentro do arquivo está outro aparelho:** ele não é carregado, e não há como forçar. Baixe o arquivo do codinome do seu aparelho.
- **Só o nome do arquivo cita outro aparelho:** o Rustodin pergunta antes de carregar. O nome é uma pista, não uma prova.
- **Nada diz para qual aparelho ele é:** o arquivo é carregado com um aviso. Muitos arquivos de vbmeta são assim. Confira a página de onde ele veio.

A comparação só acontece com um aparelho conectado que informe o modelo ou o codinome. Se ele for conectado depois, a análise faz a comparação e bloqueia a gravação.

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
