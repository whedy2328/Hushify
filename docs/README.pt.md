# Hushify · v1.0.0

[English](../README.md) · Português

Utilitário Windows nativo e leve em Rust que pausa o Spotify quando outro aplicativo reproduz áudio e retoma quando há silêncio. Interface compacta, filtros, bandeja, idiomas e EcoQoS. Sem contas, telemetria ou ambientes de execução adicionais.

## Baixar

[Hushify v1.0.0 para Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Extraia para uma pasta com permissão de escrita e execute `hushify.exe`. Para atualizar, encerre a versão antiga pela bandeja e substitua os arquivos. As configurações são preservadas. O executável não é assinado.

O ZIP contém apenas o executável; o ícone e as traduções estão incorporados. Os arquivos de configuração são criados ao salvar as preferências.

## Uso

- **Pausa automática:** ative e aplique. Hushify retoma apenas as próprias pausas; o Spotify controla as transições de áudio.
- **Inicialização:** Hushify pode iniciar oculto. A reprodução automática espera o Spotify já aberto; configure a inicialização do Spotify separadamente.
- **Filtros:** nomes EXE separados por vírgula. As exclusões têm prioridade; uma lista de permissões vazia permite os outros apps. Exemplos cinza não são regras.
- **Interrupções frequentes:** três pausas do mesmo app em um segundo abrem um diálogo no primeiro plano. Você escolhe se deseja excluir o app.
- **Idioma:** detecção da língua do Windows na primeira execução, com inglês como alternativa. As duas janelas oferecem 14 idiomas e salvam a escolha.
- **Sair:** pela janela ou bandeja; ocultar mantém o monitoramento.
- **Tema:** a interface e o menu de idiomas seguem automaticamente o modo claro ou escuro dos aplicativos do Windows.

Limite fixo de 0,01%, amostragem a cada 50 ms sem espera adicional. O tempo de resposta depende do Windows e do Spotify. EcoQoS e prioridade baixa; use `hushify.exe --normal-priority` para diagnosticar latência. É necessário o Spotify desktop local com sessão de mídia do Windows. Spotify web e Spotify Connect remoto não são suportados. O áudio não é gravado, transmitido ou modificado.

## Compilar

Rust stable no Windows: `cargo test --locked` e `cargo build --locked --release`. [Catálogo de traduções](../locales/catalog.txt).
