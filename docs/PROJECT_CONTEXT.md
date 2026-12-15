# 4Xlabs Alchemy — Media Processing Suite

**Powered by Transmutator**

## Per reprendre la feina

**Beta tancada 1 · `0.1.0-beta.1`.** GitLab és la font de veritat. Partir de `origin/develop/alchemy` i consultar la [guia de prova](../alchemy/BETA.md). `main` (`a8eea32`, etiqueta `transmutator-final-alpha`) conserva l’alfa de referència. Llegir [AGENTS.md](../AGENTS.md), [arquitectura](architecture.md), [decisions D008–D028](decision-log.md) i [guia del pilot](guides/alchemy-pilot.md).

## Estat actual

- **Distribució (D028):** paquet Arch privat de `v0.1.0-beta.1` amb signatura separada verificada. La guia de prova descriu el control de procedència. La signatura no implica publicació oberta ni instal·lació automàtica de confiança.

- **Flux de treball (D023–D025):** directe o tres cues amb còpies locals. La prova d’indisponibilitat retira les carpetes d’origen i destí, completa tres conversions locals i reenvia sense recodificar. La recategorització admet arrels diferents, lots i reenviaments anteriors amb original local. Prova reproduïble: `ALCHEMY_MOCK=1 ALCHEMY_PACK=1` amb `alchemy/smoke.py`. El lot interromput no es reprèn sol.

- **Diagnòstic del pilot (D021):** informe amb mides comparables i registre per lot. Cal reproduir els incidents de mida amb les noves traces abans de modificar perfils o toleràncies. La prova sintètica de durada verifica el rebuig, no explica per si sola els casos reals.

- **A–C:** dependències separades, fronteres de plataforma identificades i [comparativa de motors](../bench/RESULTS.md). C2 adoptat: Rust amb FFmpeg i FFprobe del sistema. El JSON HandBrake és el format dels perfils, no una garantia d’equivalència. No es migra la TUI.
- **D:** [validació](../bench/D.md) oberta. Preservar el color HDR de la referència, no confondre UHD amb HDR i mantenir la VO mono quan és l’única disponible. La revisió perceptiva i la reproducció directa de peces completes encara compten.
- **E:** pilot d’usuari independent, web en xarxa de confiança, tres rutes, selecció de pistes i edicions, credencials per URL, controls de cua, concurrència i informes. L’arrencada automàtica és opcional. [Evidència i condicions d’E25](../bench/E.md). No s’ha acreditat la paritat completa, migrat l’historial de l’alfa ni autoritzat la distribució oberta.

## Següent increment i criteri de sortida

1. L’operador dona per assolida la suficiència funcional per entrar en beta. Congelar funcionalitats i verificar el paquet en un entorn net. Recollir incidències reproduïbles i comprovar l’arrencada real sense sessió amb els volums disponibles, també si la xarxa arriba tard. No reiniciar un equip ni interrompre un lot per obtenir aquesta evidència sense permís.
2. Si hi ha incidències, reproduir amb una mostra descartable, corregir i afegir una regressió. Acceptació: el cas passa, l’original no canvia, no hi ha duplicats i l’informe correspon al lot. Revisar especialment color, sincronització, mescles multicanal, disc, cues mixtes i lliurament a xarxa.
3. Recollir resultats d’instal·lació, actualització, reversió i reproducció dels participants. No confondre beta tancada amb publicació oberta. Bazarr i altres adaptadors són candidats posteriors, no funcions disponibles.

Fora de l’alfa, fer commit i push de cada increment i verificar el SHA remot. No modificar l’alfa, migrar dades, substituir originals reals, publicar ni canviar el desplegament sense autorització. D016 continua restringida al laboratori.

## Producte i abast de l’alfa

Alchemy simplifica i uniformitza fitxers multimèdia: l’operador defineix l’estàndard de vídeo i àudio, tria un origen i una destinació i revisa les excepcions. La destinació pot coincidir amb l’origen com a objectiu de disseny; no és encara una operació validada. D016 fixa la casella opcional de substitució, el temporal verificat i la publicació segura. Cal provar-ho abans d’habilitar-ho. Les integracions amb serveis externs no defineixen el producte ni han de ser imprescindibles per processar carpetes locals.

La precisió dels presets és un requisit. Mantenir el JSON versionat de HandBrake com a format canònic sense confondre-la amb l’execució fidel de tots els paràmetres. Distingir els ajustos reproduïts, els substituïts per una política explícita i els no suportats. No acceptar degradacions silencioses. Conserva el preset original i identifica també les aproximacions. Consulta les [fonts de HandBrake](SOURCES.md).

## Aplicació, motor i integracions

**Automatitzar el que se sap i demanar només el que falta.** Origen → perfil → revisió d’excepcions → processament → destinació. Conservar les fases i categories de sempre. Per exemple: un MKV resolt pot continuar encara que quedi una ISO sense edició triada. Proposar català, castellà i VO sense duplicar ni endevinar la VO; permetre escoltar i corregir la pista al mateix pla. No afegir un selector de motors obligatori.

Conservar Radarr, Sonarr, qBittorrent i el lliurament a la carpeta de Plex (no pressuposa una API). Ampliar a Lidarr (més enllà de la categoria musical), Jellyfin i Seerr. Concretar les operacions i els permisos de cada servei abans d’implementar-los. Els serveis són opcionals per a l’usuari; l’extensibilitat és un requisit del projecte. Vegeu [D008](decision-log.md).

## Pla original i criteris de validació

L’alfa Linux és la referència de comportament, no una beta publicada. L’objectiu és reduir tant els requisits que instal·la l’usuari com les dependències mantingudes pel projecte. Mesura’ls per separat: empaquetar un binari no elimina el seu manteniment. La migració a Rust i la substitució progressiva de HandBrake per la CLI de FFmpeg estan aprovades.

1. **A · Dependències.** La web ja no carrega la TUI i es pot instal·lar per separat. `tools/build-web.sh` genera el paquet. `tools/check-web.sh dist/transmutator-web-*.tar.gz` ha verificat la suma, la instal·lació neta (26 paquets en lloc de 34), `pip check`, HTML, JS, CSS i informe JSON sense Node.js, npm, Textual ni Rich. Cal Python 3.14 i accés als paquets Python.
2. **B · Portabilitat.** Aïllats els punts dependents del sistema: bloqueig amb `fcntl`, senyals de grup POSIX, publicació amb enllaços durs, càrrega de `libbluray.so.4` i execució del lector mitjançant `sys.executable`. `tools/check-parity.sh` sobre còpies temporals: 201 proves a l’alfa i 209 a B, informes JSON, Markdown i Rich idèntics per a la mostra fixa. Verificació limitada a la suite i fonts sintètiques, sense validar discs comercials ni serveis externs.
3. **C · Experiments executats sobre el banc comú:** Python empaquetat, Rust amb FFmpeg extern i Rust amb les llibreries natives de FFmpeg. Opció escollida: C2. Conservar el mode de servei sense sessió gràfica. Avaluar la complexitat de distribució, dependències i manteniment, no la velocitat del llenguatge com a substitut del rendiment del còdec.
4. **D · Validació de C2 abans de substituir l’alfa.** Fixar versions, filtres, paràmetres i fonts sintètiques. Verificar com a regressions qualitat, mida, temps, memòria, ordre de pistes, sincronització i color. Comparar també progrés, pausa, cancel·lació i recuperació. Prioritat: Arch Linux; després altres distribucions Linux si són viables. No tancar la portabilitat a Windows o macOS, però no dedicar-hi desenvolupament ni anunciar-ne suport ara.
5. **E · Preparació de beta aprovada:** instal·lació, configuració inicial, presets, diagnòstic, credencials, actualitzacions, guies, llicències i proves en net. No implica publicar una beta ni declarar una versió 1.0.

Abans d’obrir la beta, revisar les credencials, els límits de l’API, les llicències de redistribució dels còdecs i les actualitzacions de dependències natives. La migració dels informes a XDG continua sent un increment separat amb còpia de seguretat i verificació de l’historial.

### Criteris del banc de la fase C

Una taula reproduïble per alternativa, amb ordres, versions, requisits externs, mida instal·lada, arrencada, temps de conversió, pic de memòria del conjunt de processos, mida de sortida i proves de control de feina. Separar dues preguntes:

- **Quant costa coordinar la mateixa feina?** Mateix material sintètic multipista, versions de biblioteques, còdecs, filtres i ajustos. Comprovar també què passa en interrompre i reprendre, amb poc espai o amb una sortida parcial.
- **Pot substituir l’alfa?** Comparar amb les rutes reals SDR (HandBrake) i HDR (FFmpeg), incloent-hi color, qualitat, sincronització, ordre i ajustos de cada àudio. Una prova comuna amb FFmpeg no demostra paritat amb HandBrake. Verificar també el lector de discs empaquetat. Marcar com a no verificat el que no s’hagi pogut provar.

La distribució serà FOSS, sense garantia i respectant les llicències de tercers. No confondre aquest model de distribució amb permís per degradar el resultat.

## Motors possibles després de la beta, potser després de la 1.0

Noms provisionals per reprendre el debat, no funcionalitats compromeses ni una obligació de crear quatre mòduls. Primer cal tenir una beta funcional. Quan hi hagi un cas d’ús real, revisar el nom, el límit entre motors i com preservar els originals.

| Nom provisional | Feina que podria resoldre |
| --- | --- |
| **Purifier** | Detectar i proposar la retirada de línies publicitàries dels subtítols sense confondre-les amb diàleg. |
| **Synchronizer** | Alinear subtítols amb l’àudio i lletres amb la música. |
| **Scribe** | Uniformitzar metadades internes i fitxers associats de la mateixa carpeta: NFO, SRT i lletres. |
| **Assayer** | Inspeccionar fonts i resultats, contrastar-los amb el perfil i informar de desviacions de qualitat. |

Això no canvia el tractament actual dels subtítols: aprofitar-ne les marques temporals per trobar diàleg no implica importar-los al resultat.
