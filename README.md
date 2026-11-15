# OpenDoor

Navegador open-source **experimental**, em fase muito inicial, planejado para Linux e Android.

> **Aviso:** este projeto não foi auditado e não deve ser usado para tarefas sensíveis. Ainda não há navegador funcional neste repositório.

## Estado atual

| Item | Estado |
| --- | --- |
| `opendoor-core`: validação de URLs de navegação | Implementado, com testes unitários |
| App Linux (GTK + WebKitGTK) | Não existe |
| App Android (WebView) | Não existe |
| Abas, favoritos, histórico, downloads | Não existem |
| Listas de filtros / bloqueio de rastreadores | Não existem |

Hoje o repositório contém apenas o núcleo em Rust. Não há janela, WebView nem navegação real.

## Objetivos do projeto

- Reutilizar os motores web das plataformas (WebKitGTK no Linux, Android WebView no Android), sem criar um motor próprio.
- Manter a lógica compartilhada em Rust, independente de plataforma e de interface.
- Privacidade por padrão: sem telemetria, sem envio automático de logs, sem sincronização no escopo inicial.
- Medir o consumo de memória em cenários reais antes de fazer qualquer afirmação sobre ele.

Estes são objetivos, não resultados. Nada disso foi medido ou demonstrado ainda.

## O que o núcleo faz

`crates/opendoor-core` valida endereços digitados. A função `validate_navigation_url` aceita apenas:

- URLs absolutas `http` e `https`, com host;
- sem usuário ou senha embutidos;
- sem caracteres de controle e com no máximo 2048 bytes (limite provisório).

Esquemas como `javascript:`, `file:`, `data:` e `about:` são rejeitados. Texto sem esquema, como `example.com`, também é rejeitado, e nada é enviado a um serviço de pesquisa.

O núcleo **não é um motor web** e não depende de GTK, Android ou WebKitGTK.

## Como compilar e testar

Requisito: toolchain Rust (https://rustup.rs). A versão mínima do Rust ainda não foi definida.

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
```

## Verificações realizadas

- Testes unitários do núcleo (12 testes): executados localmente em Arch Linux (rolling) com rustc 1.99.1.
- CI no GitHub (fmt, check, test em `ubuntu-latest`): passou no commit `6c8c82a`. Veja a aba Actions para execuções mais recentes.
- Linux GTK/WebKitGTK, Android, outras distribuições e aparelhos: **não testados**, pois ainda não existem.

## Dependências

- [`url`](https://crates.io/crates/url) (validação conforme o padrão WHATWG). A licença do crate e as de suas dependências indiretas ainda precisam ser revisadas.

## Licença

Ainda não foi escolhida. Não há arquivo `LICENSE`, então não presuma permissão de uso ou redistribuição.

## Segurança e privacidade

- Não use este projeto para tarefas sensíveis.
- Segurança em navegadores depende de atualizações do motor web, que são responsabilidade da plataforma e do sistema.
- Não há telemetria nem envio automático de dados.
- Ainda não existe um canal formal para relato de vulnerabilidades.
