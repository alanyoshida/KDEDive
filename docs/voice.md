# Voz: transcrição e respostas faladas

O KDEDive usa dois serviços separados, que podem rodar na sua máquina:

| Função | Serviço usado neste guia | Porta |
|---|---|---|
| Transcrever o que você fala | [Speaches](https://github.com/speaches-ai/speaches) (Whisper) | 8881 |
| Ler a resposta em voz alta | [Kokoro-FastAPI](https://github.com/remsky/Kokoro-FastAPI) | 8880 |

Você precisa de microfone, alto-falante, `alsa-utils` e Docker.

## Transcrição dentro do KDEDive (recomendado)

O KDEDive pode transcrever sozinho, na placa de vídeo, sem Docker, usando o
[transcribe.cpp](https://github.com/handy-computer/transcribe.cpp). Escreva o modelo
como `gguf:` seguido do caminho do arquivo:

```toml
[providers.local-voz]
kind = "openai-transcribe"
# Não é usado com um modelo gguf:, mas o campo é obrigatório.
endpoint = "http://127.0.0.1:9/v1"
model = "gguf:/home/SEU_USUARIO/.local/share/kdedive/models/parakeet-ultra-Q8_0.gguf"
transcription_language = "pt"

[routing]
speech = "local-voz"
```

Se você usa o Handy, o modelo que ele baixou aparece na lista sem baixar de novo.
Com esse provedor configurado, o menu do painel ganha a linha **Modelo de voz**:
escolha um modelo instalado ou um para baixar (o progresso aparece ao reabrir o menu).

Compilar exige `cmake libvulkan-dev glslc spirv-headers`. Sem placa compatível com
Vulkan, o modelo roda no processador. Para compilar sem este recurso:
`cargo build --no-default-features --features tray`.

As respostas faladas continuam vindo do servidor Kokoro descrito abaixo.

## Voz das respostas dentro do KDEDive (recomendado)

O KDEDive fala sozinho, na placa de vídeo, com o
[kokoro.cpp](https://github.com/simonfxr/kokoro.cpp). Baixe o modelo e uma voz:

```bash
D=~/.local/share/kdedive/voices; mkdir -p $D
B=https://huggingface.co/simonfxr/kokoro.cpp-GGUF/resolve/main
curl -Lo $D/kokoro-82m-q8_0.gguf $B/kokoro-82m-q8_0.gguf
curl -Lo $D/kokoro-voice-pf_dora.gguf $B/voices/kokoro-voice-pf_dora.gguf
```

E configure, sem `endpoint`:

```toml
[voice_output]
enabled = true
model = "gguf:/home/SEU_USUARIO/.local/share/kdedive/voices/kokoro-82m-q8_0.gguf"
voice = "pf_dora"
```

A primeira letra da voz define o idioma (`p` é português do Brasil). No menu do
painel, a linha **Voz das respostas** troca de voz ou de modelo e baixa o que faltar.

## 1. Subir os servidores

```bash
sh scripts/install.sh --voice
```

Ou manualmente:

```bash
docker run -d --name kdedive-tts --restart unless-stopped \
  -p 127.0.0.1:8880:8880 ghcr.io/remsky/kokoro-fastapi-cpu:latest

docker run -d --name kdedive-stt --restart unless-stopped \
  -p 127.0.0.1:8881:8000 -e WHISPER__TTL=-1 -e WHISPER__COMPUTE_TYPE=int8 \
  -v kdedive-stt-models:/home/ubuntu/.cache/huggingface/hub \
  ghcr.io/speaches-ai/speaches:latest-cpu

# baixa o modelo de transcrição
curl -X POST http://127.0.0.1:8881/v1/models/Systran/faster-whisper-small
```

Com `WHISPER__TTL=-1` o modelo fica carregado, sem atraso na primeira fala.
Em CPUs com muitos núcleos, `-e WHISPER__CPU_THREADS=<núcleos físicos>` acelera.

## 2. Configurar

Em `~/.config/kdedive/kdedive.toml`, acrescente. Se `[routing]`, `[control]` ou `[ui]`
já existirem, ponha as linhas na seção existente.

```toml
# Transcrição
[providers.whisper]
kind = "openai-transcribe"
endpoint = "http://127.0.0.1:8881/v1"
model = "Systran/faster-whisper-small"
transcription_language = "pt"

[routing]
speech = "whisper"

[control]
# Só obedece a falas que comecem com uma destas palavras.
wake_enabled = true
wake_words = ["Computador", "Dive"]
# Silêncio que encerra a frase, em milissegundos.
min_silence_ms = 1000

# Respostas faladas
[voice_output]
enabled = true
endpoint = "http://127.0.0.1:8880/v1"
model = "kokoro"
voice = "pf_dora"       # outras em português: pm_alex, pm_santa
sample_rate = 24000
```

Depois confira com `kdedive doctor` e inicie com `kdedive run` (sem `--text-only`).
Diga, por exemplo, “Computador, quanto é seis vezes sete?”.

## Ver o que foi entendido

Enquanto o painel mostra **Ouvindo**, a onda ao lado acompanha o volume do microfone.
Se você fala e ela não se mexe, o problema está na captação.

Para abrir um balão com o comando entendido (só o que passou pela palavra de
ativação), ligue:

```toml
[ui]
voice_transcript = true
```

Tudo o que foi transcrito, inclusive o que foi ignorado, fica em
`~/.config/kdedive/voice.log`, legível só pela sua conta:

```bash
tail -f ~/.config/kdedive/voice.log
```

Esse arquivo guarda o que foi falado perto do microfone. Apague quando quiser; ao
chegar a 1 MB ele vira `voice.log.1`.

## Segurar para falar (push-to-talk)

No menu do painel:

- **Microfone**: alterna entre **Aberto** e **Segurar tecla**.
- **Atalho para falar**: clique e pressione a tecla nova (Esc cancela). O padrão é F9.
  Valem F1 a F12, letras, números, Espaço, Pause, Insert e combinações com Ctrl,
  Alt, Shift ou Super.

No modo **Segurar tecla**, o áudio só é ouvido enquanto a tecla está pressionada,
**não é preciso dizer a palavra de ativação**, e a frase termina quando você solta.
Pausas de até 4 segundos com a tecla pressionada não cortam a frase.

As escolhas ficam salvas em `[control] push_to_talk` e `push_to_talk_key`.

Limitações: funciona em sessão X11; o atalho fica reservado para o KDEDive enquanto
ele roda; e apertar a tecla durante uma ação pausa a automação, como qualquer outra
tecla.

## 3. Ligar e desligar pelo menu

Abra o menu do painel flutuante do KDEDive:

- **Mic ligado / Mic desligado**: liga e desliga a escuta.
- **Resposta falada**: liga e desliga a leitura em voz alta. A resposta continua no
  balão. A escolha vale a partir da próxima resposta e fica salva em
  `[ui] silent_replies`. A linha só aparece com `[voice_output] enabled = true`.

## Problemas comuns

| Sintoma | O que verificar |
|---|---|
| Não ouve | `arecord -d 3 teste.wav && aplay teste.wav`; o menu deve mostrar “Mic ligado” |
| Ouve e ignora | A frase precisa começar com uma palavra de `wake_words` |
| Corta a frase no meio | Aumente `min_silence_ms` |
| Transcreve mal | Use um modelo maior, como `Systran/faster-whisper-medium` (mais lento) |
| Balão aparece sem som | `docker ps` deve listar `kdedive-tts`; confira a saída de áudio do KDE |
