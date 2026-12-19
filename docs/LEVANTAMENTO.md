# Levantamento do WallbZ

Este documento consolida as decisões expressas na conversa e o estado observado no código local. Uma referência visual aprovada define a direção; ela não é evidência de que todos os detalhes já foram implementados ou testados.

## Proposta e marca

- Nome aprovado: **WallbZ**, abreviação de Wall by Z, com assinatura **by BigZ Studio**.
- Identidade: fundo azul-marinho escuro, detalhes coral/rosa e o símbolo de monitor com fita em Z. A [imagem de referência da identidade](referencias/identidade-aprovada.png) está preservada; o ícone incorporado é usado na janela e na bandeja.
- Fonte aprovada: Fyro Sans Text, incluída nos recursos locais. A distribuição pública ainda requer conferência da licença da fonte.
- Aplicativo Windows para wallpapers animados locais; foco em desempenho, privacidade e operação segura. Não executar código contido em wallpapers importados.
- Futuro: estudar criação e oficina de wallpapers depois do refinamento do aplicativo. Não há oficina funcional nesta versão.

## Layout aprovado

A [imagem aprovada](referencias/layout-aprovado.png) é a referência para a implementação. Ela mostra uma navegação lateral com a marca e as áreas Wallpapers, Monitores e Configurações; prévia grande representando apenas a tela, sem moldura física de monitor; dados da tela abaixo; seletor de monitor e vídeo; painel de enquadramento, posição, velocidade e cores do Windows.

O modo de enquadramento é uma barra integrada com seleção deslizante. Os controles devem refletir os dados e o estado reais. As telas e opções que aparecem na referência precisam ser funcionais, não apenas decorativas. A prévia mostrará o vídeo escolhido; ícones e barra do Windows na referência são uma representação visual e a estratégia de simulação ainda precisa ser definida e validada.

**Estado atual:** a janela já tem prévia real, informações do monitor, controles para vídeo, pausa, enquadramento, posição, velocidade e cores. A composição, a navegação lateral, a simulação da área de trabalho e o acabamento visual ainda diferem da referência. O menu nativo, os campos e alguns controles conservam aparência do Windows. Não afirmar fidelidade visual completa antes da comparação lado a lado e da aprovação do usuário.

## Funcionalidades e validação

| Área | Estado observado | Pendente |
| --- | --- | --- |
| Vídeo por monitor | Implementado com persistência de caminho e pausa | Testar dois monitores físicos e comportamento de arquivos ausentes |
| Enquadramento | Três modos e barra animada implementados; testes locais anteriores com vídeos horizontal e vertical | Revisar aparência conforme a referência e repetir testes integrados |
| Posição e velocidade | Controles e persistência implementados; teste local anterior de posições | Revisar aparência e testar em cenários variados |
| Bandeja e inicialização | Implementados para usuário atual | Testar logon real e medir impacto no início |
| Suspensão e reconexão | Eventos tratados no código | Testar suspensão, reconexão e novo login com dois monitores; conferir vídeo e pausa de cada um |
| Cor do Windows | Amostragem do vídeo principal, opção automática e restauração implementadas | Verificar comportamento em diferentes versões do Windows, troca de arquivo e recuperação; seguir TESTE_CORES.md |
| Segurança | Restrição a vídeo local e validação de entrada implementadas | Revisão de segurança e cobertura de formatos/arquivos inválidos |
| Interface aprovada | Implementação parcial | Reproduzir navegação e controles, integrar marca, revisar acessibilidade e validar com o usuário |
| Site e distribuição | Brisa 0.3.0 publicado anteriormente | Atualizar identidade, site, GitHub e release somente após revisão e autorização |

Não há evidência nesta transferência de teste físico completo com duas telas. Testes anteriores com uma tela e testes automatizados não comprovam reconexão, suspensão e entrada em sessão com duas telas.

## Infraestrutura e organização

O aplicativo salva preferências localmente e não precisa de banco para a função atual. Neon é uma opção se houver catálogo ou serviço compartilhado no futuro; credenciais não devem ser distribuídas no aplicativo. A Cloudflare é a plataforma escolhida para o site. Repositório remoto histórico: https://github.com/marcaobigz/brisa-wallpaper . Mudanças remotas, publicação e novos downloads dependem da revisão do usuário.

## Próximas etapas sugeridas

1. Finalizar a interface seguindo a imagem e usar a identidade aprovada em todos os pontos, sem perder pausa, recuperação de cor, inicialização ou acessibilidade.
2. Revisar e testar cada controle em uma tela e comparar visualmente com a referência.
3. Testar as transições com dois monitores quando disponíveis, incluindo suspensão e novo login.
4. Revisar licença da fonte, segurança, empacotamento e instruções; só depois preparar uma versão pública e atualizar GitHub e Cloudflare com autorização.
