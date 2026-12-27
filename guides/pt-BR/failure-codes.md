# Mensagens do aparelho

Quando uma gravação falha, o aparelho envia um código e muitas vezes mostra uma mensagem na tela. Os dois ajudam a achar a causa.

| Código | Nome | Significado comum |
|---|---|---|
| -7 | Ext4 | A imagem do sistema de arquivos foi recusada |
| -6 | Size | A imagem não cabe na partição |
| -5 | Auth | A assinatura foi recusada |
| -4 | Write | O armazenamento não aceitou a gravação |
| -3 | Erase | O armazenamento não pôde ser apagado |
| -2 | WP | A partição está protegida contra gravação |

Esses nomes vêm de pesquisa pública sobre o protocolo, e não da Samsung.

## Mensagens na tela

- **SW REV CHECK FAIL:** o bootloader do firmware é mais antigo. Veja [downgrade](bootloader-incompatible.md).
- **Only official released binaries are allowed:** a imagem não é assinada pela Samsung ou o aparelho não permite mudanças.
- **Secure check fail:** a assinatura não combina com o aparelho.
- **Bloqueio por FRP ou conta:** o aparelho está ligado a uma conta Google. Entre com essa conta.
- **Bloqueio KG ou MDM:** o aparelho é gerenciado por uma empresa ou operadora. Só ela pode liberar.

> [!NOTE]
> Esses bloqueios protegem o dono. O Rustodin os explica, mas não os remove.
