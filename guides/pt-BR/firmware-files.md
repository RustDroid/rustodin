# Use BL, AP, CP e CSC

Cada arquivo tem o seu campo. O Rustodin olha dentro do arquivo para achar o campo certo, então o nome importa menos do que em outras ferramentas.

| Campo | Conteúdo | Necessário |
|---|---|---|
| BL | Bootloader e seus ajustes | Para uma instalação completa |
| AP | Android, kernel e recovery | Para uma instalação completa |
| CP | Modem | Só em aparelhos que têm modem |
| CSC | Região e operadora. Apaga os dados | Um dos dois arquivos CSC |
| CSC | HOME_CSC, a variante que mantém os dados | Um dos dois arquivos CSC |
| USERDATA | Dados iniciais. Apaga os dados | Quase nunca |

## Como carregar

- Arraste os arquivos, a pasta ou o ZIP para a janela.
- Ou clique no botão do campo e escolha o arquivo.

> [!TIP]
> Use os quatro arquivos do mesmo pacote. Misturar versões é um motivo comum para o aparelho não iniciar.

Abaixo dos campos aparece para qual aparelho cada arquivo foi feito. Se ele for de [outro aparelho](model-mismatch.md), não é carregado.

O Rustodin avisa quando as versões são diferentes, quando um arquivo está no campo errado e quando falta algum.
