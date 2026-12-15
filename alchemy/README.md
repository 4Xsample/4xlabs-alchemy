# Alchemy · beta tancada 1

**Contingut**

1. [Pilot supervisat en una xarxa de confiança](#pilot-supervisat-en-una-xarxa-de-confiança)
2. [Processos simultanis](#processos-simultanis)
3. [Configuració](#configuració)
4. [Diagnòstic](#diagnòstic)
5. [Presets](#presets)
6. [Prova de transcodificació](#prova-de-transcodificació)
7. [Prova local](#prova-local)
8. [Prova interactiva](#prova-interactiva)
9. [Interfície](#interfície)
10. [Paquet de laboratori Arch Linux](#paquet-de-laboratori-arch-linux)
11. [Credencials](#credencials)
12. [Actualització i retorn de laboratori](#actualització-i-retorn-de-laboratori)
13. [Adaptadors de prova](#adaptadors-de-prova)
14. [Blu-ray de laboratori](#blu-ray-de-laboratori)
15. [Revisió abans de redistribuir](#revisió-abans-de-redistribuir)
16. [Resolució d’incidències](#resolució-dincidències)

Per al paquet Arch, consulta [instal·lació, prova i retorn](BETA.md). La resta de la guia és per al laboratori.

1. En un clon de prova, dins `alchemy/`, executa `cargo test --locked` i `cargo run --locked -- doctor`. Calen Rust, Cargo i FFmpeg/FFprobe del sistema. El diagnòstic ha de retornar `OK` per als codificadors i filtres necessaris.
2. Si falta una capacitat, revisa el paquet de la distribució. No instal·lis aquest desenvolupament damunt de l’alfa. La descàrrega és pública i la prova, supervisada. Usa només fonts descartables i configuració sintètica.

## Pilot supervisat en una xarxa de confiança

`bash alchemy/pilot.sh prepare EXTRACT PRESETS NEW_ROOT SOURCE_TREE` des del repositori amb el paquet extret de confiança, el JSON HandBrake, una carpeta nova i l’identificador complet de l’arbre compilat. No reutilitza cap perfil ni modifica el servei anterior. Necessita Python, systemd d’usuari, FFmpeg i libbluray. Instal·la al perfil XDG de l’usuari, sense privilegis. `systemctl --user daemon-reload` i `systemctl --user start 4xlabs-alchemy` inicien la prova manual. L’arrencada automàtica és opcional. A Configuració → Servei, la casella aplica immediatament `systemctl --user enable` o `disable` sobre `4xlabs-alchemy.service`. No reinicia el servei ni la cua. Per arrencar sense sessió cal `loginctl enable-linger` al compte de servei. En arrencar, el pilot espera els muntatges de `fstab` corresponents a les tres rutes desades abans d’obrir el port. Cal `findmnt` d’util-linux. El pilot no munta volums ni reprèn conversions interrompudes. Prova aïllada amb `ALCHEMY_BOOT_TEST=1 ALCHEMY_CLICKS=1 python3 alchemy/smoke.py BINARI CLIENT PRESETS` des de l’arrel del repositori.

Amb `ALCHEMY_SUPERVISED_LAN=1` el servei escolta a `0.0.0.0:1313`. Obre `http://IP_DEL_NODE:1313` directament. Sense autenticació ni TLS: qualsevol client amb connectivitat pot llegir informes i controlar la cua compartida. No publicar a internet. Sense aquesta variable el binari escolta només en loopback. Els canvis de configuració invaliden el pla; evita preparar simultàniament dos lots en navegadors diferents.

Tria l’arrel que conté `radarr`, `tv-sonarr` i `lidarr`. **Directe** (nova instal·lació) converteix al destí sense una còpia prèvia. **Servidor / NAS · Treballa amb còpies locals** activa Importar → Convertir → Enviar solapats. Les configuracions antigues amb temporals conserven aquest flux. La còpia verificada queda a `Treball/<categoria>/.processed/`. Per provar el mode directe amb Chromium afegeix `ALCHEMY_DIRECT=1` a la prova `ALCHEMY_CLICKS=1 ALCHEMY_MIXED=1`.

El llançador activa `ALCHEMY_HOST_PATHS=1`: accés a les carpetes del servidor amb els permisos del compte, sense llista prèvia. Qualsevol client de la VLAN amb accés a la web pot explorar noms de carpetes i configurar les rutes. A Configuració tria l’arrel que conté les categories, no la categoria. Els destins locals i els muntatges de xarxa segueixen el mateix flux. Amb ISO, seleccionar conversió i edició explícita. Les integracions estan desactivades inicialment. Per repetir una prova amb el mateix nom aparta les sortides anteriors o canvia el nom de l’entrada. No es purga res automàticament. Per aturar, comprova la cua i executa `systemctl --user stop 4xlabs-alchemy`. Les dades i informes persisteixen.

## Processos simultanis

Amb temporals, reserva prou espai per a totes les entrades i sortides. Si cau el destí, selecciona només **Enviar** quan torni. Es comproven també els fitxers existents, sense tornar-los a copiar si són idèntics. `ALCHEMY_MOCK=1 ALCHEMY_OUTAGE=1 python3 smoke.py BINARI CLIENT PRESETS` prova pèrdua d’origen i destí, reenviament i categoria amb un proveïdor simulat.

A Configuració, «Una sola conversió alhora» conserva el mode seqüencial per defecte. Desmarca'l per triar entre 1 i 16 treballs de vídeo i entre 1 i 16 d’àudio. Els límits se sumen en lots mixtos; les pistes d’un vídeo no són treballs d’àudio separats. Cada plaça abasta la conversió i verificació; importació i lliurament tenen una plaça cadascun. No limita els fils interns de FFmpeg. Comença amb un vídeo i dos àudios i vigila CPU, RAM i espai temporal. La substitució experimental continua sent seqüencial. Pausa i aturada afecten el lot sencer.

`ALCHEMY_PARALLEL=1 python3 smoke.py BINARI CLIENT PRESETS` comprova els límits amb set fitxers sintètics, pausa i represa. No ho combinis amb altres modes de prova.

## Configuració

`4xlabs-alchemy paths` resol XDG, sense crear directoris. `import-config /ruta/exemple.yaml` crea `config.json` sense substituir res, només amb els camps admesos. No trasllada les credencials ni activa serveis. Comprova els camins, perfils i opcions no admeses abans d’utilitzar-ho. L’alfa no llegeix aquest fitxer. No utilitzis el mateix directori de treball que l’alfa.

## Diagnòstic

Ajusta `diagnostics.level` (`DEBUG` per defecte, `TRACE` per veure les ordres) i `diagnostics.days` (14 per defecte, 1–90) a la web. Descarrega el JSONL des de l’informe. No publiquis els registres: poden contenir rutes privades. Els quatre segments de 4 MiB per pla roten independentment de l’historial.

Per provar el rebuig de durada, executa `ALCHEMY_LOG_FAILURE=1 python3 alchemy/smoke.py BINARI PUBLIC PRESETS` des de l’arrel del repositori amb els tres camins absoluts. La prova crea una pista més llarga, en descarta la selecció i comprova el diagnòstic descarregat, l’original i l’absència de lliurament.

## Presets

`4xlabs-alchemy import-presets /ruta/presets.json` conserva byte a byte el JSON HandBrake 72 al directori de dades XDG. No substitueix un document existent. Només s’ha provat el subconjunt de `4Xmovie` i `4Xseries`; acceptar l’estructura no implica equivalència. No executa cadenes d’opcions arbitràries. Les proves de conversió queden limitades a material descartable.

## Prova de transcodificació

`ALCHEMY_TEST_PRESETS=/ruta/presets.json cargo test --locked profiles_smoke` genera fonts SDR, PQ i HLG sintètiques de dues pistes, aplica els dos perfils i comprova les llengües i la senyalització SDR de la sortida HDR, a més d’una sortida MP3. Sense la variable no fa conversions. No és una prova de paritat visual. El candidat SDR utilitza `bwdif` condicional, `cropdetect` i `fps=30`, que no reprodueixen necessàriament `decomb`, el retall i l’alineació de HandBrake. El DRC del descodificador només s’aplica a AC3/EAC3 en SDR. HDR segueix la branca separada amb limitador. Manteniu-ho en proves amb mitjans descartables.

## Prova local

1. Compila `cargo build --locked` i disposa del client construït (`Pipboy-Transfer/dist/public`). Executa `python3 smoke.py target/debug/4xlabs-alchemy ../Pipboy-Transfer/dist/public /ruta/presets.json`. La prova genera una font, obre un port efímer, comprova el pla i l’audició, pausa i reprèn el lot i torna a enviar el resultat sense recodificar. Comprova `OK` i la sortida 0.
2. Per inspeccionar manualment, només en un entorn temporal, crea `.alchemy-test` a l’arrel de les carpetes descartables. Executa `4xlabs-alchemy web /ruta/descartable /ruta/dist/public 0` i obre la URL impresa. No serveixis el repositori com a client. Només s’accepten rutes de mèdia dins d’aquesta arrel. Un pla obsolet requereix tornar a previsualitzar. Els serveis en viu no formen part d’aquesta prova.
3. Per defecte el candidat conserva les còpies. D016 només s’assaja amb `ALCHEMY_REPLACE=mkv` o `ALCHEMY_REPLACE=mp4` i `smoke.py`. Requereix l’arrel de laboratori declarada exclusiva (`.exclusive-synthetic`), carpeta privada 0700 comuna de staging i sortida, vídeo local, sense importació, lliurament ni qBittorrent. El pla mostra les rutes i la casella, que es desmarca en canviar la selecció. Els bloquejos són cooperatius: no garanteixen exclusivitat davant altres programes. No utilitzis el marcador amb dades reals. Si queda `.alchemy-replacement.json`, el pla omet la carpeta afectada i mostra la fase. No segueix les rutes escrites al diari ni reprèn automàticament la substitució. Conserva les còpies i revisa la font i la sortida: `prepared` no exclou una publicació interrompuda, `published` no garanteix que la font encara existeixi i `done` pot indicar neteja pendent. Un diari il·legible també bloqueja la carpeta. Arxiva el diari fora de l’arrel només després de comprovar la integritat i resoldre el conflicte; després torna a generar el pla. No hi ha autorització per a producció.

## Prova interactiva

Amb Chromium i ChromeDriver compatibles, executa `ALCHEMY_CLICKS=1 python3 smoke.py /ruta/binari /ruta/client /ruta/presets.json`. No combinis aquesta variable amb els altres modes de prova. WebDriver utilitza un perfil temporal, àudio silenciat i loopback. Només s’inicialitzen per API les rutes de prova. Selecció, revisió de pistes, reproducció, inici, pausa, represa i consulta de l’informe es fan des del client. El navegador comprova que avança el temps dels fragments, no la qualitat percebuda.

Amb `ALCHEMY_CLICKS=1 ALCHEMY_MIXED=1`, el mateix recorregut inclou pel·lícula, episodi amb àudio AC3 5.1, FLAC i MP3. Es verifiquen els perfils, els bytes de l’MP3 copiat, els originals, els recomptes per categoria i la sincronització de dos flaixos amb polsos al canal central. La mesura té resolució de 10 ms en àudio i d’un fotograma en vídeo; no mesura la intel·ligibilitat de veu.

## Interfície

La guia il·lustrada del primer lot és a `docs/guides/alchemy-first-run.md` del projecte GitLab `rossell_j/4xlabs-alchemy`, branca `develop/alchemy`. Les captures no formen part del paquet Arch.

E18 queda exclòs per D014: el producte Rust no inclou TUI ni Textual. `doctor`, `paths` i les eines d’importació són ordres de manteniment sense dependència gràfica. No modifiquen l’alfa.

## Paquet de laboratori Arch Linux

Executa `bash package.sh HEAD /ruta/buida` amb `base-devel`, `licenses`, `bubblewrap`, Python, npm, Node, FFmpeg i Rust. El resultat local de `package.sh` no està signat. No el confonguis amb el paquet signat de GitLab Releases. Extreu-lo amb `bsdtar -xf` en una carpeta buida, sense instal·lar-lo al sistema. Utilitza `usr/bin/4xlabs-alchemy doctor` i `usr/share/4xlabs-alchemy/public` com a client. `usr/share/4xlabs-alchemy/SOURCE_TREE` identifica l’arbre compilat. Les biblioteques i els còdecs del sistema no s’hi inclouen. La compilació remapeja la ruta Cargo i executa `makepkg` en un espai de noms sense xarxa amb arrel de treball `/build`. Rebutja el paquet si hi detecta la ruta personal, temporal o de Cargo. `.BUILDINFO` conserva l’inventari de paquets de compilació; per distribuir caldria construir en un entorn net. El marcador i el README van fora de `usr/share/doc` perquè Arch base pot excloure aquesta ruta amb `NoExtract`. El selector encara admet el marcador antic per al retorn.

Per provar només paquets locals de confiança: `bash check-arch.sh /ruta/paquet.pkg.tar.zst HEAD`. Requereix Docker local, accés als miralls i l’arbre Git de la compilació. Crea un contenidor Arch efímer sense ports publicats, amb només el paquet muntat en lectura. Actualitza el contenidor, instal·la amb dependències, verifica fitxers, doctor, XDG i web com a usuari no privilegiat i desinstal·la. Exigeix signatures de confiança en una configuració temporal de pacman. Rebutja el paquet sense signar, la clau encara no acreditada i una còpia alterada. Instal·la la còpia signada amb una clau Ed25519 efímera local al contenidor. No prova systemd ni acredita una identitat de distribució.

## Credencials

IDs disponibles: `radarr`, `sonarr`, `qbittorrent`. Amb systemd, utilitza `LoadCredentialEncrypted=` i un directori de credencials de la unitat. En mode manual només s’accepten fitxers regulars 0600 del mateix usuari a `credentials/` (0700) sota el directori de configuració d’Alchemy. El servidor només indica `credential_configured`. Sense `CREDENTIALS_DIRECTORY`, Configuració permet provar una clau sense desar-la i desar-la vinculada a la URL exacta a `web-credentials/` (0700, fitxers 0600, text pla). Un camp buit conserva la credencial. No es retorna a la web. Introdueix-la des de loopback o per transport segur: HTTP no xifra la xarxa. Les escriptures exigeixen origen coincident, no és autenticació multiusuari. No connectis aquest candidat a serveis de producció.

## Actualització i retorn de laboratori

1. Amb els serveis de prova aturats, verifica la procedència dels paquets i extreu-los en directoris nous. Executa `bash check-release.sh /ruta/A /ruta/B ../config.example.yaml` des d’`alchemy/`. Cal obtenir `OK A → B → A`. El selector no valida signatures: només s’admeten artefactes propis ja verificats.
2. En un directori privat descartable amb `.alchemy-test`, conserva cada versió a `releases/<SHA-arbre>/usr`. `bash release.sh /arrel/absoluta SHA-arbre` comprova identitat i diagnòstic, i canvia l’enllaç `current` atòmicament. No instal·la ni inicia serveis.
3. Per a cada arrencada manual, fixa les bases XDG a directoris independents de `profiles/<SHA-arbre>/` per a configuració, dades, cache i estat. Importa una còpia del YAML sense secrets i els perfils. No comparteixis l’estat modificable entre versions. Per tornar enrere selecciona l’arbre anterior i les seves bases XDG. No es migren informes ni es desfan els efectes d’un lliurament. L’actualització del sistema i la migració real no estan autoritzades.

## Adaptadors de prova

`bash alchemy/check-services.sh /ruta/paquet.pkg.tar.zst /ruta/presets.json` des de l’arrel del repositori: Docker local i paquet propi de confiança. Instal·la dependències en un contenidor descartable, en desconnecta la xarxa i hi executa Radarr, Sonarr i qBittorrent amb perfils nous. L’amfitrió descarrega dues distribucions ARR amb versions i SHA-256 fixats; no es redistribueixen. Prova les API v3 amb catàlegs sintètics i un torrent privat sense tracker. Les dues bases SQLite es creen en blanc pels serveis i es poblen amb els processos aturats, només dins del laboratori. Les dades depenen de les versions fixades. Es comproven el parser real, els avisos de VO i les pistes AAC finals amb FFprobe. No utilitza credencials ni biblioteques existents.

`providers.json` defineix el format 1 i els vincles. Es pot substituir al directori de configuració XDG. Per a credencials externes, a `endpoints.json`, autoritza localment les URL exactes per identificador (`radarr`, `sonarr`, `qbittorrent`); la web no pot canviar aquesta llista. Només calen si s’activen les integracions. Usa HTTPS fora d’un simulador local. ARR v3 consulta cua i parser; no s’infereix la VO quan no hi ha evidència. La recategorització requereix activació explícita, importació, conversió i lliurament reeixits i un únic torrent acabat amb ruta exacta. No s’aplica a paquets, discs ni reenviaments. No utilitzis serveis reals en aquesta fase.

## Blu-ray de laboratori

Amb les capçaleres de libbluray, compila `cc -O2 reader.c -lbluray -o target/debug/alchemy-bd` al costat de l’executable Rust. El paquet ho fa automàticament. Prova `smoke.py` amb `ALCHEMY_DISC=/ruta/disc.iso` generada segons D6, sense activar el simulador. El lector treballa en un procés separat. Només s’accepten muntatges estables d’un angle i fluxos principals; no s’admeten DV multicapa ni imatges fixes. Les variants compatibles comparteixen línia temporal i capítols exactes. Una edició requereix selecció explícita. El remux efímer es comprova abans de convertir; no es recategoritza el disc. Les pistes de diàleg per subtítols de disc no estan validades.

## Revisió abans de redistribuir

Després de `npm ci`, `npm run build` i de compilar Rust, `python3 notices.py ../Pipboy-Transfer /ruta/nova/THIRD-PARTY.txt` inventaria biblioteques Cargo del destí Linux i paquets npm instal·lats no marcats com a desenvolupament. El paquet de prova inclou primer el manifest del client Vite i després l’inventari ampli. Si Vite no troba un text, només s’accepta un suplement de `licenses/` per nom, versió i llicència exactes, amb SHA-256 comprovat; si falta, el paquet falla. Per actualitzar-lo, comparar `dist.integrity` d’npm amb el lock i obtenir el text del repositori al `gitHead` d’aquella versió. Cerca `REVIEW` i contrasta’l amb el contingut efectiu del JS i del binari: no és una llista exacta de codi enllaçat. Revisar també fonts externes, imatges, dependències natives i llicències de còdecs abans de distribuir. La revisió Arch 2 té distribució pública autoritzada. No extrapolis aquesta autorització a altres compilacions.

## Resolució d’incidències

Si `doctor` falla, comprova els codificadors i filtres de la versió local de FFmpeg. Si el paquet no inclou els avisos, comprova el paquet `licenses` d’Arch i els suplements de Vite abans de repetir la compilació. Per al servei, consulta la guia del pilot del repositori (`docs/guides/alchemy-pilot.md`).
