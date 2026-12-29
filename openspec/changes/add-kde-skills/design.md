# Design

## Context

Motivação em `proposal.md`. As skills incluídas são arquivos embutidos na lista `BUNDLED` (`src/config/skills.rs`), com descrição de até 200 caracteres e corpo de até 8 KB, cortado em silêncio. O total é de 32 skills, com as do usuário primeiro. Depende de `add-kde-command-tool` implementada, porque cita seus comandos.

## Goals / Non-Goals

**Goals:**

- Descrições que façam o modelo abrir a skill certa.
- Um teste que acuse quando a skill e a lista de comandos divergirem.

**Non-Goals:**

- Mudar o carregamento ou os limites das skills.
- Garantir pelo programa o que a skill orienta. As garantias ficam nos comandos.

## Decisions

### 1. Três skills em vez de uma

O modelo carrega só o que o pedido exige, e o usuário pode substituir uma sem perder as outras. *Alternativa:* uma skill única gastaria mais contexto e ficaria perto do limite.

### 2. Nomes em português, corpo em inglês

Segue a `planejamento`. As descrições citam o que o usuário costuma pedir. O catálogo e as perguntas ao usuário saem no idioma dele, como o resto das respostas.

### 3. Comandos citados em formato verificável

Comandos, consultas e páginas aparecem entre crases. Um teste extrai esses nomes e os compara com os `enum` e a tabela de páginas. Outro confere que nenhuma skill incluída foi cortada.

### 4. Catálogo fixo e curto

De um a três aplicativos por tarefa, com nome e palavras de busca:

| Tarefa | Sugestões |
|---|---|
| Editar foto ou imagem | GIMP, Krita |
| Desenho vetorial | Inkscape |
| Vídeo | Kdenlive |
| Áudio | Audacity |
| Gravar a tela | OBS Studio |
| PDF | Okular |
| Textos e planilhas | LibreOffice |
| 3D | Blender |

*Alternativa:* consultar a loja daria opções atuais, mas exige rede e um comando novo.

### 5. "Não encontrado" em vez de "não instalado"

A busca omite aplicativos bloqueados pelo usuário. A skill manda dizer que não encontrou, para não afirmar algo falso.

## Risks / Trade-offs

- [O modelo pode não abrir a skill ou não segui-la] → testar com o modelo real e ajustar a descrição. As confirmações não dependem disso.
- [Usuário com 32 skills próprias não vê as incluídas] → limite atual, mantido.
- [O catálogo envelhece] → é curto e usa projetos estáveis. O usuário pode substituir a skill.
