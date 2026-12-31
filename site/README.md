# Site do KDEDive

Página de produto e documentação, em [Astro Starlight](https://starlight.astro.build).

```bash
npm ci
npm run dev      # http://localhost:4321/KDEDive/
npm run build    # gera dist/ e confere os links internos
```

- Página de produto: `src/pages/index.astro`
- Guias em português: `src/content/docs/guia/`
- Referência: vem de `../docs`. Edite lá; `src/content/docs/docs/` é recriado a cada build.
  Um arquivo novo em `docs/` precisa entrar em `scripts/sincronizar-docs.mjs` e no menu de `astro.config.mjs`.

O workflow `.github/workflows/pages.yml` publica a cada envio para `main`.
