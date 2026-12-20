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

## D005 — Tone mapping d’HDR amb ffmpeg en lloc de HandBrake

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

## D008 — Separar les regles de processament dels proveïdors

- **Data:** 2026-12-14. **Estat:** requisit de disseny aprovat; format i mecanisme d’extensió pendents de prototip.
- **Context:** els identificadors de serveis també fan de categories, condicionen els presets i apareixen en la detecció i la conversió. Afegir un client no hauria d’obligar a modificar el motor.
- **Decisió:** definir les integracions en fitxers externs al nucli. Distingir tipus de contingut, perfils de processament, proveïdors i instàncies configurades. Conservar les configuracions existents mitjançant una traducció a la frontera. Separar les credencials de les definicions distribuïbles.
- **Alternatives i conseqüències:** evitar tant les condicions per marca al motor com l’execució de codi arbitrari des de la configuració. Provar manifestos declaratius versionats i adaptadors per als protocols que no es puguin expressar amb mapatges simples. Verificar que es pugui afegir un segon proveïdor sense tocar el motor i executar un lot local sense serveis externs.

## D009 — 4Xlabs Alchemy · Media Processing Suite

- **Data:** 2026-12-14. **Estat:** identitat adoptada; migració tècnica pendent.
- **Context:** als [scripts Bash originals](history/origins.md), l’operador triava què volia processar. El programa copiava les fonts a l’espai de treball, aplicava el preset amb HandBrakeCLI i lliurava el resultat. Aquesta és la promesa que cal conservar encara que canviïn totes les peces internes.
- **Opcions:** MPS descriu la funció però identifica poc el projecte. M³ té força gràfica però divideix cerques, ordres i documentació entre M³, M3 i MMM. Alchemy necessita un descriptor, però uneix la idea de transformar i refinar amb el nom del motor.
- **Decisió:** **4Xlabs Alchemy** és el projecte; **Media Processing Suite**, el subtítol; **Powered by Transmutator**, el reconeixement al motor i un homenatge explícit als orígens. No és una etiqueta transitòria de migració.
- **Conseqüències:** no confondre la marca amb els identificadors tècnics. Abans de canviar paquets, ordres, repositori, servei o rutes, comprovar col·lisions i acordar una migració reversible que preservi configuració i historial.

## D010 — Alchemy coordina; Transmutator transforma

- **Data:** 2026-12-14. **Estat:** arquitectura objectiu adoptada (opció B); no descriu encara la [implementació de l’alfa](architecture.md).
- **Context i opcions:** amb A, Alchemy seria una façana i Transmutator continuaria gestionant des dels torrents fins al lliurament. Qualsevol motor futur hauria de dependre del de vídeo o duplicar aquesta feina. Amb B, el flux pertany a la suite i els motors comparteixen els serveis que necessiten.
- **Decisió:** separar responsabilitats, sense imposar processos independents, plugins ni un llenguatge. El perfil descriu el resultat volgut. El motor analitza la font i proposa operacions; Alchemy mostra les excepcions, conserva la tria i encarrega l’execució. El motor retorna resultat i diagnòstic, no publica fitxers a la biblioteca.

```text
4Xlabs Alchemy
├── Nucli: origen, espai de treball, pla, cua, progrés, recuperació i informes
├── Integracions (D008): descoberta, metadades i accions externes
├── Lliurament: validar, publicar i només després confirmar als serveis
└── Motors
    ├── Transmutator: anàlisi, discs, edicions, pistes, audició i conversió SDR/HDR
    └── Altres motors: possibilitat futura, no requisit per a la beta
```

- **Conseqüències:** afegir un client de torrents no ha de canviar la conversió. Si falla el lliurament, s’ha de poder repetir sense recodificar. Si només hi ha una carpeta i un perfil, no cal configurar serveis ni escollir motor. La modularitat interna no justifica pantalles noves.

## D011 — Escollir la tecnologia a partir de proves comparables

- **Data:** 2026-12-14. **Estat:** mètode adoptat; tecnologia pendent.
- **Context i opcions:** empaquetar Python preserva la base; Rust amb FFmpeg extern aïlla el control de processos; Rust amb biblioteques natives permet estudiar el cost de controlar directament els fluxos. Cap opció elimina per si sola els còdecs, les llicències ni les actualitzacions.
- **Decisió:** comparar les tres vies abans d’escollir. Separar requisits d’instal·lació de dependències que el projecte haurà de mantenir. No atribuir al llenguatge una diferència causada per canviar el motor audiovisual.
- **Conseqüències:** la referència és el resultat de l’alfa. Si una via no pot reproduir un ajust, documentar la diferència i aturar la decisió; no rebaixar el perfil per fer passar la prova. Vegeu el [pla de treball](PROJECT_CONTEXT.md).

## D012 — Integrar Alchemy per increments al mateix repositori GitLab

- **Data:** 2026-12-14. **Estat:** adoptada.
- **Context i opcions:** un únic canvi al final dificultaria detectar regressions; un repositori nou separaria el projecte dels seus orígens. Conservar l’historial i una alfa utilitzable mentre s’avalua la nova arquitectura.
- **Decisió:** GitLab és l’única font de veritat. Els worktrees, les còpies locals i les converses no substitueixen els commits publicats. Fora de l’alfa, fer commit i push a la branca de treball a cada fase. Comprovar la branca i el SHA remot després de cada push. Qualsevol modificació de l’alfa, tant a `main` com a la instal·lació en ús, requereix confirmació prèvia de l’operador. Publicar una branca no és desplegar ni publicar una beta.

| Branca | Flux de treball |
| --- | --- |
| `main` | Alfa estable. Correccions en `fix/*` cap a `main`; traslladar les aplicables a Alchemy i incorporar periòdicament els canvis de `main`. |
| `develop/alchemy` | Integració funcional entre increments. Obrir `feature/*` o `refactor/*` quan calgui i revisar cada increment amb proves i documentació en una merge request petita cap a aquesta branca. |
| `experiment/*` | Una branca per alternativa de D011, des del mateix commit i amb el mateix banc de proves. Integrar metodologia, resultats i decisió; no incorporar automàticament els prototips descartats. |

- **Pas a `main`:** obrir la merge request d’integració quan hi hagi paritat funcional, inclosos discs i integracions, sense regressions audiovisuals ni de rendiment inexplicades. Exigir instal·lació neta, migració i retorn provats, i validació de l’operador en paral·lel amb l’alfa. No cal esperar els motors futurs.
- **Transició:** abans de substituir l’alfa, etiquetar-ne l’última versió funcional; mantenir `legacy/transmutator` només si cal suport. Després de la integració, coordinar el canvi de nom del mateix projecte, remots, documentació i distribució amb autorització explícita. La beta pública és una decisió separada.

## D013 — Rust amb FFmpeg extern (C2)

- **Data:** 2026-12-14. **Estat:** arquitectura objectiu aprovada per l’operador. Resol la tria de D011; la validació de la migració continua oberta.
- **Decisió:** migrar Alchemy a Rust. Transmutator executarà `ffmpeg` com a subprocés per substituir progressivament HandBrake. Alchemy coordina el lot (D010); l’adaptador de Transmutator prepara arguments, interpreta progrés i errors i controla el procés. No s’enllaça directament amb `libav*`.
- **Motiu:** prioritzar el manteniment. C2 delega buffers, codificació i multiplexació a la CLI, sense assumir el manteniment del pont natiu de C3. C1 conserva Python. El [banc comú](../bench/RESULTS.md) demostra viabilitat en una mostra, no superioritat general ni equivalència amb HandBrake.
- **Conseqüències:** cal comprovar versions, capacitats i disponibilitat de FFmpeg. La distribució de l’executable encara no està decidida. Conservar el JSON original dels presets i validar els ajustos SDR/HDR, àudios, discs i controls abans de retirar cada ruta anterior. Si hi ha diferències no aprovades, aturar la substitució afectada i consultar l’operador. D002 continua descrivint l’alfa; D012 en manté la protecció.

## D014 — Distribució, perfils i interfície d’Alchemy

- **Data:** 2026-12-14. **Estat:** adoptada per a la migració, no implementada a l’alfa.
- **Distribució:** D013 utilitzarà `ffmpeg` i `ffprobe` del sistema. Declarar la dependència del gestor de paquets, sense incorporar binaris, baixar-los automàticament ni enllaçar `libav*`. Això redueix la càrrega de redistribució davant un paquet propi o híbrid; no eximeix de revisar llicències i patents. Comprovar versions i capacitats per perfil i font abans de treballar. Si en falta una, explicar-ho i no degradar el perfil.
- **Perfils:** el JSON versionat de HandBrake és el format canònic, no un simple importador cap a un format propi. Preservar l’original, carpetes, versions i camps desconeguts. La traducció interna a arguments segurs de FFmpeg ha de distingir fidelitat, substitucions, aproximacions i incompatibilitats. No cal HandBrake en execució com a objectiu final; continua com a referència de proves.
- **Interfície:** conservar al màxim el client web actual, aparença, navegació, pla, audició i contractes compatibles. Adaptar el backend abans de redissenyar el client, sense conservar exposicions de secrets. Excloure la TUI del producte Rust i dels criteris de paritat; si torna, serà una implementació nova. La TUI històrica no s’elimina de l’alfa. Mantenir el servei sense sessió gràfica.

## D015 — Credencials i identitat operativa

- **Data:** 2026-12-14. **Estat:** disseny adoptat; migració separada i reversible segons D009 i D012.
- **Decisió:** `4xlabs-alchemy` com a paquet, executable i subdirectori XDG de configuració, dades, estat i memòria cau; `4xlabs-alchemy.service` com a unitat d’usuari. Evita la denominació genèrica `alchemy`. Transmutator identifica el motor. Revalidar col·lisions abans de publicar. No canviar ara el repositori, el servei, les rutes ni l’historial existents.
- **Entrada web del pilot:** l’operador pot provar i desar una credencial des del formulari si no hi ha credencials gestionades per systemd. Vincular-la al servei i a la URL exacta en fitxer privat separat. No retornar-la ni reutilitzar-la en canviar de servidor.
- **Secrets:** desar només identificadors per instància a la configuració general. Amb systemd, prioritzar `LoadCredentialEncrypted=` i llegir del directori de credencials de la unitat. Sense systemd, admetre fitxers privats subministrats externament (directori 0700, fitxer regular 0600 del mateix usuari, sense enllaços). No guardar valors al YAML, navegador, arguments, registres ni informes; l’API només indica si la credencial està configurada. No passar secrets als processos multimèdia. Si falten, desactivar només la integració afectada i explicar-ho. Evitar la dependència obligatòria d’una sessió gràfica o d’un proveïdor concret.

## D017 — Referència de color i continuïtat de la VO

- **Decisió:** no reduir el tractament HDR al de HandBrake. La referència per a PQ i HLG és el camí FFmpeg de `705b887` amb la correcció `2929683`: escalat en llum lineal, primàries BT.709, mapatge tonal Hable per defecte, rang limitat i etiquetes als fotogrames i a la sortida. Preservar la cadència HDR. El camí HDR històric no aplica el tune `fastdecode` de l’SDR. La resolució UHD per si sola no indica HDR. No assignar BT.709 a cegues per tapar metadades absents.
- **Acceptació:** comparar imatge descodificada amb la referència, no només les etiquetes. Quan hi ha indicis HDR o BT.2020 sense una transferència compatible, apartar la font per a revisió, no enviar-la silenciosament al camí SDR.
- **Àudio:** si la VO confirmada només està disponible en mono, conservar-la en mono. No és una ordre de canviar globalment el perfil de doblatges ni d’inferir la VO pel nombre de canals. La selecció manual preval.

## D016 — Substitució explícita i verificada a la carpeta d’origen

- **Data:** 2026-12-14. **Estat:** requisit aprovat, prototip parcial només per a vídeo local de laboratori ([límits](../alchemy/README.md)). No autoritza operacions reals.
- **Decisió:** si coincideixen origen i destinació, mostrar «Sobreescriu l’original» al pla, desmarcada per defecte i limitada a la selecció confirmada. Mostrar les rutes afectades. Sense permís, mantenir l’original i publicar només en una ruta lliure diferent o ometre el conflicte. No reprocessar temporals ni resultats del lot.
- **Seqüència:** convertir en un temporal privat al mateix sistema de fitxers de destinació. Exigir finalització correcta, validar integritat, durada, format i pistes contra el perfil i la tria, sincronitzar el fitxer i revalidar la identitat de la font sota control exclusiu. Rebutjar fonts canviades, enllaços ambigus, contingut en compartició activa o sense exclusivitat garantida. No aplicar a arbres de disc ni a múltiples edicions.
- **Publicació:** a la mateixa ruta, substituir atòmicament amb `rename`, sense esborrar abans: una fallada entre esborrat i canvi de nom deixaria la ruta buida. Si canvia l’extensió, publicar sense reemplaçar cap tercer fitxer, sincronitzar el directori i només llavors retirar la font revalidada. Sincronitzar el directori després de cada canvi i registrar l’estat per recuperar interrupcions. Si no es pot garantir la seqüència, conservar l’original i avisar; mai recórrer a esborrar primer.
- **Acceptació:** provar cancel·lació, falta d’espai, sortida corrupta, col·lisió, canvi de font, interrupció entre passos i reintent. L’error anterior a la publicació ha de deixar intacte l’original; després d’una interrupció sempre ha de quedar almenys una còpia vàlida.

## D018 — Tres rutes, un únic destí

- **Decisió:** origen, temporals i destí. La còpia processada i verificada forma part del treball temporal. Enviar publica aquesta còpia directament al destí, local o muntat en xarxa. No hi ha una quarta ruta configurable.
- **Motiu:** separar conversió i lliurament permet reintentar només l’enviament sense recodificar ni confondre l’original amb el resultat. La regla de retenció inicial queda substituïda per la decisió de pressupost temporal. La substitució continua subjecta a D016.

## D019 — Paral·lelisme per tipus de fitxer

- **Data:** 2026-12-15. **Estat:** adoptada al pilot.
- **Context i opcions:** una única cua seqüencial desaprofita la capacitat disponible per a música; un sol límit global no diferencia el cost de vídeo i àudio.
- **Decisió:** mantenir el mode seqüencial per defecte i oferir límits independents per tipus. Una plaça segueix el fitxer de la importació fins al lliurament. Les pistes d’un vídeo no són tasques de música.
- **Conseqüències:** progrés per fila, pausa i aturada de tot el lot, informe en ordre de pla. La suma dels límits pot saturar el disc o la CPU. La substitució experimental continua seqüencial.

## D020 — Arrencada sense sessió gràfica

- **Data:** 2026-12-15. **Estat:** adoptada per al pilot Linux.
- **Context i opcions:** l’autoinici de l’escriptori exigeix sessió. Un servei de sistema independent canviaria la identitat d’accés a dades i configuració. Es conserva la unitat d’usuari amb persistència del gestor (`linger`).
- **Decisió:** la casella consulta i canvia l’habilitació real de la unitat. No duplica aquest estat al JSON ni altera la cua. El llançador espera els volums declarats abans dels muntatges de Bubblewrap.
- **Conseqüències:** sense persistència del gestor, l’activació queda vinculada a la sessió. Si falta una arrel, el port no s’obre fins que aparegui. Arrencar el servei no equival a reprendre treballs interromputs. La comprovació de reinici físic continua pendent.

## D021 — Diagnòstic per lot i comparació de mides

- **Data:** 2026-12-15. **Estat:** adoptada per al pilot Rust.
- **Context i opcions:** el resum no permet distingir creixement, còpia incompleta i rebuig de durada. El diari general barreja processos i bolcar-hi tota la configuració exposaria secrets.
- **Decisió:** registre JSONL separat de l’informe, identificadors de pla i fitxer, rotació fixa i retenció configurable en dies. `DEBUG` per defecte; arguments multimèdia complets a `TRACE`. No registrar credencials d’integracions ni peticions completes. Comparar només parelles de mides conegudes i reeixides.
- **Conseqüències:** la rotació pot perdre l’inici d’un lot llarg. Els informes sobreviuen a la caducitat del diagnòstic. El registre és privat i no anònim. No es relaxa la verificació ni es canvia la codificació.

## D022 — Carpetes del servidor sense llista prèvia al pilot

- **Data:** 2026-12-15. **Estat:** adoptada per al pilot supervisat. Actualitza D020.
- **Context:** una carpeta escrivible del sistema podia ser invisible per al servei i rebutjada pel validador. Afegir excepcions per muntatge obligava a reiniciar i no resolia la tria des de la web.
- **Decisió:** el pilot utilitza els muntatges vius i permisos del compte, sense elevar privilegis. El selector i la cua apliquen el mateix criteri. L’espera d’arrencada usa els muntatges de `fstab` de les rutes desades.
- **Conseqüències:** només per a xarxa de confiança: els clients poden explorar directoris i dirigir les operacions del servei. Es mantenen la verificació de còpies, la no-substitució per defecte i l’aïllament de les proves.

## D023 — Autonomia local del lot amb temporals

- **Data:** 2026-12-15. **Estat:** adoptada. Actualitza D019.
- **Context:** una plaça per fitxer de principi a fi deixava la CPU sense feina si fallava la xarxa. Esperar la descàrrega íntegra ajornaria innecessàriament la primera conversió.
- **Decisió:** importar tot el lot sense esperar la CPU, convertir cada entrada ja verificada i lliurar cada resultat disponible. Límits de vídeo i música només a la conversió. Conservar les còpies locals i vincular la recategorització pendent a les empremtes de font i resultat, mai només al nom.
- **Conseqüències:** cal espai local suficient. Un error no cancel·la les altres files. Enviar sol pot completar un canvi de categoria pendent després de verificar el lliurament, si el torrent complet s’identifica inequívocament per la ruta del fitxer. No s’infereix la categoria de carpetes amb múltiples fitxers ni de discs.

## D024 — Flux directe o amb còpies locals

- **Data:** 2026-12-15. **Estat:** adoptada; complementa D018 i D023, no amplia l’autorització de substitució de D016.
- **Context:** copiar les entrades és essencial per treballar sense xarxa, però duplica E/S i espai si tot és local. El tipus de muntatge no revela la intenció de l’operador.
- **Decisió:** `local_staging` explícit. Directe en instal·lacions noves; les configuracions anteriors amb temporals conserven les tres fases. En directe només se selecciona Convertir; el temporal de publicació es verifica al destí. Els discs necessiten remux privat. El canvi de categoria és opcional i posterior a la publicació verificada.
- **Conseqüències:** la desconnexió en directe pot interrompre la conversió. No es canvien perfils, límits d’integritat ni polítiques de col·lisió. No s’esborren fitxers en canviar de mode.

## D025 — Identitat del torrent i confirmació per lot

- **Data:** 2026-12-15. **Estat:** adoptada; amplia D023 i D024.
- **Context:** el client i el NAS poden veure arrels diferents. Una carpeta pot contenir més d’un vídeo i una conversió antiga pot no tenir comprovant.
- **Decisió:** seleccionar les categories de l’API sense normalitzar majúscules. Identificar un únic torrent complet per categoria, ruta relativa i bytes originals. Sense comprovant cal correspondència única i còpia local de la mateixa mida. No fer servir la mida recodificada.
- **Conseqüències:** `verified-members` a l’estat XDG conserva empremtes de font i destí per hash de torrent. S’exclouen imatges i auxiliars coneguts; un membre desconegut bloqueja el canvi. Només amb totes les sortides verificades es demana el canvi i es rellegeix el hash. L’informe separa lliurament, espera i error. No s’esborren torrents.

## D026 — Tancament funcional de l’alfa i preparació de la beta tancada

- **Data:** 2026-12-15. **Estat:** adoptada. Complementa D012 i D015.
- **Context:** l’operador ja resol el flux habitual amb Alchemy i no necessita tornar a l’aplicació Python. Aquesta acceptació funcional no acredita paritat audiovisual universal.
- **Decisió:** preservar l’alfa Python amb l’etiqueta anotada `transmutator-final-alpha`, integrar la branca Rust a `develop/alchemy` sense squash i preparar la beta en el mateix projecte. No crear un repositori desconnectat dels [orígens](history/origins.md). Alchemy identifica l’aplicació i Transmutator el motor. Ajornar el canvi de ruta de GitLab fins a verificar redireccions, remots i dependències.
- **Darrer canvi funcional:** verd normal, ambre per a atenció i vermell per a la decisió concreta o un error. No fer que tots els avisos informatius siguin alarmes. Mantenir indicacions textuals i permetre confirmar sense canviar pistes.
- **Conseqüències:** congelació funcional, excepte correccions i estabilització. Validar l’empaquetament, la migració, el retorn i els casos oberts de D i E abans de promoure a `main`. No modificar el servei de l’operador ni distribuir paquets com a part de la integració.

## D027 — Beta tancada 1 per a Arch Linux x86-64

- **Data:** 2026-12-15. **Estat:** adoptada per a proves supervisades.
- **Context:** una còpia del pilot depèn de perfils locals i el seu servei executa binaris privats. Una actualització per pacman no modificaria aquella còpia.
- **Decisió:** `0.1.0-beta.1` (`0.1.0.beta1-1` a Arch) incorpora dos perfils mínims JSON 72, no pas dades d’usuari. `4xlabs-alchemy-service init` prepara un compte nou i fa servir `/usr/bin`. Es manté el pilot independent. FFmpeg i libbluray són dependències del sistema.
- **Límits:** lliurament privat, SHA-256 per canal de confiança i sense signatura pública de distribució. L’etiqueta identifica codi font, no publica binaris. S’apliquen les condicions pendents d’E25 abans de substituir l’alfa a `main`. No es migren automàticament l’historial ni les credencials. Vegeu [guia de la beta](../alchemy/BETA.md).

## D028 — Signatura del paquet privat

- **Data:** 2026-12-16. **Estat:** adoptada; substitueix la previsió de lliurament sense signatura de D027.
- **Context:** una suma distribuïda amb el binari no autentica el productor.
- **Decisió:** signatura OpenPGP separada amb la subclau Ed25519 de 4Xlabs sobre el paquet ja validat. Comprovar les dues empremtes per un canal independent i verificar amb un clauer buit segons la [guia de la beta](../alchemy/BETA.md).
- **Conseqüències:** no es reconstrueix el paquet, no es mou l’etiqueta i no es publica el binari. La confiança de pacman es gestiona a part. El pilot manual conserva la configuració i s’actualitza només fora de lot.

## D029 — Descàrrega pública de la beta 1 · revisió Arch 2

- **Data:** 2026-12-16. **Estat:** adoptada; substitueix la restricció de distribució de D027–D028.
- **Context:** una etiqueta de codi no facilita la instal·lació. La revisió dels crèdits ha identificat recursos de plantilla i la necessitat d’acompanyar el lector amb el text de la LGPL.
- **Decisió:** publicar el paquet `0.1.0.beta1-2` a GitLab Releases amb la signatura, el certificat públic, les sumes, la guia i els crèdits. Conservar la revisió privada anterior sense moure l’etiqueta. No incloure còpies del clauer ni claus privades.
- **Conseqüències:** distingir l’abast de la prova del de la descàrrega. El servei continua sent només per a xarxes de confiança. La [revisió de dependències](../alchemy/CREDITS.md) no és una certificació jurídica.

## D030 — Canvi de ruta del projecte a GitLab

- **Data:** 2026-12-16. **Estat:** adoptada; resol l’ajornament de D026.
- **Context:** el nom de l’antic repositori identificava el motor, no el conjunt de l’aplicació. Crear un projecte nou hauria separat la beta de l’historial de Transmutator.
- **Decisió:** canviar `rossell_j/transmutator` per `rossell_j/4xlabs-alchemy` dins del mateix projecte GitLab, sense canviar el propietari, reescriure commits ni moure etiquetes.
- **Conseqüències:** els clons han d’apuntar a la ruta nova. La branca per treballar en Alchemy és `develop/alchemy`; `main` conserva l’alfa Python. El nom Transmutator continua vigent per al motor i per a les referències històriques.

## D031 — Portada pública d’Alchemy

- **Data:** 2026-12-16. **Estat:** adoptada. Complementa D030.
- **Context:** després del canvi de ruta, GitLab encara obria el README i la captura de l’alfa Python.
- **Decisió:** fer de `develop/alchemy` la branca predeterminada de GitLab, en lloc de substituir el contingut de `main`.
- **Conseqüències:** la portada i els clons nous obren Alchemy. Es conserven `main` i `transmutator-final-alpha`. Les captures reflecteixen el client de la branca, que pot incorporar correccions posteriors a la darrera versió signada.

## D032 — Imatge Docker sobre Alpine i abast de D014

- **Data:** 2026-12-18. **Estat:** adoptada a la branca de desenvolupament per a la beta.
- **Context i opcions:** per distribuir Alchemy en contenidor s’ha avaluat Debian/Ubuntu slim, `scratch` i Alpine Linux multi-stage. Debian/Ubuntu arrosseguen dependències d’escriptori pesants amb `ffmpeg`; `scratch` obligaria a mantenir un binari estàtic de `ffmpeg`. Alpine 3.25 inclou `ffmpeg` complet (amb `libx264`, `aac`, `libmp3lame`, filtres i protocol `bluray`), `libbluray 1.5.0` nativa i no requereix `systemd` ni Python en execució.
- **Decisió:** imatge multi-stage sobre Alpine Linux 3.25 amb execució estàndard sense privilegis (`--user UID:GID`, `1000:1000` per defecte), volums `/config` i `/data`, `ALCHEMY_HOST_PATHS=1` per a muntatges addicionals i `ALCHEMY_SUPERVISED_LAN=1`. Per a la imatge OCI publicada s’aclareix l’abast de D014: les capes d’execució distribueixen els paquets oficials `ffmpeg` i `libbluray` d’Alpine Linux per permetre un contenidor autònom.
- **Conseqüències:** cal conservar els avisos i llicències corresponents a `/usr/share/licenses/4xlabs-alchemy/`, mantenir la concordança entre el port publicat i `ALCHEMY_PORT` per la comprovació de `Host`, i recordar que el servei continua adreçat només a xarxes de confiança.

## D033 — Pressupost de temporals i neteja després de publicar

- **Decisió:** permetre un límit en GiB, amb 200 per defecte. Comptar el treball existent abans d’admetre una nova operació; aplicar un sostre efectiu a les escriptures multimèdia i fer esperar l’entrada si la cua activa encara pot alliberar espai.
- **Retenció:** només retirar les còpies que ha gestionat Alchemy amb el destí verificat. No tocar fonts de descàrrega, fitxers finals, originals de conversions no lliurades ni fitxers antics sense prova de lliurament. Una recategorització pendent de més membres del mateix torrent no bloqueja la neteja si el comprovant de lliurament d’aquell membre ja s’ha desat.
- **Metadades:** reservar espai per a la còpia de retorn i la sortida temporal; retirar la còpia de retorn només amb la substitució verificada. Mantenir les còpies de recuperació en cas de fallada i no fer cap purga retroactiva.
