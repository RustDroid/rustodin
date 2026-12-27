# Entenda o risco de perder dados

Considere que qualquer gravação pode apagar o aparelho. A tabela mostra o que se espera, e não o que é garantido.

| Ação | Dados |
|---|---|
| Gravar com HOME_CSC | Normalmente mantidos |
| Gravar com CSC | Apagados |
| Gravar com USERDATA | Apagados |
| Restauração de fábrica no recovery | Apagados |
| Desbloquear o bootloader | Apagados |
| Gravação interrompida | Desconhecido |

## Por que não dá para recuperar

O armazenamento é criptografado com uma chave que fica dentro do aparelho. Quando o sistema é apagado, a chave é destruída. Depois disso, nenhum programa consegue ler os dados antigos.

O Rustodin mostra um aviso no relatório sempre que um arquivo selecionado apaga o aparelho.

Faça o seu [backup](backup.md) antes de conectar o cabo.
