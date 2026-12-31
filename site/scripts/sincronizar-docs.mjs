// Gera src/content/docs/ a partir de ../docs, para o texto existir em um só lugar.
// Edite sempre os arquivos em docs/; o que está em src/content/docs/docs é recriado a cada build.
import { mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const raiz = fileURLToPath(new URL('../../', import.meta.url));
const destino = fileURLToPath(new URL('../src/content/docs/docs/', import.meta.url));
const REPO = 'https://github.com/alanyoshida/KDEDive/blob/main';
export const BASE = '/KDEDive';

// Páginas em português primeiro. O restante da documentação ainda está em inglês.
const paginas = {
  'voice.md': { slug: 'voz', titulo: 'Voz e transcrição', descricao: 'Como configurar a transcrição, as respostas faladas e o push-to-talk.', ingles: false },
  'architecture.md': { slug: 'arquitetura', titulo: 'Arquitetura', descricao: 'Camadas, limites e pontos de extensão do KDEDive.' },
  'configuration.md': { slug: 'configuracao', titulo: 'Configuração', descricao: 'Referência completa do kdedive.toml.' },
  'cli-and-tui.md': { slug: 'linha-de-comando', titulo: 'Linha de comando e console', descricao: 'Comandos, console de terminal, MCP e agentes.' },
  'host-protocol.md': { slug: 'protocolo', titulo: 'Protocolo', descricao: 'IPC, clientes externos e superfícies.' },
  'realtime.md': { slug: 'tempo-real', titulo: 'Voz em tempo real', descricao: 'Trocas em tempo real e saída de voz.' },
  'session-events.md': { slug: 'eventos', titulo: 'Eventos da sessão', descricao: 'Fluxo local e somente leitura de eventos.' },
  'wayland.md': { slug: 'wayland', titulo: 'Wayland e X11', descricao: 'Situação de cada tipo de sessão no Linux.' },
};

const existentes = new Set((await readdir(path.join(raiz, 'docs'))).filter((f) => f.endsWith('.md')));
const semPagina = [...existentes].filter((f) => !paginas[f]);
if (semPagina.length) throw new Error(`Inclua em sincronizar-docs.mjs: ${semPagina.join(', ')}`);

// Reescreve um link do Markdown para o endereço dele no site ou no GitHub.
function link(texto, alvo) {
  if (/^(https?:|mailto:|#)/.test(alvo)) return `[${texto}](${alvo})`;
  const [arquivo, ancora] = alvo.split('#');
  const limpo = path.posix.normalize(path.posix.join('docs', arquivo));
  const nome = path.posix.basename(limpo);
  if (path.posix.dirname(limpo) === 'docs' && paginas[nome]) {
    return `[${texto}](${BASE}/docs/${paginas[nome].slug}/${ancora ? `#${ancora}` : ''})`;
  }
  return null;
}

const { access } = await import('node:fs/promises');
const existe = (p) => access(path.join(raiz, p)).then(() => true, () => false);

async function converter(origem, md) {
  const partes = md.split(/(^```[\s\S]*?^```)/m);
  for (let i = 0; i < partes.length; i += 2) {
    const achados = [...partes[i].matchAll(/(!?)\[((?:[^\[\]]|\[[^\]]*\])*)\]\(([^)\s]+)\)/g)];
    for (const [inteiro, imagem, texto, alvo] of achados.reverse()) {
      let novo = imagem ? null : link(texto, alvo);
      if (!novo) {
        if (/^https?:/.test(alvo)) continue;
        const [arquivo] = alvo.split('#');
        const limpo = path.posix.normalize(path.posix.join('docs', arquivo));
        // Arquivo do repositório vira link do GitHub; o que não existe mais vira só texto.
        novo = !imagem && (await existe(limpo)) ? `[${texto}](${REPO}/${limpo})` : imagem ? '' : texto;
      }
      partes[i] = partes[i].replace(inteiro, () => novo);
    }
  }
  return partes.join('');
}

await rm(destino, { recursive: true, force: true });
await mkdir(destino, { recursive: true });
for (const [arquivo, p] of Object.entries(paginas)) {
  if (!existentes.has(arquivo)) throw new Error(`docs/${arquivo} não existe mais`);
  const md = (await readFile(path.join(raiz, 'docs', arquivo), 'utf8')).replace(/^# .*\n+/, '');
  const corpo = await converter(arquivo, md);
  const aviso = p.ingles === false ? '' : ':::note[Página em inglês]\nEsta referência ainda não foi traduzida e pode citar outros sistemas. O KDEDive funciona só no Linux, com foco no KDE Plasma.\n:::\n\n';
  const diagrama = arquivo === 'architecture.md' ? `Veja também o [desenho da arquitetura](${BASE}/#arquitetura) na página inicial.\n\n` : '';
  const texto = diagrama ? corpo.replace(/## System overview\s+```mermaid[\s\S]*?```\n+/, '') : corpo;
  await writeFile(
    path.join(destino, `${p.slug}.md`),
    `---\ntitle: ${JSON.stringify(p.titulo)}\ndescription: ${JSON.stringify(p.descricao)}\neditUrl: ${REPO.replace('/blob/', '/edit/')}/docs/${arquivo}\n---\n\n${aviso}${diagrama}${texto}`,
  );
}
console.log(`${Object.keys(paginas).length} páginas geradas a partir de docs/`);
