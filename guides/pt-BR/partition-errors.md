# Erros de partição

A tabela de partições, chamada PIT, diz para onde vai cada imagem. Um erro aqui quer dizer que o firmware e a tabela não combinam.

- **Imagem sem partição:** o firmware é de outro modelo ou de outra capacidade de armazenamento.
- **Imagem grande demais:** o espaço na tabela é menor que a imagem.
- **Tabela ilegível:** a conexão falhou ou o aparelho respondeu algo inesperado.

## O que fazer

1. Confira o [modelo](check-model.md) e a capacidade de armazenamento do aparelho.
2. Leia a tabela de novo na aba **PIT**.
3. Compare com a tabela que vem no arquivo CSC.
4. Exporte a tabela e o registro se precisar de ajuda.

O Rustodin só lê a tabela. Ele não grava uma nova nem reparticiona, porque um erro nesse ponto é muito mais difícil de desfazer.
