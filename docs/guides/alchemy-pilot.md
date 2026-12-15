# Provar 4Xlabs Alchemy en segon pla a Linux

**Contingut**

1. [Activar l’arrencada](#activar-larrencada)
2. [Comprovar fitxers i arrencada sense sessió](#comprovar-fitxers-i-arrencada-sense-sessió)
3. [Posar nom als àudios](#posar-nom-als-àudios)
4. [Triar el flux de treball](#triar-el-flux-de-treball)
5. [Validar el lot](#validar-el-lot)
6. [Diagnòstic d’un lot](#diagnòstic-dun-lot)
7. [Resolució d’incidències](#resolució-dincidències)
8. [Actualitzar una còpia privada del pilot](#actualitzar-una-còpia-privada-del-pilot)

Per a l’operador del pilot, no per a una instal·lació de producció. La unitat d’usuari, les dades i els informes són independents de l’alfa de referència. No executis `prepare` sobre una instal·lació existent.

## Activar l’arrencada

1. En un equip nou, segueix la [primera prova del paquet signat](alchemy-first-run.md). Al pilot instal·lat, obre la web al port `1313` del servidor, des d’una xarxa de confiança. La connexió HTTP no està xifrada ni exigeix autenticació.
2. A **Edit System Config → Servei**, marca «Arrenca Alchemy automàticament en engegar l’equip». El canvi és immediat, independent del botó de desar. Desmarcar-la no atura el lot en curs.
3. Comprova l’estat amb el mateix compte que executa la unitat:

   ```bash
   systemctl --user is-enabled 4xlabs-alchemy.service
   loginctl show-user "$USER" -p Linger
   systemctl --user is-active 4xlabs-alchemy.service
   ```

   Sortida del pilot durant la validació:

   ```text
   enabled
   Linger=yes
   active
   ```

4. Si surt `Linger=no`, activa `loginctl enable-linger "$USER"` amb els permisos necessaris i repeteix el pas 3. Aquesta opció afecta el compte sencer, no només Alchemy. La casella no la modifica.

## Comprovar fitxers i arrencada sense sessió

1. Configura els volums de xarxa al sistema, no només al gestor de fitxers gràfic. A Configuració → Arrels → `/`, navega fins a la carpeta o escriu-ne el camí absolut. Els [muntatges](../reference/configuration.md) són els del servidor, no els del navegador. Qualsevol client amb accés al pilot pot explorar aquests directoris i configurar destinacions amb els permisos del servei. Comprova permisos efectius del compte i disponibilitat del directori personal sense desbloqueig gràfic.
2. En un reinici programat amb la cua en repòs, abans d’iniciar sessió al servidor, obre la web des d’un altre equip. A Configuració, navega per l’origen i comprova les categories. La pàgina d’estat no és suficient per acreditar accés a les dades.
3. Processa una còpia descartable. Comprova que el fitxer final s’obre, que l’informe indica el destí real i que l’original no ha canviat. No s’han de reprendre automàticament lots interromputs.

## Posar nom als àudios

![Pla de vuit episodis sintètics amb avisos de versió original sense confirmar, abans de validar les pistes](../screenshots/03-alchemy-review.png)

Les captures de la beta corresponen a Chromium amb el paquet Arch de la revisió 2 i dades sintètiques. Per reproduir les vistes, executa des de l’arrel del repositori, amb el paquet instal·lat, Python, Chromium i ChromeDriver compatibles:

```bash
ALCHEMY_SERIES=1 python3 alchemy/smoke.py /usr/bin/4xlabs-alchemy \
  /usr/share/4xlabs-alchemy/public /usr/share/4xlabs-alchemy/presets.json
```

La prova crea un entorn temporal i valida la selecció de Sèries i el pla de vuit episodis. No usa el compte del pilot ni desa captures automàticament.

Abans d’iniciar la cua, desplega el vídeo amb **[+]**. Escolta cada pista seleccionada i escriu a **Nom MP4** el text que vols al reproductor, per exemple `VO` i `VO + comentaris`. Deixa el camp buit per no imposar cap nom. Reordenar les pistes mou també els noms. El navegador recorda la tria mentre coincideixi l’empremta del fitxer. El nom no canvia la llengua, l’ordre ni la pista predeterminada. Alguns reproductors només mostren la llengua o el número.

**Revisions.** Verd indica funcionament normal. Una fila ambre requereix atenció; el text vermell identifica la decisió o l’error. Prem **Per revisar** per filtrar sense modificar el lot. Obre l’avís i tria **Mantenir la selecció actual** o confirma les pistes modificades. Obrir la fila no resol l’avís. La decisió es recorda en aquest navegador per a la mateixa font, selecció i motius. El filtre no exclou fitxers i els avisos no bloquegen l’inici. Confirmar no identifica la VO ni modifica les metadades.

**Àudio d’una temporada.** En afegir o treure una pista a **[+]**, el botó contextual indica quants altres episodis canviaran. Conserva les tries individuals. **Replicar selecció i ordre** les substitueix, sense copiar els noms MP4. **Desfer** restaura els altres episodis, no l’edició inicial; està disponible fins a la següent edició de pistes, exclusió o recàrrega.

Es reconeixen noms com `Prova.S01E02` i `Prova.1x02` a Sèries, també en carpetes separades. Sense títol al nom es fa servir la carpeta de la sèrie. No es barregen temporades ni s’inclouen discs o episodis omesos. Es comparen posició, idioma, còdec, canals, títol i marques de comentaris i audiodescripció. Les discrepàncies i els intents de treure l’última pista queden per revisar. La coincidència de metadades no garanteix el doblatge: en cas de dubte, escolta la pista. Prova aïllada: `ALCHEMY_SERIES=1` amb `alchemy/smoke.py`.

## Triar el flux de treball

A **Edit System Config → Flux de treball**, activa **Servidor / NAS · Treballa amb còpies locals** per usar les tres cues. Situa els temporals en un disc local amb espai per al lot complet, inclosos resultats. A l’inici activa Importar, Convertir i Enviar per categoria. La primera entrada verificada passa a conversió mentre continua la importació. A **Files**, comprova els tres comptadors: quan Importar arriba al total, les conversions ja no necessiten l’origen. Un muntatge bloquejat pot mantenir pendent el final del lot, però no ocupa una plaça de conversió.

Si falla el destí, recupera el muntatge i activa **només Enviar** a la categoria. Es revisa tot `.processed`, també d’altres lots. No es recodifica ni es reemplaça un fitxer diferent. Els idèntics es comproven per SHA-256. Si qBittorrent està configurat, el comprovant pendent permet recategoritzar després del lliurament quan la font continua identificable. Si manca el comprovant, cal conservar la còpia original a Treball i la font del torrent. Revisa els avisos de categoria per separat.

A **Configuració → qBittorrent**, els tres orígens i el destí són desplegables del client, independents dels noms de carpeta. Amb credencials desades es carreguen en obrir; per actualitzar-los prem **Test qBittorrent**. Tria el nom exacte, activa el canvi automàtic i desa. Un valor antic absent no se substitueix automàticament. Amb gestió automàtica, el client pot moure els originals. Un avís «Lot pendent» indica l’estat en aquell moment: la darrera entrega pot completar el lot. No es dedueix la correspondència només per semblança del nom.

Desactiva la casella per al mode **Directe**: només Origen i Destí, amb les mateixes subcarpetes de categoria. Tria Convertir. Un fitxer ordinari no es descarrega primer, però encara es verifica la còpia abans de publicar-la. Evita orígens i destins coincidents: no s’activa cap substitució real. Canvia de mode només amb el lot aturat.

## Validar el lot

1. Tria les rutes segons el mode. Per provar un lot mixt en paral·lel, desmarca «Una sola conversió alhora» i tria límits separats. Desa els canvis abans del pla.
2. Prova les integracions abans de desar-les. Revisa la VO, l’ordre i l’audició de pistes i, als discs, tria explícitament l’edició. No interpretis una VO desconeguda com a anglès.
3. A **Files**, comprova progrés per fila, velocitat i ETA. Prova pausa i represa. A **Processed Files**, obre la carpeta del resultat. Per reintentar un lliurament sense convertir, activa només Enviar.
4. Anota tipus de font, perfil, acció, resultat esperat i observat, fase i missatge. Evita adjuntar credencials, rutes privades o informes sense revisar. Comprova reproducció directa, color i sincronització al dispositiu final.

## Diagnòstic d’un lot

1. A la configuració, deixa `DEBUG` i 14 dies per a la prova habitual. Si cal veure la comanda exacta de FFmpeg, desa `TRACE` abans de generar el pla i torna a `DEBUG` després del lot.
2. A l’informe, prem **Descarrega el diagnòstic del lot · JSONL**. Cada línia és un esdeveniment. Filtra per `file` dins del mateix `batch`, no per proximitat entre línies: en paral·lel es barregen fitxers.
3. Per a una diferència de mida, compara `verify.input` i `verify.output` (durada, pistes i bitrate), `transfer.integrity` i `job.result`. Un augment de bytes no prova corrupció. Per a un rebuig de durada, `verify.duration` mostra segons d’entrada i sortida, diferència i tolerància abans de descartar el temporal.
4. Si no hi ha enllaç, comprova el nivell i la retenció. No es reconstrueixen lots anteriors. El registre pot contenir títols, rutes i missatges d’eines externes: revisa’l abans de compartir-lo i no el pugis a Git.

## Resolució d’incidències

1. Si la web no respon, consulta `journalctl --user -u 4xlabs-alchemy.service -n 40 --no-pager`. «Esperant els volums» indica que el llançador reintenta cada 10 segons. Comprova `findmnt --mountpoint "$VOLUM"` amb `VOLUM` definit al punt de muntatge. Si el muntatge ha fallat, recupera’l al sistema; el pilot no el munta.
2. Si falta la casella, comprova la versió servida i refresca la pàgina. Si no està disponible, verifica que l’arrencada s’ha fet amb el llançador del pilot i no amb el binari sol. Després d’actualitzar fitxers, reinicia la unitat només amb la cua en repòs.
3. Si una conversió s’interromp, revisa l’informe i torna a preparar el pla. No esborris originals ni assumeixis que un temporal és una sortida vàlida.

## Actualitzar una còpia privada del pilot

1. Verifica el [paquet signat](../../alchemy/BETA.md) i contrasta `SOURCE_TREE` amb `git rev-parse 'v0.1.0-beta.1-arch.2^{tree}'`. Comprova amb `systemctl --user show 4xlabs-alchemy -p ExecStart` que la unitat usa el llançador privat, no el de pacman.
2. Prepara un directori germà de `pilot` al mateix volum amb `usr` extret, `usr/bin/4xlabs-alchemy-service` copiat com a `pilot.sh` i el fitxer `workspace` anterior. No executis `init` ni `prepare` i no substitueixis els perfils XDG.
3. Espera que el lot acabi. Si està en pausa o aturant-se, no reiniciïs. Evita l’inici de nous lots durant el canvi. Amb la cua inactiva, atura la unitat, intercanvia els dos directoris amb `mv --exchange -T` i arrenca la unitat.
4. Verifica el binari del procés, el client web, `/api/status`, `/api/autostart` i l’accés a les rutes configurades. Si falla l’arrencada, atura la unitat, desfés l’intercanvi i torna a iniciar la versió anterior. Conserva la còpia de retorn fins a validar el pilot.
