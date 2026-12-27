# O aparelho não inicia

Um aparelho que mostra o logotipo e reinicia sem parar está em bootloop. Na maioria dos casos ele ainda pode ser recuperado enquanto o Download Mode funcionar.

```mermaid
flowchart TD
  a["Espere quinze minutos"] --> b["O recovery abre?"]
  b -->|sim| c["Limpe o cache e reinicie"]
  b -->|não| d["O Download Mode abre?"]
  d -->|sim| e["Instale o firmware completo"]
  d -->|não| f["Procure assistência técnica"]
```

1. Espere. A primeira inicialização depois de uma gravação pode levar quinze minutos.
2. Force a reinicialização segurando Volume − e Ligar por mais de sete segundos.
3. Abra o [recovery](recovery-mode.md) e limpe a partição de cache.
4. Se continuar, instale o conjunto completo de arquivos da mesma versão.
5. Em último caso, apague os dados no recovery. Tudo o que está no aparelho é perdido.

> [!WARNING]
> Não experimente firmwares ao acaso. Cada tentativa pode aumentar a revisão do bootloader e reduzir as suas opções.
