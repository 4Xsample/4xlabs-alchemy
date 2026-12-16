# 4Xlabs Alchemy · crèdits i llicències

**Media Processing Suite · Powered by Transmutator**

Copyright (c) 2026 Jordi Rossell Ferrer (4Xsample). El codi propi es distribueix sota la llicència MIT del fitxer `LICENSE`. Aquesta llicència no substitueix les de tercers.

Identitat gràfica: 4Xsample · 4Xlabs. El favicon és el logotip original `4Xlogo.png`.

## Components de la beta 1 per a Arch x86-64

- **Motor Rust:** `THIRD-PARTY.txt` inclou els textos recollits per a 145 paquets Cargo de la plataforma, incloses dependències de compilació. L’inventari no implica que tots es vinculin al binari. Es conserven els avisos combinats de `ring`, `matchit` i `unicode-ident` i les condicions CDLA-Permissive-2.0 de `webpki-roots`.
- **Client web:** React, Radix UI, Wouter i altres components. La secció Vite inclou 42 entrades amb text de llicència: 39 MIT, una Apache-2.0, una ISC i una Unlicense. Icones Lucide (Lucide Contributors), amb parts de Feather (Cole Bemis). Els avisos complets prevalen sobre aquest resum.
- **Inventari npm ampliat:** no es distribueix `node_modules`. Les marques `REVIEW` indiquen absències a l’inventari auxiliar, no llicències atorgades per Alchemy. Per identificar el codi enviat al navegador, consulteu la secció Vite. El client demana les fonts Share Tech Mono i VT323 a Google Fonts; no s’inclouen els fitxers tipogràfics.
- **Discos:** `alchemy-bd` utilitza la biblioteca compartida libbluray del projecte VideoLAN i els seus col·laboradors (LGPL-2.1-only a Arch). No se’n distribueix cap còpia. Es pot substituir per una versió compatible modificada; no es restringeix l’enginyeria inversa per depurar aquestes modificacions. Vegeu `LGPL-2.1-only.txt` i https://www.videolan.org/developers/libbluray.html.
- **Multimèdia:** FFmpeg i FFprobe són executables externs del projecte FFmpeg. HandBrake és la referència del format dels perfils; no se’n redistribueix el motor. Les integracions són opcionals i no impliquen afiliació.

Els textos i avisos s’instal·len a `/usr/share/licenses/4xlabs-alchemy/`. El codi font de la revisió pública correspon a l’etiqueta `v0.1.0-beta.1-arch.3`. Per reconstruir el paquet amb `alchemy/package.sh` cal disposar del text SPDX de la LGPL 2.1 al sistema de compilació. Reviseu de nou l’inventari si canvien les dependències.
