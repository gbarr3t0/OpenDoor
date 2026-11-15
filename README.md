# OpenDoor

Protótipo experimental de navegador para Linux (GTK 4/WebKitGTK) e Android (Android WebView). Não auditado; não use para tarefas sensíveis.

## Estado e limites

- `opendoor-core`: valida URLs e constrói URLs públicas de pesquisa para DuckDuckGo e Bing. Isso não é uma API de busca; ao abrir a URL, a consulta é enviada ao provedor.
- Linux: protótipo GTK/WebKit com abas, favoritos e histórico em memória. O app Linux ainda requer validação local de build/runtime.
- Android: shell experimental Android WebView em `apps/android`; usa WebView do sistema, abas limitadas, histórico apenas na sessão, favoritos em SharedPreferences e seleção de provedor.
- Tor: não implementado. A UI não deve indicar que o tráfego está sendo roteado por Tor. Um proxy configurado no WebView não fornece, sozinho, garantia de ausência de tráfego direto/fallback.
- Favoritos Android persistem localmente; o estado Linux atual é mantido em memória e se perde ao fechar o app.
- `private_mode`/histórico da sessão não deve ser interpretado como isolamento completo de cookies, cache ou rede.

## Android

Abra `apps/android` no Android Studio com Android Gradle Plugin 8.7.3 e SDK 35. Não há Gradle wrapper neste protótipo. Build e execução ainda precisam ser testados em aparelho/emulador.

## Linux

Instale GTK 4 e WebKitGTK compatíveis com `webkit6`, então rode `cargo run --release -p opendoor-linux` (sem `--release` o app fica muito mais lento). Verifique também `cargo fmt --all -- --check`, `cargo check --workspace --locked` e `cargo test --workspace --locked`. CI ainda não valida o binário GTK nem o app Android.

## Segurança

O motor de renderização é fornecido pela plataforma e não foi auditado pelo projeto. Downloads e permissões são bloqueados no protótipo Linux. Janelas abertas sem clique do usuário também são bloqueadas, e links que pedem nova janela por clique abrem como nova aba. Isso não equivale a uma auditoria de segurança. Ainda não há licença escolhida.

## Pesquisa e privacidade (protótipo Linux)

- Ao abrir o app e ao abrir uma aba nova, nada é carregado: a aba começa em branco e nenhuma requisição é feita até você digitar um endereço.
- A pesquisa pela barra de endereço vem **desligada**. Você pode ligá-la em Configurações escolhendo DuckDuckGo ou Bing; ao ligar, o texto digitado que não for um endereço é enviado ao provedor escolhido.
- A sessão de rede é efêmera: cookies e cache não são gravados em disco. O código do OpenDoor não inclui telemetria; o comportamento de rede do motor WebKitGTK não foi auditado por nós.
