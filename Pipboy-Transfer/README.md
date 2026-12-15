# Pipboy-Transfer — Client web de 4Xlabs Alchemy

Interfície React i TypeScript amb estètica Pip-Boy. El client consumeix l’[API local](../docs/reference/api.md) del servidor Rust al mateix origen. El servidor Express inclòs en aquest directori no executa el pipeline ni substitueix Axum.

![Client d’Alchemy amb Sèries seleccionada i les tres fases actives](../docs/screenshots/02-alchemy-home.png)

Des d’aquest directori, amb Node.js i npm:

```bash
npm ci && npm run build
```

El client queda a `dist/public/`. Consulta les [proves del motor i del client](../alchemy/README.md); Node.js no és necessari per servir el client un cop construït. No exposis el servidor de desenvolupament ni l’API a la xarxa.

- [`client/src/`](client/src/) — pàgines i components del client.
- [`client/src/lib/api.ts`](client/src/lib/api.ts) — tipus i peticions de l’API.
- [`script/build.ts`](script/build.ts) — procés de build del client i del servidor Node auxiliar.
