# Teste de cores do WallbZ

Objetivo: verificar a cor de destaque escolhida a partir do vídeo do monitor principal e a restauração da preferência anterior.

## Preparação

- Registrar a versão do Windows, a versão do WallbZ, a quantidade de monitores e se o Windows está no modo de cor automático ou manual.
- Anotar a cor de destaque anterior e o estado das opções de cor na barra de tarefas e nas bordas das janelas.
- Usar vídeos de teste vermelho, verde e azul em MP4/H.264, além de um vídeo que comece preto e mude de cor.
- Fazer o teste com a versão local e guardar o resultado antes de liberar uma versão pública.

## Casos

| Cenário | Ação | Resultado esperado |
| --- | --- | --- |
| Aplicar | Aplicar um vídeo vermelho ao monitor principal e clicar em Aplicar cor. | A cor de destaque muda para a cor obtida do primeiro quadro. A opção de colorir barra e bordas continua como estava. |
| Troca de vídeo | Aplicar verde ao monitor principal e observar sem clicar em Aplicar cor. Em seguida, clicar. | Registrar o comportamento atual e confirmar que a cor muda após a ação explícita. |
| Monitor secundário | Usar vídeos de cores diferentes e alterar a seleção na janela. | Aplicar cor sempre usa o vídeo do monitor principal. |
| Repetição | Aplicar vermelho e depois verde sem restaurar. | Restaurar cor retorna à preferência anterior à primeira aplicação. |
| Reabrir | Aplicar uma cor, sair do WallbZ, reabrir e clicar em Restaurar cor. | A cor anterior é restaurada e o registro de recuperação é removido após sucesso. |
| Modo automático | Repetir com cor automática ativada no Windows. | Após restaurar, o modo automático e seu comportamento anterior voltam. |
| Mudança externa | Aplicar uma cor, mudar a cor nas Configurações do Windows e restaurar no WallbZ. | Registrar o resultado e verificar se o comportamento está claro para o usuário. |
| Arquivo ausente | Mover o vídeo principal e clicar em Aplicar cor. | O app informa o erro e conserva a cor atual e a possibilidade de restaurar. |
| Quadro inicial preto | Usar vídeo com início preto e restante colorido. | Registrar a cor escolhida e decidir se a amostragem de um único quadro atende à experiência desejada. |
| Interrupção | Encerrar o processo depois de aplicar e abrir novamente. | A opção Restaurar cor recupera a preferência anterior. |

## Comparação com Wallpaper Engine

Usar o mesmo vídeo e o mesmo monitor. Registrar se cada app usa uma cor de esquema ou uma amostra do vídeo, quando atualiza a cor e o que acontece ao desativar a função. A documentação do Wallpaper Engine informa que a opção Adjust Windows color utiliza a propriedade scheme color. Não presumir que ele atualiza a cor a cada quadro.

## Registro

Anotar cor antes e depois, modo automático ou manual, comportamento da barra e das bordas, tempo até a mudança e qualquer erro. Repetir em pelo menos duas versões do Windows 11 e com dois monitores antes da publicação.

Fontes: https://docs.wallpaperengine.io/en/web/customization/properties.html e https://support.microsoft.com/en-us/windows/experience/personalization/personalize-your-colors-in-windows
