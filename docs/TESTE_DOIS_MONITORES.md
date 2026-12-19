# WallbZ em dois monitores — teste local de 19/12/2026

A correção passou nos testes físicos de reconexão, suspensão e novo login. A primeira rodada abaixo documenta a falha original. As rodadas seguintes trazem as medições feitas após a correção.

## Primeira rodada

| Verificação | Resultado |
| --- | --- |
| Identificação | DISPLAY1 principal, 1920 × 1080. DISPLAY5 ultrawide, 3440 × 1440, situada acima da principal nas coordenadas do Windows. |
| Vídeo e pausa por tela | O vídeo pessoal da principal permaneceu associado a ela. A ultrawide recebeu um MP4 vertical verde. O botão de pausa de cada monitor mudou independentemente. Quando a principal teve a pausa manual desativada, a pausa automática por cobertura permaneceu ativa. |
| Inicialização do app | Ao executar o comando registrado para o login com os perfis de teste, o WallbZ restaurou a pausa manual na principal e a reprodução na ultrawide. |
| Retirada e reconexão do cabo | O Windows e o WallbZ passaram de duas telas a uma e voltaram a duas. O mesmo processo recriou a saída da ultrawide nas coordenadas esperadas. O usuário confirmou a faixa verde na tela. |
| Suspensão e retomada | O log do Windows registrou os eventos de energia 42 e 107 e o evento de retomada 1. A saída de vídeo desapareceu e foi recriada pelo mesmo processo. Após o retorno, a ultrawide indicou reprodução e três pontos centrais exibiram RGB (0, 255, 1). A principal continuou em pausa manual. |
| Quadro pausado na principal | O arquivo e a pausa foram preservados. Após a inicialização e a retomada, o app não criou superfície de vídeo para o monitor pausado. O código adia a criação do player enquanto a pausa está ativa. A restauração visual do quadro congelado segue pendente. |
| Saída e novo login da conta | O usuário informou ter saído e voltado. Na sessão observada, o Explorer e o WallbZ mantiveram os mesmos PIDs e horários de criação. O último evento de início de sessão antecedia o teste. Os valores exibidos também divergiram dos perfis de teste. Resultado inconclusivo para um novo login real. |

A faixa verde central corresponde ao conteúdo do MP4 vertical usado no teste. Esta rodada não mediu a fluidez de vídeo em movimento nos dois monitores simultaneamente.

## Reteste da restauração do quadro pausado

O executável corrigido preserva em memória a posição do vídeo de cada monitor em pausa manual. Ao substituir a superfície do desktop, o player volta a essa posição antes de mostrar a superfície. Ao iniciar um novo processo com o perfil já pausado, o quadro inicial é a referência.

O teste usou dois MP4 distintos, com a tonalidade mudando ao longo da reprodução. Ambos foram pausados depois do início. A medição leu três pontos centrais por tela, repetiu a leitura após 1,3 segundo e comparou com a referência de cada monitor.

| Evento físico | Principal, 1920 × 1080 | Ultrawide, 3440 × 1440 |
| --- | --- | --- |
| Antes da retirada do cabo | RGB (209, 35, 30) | RGB (20, 34, 209) |
| Depois da reconexão da ultrawide | Mesmo RGB e pausa manual | Mesmo RGB e pausa manual |
| Depois de suspender e acordar o PC | Mesmo RGB e pausa manual | Mesmo RGB e pausa manual |

O Windows registrou a suspensão e a retomada. O WallbZ recriou as duas saídas no mesmo processo. Em uma rodada adicional com recriação simulada, Retomar voltou a animar cada tela individualmente. Na primeira tentativa de medir movimento, a principal ainda estava preta na leitura feita após dois segundos. A repetição com espera por mudança entre quadros confirmou a reprodução. Os perfis originais foram restaurados e conferidos no encerramento.

## Persistência da pausa ao iniciar um novo processo

O WallbZ passou a salvar a posição de pausa manual no perfil do usuário do Windows, por identificador do monitor e caminho do vídeo. Um perfil antigo sem marcador começa pelo quadro inicial. A troca de vídeo descarta o marcador anterior.

Na rodada de 19/12/2026, a tela principal foi pausada em 35.344.134 unidades de 100 ns e a ultrawide em 75.248.680. Antes de encerrar o processo, os pontos centrais medidos eram RGB (210, 30, 30) e (20, 46, 210), respectivamente. Após iniciar o executável com o argumento de login, ambas as pausas e as duas medições foram reproduzidas. No teste físico, o Windows registrou a saída da conta às 10h16min53s e o novo login às 10h17min08s. A sessão mudou de 6 para 7 e o WallbZ abriu automaticamente com o argumento de inicialização. Três pontos por tela, medidos duas vezes no novo processo, retornaram os mesmos valores RGB da referência. As pausas manuais permaneceram ativas nas duas telas. Os perfis e marcadores originais foram restaurados após a comparação.
