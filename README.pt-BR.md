# orbiterror.com

<p>
  <a href="README.pt-BR.md"><img src="https://flagcdn.com/24x18/br.png" width="24" height="18" alt="Português"> Português</a>
  &nbsp;·&nbsp;
  <a href="README.md"><img src="https://flagcdn.com/24x18/us.png" width="24" height="18" alt="English"> English</a>
</p>

<a href="https://youtu.be/FbPs5mvKd98" title="Assista ao teaser de orbiterror.com">
  <img src="https://img.youtube.com/vi/FbPs5mvKd98/maxresdefault.jpg" width="720" alt="Teaser de orbiterror.com: clique para assistir">
</a>

▶ [Assista ao teaser](https://youtu.be/FbPs5mvKd98)

Versão 0.7.0 (Módulo 7)

Um jogo em primeira pessoa numa estação espacial às escuras, escrito em Rust
com seu próprio ray tracer, e um curso que ensina como ele é construído, um
módulo de cada vez.

## A história

Uma falha no controle de órbita atingiu a estação, e ela está caindo em direção
à atmosfera. Atravesse o labirinto escuro de corredores até o hangar do ônibus
espacial antes que ela pegue fogo.

O visor do capacete faz a contagem regressiva até o momento em que a estação se
desintegra. Encontre a porta da câmara de descompressão com a lâmpada vermelha e
entre nela antes que o tempo acabe. Se a contagem chegar a zero, a estação se
desfaz e a partida está perdida. Cada partida gera um labirinto novo, e o tempo
que você recebe vem desse labirinto, então toda partida pode ser vencida. No
último minuto os números ficam vermelhos e piscam, a visão treme, o calor avança
pelas bordas e o metal range com mais frequência.

## Antes do primeiro passo

- Toda vez que o jogo começa, abre com um curta, com som próprio e sem música.
  **Escape** pula o filme. Depois aparece o menu e a música começa.
- O menu e a ajuda ficam em **português** (na primeira vez) ou **inglês**:
  **L** troca, e a escolha é guardada.
- **H** no menu abre a ajuda: a história, o objetivo, as teclas, os biobots,
  suas ferramentas, o mapa, as recargas e o relógio, em sete páginas.
- A estação em si só fala inglês: visor, avisos e mensagens finais são os
  mesmos nos dois idiomas.

O Módulo 7 é o último que acrescenta recursos ao jogo. O Módulo 8 leva o mesmo
jogo para o navegador.

## A arma de raios

Sua mão direita, na luva do traje pressurizado, segura uma arma de raios.

- Uma pequena mira marca o centro da visão. Mire com o mouse e atire com o
  botão esquerdo ou Espaço: um toque, um tiro.
- O tiro dá um clarão, estala pelo corredor, solta faíscas e deixa uma marca de
  queimado que fica até o fim da partida.
- A arma guarda 6 cargas, mostradas ao lado do relógio. Vazia, ela só faz
  clique.
- Células de carga ficam penduradas em algumas paredes dos corredores, com uma
  luzinha piscando, e aparecem no mapa. Perto de uma, aperte E para pegar 3
  cargas, até o máximo de 6.

## Eles ainda estão aqui

Os alienígenas que atingiram a estação nunca subiram a bordo. Seus drones
biológicos, sim: vieram como sementes dentro de micrometeoritos e estão
crescendo no escuro. **Um toque de qualquer um deles mata.**

- **Vermes** são centopeias pálidas do comprimento de um braço. São cegos e
  sentem o movimento: fique parado e o verme ignora você. Ele vem rápido, pelo
  chão, pelas paredes e pelo teto, e explode quando alcança você. Só um tiro na
  cabeça o detém. Preste atenção no som de muitas patinhas.
- **Bolhas de gosma** são bolas irregulares que brilham verde-limão e zumbem
  como um motor. Elas vão atrás da luz: sua lanterna, o clarão de um tiro, um
  bastão de luz aceso. Desligue a lanterna (F3) e elas perdem você. Antes de
  cuspir um disparo, a bolha brilha muito mais forte por meio segundo: saia da
  frente. Um tiro certeiro a mata.
- **Bastões de luz**: você leva 7. O botão direito do mouse lança um. Enquanto
  ele rola, os vermes o sentem; enquanto brilha, as bolhas o veem; e qualquer um
  deles prefere o que estiver mais perto.

Nenhuma perseguição dura mais que alguns segundos, então dá para escapar sem
lutar. O labirinto padrão começa com dois de cada, nunca perto de você.
`--no-biobots` deixa a estação vazia.

## O jogo em volta do labirinto

- Depois do filme vem uma imagem de título com um menu. Enter começa uma
  partida.
- Escape durante a partida (ou trocar para outra janela) pausa e abre o mesmo
  menu. Enter retoma exatamente de onde parou, e G desiste.
- Toda partida termina com uma mensagem curta, seja porque você escapou, a
  estação pegou fogo ou você desistiu, e então o menu volta.
- O labirinto só cresce quando você pede: B no menu deixa o próximo 4 casas
  mais largo, até 101. Labirintos maiores também dão um pouco menos de tempo de
  sobra por metro.
- Seu melhor tempo de fuga para cada tamanho de labirinto é guardado entre uma
  execução e outra.

A energia da estação está falhando:

- algumas lâmpadas do teto ainda funcionam, a maioria pisca ou está apagada, e
  as que ficam no caminho para o hangar funcionam um pouco mais;
- poeira flutua no facho da sua lanterna, e o metal mostra aço nu onde a tinta
  saiu e ferrugem fosca em todo o resto;
- o mapa do capacete precisa de energia para carregar. Aperte F2, espere, e ele
  aparece por dez segundos com manchas cobrindo partes dele.

A estação pode ser ouvida. Jogue com fones de ouvido, se puder:

- suas botas na grade do piso, o zumbido das máquinas que ainda funcionam, o
  chiado das lâmpadas com defeito, fios que estalam, metal que range;
- sua própria respiração dentro do capacete, mais rápida no último minuto, e o
  estrondo quando a estação se desfaz;
- cada som vem do seu lugar: esquerda ou direita, perto ou longe, abafado atrás
  das paredes;
- e às vezes, ao longe, algo que não é a estação;
- uma música de fundo baixinha, em loop, que M liga e desliga.

Todos os efeitos sonoros são sintetizados pelo próprio código do jogo e
mixados pelo seu próprio mixer. Sem um dispositivo de áudio, o jogo registra uma
linha no log e roda em silêncio.

## Requisitos

- Um toolchain Rust estável, instalado com o [rustup](https://rustup.rs)
- Uma placa de vídeo com driver Vulkan, Metal ou DirectX 12
- No Linux, os arquivos de desenvolvimento do ALSA para compilar
  (`libasound2-dev` no Debian e no Ubuntu, `alsa-lib-devel` no Fedora)
- Opcional: fones de ouvido ou caixas de som
- Teclado e mouse

## Compilar e executar

```sh
cargo run --release
```

Rode os testes com `cargo test --workspace`. Os testes de desenho precisam de um
adaptador gráfico; um adaptador por software basta.

## Opções

Passe as opções depois de dois traços, por exemplo
`cargo run --release -- --seed 42`.

| Opção | Padrão | Significado |
| --- | --- | --- |
| `--seed <número>` | aleatório | Labirinto da primeira partida, no tamanho escolhido naquele momento; o mesmo número e o mesmo tamanho dão o mesmo labirinto |
| `--size <casas>` | 21 | Tamanho inicial: casas por lado, ímpar, de 5 a 101. B no menu aumenta a partir daí |
| `--sensitivity <valor>` | 1.0 | Velocidade do mouse, acima de 0 até 10 |
| `--resolution <l>x<a>` | 640x360 | Imagem interna, de 64x36 a 3840x2160 |
| `--countdown <segundos>` | do labirinto | Tempo até a estação pegar fogo, de 1 a 86400, para todas as partidas |
| `--best-times <caminho>` | na sua pasta de dados | Arquivo dos melhores tempos |
| `--no-biobots` | desligado | Estação vazia: sem vermes e sem bolhas de gosma |
| `--no-cutscene` | desligado | Começa no menu, sem o filme de abertura |
| `--lang <pt\|en>` | o que está salvo | Idioma do menu e da ajuda desta vez; não é salvo |
| `--debug-map` | desligado | F2 mostra o mapa inteiro de uma vez, sem carregar e sem manchas |
| `--version` | | Mostra a versão |
| `--help` | | Mostra as opções |

## Controles

No menu:

| Entrada | Ação |
| --- | --- |
| Enter | Começar ou retomar |
| B | Mais difícil: labirinto maior |
| G | Desistir (partida pausada) |
| H | Ajuda |
| L | Idioma: português ou inglês |

Na ajuda:

| Entrada | Ação |
| --- | --- |
| Direita, Baixo, Page Down, Enter | Próxima página |
| Esquerda, Cima, Page Up | Página anterior |
| L | Idioma |
| H, Escape | Voltar ao menu |

Durante o filme de abertura só o Escape faz alguma coisa: ele pula para o menu.

Numa partida:

| Entrada | Ação |
| --- | --- |
| W, A, S, D | Andar |
| Shift (segurado) | Correr |
| Mouse | Olhar |
| Botão esquerdo do mouse, Espaço | Atirar |
| Botão direito do mouse | Lançar um bastão de luz |
| E | Pegar uma célula de carga |
| Tab | Soltar ou capturar o mouse |
| Clique (mouse solto) | Capturar o mouse de novo, sem atirar |
| F1 | Painel de depuração |
| F2 | Mapa |
| F3 | Lanterna ligada ou desligada (as bolhas a veem) |
| F4 | Poeira ligada ou desligada |

Em qualquer lugar:

| Entrada | Ação |
| --- | --- |
| M | Música ligada ou desligada |
| Escape | Menu (numa partida) ou sair (no menu) |

Na mensagem do fim da partida, Enter, Espaço, Escape ou um clique voltam ao menu
depois do primeiro segundo; depois de oito segundos ele volta sozinho.

O painel do F1 mostra a versão, a taxa de quadros, o tempo de cada quadro, a
semente, a posição, o tamanho do labirinto, o som (`audio: off`, ou a taxa de
amostragem, as vozes tocando e a música), a arma: cargas, faíscas, marcas de
queimado e recargas restantes, e os biobots: quantos estão vivos, bastões
restantes, quantos estão perseguindo e o tempo que o comportamento deles levou.
O F2 pede o mapa: ele carrega devagar, mostra manchas e fecha sozinho. Com
`--debug-map` ele é instantâneo, inteiro e liga e desliga.

## O filme de abertura

O jogo exibe `assets/video/intro.mp4`: um arquivo MP4 com vídeo Motion JPEG e
som MP3, lido pelo próprio código do jogo. Para usar um filme seu, converta-o
com o [ffmpeg](https://ffmpeg.org), que só é necessário para este passo:

```sh
ffmpeg -i cutscene-original.mp4 -vf "scale=960:-2,fps=24" -c:v mjpeg -q:v 5 -pix_fmt yuvj420p -c:a libmp3lame -ar 48000 -ac 2 -b:a 160k assets/video/intro.mp4
```

Sem o arquivo, ou com um que o jogo não consiga ler, ele diz o motivo em uma
linha e abre no menu.

## Melhores tempos e configurações

Ficam num pequeno arquivo de texto, uma linha por tamanho de labirinto, como
`21 83.42`:

| Sistema | Arquivo |
| --- | --- |
| Linux e outros Unix | `$XDG_DATA_HOME/orbiterror/best-times.txt`, ou `~/.local/share/orbiterror/best-times.txt` |
| Windows | `%APPDATA%\orbiterror\best-times.txt` |
| macOS | `~/Library/Application Support/orbiterror/best-times.txt` |

Se o arquivo não puder ser lido ou gravado, o jogo avisa em uma linha e guarda
os tempos até ser fechado.

O idioma escolhido fica em `settings.txt`, na mesma pasta, numa linha só:
`language pt` ou `language en`.

Para ouvir cada som separadamente, `cargo run --release -p app --example
sounds` grava arquivos WAV em `target/sounds/` e redesenha as figuras de forma de
onda da apostila do Módulo 3. `cargo run --release -p game-core --example brain`
mede o tempo que os biobots levam para pensar. `cargo run --release -p app
--example screens` desenha o menu e a ajuda nos dois idiomas, o visor, a arma e
as telas finais sem abrir janela, `--example curves` redesenha os gráficos das
apostilas dos Módulos 4 e 5, e `--example timing` mede quanto tempo a placa de
vídeo leva para gerar um quadro.

## Licença

O código está sob a Apache License 2.0. Veja [LICENSE](LICENSE).

A música de fundo, "Station X", de Cleuton Sampaio, não é coberta por essa
licença: todos os direitos são reservados ao autor. Veja
[assets/music/README.md](assets/music/README.md).

A imagem de título, de Cleuton Sampaio, também não. Veja
[assets/images/README.md](assets/images/README.md).

Nem o filme de abertura, fornecido por Cleuton Sampaio. Veja
[assets/video/README.md](assets/video/README.md).
