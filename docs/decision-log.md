# Registre de decisions

## D001 — Separar l’origen del treball de conversió

- **Data:** 2026-01-25 (documentació del pipeline v1).
- **Estat:** adoptada; verificada al [disseny actual](architecture.md).
- **Context i opcions:** convertir sobre l’origen, o copiar a un staging local abans de convertir.
- **Decisió:** preservar l’original i fer la feina intensiva al disc local.
- **Conseqüències:** el client de torrents pot continuar compartint l’original, però cal espai per a les còpies i revisar el resultat d’execucions parcials.

## D002 — Servir el client web i l’API des de Python

- **Data:** 2026-04-27 (integració documentada per l’historial del repositori).
- **Estat:** adoptada per al web. La proposta d’accés remot no és una recomanació d’ús.
- **Context i opcions:** mantenir un servidor Node davant del pipeline Python o servir el client construït des de FastAPI.
- **Decisió:** servir el client i l’API al mateix origen amb el servidor Python; mantenir la TUI com a alternativa.
- **Conseqüències:** el build necessita Node.js, però l’execució web habitual no. No es requereix WebView ni un desplegament Express separat.

## D003 — Resoldre la versió original amb evidència

- **Data:** 2026-11-29 (canvi de la versió `0.9.2`).
- **Estat:** adoptada; substitueix la inferència de VO per descart.
- **Context i opcions:** inferir l’idioma a partir de les pistes restants, o fer servir metadades de l’obra i marques explícites del fitxer.
- **Decisió:** consultar Radarr o Sonarr quan estiguin configurats, o fer servir una marca explícita del contenidor. Si no hi ha evidència, deixar la VO sense resoldre i permetre la revisió manual.
- **Conseqüències:** es redueixen les assignacions falses, però la tria automàtica pot ser incompleta.

## D004 — Separar la configuració local del repositori

- **Data:** 2026-12-01.
- **Estat:** adoptada; l’aplicació i el diagnòstic comparteixen el mateix criteri de cerca.
- **Context i opcions:** mantenir `config.yaml` ignorat a l’arrel lligava la configuració al clon i al directori de treball; XDG permet separar-la del codi.
- **Decisió:** cercar el YAML a XDG per defecte i acceptar `TRANSMUTATOR_CONFIG` com a ruta explícita amb prioritat. No consultar l’antic fitxer de l’arrel.
- **Conseqüències:** instal·lacions anteriors han de seguir la [guia de migració](guides/install-and-run.md#migrar-una-configuració-existent). Els informes i la gestió de credencials tenen un abast separat.

## D004 — Tone mapping d’HDR amb ffmpeg en lloc de HandBrake

- **Data:** 2026-12-13.
- **Estat:** proposada.
- **Context i opcions:** HandBrake no fa tone mapping HDR→SDR; una font HDR10/HLG convertida amb el preset (x264, 8 bit, BT.709) surt apagada. Opcions: etiquetar-la a mà, passar per un intermedi HEVC amb HandBrake, o fer un sol pas amb ffmpeg per als fitxers HDR.
- **Decisió:** detectar HDR amb ffprobe (`color_transfer` = `smpte2084` o `arib-std-b67`) i convertir aquests fitxers amb un sol ffmpeg (retall, escalat en llum lineal, tone mapping, BT.709, libx264 per CPU), amb els paràmetres de vídeo i àudio del mateix preset de HandBrake. Dolby Vision perfil 5 es rebutja. `video.hdr_mode: off` desactiva la branca.
- **Conseqüències:** sense intermedis ni codificació doble. No es replica el 30 fps cfr del preset, ni subtítols, ni el DRC (hi ha un limitador després del guany). El tone mapping és estàtic (HDR10+ i Dolby Vision dinàmics s’ignoren) i va per CPU, així que el 4K és lent.

## D006 — Preparar les edicions al pre-flight, no en una cua paral·lela

- **Data:** 2026-12-14.
- **Estat:** adoptada a la branca de desenvolupament.
- **Context i opcions:** una ISO pot contenir més d’un muntatge, variants regionals i menús. Una cua separada duplica la revisió d’àudio; escollir el títol més llarg pot seleccionar contingut aliè a la pel·lícula.
- **Decisió:** permetre zero o més playlists explícites dins el pla habitual. El remux local substitueix la còpia íntegra de la ISO de D001; l’original es conserva. No inferir una edició ni una VO. L’audició és compartida amb els fitxers normals.
- **Conseqüències:** cal tenir accés a la font durant l’extracció, reservar espai i distingir l’èxit de cada edició del lliurament del conjunt. L’omissió d’un disc no impedeix convertir la resta.

## D007 — Unificar només variants del mateix vídeo físic

- **Data:** 2026-12-14. **Estat:** adoptada en desenvolupament.
- **Context:** una autoria regional pot exposar diferents PID d’àudio sobre els mateixos clips. La mateixa durada no demostra identitat de muntatge.
- **Decisió:** dins d’un sol disc, comparar l’ordre i els temps exactes dels clips, paquets, capítols, PID de vídeo, resolució i HDR. No combinar múltiples angles, subcamins d’àudio, formats de pista inestables o descripcions contradictòries d’un PID. Conservar els índexs de la playlist de número més baix i afegir els PID nous al final. No deduplicar mai per idioma.
- **Conseqüències:** l’audició i el remux utilitzen el mateix catàleg. No hi ha sincronització aproximada ni barreja entre edicions. Una selecció antiga d’una variant absorbida no es trasllada per posició: podria apuntar a un altre àudio.
