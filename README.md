# OpenDoor

Navegador experimental, ainda em desenvolvimento. **Não foi auditado e não deve ser usado para tarefas sensíveis.**

## Estado do projeto

| Componente | Estado |
| --- | --- |
| `opendoor-core` | Validação de URLs em Rust, com testes unitários |
| App Linux (GTK + WebKitGTK) | Protótipo navegável; testar localmente antes de usar |
| App Android (WebView) | Protótipo inicial adicionado; compilação e execução ainda não verificadas |
| Abas, favoritos, histórico persistente e downloads | Ainda não implementados |

O app Android usa o WebView fornecido pelo sistema, não um motor próprio. No momento, seu validador de entrada está em Kotlin e ainda não chama o núcleo Rust; compartilhar o mesmo código entre plataformas continua pendente.

## Funcionalidades do protótipo Android

- Barra que abre endereços HTTP/HTTPS e pesquisa texto no DuckDuckGo.
- Navegação voltar/avançar/recarregar e indicador de carregamento.
- HTTP sem TLS bloqueado por padrão no manifesto; erros de certificado TLS são sempre cancelados.
- Acesso a arquivos e conteúdo local desativado; conteúdo misto bloqueado.
- Pop-ups, permissões e downloads bloqueados (não há fluxos de consentimento/download implementados).
- Cookies desativados e cache/formulários limpos na inicialização; isso não substitui uma auditoria de armazenamento do WebView.

Enviar uma pesquisa transmite o texto ao DuckDuckGo por uma URL pública. Não é uma API de resultados nem um proxy privado.

## Compilar e testar

### Núcleo Rust e Linux

Requer Rust e, para o app Linux, GTK 4.10+ e WebKitGTK compatível.

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
```

### Android

Requer JDK 11+, Android SDK Platform 35 e Gradle 8.9+ instalado. A partir da raiz:

```bash
gradle -p android :app:assembleDebug
gradle -p android :app:installDebug
```

O alvo mínimo é Android 8 (API 26). O protótipo Android ainda não foi compilado ou testado em dispositivo/emulador neste projeto.

## Privacidade e segurança

- Sem telemetria, sincronização ou envio automático de logs implementados.
- O site visitado ainda recebe as requisições normais do navegador; o WebView é mantido pelo sistema Android.
- A busca envia a consulta ao DuckDuckGo quando o usuário a submete.
- Não use para tarefas sensíveis. A segurança de um navegador também depende de atualizações da plataforma e do motor web.
- A licença do projeto ainda não foi definida.
