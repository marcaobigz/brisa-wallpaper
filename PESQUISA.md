# Direção inicial do projeto

Aplicativo para Windows 11, com núcleo em Rust e reprodução de MP4/H.264 local. Esta é uma especificação inicial. As metas dependem de validação em hardware real.

## Necessidades observadas

| Relato público | Decisão proposta |
| --- | --- |
| [Wallpaper Engine mostra preto após suspensão no segundo monitor](https://www.reddit.com/r/wallpaperengine/comments/hgbqh4/2nd_monitor_goes_black/) | Restaurar a associação de cada tela ao reconectar e manter uma imagem estática disponível durante a recuperação. |
| [Pausa inesperada em configuração com várias telas no Lively](https://github.com/lively-community/lively/issues/3110) | Oferecer pausa por tela ou global e indicar a regra ativa na bandeja. |
| [Resultados de busca fora do tema no Workshop](https://www.reddit.com/r/wallpaperengine/comments/1g2ukym/why_are_wallpapers_so_bad/) | Se houver catálogo, persistir filtros de inclusão e exclusão entre buscas. |
| [Modo de alta prioridade afeta outras contas](https://steamcommunity.com/app/431960/discussions/2/1743342383226155273/) | Inicialização opcional por usuário. |

Relatos qualitativos apontam cenários para teste. A amostra não mede frequência nem participação de mercado.

## Segurança e inicialização

- Importar somente arquivos de vídeo locais. Verificar contêiner e codec, limitar dimensões e rejeitar mídia inválida antes de salvar a configuração. Não executar conteúdo importado. [Contexto sobre wallpapers executáveis](https://www.tomshardware.com/tech-industry/cyber-security/kaspersky-finds-malware-hidden-in-steam-wallpapers-that-hijacks-accounts-to-spread-itself)
- Para a primeira distribuição Win32, usar entrada opcional em HKCU Run. Registrar somente o executável instalado com caminho entre aspas e argumento fixo. Respeitar a desativação pelo Windows. O sistema pode adiar a execução. [Documentação Microsoft](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys)
- Ao entrar, ler somente o perfil ativo. Aguardar a área de trabalho, restaurar as telas e iniciar o decodificador apenas onde houver reprodução. Adiar biblioteca e miniaturas até a abertura da interface.
- Se o arquivo sumir ou falhar repetidamente, manter fundo estático, registrar o motivo localmente e permitir escolher outro arquivo pela bandeja.

## Validação proposta

Comparar inicialização desativada e ativada na mesma máquina. Medir tempo até desktop utilizável, tempo entre início do processo e primeiro quadro, CPU e leitura de disco no logon. Testar login frio, suspensão, reinício do Explorer, reconexão de monitor, mídia inválida e desativação no Gerenciador de Tarefas.
