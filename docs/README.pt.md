<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Português

Utilitário Windows nativo e leve em Rust que pausa o Spotify quando outro aplicativo reproduz áudio e retoma quando há silêncio. Interface compacta, filtros, bandeja, idiomas e EcoQoS. Sem contas, telemetria ou ambientes de execução adicionais.

> [!NOTE]
> **Projeto criado com vibe coding e IA.** Hushify foi concebido, orientado e testado por [whedy2328](https://github.com/whedy2328) e desenvolvido com a ajuda do **ChatGPT**.

## Baixar

[Hushify v1.0.0 para Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Baixe `hushify.exe` em uma pasta com permissão de escrita e execute-o. Para atualizar, encerre a versão antiga pela bandeja e substitua o executável. As configurações são preservadas. O executável não é assinado.

O ícone e as traduções estão incorporados no EXE. Os arquivos de configuração são criados ao salvar as preferências.

## Uso

- **Pausa automática:** O Hushify pausa o Spotify automaticamente, ignora sons do sistema Windows e retoma apenas as próprias pausas.
- **Inicialização:** Hushify pode iniciar oculto. A reprodução automática aguarda o Spotify sem limite de tempo, mesmo se aberto manualmente depois; Hushify não abre o Spotify sozinho.
- **Filtros:** nomes EXE separados por vírgula. As exclusões têm prioridade; uma lista de permissões vazia permite os outros apps. Exemplos cinza não são regras.
- **Escolher apps:** clique em `+` ao lado de um filtro para buscar executáveis em execução e adicionar vários apps. Ainda é possível digitar nomes; Aplicar salva a seleção.
- **Redefinir configurações:** restaura os padrões após confirmação, incluindo filtros e inicialização, preservando o idioma e os registros existentes.
- **Interrupções frequentes:** Quatro pausas rápidas do mesmo app abrem imediatamente um diálogo no primeiro plano. A janela de detecção se adapta aos atrasos. O app é ignorado temporariamente até você decidir; nenhuma exclusão permanente sem consentimento.
- **Idioma:** detecção da língua do Windows na primeira execução, com inglês como alternativa. As duas janelas oferecem 14 idiomas e salvam a escolha.
- **Sair:** Saia pela janela ou bandeja. Se Minimizar para a bandeja ao fechar estiver ativado, X oculta a janela; caso contrário, encerra o Hushify.
- **Tema:** a interface e o menu de idiomas seguem automaticamente o modo claro ou escuro dos aplicativos do Windows.
- **Atualizações:** consulta o GitHub uma vez ao iniciar ou manualmente e notifica novas versões pelo Windows. Atualizações automáticas vêm desativadas; se ativadas, o EXE é verificado com SHA-256 e instalado quando a janela está minimizada ou oculta.

Nas configurações avançadas, ajuste sensibilidade, duração mínima do som, espera de silêncio e filtros. Padrões: 0%, som mínimo 0 ms, silêncio 0 ms; amostragem 50 ms. O tempo de resposta depende do Windows e do Spotify. EcoQoS e prioridade baixa; use `hushify.exe --normal-priority` para diagnosticar latência. É necessário o Spotify desktop local com sessão de mídia do Windows. Spotify web e Spotify Connect remoto não são suportados. O áudio não é gravado, transmitido ou modificado.

O log de diagnóstico fica desativado por padrão. Ative-o nas configurações avançadas para registrar localmente nomes EXE, configurações, picos de áudio e eventos de mídia com intervalo alvo de 20 ms. Dois arquivos de até 8 MiB: Hushify.log e Hushify.previous.log. Revise o log antes de anexá-lo voluntariamente a uma issue. Áudio, títulos, URLs e caminhos completos não são registrados.

## Compilar

Rust stable no Windows: `cargo test --locked` e `cargo build --locked --release`. [Catálogo de traduções](../locales/catalog.txt).

## Licença e privacidade

[Licença MIT](../LICENSE) · [Privacidade](../PRIVACY.md)
