import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import validarLinks from 'starlight-links-validator';

const pagina = (label, slug) => ({ label, slug });

export default defineConfig({
  site: 'https://alanyoshida.github.io',
  base: '/KDEDive',
  integrations: [
    starlight({
      title: 'KDEDive',
      description: 'Assistente de voz e visão para o KDE Plasma.',
      logo: { src: './src/assets/kdedive.svg', alt: '' },
      favicon: '/favicon.svg',
      locales: { root: { label: 'Português', lang: 'pt-BR' } },
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/alanyoshida/KDEDive' }],
      customCss: ['@fontsource-variable/schibsted-grotesk', '@fontsource-variable/jetbrains-mono', './src/styles/docs.css'],
      plugins: [validarLinks({ exclude: ['/KDEDive/', '/KDEDive/#*'] })],
      sidebar: [
        { label: 'Comece aqui', items: [pagina('Instalação', 'guia/instalacao'), pagina('Recursos do dia a dia', 'guia/recursos'), pagina('Segurança', 'guia/seguranca')] },
        { label: 'Voz', items: [pagina('Voz e transcrição', 'docs/voz'), pagina('Voz em tempo real', 'docs/tempo-real')] },
        { label: 'Referência', items: [pagina('Arquitetura', 'docs/arquitetura'), pagina('Configuração', 'docs/configuracao'), pagina('Linha de comando', 'docs/linha-de-comando'), pagina('Protocolo', 'docs/protocolo'), pagina('Eventos da sessão', 'docs/eventos'), pagina('Wayland e X11', 'docs/wayland')] },
      ],
    }),
  ],
});
