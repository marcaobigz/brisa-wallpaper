# WallbZ · by BigZ Studio

WallbZ é um aplicativo para Windows que usa vídeos locais como papéis de parede animados. A proposta é oferecer uma experiência leve, privada e fácil de configurar, com controle individual por monitor e recuperação confiável quando a configuração das telas muda.

Este repositório reúne o histórico do projeto anteriormente chamado Brisa Wallpaper e a implementação local do WallbZ. A versão pública existente ainda é o **Brisa 0.3.0**; as mudanças de identidade e interface aqui descritas ainda precisam de revisão e não foram publicadas.

![Identidade aprovada](docs/referencias/identidade-aprovada.png)

## O que existe na versão local

- Reprodução em loop de MP4 local usando Windows Media Foundation, atrás dos ícones da área de trabalho.
- Seleção, vídeo e pausa manual por monitor, com controles na janela e na bandeja.
- Inicialização opcional por usuário e restauração das preferências salvas localmente.
- Prévia do vídeo, informações do monitor e enquadramento **Preencher**, **Ajustar** ou **Esticar** com barra animada; posição e velocidade configuráveis.
- Cor de destaque do Windows a partir de uma amostra do vídeo do monitor principal, aplicação automática opcional ao trocar o vídeo e restauração da configuração anterior. A integração usa funções internas do Windows e precisa de validação entre versões do sistema.
- Restauração do quadro pausado por monitor após reconexão, suspensão e novo login no Windows. Consulte o [relatório dos testes em duas telas](docs/TESTE_DOIS_MONITORES.md).

O desenho da janela ainda está em desenvolvimento e **não corresponde integralmente ao layout aprovado**. Veja [levantamento, decisões e pendências](docs/LEVANTAMENTO.md) e a [referência visual](docs/referencias/layout-aprovado.png).

## Compilar e executar

É necessário Windows, Rust e as ferramentas C++ MSVC. No PowerShell, nesta pasta:

```powershell
cargo test --locked
cargo run --release --locked
```

O binário local é gerado em `target/release/brisa-wallpaper.exe`. O nome técnico e as chaves de configuração antigas ainda são mantidos por compatibilidade. Use o seletor da janela para escolher um MP4/H.264. Fechar a janela recolhe o aplicativo para a bandeja; use o menu da bandeja para sair.

## Arquivos do projeto

- `src/`: reprodução, monitores, interface, configurações e cores do Windows.
- `assets/`: ícone e fontes incorporados ao aplicativo.
- `docs/`: levantamento e referências aprovadas.
- `PESQUISA.md`: pesquisa inicial e fontes.
- `TESTE_CORES.md`: roteiro de validação da cor do Windows.
- `site/`: site do Brisa existente, ainda não atualizado para esta identidade.
- `target/`: compilações e materiais locais de testes; não é incluído no Git.

As preferências ficam no computador e o app funciona sem banco de dados. Caso um recurso futuro necessite dados compartilhados, a intenção é avaliar Neon no servidor. O site é hospedado na Cloudflare; nenhuma alteração no site ou GitHub acompanha esta revisão local.
