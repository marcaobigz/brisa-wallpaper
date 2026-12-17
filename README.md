# Brisa Wallpaper

Brisa é um projeto de aplicativo para Windows 11 que transforma vídeos locais em papéis de parede animados. A ideia é simples: escolha um vídeo para cada monitor e decida o que acontece quando você abre um jogo, desconecta uma tela ou passa a usar a bateria.

**Fase atual:** planejamento. O primeiro marco é um protótipo em Rust. O desempenho será publicado depois de medido em hardware real.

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
