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

Instale GTK 4 e WebKitGTK compatíveis com `webkit6`, então rode `cargo run -p opendoor-linux`. Verifique também `cargo fmt --all -- --check`, `cargo check --workspace --locked` e `cargo test --workspace --locked`. CI ainda não valida o binário GTK nem o app Android.

## Segurança

O motor de renderização é fornecido pela plataforma e não foi auditado pelo projeto. Downloads, permissões e pop-ups são bloqueados no protótipo Linux. Isso não equivale a uma auditoria de segurança. Ainda não há licença escolhida.
