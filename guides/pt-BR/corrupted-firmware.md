# Firmware corrompido

O arquivo não confere com a própria soma de verificação ou não pode ser lido até o fim. O Rustodin bloqueia, porque gravá-lo deixaria uma partição incompleta.

1. Compare o tamanho do arquivo com o informado onde você o conseguiu.
2. Apague o arquivo e baixe de novo.
3. Se ele veio em um ZIP ou 7z, extraia de novo.
4. Copie para um disco interno, e não para um pen drive.
5. Analise mais uma vez.

## O que cada verificação diz

| Verificação | O que encontra |
|---|---|
| MD5 do pacote | Qualquer mudança depois que o arquivo foi empacotado |
| Estrutura LZ4 e da imagem | Dano dentro de uma imagem |
| SHA-256 na página Firmware | Se duas cópias são idênticas |

> [!WARNING]
> Nunca renomeie o arquivo nem tire o final `.md5` para passar pela verificação. O dano continua lá.

Se o erro voltar com um novo download, teste a memória e o disco do computador.
