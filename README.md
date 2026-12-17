# Brisa Wallpaper

Brisa é um projeto de aplicativo para Windows 11 que transforma vídeos locais em papéis de parede animados. A ideia é simples: escolha um vídeo para cada monitor e decida o que acontece quando você abre um jogo, desconecta uma tela ou passa a usar a bateria.

**Versão pública 0.1.0 para Windows 11 x64.** O Brisa reproduz MP4/H.264 locais em loop, com controle por monitor.

[Site e instruções](https://brisa-wallpaper.pressao-mundial-loggi.workers.dev/) · [Baixar executável](https://github.com/marcaobigz/brisa-wallpaper/releases/download/v0.1.0/brisa-wallpaper-windows-x64.exe) · [Release e SHA-256](https://github.com/marcaobigz/brisa-wallpaper/releases/tag/v0.1.0)

## Usar a interface da branch principal

Com o Rust e as ferramentas de compilação MSVC instalados, abra o PowerShell na pasta do projeto:

```powershell
cargo run --release
```

Selecione um monitor, clique em **Escolher vídeo…** e abra um MP4/H.264. A janela mostra o arquivo atual e o estado da tela. Cancelar o seletor ou escolher um arquivo incompatível preserva a escolha anterior. Essa interface está no código da branch principal e é posterior à versão 0.1.0.

Use **Pausar** ou **Retomar** na janela ou clique com o botão direito no ícone do Brisa na bandeja e escolha o monitor. A pausa automática continua valendo enquanto uma janela maximizada ou em tela cheia cobre a tela. O botão **X** recolhe o controle para a bandeja. Use **Abrir Brisa** para voltar ou **Sair do Brisa** para encerrar a reprodução.

O Brisa salva o caminho do vídeo e a pausa manual de cada monitor no perfil do usuário do Windows. A pausa automática é recalculada conforme as janelas abertas. Ao receber uma notificação de suspensão, o app libera os players. Ao retomar ou detectar mudança de monitores, recompõe a saída nos monitores disponíveis. Um player recriado começa no início do vídeo.

## Restaurar ao entrar no Windows

Use uma cópia do executável em uma pasta permanente, aplique o primeiro vídeo e clique em **Iniciar com o Windows** na janela do Brisa. Clique novamente para desativar. O Windows também permite bloquear a partida em **Aplicativos de inicialização**. A opção é individual para cada conta.

Ao entrar, o Brisa inicia na bandeja, aguarda o primeiro ciclo do temporizador e consulta os monitores conectados. O decodificador só é inicializado quando uma tela tem um arquivo configurado e pode reproduzir. Se o arquivo estiver indisponível, o fundo do Windows continua visível e o app tenta novamente após 30 segundos.

Feche a sessão atual do Brisa antes de aplicar um perfil pela linha de comando. Um arquivo sem seletor define o vídeo dos monitores conectados e o padrão para telas novas. Para trocar apenas uma tela, use o nome mostrado no menu. Exemplos para um executável instalado:

```powershell
.\brisa-wallpaper.exe --monitor DISPLAY2 "C:\Videos\mar.mp4"
.\brisa-wallpaper.exe --restore
.\brisa-wallpaper.exe --autostart on
.\brisa-wallpaper.exe --autostart off
```

Para verificar um arquivo sem aplicar o wallpaper, use `cargo run -- --check "C:\Videos\paisagem.mp4"`. Os testes unitários rodam com `cargo test`.

## Como será usar o Brisa

1. Arraste um MP4 com vídeo H.264 e escolha o monitor.
2. Selecione a regra de pausa. Durante um jogo, o segundo monitor poderá continuar animado ou acompanhar a pausa do principal.
3. Feche a janela. O ícone da bandeja mostrará o estado de cada tela, com mensagens como “Pausado por tela cheia”.
4. Se quiser restaurar o perfil ao entrar no Windows, ative a inicialização para a sua conta.

O vídeo e as preferências ficarão no computador. O importador aceitará mídia local validada. Se o arquivo mudar de lugar, o app preservará o fundo estático e indicará pela bandeja como escolher outro.

## Plano de desenvolvimento

| Marco | Entrega | Como vamos validar |
| --- | --- | --- |
| 1. Reprodução | Núcleo em Rust e vídeo local via Media Foundation e Direct3D 11 | Reproduzir em loop atrás dos ícones, fechar o app e recuperar a área de trabalho. Rejeitar arquivos inválidos. |
| 2. Monitores e pausa | Perfil por tela, pausa manual, por cobertura e por bateria | Testar um jogo em um monitor, reconectar o segundo e retomar após suspensão e reinício do Explorer. |
| 3. Inicialização | Opção por usuário, restauração do perfil e recuperação com imagem estática | Comparar logons com a opção ligada e desligada. Verificar que desativá-la pelo Windows é respeitado. |
| 4. Primeira versão pública | Distribuição pelo GitHub e site estático na Cloudflare | Testar instalação e remoção em conta comum e publicar resultados com hardware, vídeo e configurações usados. |

## Como avaliaremos o desempenho

Usaremos o mesmo vídeo, resolução e taxa de quadros no Brisa, no Wallpaper Engine e no Lively, com fundo estático como referência. Mediremos memória e consumo de energia com o desktop visível, regularidade dos quadros do jogo com o wallpaper pausado e custo de manter a segunda tela animada. No logon, registraremos separadamente o tempo até o desktop utilizável e o tempo do início do processo ao primeiro quadro.

## Site e dados

O site de apresentação e os links de download serão hospedados na Cloudflare. A primeira versão guardará as configurações localmente e funcionará offline. Se surgir um recurso que precise de dados compartilhados, como um catálogo público, usaremos Postgres no Neon por meio de uma API. As credenciais ficarão no servidor.

As decisões sobre recuperação de monitores, pausa e inicialização vieram de [relatos de usuários e da pesquisa do projeto](PESQUISA.md).
