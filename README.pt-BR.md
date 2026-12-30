<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
  <img src="assets/banner.svg" width="100%" alt="Rustodin: flash smarter, stay in control">
</picture>

# Rustodin

### Flash smarter. Stay in control.

Uma ferramenta de firmware multiplataforma para aparelhos Samsung Galaxy, feita em Rust.

[🇺🇸 English](README.md) • 🇧🇷 Português Brasileiro

[Recursos](#-recursos) •
[Instalação](#-instalação) •
[Documentação](#-documentação) •
[Roadmap](#%EF%B8%8F-roadmap) •
[Como contribuir](#-como-contribuir)

[![Rust](https://img.shields.io/badge/Rust-1.95+-F74C00?style=for-the-badge&logo=rust&logoColor=F0F6FC&labelColor=0D1117)](https://www.rust-lang.org)
[![Windows](https://img.shields.io/badge/Windows-x64_%C2%B7_ARM64-38BDF8?style=for-the-badge&labelColor=0D1117)](docs/installation/windows.md)
[![Linux](https://img.shields.io/badge/Linux-x64_%C2%B7_ARM64-38BDF8?style=for-the-badge&logo=linux&logoColor=F0F6FC&labelColor=0D1117)](docs/installation/linux.md)
[![macOS](https://img.shields.io/badge/macOS-Intel_%C2%B7_Apple_Silicon-38BDF8?style=for-the-badge&logo=apple&logoColor=F0F6FC&labelColor=0D1117)](docs/installation/macos.md)

[![Build status](https://img.shields.io/github/actions/workflow/status/RustDroid/rustodin/ci.yml?style=for-the-badge&label=Build&color=8B5CF6&labelColor=0D1117)](https://github.com/RustDroid/rustodin/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/RustDroid/rustodin?include_prereleases&style=for-the-badge&label=Release&color=8B5CF6&labelColor=0D1117)](https://github.com/RustDroid/rustodin/releases)
[![Total downloads](https://img.shields.io/github/downloads/RustDroid/rustodin/total?style=for-the-badge&label=Downloads&color=8B5CF6&labelColor=0D1117)](https://github.com/RustDroid/rustodin/releases)
[![License](https://img.shields.io/badge/License-MIT_or_Apache--2.0-8B5CF6?style=for-the-badge&labelColor=0D1117)](#-licen%C3%A7a)

[![Stars](https://img.shields.io/github/stars/RustDroid/rustodin?style=for-the-badge&label=Stars&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin)
[![Forks](https://img.shields.io/github/forks/RustDroid/rustodin?style=for-the-badge&label=Forks&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/forks)
[![Last commit](https://img.shields.io/github/last-commit/RustDroid/rustodin?style=for-the-badge&label=Last%20commit&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/commits)
[![Open issues](https://img.shields.io/github/issues/RustDroid/rustodin?style=for-the-badge&label=Issues&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/issues)
[![Contributors](https://img.shields.io/github/contributors/RustDroid/rustodin?style=for-the-badge&label=Contributors&color=8B949E&labelColor=0D1117)](https://github.com/RustDroid/rustodin/graphs/contributors)

</div>

> [!CAUTION]
> **Versão de desenvolvimento.** O motor de gravação passa nos testes com o simulador interno e foi usado em **[só dois aparelhos físicos](COMPATIBILITY.md#tested-devices)** até agora, pela linha de comando no Linux e pela janela no Windows. A gravação em aparelhos físicos vem desligada e é marcada como experimental.

<details>
<summary><b>Índice</b></summary>

- [⚡ Introdução](#-introdução)
- [🖥️ Visão geral](#%EF%B8%8F-visão-geral)
- [✨ Recursos](#-recursos)
- [🛡️ Segurança e compatibilidade](#%EF%B8%8F-segurança-e-compatibilidade)
- [📊 Comparação de recursos](#-comparação-de-recursos)
- [📦 Instalação](#-instalação)
- [🚀 Primeiros passos](#-primeiros-passos)
- [📱 Aparelhos suportados](#-aparelhos-suportados)
- [🔍 Análise de firmware](#-análise-de-firmware)
- [🧰 Ferramentas do aparelho](#-ferramentas-do-aparelho)
- [📖 Documentação](#-documentação)
- [🏗️ Arquitetura](#%EF%B8%8F-arquitetura)
- [🔨 Como compilar](#-como-compilar)
- [🗺️ Roadmap](#%EF%B8%8F-roadmap)
- [🤝 Como contribuir](#-como-contribuir)
- [🔐 Segurança](#-segurança)
- [❤️ Agradecimentos](#%EF%B8%8F-agradecimentos)
- [📜 Licença](#-licença)

</details>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## ⚡ Introdução

O Rustodin é uma ferramenta independente para examinar, conferir e instalar firmware em aparelhos Samsung Galaxy no Windows, no Linux e no macOS. Se você conhece o Odin3, já conhece o essencial: BL / AP / CP / CSC / USERDATA, um log e um botão Iniciar. Ele também instala custom ROMs e atualizações por ADB Sideload.

O que muda é tudo em volta desse botão. O Rustodin lê o firmware antes de tocar no aparelho, diz o que conseguiu e o que não conseguiu verificar e se recusa a gravar quando confirma uma incompatibilidade.

| | |
|---|---|
| **Segurança** | O botão Iniciar fica bloqueado quando a análise encontra uma incompatibilidade. "Não verificado" nunca aparece como "seguro". |
| **Transparência** | Cada valor mostra de onde veio e quanto se pode confiar nele. Cada erro tem um código, uma causa e um próximo passo. |
| **Desempenho** | Um programa nativo. O firmware é lido em blocos pequenos e nunca é carregado inteiro na memória. |
| **Familiaridade** | Os campos e os nomes do Odin3 em uma janela Material 3 Expressive, com tutorial para iniciantes e um modo técnico para assistências. |
| **Privacidade** | Funciona sem internet, que só é usada se você pedir para baixar o ADB. Não há telemetria. Números de série e IMEIs ficam ocultos por padrão. |

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🖥️ Visão geral

<!-- screenshots:start -->
<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/screenshots/flash-light-pt.png">
  <img src="assets/screenshots/flash-dark-pt.png" width="100%" alt="A página Flash: aparelho, arquivos e relatório de compatibilidade, com o log ao lado">
</picture>

| **Firmware.** O que há dentro e a comparação com o aparelho | **Aparelho.** Informações, ferramentas e verificação da conexão |
|:---:|:---:|
| <img src="assets/screenshots/firmware-dark-pt.png" alt="Firmware. O que há dentro e a comparação com o aparelho"> | <img src="assets/screenshots/device-dark-pt.png" alt="Aparelho. Informações, ferramentas e verificação da conexão"> |
| **Guias.** 38 guias sem internet, com pesquisa | **Gravação.** Partição, velocidade e tempo restante |
| <img src="assets/screenshots/guides-dark-pt.png" alt="Guias. 38 guias sem internet, com pesquisa"> | <img src="assets/screenshots/flashing-light-pt.png" alt="Gravação. Partição, velocidade e tempo restante"> |

<sub>Aplicativo real, capturado pelo CI com o aparelho simulado e um firmware de exemplo.</sub>
<!-- screenshots:end -->

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## ✨ Recursos

**Legenda:** ✅ Implementado e testado no CI · 🧪 Experimental, com pouca ou nenhuma validação em aparelho real · 🟡 Parcial · 📋 Planejado

<table>
<tr>
<td width="50%" valign="top">

**Essencial**

| | Recurso |
|:---:|---|
| 🧪 | Detecção do Download Mode |
| 🧪 | Gravação de firmware |
| 🧪 | ADB Sideload em um passo, com os logs da instalação |
| ✅ | BL, AP, CP, CSC, HOME_CSC, USERDATA |
| ✅ | Progresso, velocidade e tempo restante |
| ✅ | Visualizador de PIT |
| 🧪 | Leitura do PIT do aparelho |
| ✅ | Versões para Windows, Linux e macOS |

</td>
<td width="50%" valign="top">

**Análise de firmware**

| | Recurso |
|:---:|---|
| ✅ | Detecção pelo conteúdo, não pelo nome |
| ✅ | TAR, TAR.MD5, ZIP, LZ4, sparse, IMG |
| ✅ | Verificação de integridade |
| ✅ | Conferência de modelo e bootloader |
| ✅ | Bloqueio de arquivos feitos para outro aparelho |
| ✅ | Extração de metadados |
| ✅ | Comparação entre aparelho e firmware |
| ✅ | Lista com 3.275 modelos Samsung, por número, nome ou codinome |

</td>
</tr>
<tr>
<td valign="top">

**Aparelho**

| | Recurso |
|:---:|---|
| 🧪 | Informações por ADB |
| 🧪 | Reiniciar em recovery, download ou sistema, em um só botão |
| ✅ | Download do ADB pelo aplicativo |
| 🧪 | Aviso quando o aparelho não é Samsung |
| 🧪 | Modelo no Download Mode, quando o aparelho responde |
| 🟡 | Diagnóstico de USB e driver |
| 🧪 | Detecção de desconexão |
| 📋 | Vários aparelhos ao mesmo tempo |

</td>
<td valign="top">

**Segurança e diagnóstico**

| | Recurso |
|:---:|---|
| ✅ | Motor de compatibilidade |
| ✅ | Simulação sem gravação (Dry Run) |
| ✅ | Erros com código, causa e solução |
| ✅ | Log estruturado, exportação TXT e JSON |
| ✅ | Histórico local de operações |
| ✅ | Relatório de suporte sem dados pessoais |

</td>
</tr>
<tr>
<td valign="top">

**Experiência**

| | Recurso |
|:---:|---|
| ✅ | Material 3 Expressive, claro e escuro, seis cores |
| ✅ | Animações e motion blur, que podem ser desligados |
| ✅ | Boas-vindas e tutorial rápido |
| ✅ | Arrastar e soltar |
| ✅ | Guias sem internet, com pesquisa |
| ✅ | Português brasileiro e inglês |
| ✅ | Modos iniciante e avançado |

</td>
<td valign="top">

**Ferramentas**

| | Recurso |
|:---:|---|
| ✅ | Biblioteca de firmwares e favoritos |
| ✅ | Visualizador de TAR e imagens |
| ✅ | Calculadora de SHA-256 e MD5 |
| ✅ | Modo portátil |
| 📋 | Busca de atualização, só a pedido |

</td>
</tr>
</table>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🛡️ Segurança e compatibilidade

> [!WARNING]
> Gravar firmware pode apagar seus dados ou impedir que o aparelho ligue. Nenhuma ferramenta elimina esse risco. Confira a compatibilidade e faça um backup antes.

> [!IMPORTANT]
> O Rustodin é um projeto independente. Não é afiliado à Samsung Electronics, nem aprovado ou mantido por ela.

> [!NOTE]
> O que o Rustodin consegue verificar depende do modelo, do firmware e do modo em que o aparelho está. O Download Mode informa muito menos que o Android.

Toda análise termina em um de quatro estados:

| Estado | Significado | Botão Iniciar |
|---|---|---|
| 🟢 **Compatível** | Nenhuma incompatibilidade conhecida foi encontrada. | Liberado |
| 🟡 **Atenção** | Algo precisa da sua decisão, como uma provável perda de dados. | Liberado depois da sua confirmação |
| 🔴 **Incompatível** | Uma incompatibilidade foi confirmada. | Bloqueado, com as exceções abaixo |
| ⚪ **Não verificado** | Falta uma informação essencial. | Bloqueado em aparelhos físicos |

**As duas exceções.** As duas pedem três confirmações e o modelo, depois dos avisos de risco:

- Um firmware com as marcas de um oficial, íntegro e com o MD5 conferido, que só não foi reconhecido como deste aparelho.
- Um recovery custom ou vbmeta bloqueado pela versão do firmware em que foi feito, o que pode ser um falso positivo. O botão fica logo abaixo de **INCOMPATÍVEL**.

Arquivo danificado, imagem que não cabe na partição e firmware oficial com bootloader mais antigo continuam bloqueados.

**Arquivo de outro aparelho.** Se o arquivo diz por dentro que é para outro codinome, ele nem é carregado. Se só o nome do arquivo diz, o Rustodin pergunta. Nem todo arquivo traz essa informação.

**Custom recovery e vbmeta.** O Rustodin avisa antes da gravação, e você pode ocultar esse aviso. A imagem só funciona com o bootloader desbloqueado de forma oficial.

**O que o Rustodin não faz.** Não contorna FRP, Knox, KG, RMM, Secure Boot, assinaturas nem bloqueios de administrador. Não reparticiona, não apaga a NAND, não muda a região e não mexe em indicadores de garantia. Não repete sozinho uma gravação que falhou.

**Limites conhecidos.** O MD5 no fim do arquivo só mostra que ele chegou inteiro, e não quem o fez. No Download Mode, o nível da bateria e a versão do Android não estão disponíveis. Reportagens de 2026 descrevem restrições ao Download Mode em modelos recentes com One UI 8.5. Os detalhes são contraditórios e estão em [COMPATIBILITY.md](COMPATIBILITY.md). Aparelhos mais novos podem pedir uma autenticação que nenhuma fonte pública descreve: o Rustodin lê esses aparelhos e se recusa a gravar neles.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📊 Comparação de recursos

| Recurso | Odin3 | Heimdall | Rustodin |
|---|:---:|:---:|:---:|
| Windows | ✅ | ✅ | 🧪 |
| Linux | ❌ | ✅ | 🧪 |
| macOS | ❌ | ✅ | 🧪 |
| Código-fonte disponível | ❌ | ✅ | ✅ |
| Validado em aparelhos reais | ✅ | ✅ | 🟡 |
| Interface nativa | ✅ | ✅ | ✅ |
| Tema escuro | ❔ | ❌ | ✅ |
| Detecção automática do firmware | ❔ | ❌ | ✅ |
| Lê `.tar.md5` oficial diretamente | ✅ | ❌ | ✅ |
| Conferência de compatibilidade | ❔ | 🟡 | ✅ |
| Diagnóstico avançado de erros | ❔ | 🟡 | ✅ |
| Simulação da gravação | ❔ | ❌ | ✅ |
| Documentação integrada | ❔ | ❌ | ✅ |
| Informações do aparelho | ❔ | 🟡 | 🧪 |
| Gerenciador de firmwares | ❔ | 🟡 | ✅ |
| Reiniciar em recovery | ❔ | ❌ | 🧪 |
| ADB Sideload | ❔ | ❌ | 🧪 |
| Log estruturado | ❔ | ❌ | ✅ |
| Interface em vários idiomas | ❌ | ❌ | ✅ |

✅ Tem · 🟡 Parcial · 🧪 Experimental · 📋 Planejado · ❌ Não tem · ❔ Não verificado

<sub>O Heimdall foi conferido no código-fonte público (último commit: março de 2021). Sobre os 🟡 dele: os pacotes listam os aparelhos de destino sem conferi-los, o modo detalhado mostra erros da libusb, `detect --verbose` mostra descritores USB e ele cria um formato próprio de pacote. O Odin3 tem código fechado e não é documentado, então tudo o que não pôde ser confirmado está como ❔. O Odin4, ferramenta de linha de comando da Samsung para Linux, não é o Odin3.</sub>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📦 Instalação

<div align="center">

[<img src="assets/badges/windows.svg" height="60" alt="Windows, x86-64 e ARM64">](docs/installation/windows.md)
[<img src="assets/badges/linux.svg" height="60" alt="Linux, x86-64 e ARM64">](docs/installation/linux.md)
[<img src="assets/badges/macos.svg" height="60" alt="macOS, Intel e Apple Silicon">](docs/installation/macos.md)

</div>

> [!NOTE]
> **Só há versões de teste publicadas**, na [página de versões](https://github.com/RustDroid/rustodin/releases). Os pacotes do código mais novo são feitos pelo CI e ficam disponíveis, para quem entrou no GitHub, como artefatos de cada [execução do Packages](https://github.com/RustDroid/rustodin/actions/workflows/packages.yml).

| Sistema | Arquitetura | Pacote | Download |
|---|---|---|---|
| Windows | x86-64 | Instalador `.exe`, portátil `.zip` | Versão de teste: [baixar](https://github.com/RustDroid/rustodin/releases) |
| Windows | ARM64 | Instalador `.exe`, portátil `.zip` | Versão de teste: [baixar](https://github.com/RustDroid/rustodin/releases) |
| Linux | x86-64, ARM64 | AppImage, `.deb`, `.rpm`, `.tar.gz` | Versão de teste: [baixar](https://github.com/RustDroid/rustodin/releases) |
| Arch Linux | x86-64 | `.pkg.tar.zst` ou [PKGBUILD](packaging/arch/PKGBUILD) | Versão de teste: [baixar](https://github.com/RustDroid/rustodin/releases) |
| macOS | Apple Silicon, Intel | `.dmg` | Versão de teste: [baixar](https://github.com/RustDroid/rustodin/releases) |

<details>
<summary><b>Windows</b></summary>

1. Instale o driver USB oficial da Samsung para que o aparelho apareça no Download Mode.
2. Execute o instalador ou extraia a versão portátil em qualquer pasta. A versão portátil guarda os dados ao lado do programa.
3. Os programas ainda não têm assinatura digital, então o SmartScreen vai avisar. Confira o SHA-256 antes.

Drivers e conflitos: [docs/installation/windows.md](docs/installation/windows.md)

</details>

<details>
<summary><b>Linux</b></summary>

```bash
sudo apt install ./rustodin_*.deb        # Debian, Ubuntu, Mint
sudo dnf install ./rustodin-*.rpm        # Fedora
sudo pacman -U ./rustodin-*.pkg.tar.zst  # Arch, CachyOS, EndeavourOS, Manjaro
chmod +x Rustodin-*.AppImage && ./Rustodin-*.AppImage
```

Esses três pacotes instalam a regra udev. Para o AppImage ou o arquivo compactado, instale-a uma vez para nunca precisar executar o Rustodin como root:

```bash
sudo cp packaging/linux/60-rustodin.rules /etc/udev/rules.d/
sudo udevadm control --reload
```

Mais: [docs/installation/linux.md](docs/installation/linux.md)

</details>

<details>
<summary><b>macOS</b></summary>

1. Abra o DMG do seu processador e arraste o Rustodin para Aplicativos.
2. O aplicativo ainda não tem o reconhecimento da Apple. Depois da primeira recusa, abra **Ajustes do Sistema → Privacidade e Segurança** e escolha **Abrir Mesmo Assim**.

Limites do USB e assinatura: [docs/installation/macos.md](docs/installation/macos.md)

</details>

<details>
<summary><b>Conferir um download com SHA-256</b></summary>

Cada compilação traz um `SHA256SUMS.txt`.

```bash
sha256sum --check --ignore-missing SHA256SUMS.txt      # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS.txt  # macOS
```

```powershell
Get-FileHash .\Rustodin-setup-x64.exe -Algorithm SHA256   # compare com o SHA256SUMS.txt
```

</details>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🚀 Primeiros passos

1. **Faça um backup.** Considere que tudo no aparelho pode ser perdido.
2. **Solte a pasta do firmware** na janela. BL, AP, CP e CSC são preenchidos quando a identificação é confiável.
3. **Conecte o aparelho** com o Android ligado e a depuração USB autorizada. O Rustodin lê o modelo, o bootloader e o CSC exatos.
4. **Analise** e leia o relatório. Nada é gravado.
5. **Reinicie em Download Mode** pelo botão Reiniciar e decida a partir daí.

**Uma custom ROM ou atualização em ZIP?** Na página **Sideload**, escolha o arquivo e confirme uma vez. O aparelho reinicia no recovery, recebe o pacote, e os logs da instalação vêm para o computador quando o recovery permite.

Não tem um aparelho à mão? Ligue o simulador em **Ajustes**. Ele percorre todo o processo com um aparelho simulado e um firmware de exemplo, e também ensaia uma gravação sem gravar nada.

O mesmo motor funciona na linha de comando:

```bash
rustodin-cli analyze ~/Downloads/firmware
rustodin-cli dry-run ~/Downloads/firmware --pit device.pit
rustodin-cli flash ~/Downloads/firmware --simulate disconnect
rustodin-cli sideload rom.zip --confirm
rustodin-cli devices
rustodin-cli explain FW-BOOT-002
```

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📱 Aparelhos suportados

**Só dois aparelhos foram gravados até agora.** Para incluir o seu, preencha o [relatório de compatibilidade](https://github.com/RustDroid/rustodin/issues/new?template=device_compatibility.yml). Os passos que só leem já bastam.

| Modelo | Bootloader | Sistema | Nível | O que foi testado |
|---|---|---|---|---|
| Galaxy A01, `SM-A015M` | `A015MUBS5CWI3` | Linux | Confirmado | Recovery, vbmeta e o firmware oficial completo. O aparelho iniciou depois. [Log](docs/compatibility/sm-a015m-a015mubs5cwi3.txt) |
| Galaxy S20 FE 5G, `SM-G781B` | `G781BXXSFHXL1` | Windows | Parcial | O firmware oficial completo e depois um custom recovery e um vbmeta modificado, pela janela. O aparelho confirmou todas as partições. Não foi informado se o Android iniciou |

| Nível | Significado |
|---|---|
| Confirmado | Firmware completo gravado em aparelho real, com log publicado |
| Parcial | A gravação terminou, mas só algumas imagens foram testadas, não foi informado se o aparelho iniciou, ou o log não é público |
| Somente leitura | Detecção, identificação e leitura do PIT confirmadas, sem tentativa de gravação |
| Simulado | Funciona apenas com o simulador. **É onde todos os outros aparelhos estão hoje.** |
| Bloqueado | O aparelho ou a política dele recusa operações no Download Mode |

A matriz está em [COMPATIBILITY.md](COMPATIBILITY.md).

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🔍 Análise de firmware

Solte um arquivo ou uma pasta e o Rustodin descobre o que é pelos bytes: estrutura de TAR e ZIP, blocos LZ4, cabeçalhos de imagens sparse, cabeçalhos de boot do Android, metadados AVB e blocos de assinatura da Samsung. O nome do arquivo serve apenas como indício, e aparece identificado assim.

| Informação | Fonte principal | Confiança |
|---|---|---|
| Campo (BL, AP, CP, CSC) | Conteúdo do pacote | Alta |
| Versão do Android, patch de segurança, build | Propriedades AVB, cabeçalho de boot | Alta |
| Modelo, revisão do bootloader, mês da build | Texto da versão do firmware | Média: formato documentado pela comunidade |
| Aparelho para o qual o arquivo foi feito | Codinome dentro da imagem ou do pacote | Alta. O nome do arquivo é só uma pista |
| CSC ou HOME_CSC | Conteúdo do pacote e nome | Média: na dúvida, considera que apaga os dados |

Os pacotes são tratados como entrada hostil: caminhos fora da pasta, links, bombas de descompressão, imagens cortadas e cabeçalhos exagerados são recusados com um erro específico.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🧰 Ferramentas do aparelho

| Ferramenta | Precisa de | Como |
|---|---|---|
| Reiniciar em Recovery, Download Mode ou sistema | ADB autorizado | O serviço `reboot:`, que é documentado |
| Baixar o ADB | Internet e `curl` | Versão fixa do Google, conferida por SHA-256. Só quando você pede |
| Atualizar as informações do aparelho | ADB autorizado | Propriedades do sistema, bateria e armazenamento |
| ADB Sideload | ADB autorizado ou um recovery | O serviço `sideload-host:`, que é documentado. Desativado no Download Mode |
| Logs da instalação | Um recovery que dê acesso a eles, como o TWRP | Copia `/tmp/recovery.log` e o que o recovery deixou em `/cache` |
| Identificar no Download Mode | Acesso USB | Consulta que só lê, enviada uma vez quando o aparelho aparece. **Ajustes** desliga |
| Verificação do USB e do driver | Nada | Exame local. Nada é enviado ao aparelho |

Uma ferramenta que não funciona no modo atual fica desativada e explica o motivo.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📖 Documentação

Os documentos técnicos estão em inglês. Os guias, os erros e a interface existem nos dois idiomas.

| Documento | O que contém |
|---|---|
| [PROTOCOL.md](PROTOCOL.md) | Protocolo do Download Mode, PIT e formatos, com fontes e grau de confiança |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Crates, fluxo de dados e decisões |
| [COMPATIBILITY.md](COMPATIBILITY.md) | Matriz de aparelhos e regras de compatibilidade |
| [ERRORS.md](ERRORS.md) | Todos os códigos de erro, com causa e solução |
| [BUILD.md](BUILD.md) | Compilação e pacotes em cada sistema |
| [Solução de problemas](docs/troubleshooting/README.md) | Aparelho não detectado, drivers, permissões |
| [Testes](docs/development/testing.md) | Conjuntos de testes, simulador, fuzzing |

Os guias para iniciantes, firmware oficial, custom recovery e diagnóstico vêm no aplicativo e estão em [`guides/`](guides/README.md).

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🏗️ Arquitetura

A interface nunca fala com o USB, e o motor não sabe que existe uma janela. A linha de comando e o aplicativo são duas entradas para os mesmos crates.

```mermaid
flowchart TB
    UI["Rustodin, com janela"]:::front
    CLI["rustodin-cli"]:::front
    APP["Aplicação<br/>estado · seleção · sessão"]:::front

    subgraph engine [Motor]
        direction TB
        FLASH["Motor de gravação<br/>plano · simulação · gravação"]:::core
        VALID["Motor de compatibilidade"]:::core
        FW["Análise de firmware"]:::core
        PIT["PIT"]:::core
        PROTO["Protocolo do Download Mode"]:::core
    end

    subgraph links [Conexões]
        USB["USB"]:::link
        ADB["Cliente ADB"]:::link
        SIM["Simulador"]:::sim
    end

    subgraph shared [Serviços comuns]
        DIAG["Diagnóstico"]:::base
        LOG["Logging"]:::base
        STORE["Armazenamento"]:::base
        CORE["Tipos · máquina de estados"]:::base
    end

    DEV(["Aparelho Samsung"]):::device

    UI --> APP
    CLI --> APP
    APP --> FLASH & ADB & USB & STORE
    FLASH --> VALID & PROTO
    VALID --> FW & PIT
    PROTO -->|Transporte| USB & SIM
    USB <--> DEV
    ADB <--> DEV
    engine --> shared

    classDef front fill:#8B5CF6,stroke:#0D1117,color:#F0F6FC
    classDef group fill:none,stroke:#8B949E
    classDef core fill:#F74C00,stroke:#0D1117,color:#F0F6FC
    classDef link fill:#38BDF8,stroke:#0D1117,color:#0D1117
    classDef sim fill:#F0F6FC,stroke:#38BDF8,color:#0D1117,stroke-dasharray:4 3
    classDef base fill:#0D1117,stroke:#8B949E,color:#F0F6FC
    classDef device fill:#F0F6FC,stroke:#0D1117,color:#0D1117
    class engine,links,shared group
```

<details>
<summary><b>Organização do repositório</b></summary>

```text
Rustodin/
├── crates/
│   ├── rustodin-core/         Tipos, máquina de estados, privacidade, traduções
│   ├── rustodin-diagnostics/  Catálogo de erros e relatório de suporte
│   ├── rustodin-logging/      Log estruturado, filtros, exportação TXT e JSON
│   ├── rustodin-pit/          Leitor da tabela de partições
│   ├── rustodin-firmware/     Análise de pacotes, imagens e metadados
│   ├── rustodin-protocol/     Sessão do Download Mode sobre qualquer transporte
│   ├── rustodin-usb/          Detecção e transportes USB e serial
│   ├── rustodin-adb/          Cliente do servidor ADB local
│   ├── rustodin-validator/    Motor de compatibilidade
│   ├── rustodin-flash/        Plano, simulação e gravação
│   ├── rustodin-simulator/    Aparelho Samsung simulado
│   ├── rustodin-storage/      Ajustes, histórico, biblioteca de firmwares
│   ├── rustodin-guides/       Guias e seus diagramas
│   ├── rustodin-app/          O aplicativo sem a janela
│   ├── rustodin-ui/           Aplicativo com janela
│   └── rustodin-cli/          Aplicativo de linha de comando
├── assets/                    Marca e capturas de tela
├── docs/                      Instalação, desenvolvimento, solução de problemas
├── fuzz/                      Testes de fuzzing dos leitores de arquivos
├── guides/                    Guias do aplicativo, pt-BR e en-US
├── locales/                   Textos da interface e dos erros
├── packaging/                 Pacotes para Windows, Linux e macOS
└── scripts/                   Geradores e verificações de documentos e traduções
```

</details>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🔨 Como compilar

**Você precisa** do Rust 1.95 ou mais novo e do Git. O Linux também precisa de um linker C, o Windows das MSVC Build Tools e o macOS das Xcode Command Line Tools.

```bash
# Debian / Ubuntu
sudo apt install build-essential
# Fedora
sudo dnf install gcc
```

```bash
git clone https://github.com/RustDroid/rustodin.git
cd rustodin

cargo run -p rustodin-ui                 # compila para depuração e abre o aplicativo
cargo build --release --workspace        # target/release/rustodin e rustodin-cli
```

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Instaladores e outras arquiteturas: [BUILD.md](BUILD.md). O CI executa estes mesmos comandos.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🗺️ Roadmap

Um item só é marcado quando o trabalho terminou **e** os testes dele passam no CI.

<!-- roadmap:start -->
**Fase 1: base**

- [x] Arquitetura do projeto
- [x] Workspace do Cargo
- [x] Marca e identidade visual
- [x] Interface nativa
- [x] Sistema de logs

**Fase 2: aparelhos**

- [ ] Comunicação USB, escrita e à espera de validação em aparelho real
- [ ] Identificação do aparelho, escrita e à espera de validação em aparelho real
- [ ] Integração com ADB autorizado, escrita e à espera de validação em aparelho real
- [ ] ADB Sideload, escrito e à espera de validação em aparelho real
- [x] Painel de informações do aparelho

**Fase 3: firmware**

- [x] Leitor de firmware
- [x] Detecção automática do firmware
- [x] Verificação de integridade
- [x] Motor de compatibilidade
- [x] Comparação de firmware

**Fase 4: gravação**

- [x] Simulação sem gravação
- [ ] Motor de gravação, gravou firmware oficial em um aparelho e espera outros
- [x] Acompanhamento do progresso
- [x] Diagnóstico de erros
- [ ] Validação em aparelhos reais, iniciada com um aparelho

**Fase 5: distribuição**

- [x] Versões para Windows
- [x] Versões para Linux
- [x] Versões para macOS
- [ ] Primeira versão pública
- [x] Documentação integrada
- [ ] Versão estável
<!-- roadmap:end -->

Detalhes e próximos passos: [ROADMAP.md](ROADMAP.md)

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🤝 Como contribuir

Você não precisa saber Rust para ajudar.

- **Achou um problema?** Abra um [relato de erro](https://github.com/RustDroid/rustodin/issues/new?template=bug_report.yml) com o relatório sem dados pessoais que o aplicativo cria. Pode escrever em português.
- **Tem um aparelho Samsung?** Um [relatório de compatibilidade](https://github.com/RustDroid/rustodin/issues/new?template=device_compatibility.yml) só com as etapas de leitura é a contribuição mais valiosa agora.
- **Fala outro idioma?** Copie `locales/en-US` e `guides/en-US`, traduza e abra um pull request.
- **Tem uma ideia?** Comece por uma [sugestão de recurso](https://github.com/RustDroid/rustodin/issues/new?template=feature_request.yml).
- **Quer programar?** O [CONTRIBUTING.md](CONTRIBUTING.md) explica a preparação, o estilo, os testes e os pull requests.

<a href="https://github.com/RustDroid/rustodin/graphs/contributors"><img src="https://contrib.rocks/image?repo=RustDroid/rustodin" alt="Fotos de perfil de quem contribuiu com o projeto"></a>

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 🔐 Segurança

Relate vulnerabilidades de forma privada, como explica o [SECURITY.md](SECURITY.md). Pedidos para contornar proteções do aparelho estão fora do escopo e são encerrados.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## ❤️ Agradecimentos

O Rustodin é uma implementação independente, possível graças a quem publicou o que aprendeu:

- [Heimdall](https://github.com/Benjamin-Dobell/Heimdall), de Benjamin Dobell (MIT), a primeira implementação aberta do protocolo.
- [samsung-docs](https://github.com/Samsung-Loki/samsung-docs) e [Thor](https://github.com/Samsung-Loki/Thor), do projeto Samsung-Loki (MPL-2.0).
- O Android Open Source Project, pelas especificações do ADB, das imagens sparse, das imagens de boot e do AVB.
- [egui](https://github.com/emilk/egui) e [nusb](https://github.com/kevinmehall/nusb), que são a base do aplicativo e do acesso USB.

Nenhum código foi copiado desses projetos do protocolo. O [PROTOCOL.md](PROTOCOL.md) registra a origem de cada informação.

<img src="assets/dividers/circuit.svg" width="100%" alt="">

## 📜 Licença

O Rustodin é software livre, sob a [licença MIT](LICENSE-MIT) ou a [licença Apache 2.0](LICENSE-APACHE), a que você preferir. Se você não disser o contrário, suas contribuições são licenciadas da mesma forma.

As fontes Noto em `assets/fonts` têm licença própria, a [SIL Open Font License 1.1](assets/fonts/OFL.txt). Os ícones são [Material Symbols](https://github.com/google/material-design-icons), do Google, sob a Apache License 2.0.

<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/footer-light.svg">
  <img src="assets/footer.svg" width="100%" alt="">
</picture>

Feito com 🦀 Rust e movido pela comunidade.

⭐ Se o Rustodin for útil para você, considere dar uma estrela!

[Voltar ao topo](#rustodin)

<sub>O Rustodin é um projeto independente, sem nenhuma afiliação com a Samsung Electronics. Samsung, Galaxy, Odin e Knox são marcas de seus respectivos donos.</sub>

</div>
