# E24–E25 · Avaluació del candidat intern

**Dictamen històric sobre el candidat alfa: no publicar ni migrar aquest arbre.** L’arbre `2c8abbeb7d9fe37df38b8cf2d58481d32177ee87` (`6d5ce51`) s’ha compilat i provat com a paquet Arch x86-64 sense instal·lar-lo a l’amfitrió. És una prova del candidat, no una acceptació de la beta.

## Abast del dictamen

La [decisió D029](../docs/decision-log.md) autoritza la descàrrega pública d’un altre arbre: `v0.1.0-beta.1-arch.2` (`3a9eb05`). La revisió 2 ha passat la instal·lació i retirada en Arch net i la verificació OpenPGP independent. La prova d’instal·lació usa una clau efímera dins del contenidor, no la confiança de pacman de l’operador. Els criteris per substituir l’alfa no es donen per superats pel fet de publicar un paquet.

## Repetició

Des de l’arrel d’un clon de laboratori, amb les eines de [compilació](../alchemy/README.md), Chromium i ChromeDriver compatibles, HandBrakeCLI, un paquet anterior extret en una carpeta independent, els dos presets JSON 72 i la ISO sintètica de [D6](D.md):

```sh
bash alchemy/check-candidate.sh /ruta/anterior /ruta/presets.json /ruta/disc.iso 6d5ce51
```

Cal veure `OK candidate tree` amb l’arbre anterior. Es destrueix la còpia temporal; no hi ha instal·lació ni reinici. El codi de proves s’executa des del clon. No usar dades de treball.

En un contenidor Arch net, executar separadament `bash alchemy/check-arch.sh /ruta/paquet.pkg.tar.zst 6d5ce51` amb el paquet generat per `bash alchemy/package.sh 6d5ce51 /ruta/buida`.

## Evidència

- `0.1.0.alpha-3` (`6d5ce51`): en un contenidor nou, pacman amb signatura obligatòria rebutja tres casos (sense signatura, signant no acreditat i paquet alterat). Accepta la còpia signada amb la clau efímera després d’acreditar-la, 19 entrades sense alteracions, doctor i web correctes, desinstal·lació completa del paquet. Cap clau de publicació creada. En comparar amb `f936312`, la ruta personal al conjunt de fitxers descomprimits passa de 354 aparicions a zero. `.BUILDINFO` conserva l’inventari de compilació; no publicar el de l’amfitrió. La prova no certifica una compilació reproduïble ni el contingut de tercers.

- Arch base exclou `usr/share/doc/*` amb `NoExtract`: el paquet anterior perdia el marcador. Amb `0.1.0.alpha-2`, `pacman -U` ha resolt les dependències (FFmpeg `2:9.1-2`), `pacman -Qkk` ha comprovat 19 entrades sense alteracions, i `libbluray.so.4` s’ha resolt. Doctor, XDG, client web i API en repòs verificats amb UID 1000, seguits de `pacman -R` sense restes del paquet ni pèrdua del marcador de l’usuari. Retorn comprovat des de `2d4559b` al nou format i enrere. No és una arrencada de sistema ni una prova amb serveis de producció.

- [D3 i D017](D.md): banc independent amb 24/24 coincidències d’etiquetes SDR i 96/96 fotogrames HDR idèntics a la referència. Al paquet, el segon proveïdor identifica la VO mono: −17,275 dBFS en lloc de −20,285 dBFS en la prova de to; HandBrake dona −17,276 dBFS. La pista doblada conserva el perfil estèreo.
- 23 proves Rust superades amb els presets, inclosa la descodificació SDR, PQ i HLG. Prova separada de les còpies Python: 201 a `a8eea32`, 209 a `3610af2`, paritat dels informes de referència Python. No són 209 proves del motor Rust.
- `npm ci`, comprovació de tipus, build i càrrega del client en Chromium sense perfil de l’operador. WebDriver amb clics reals: selecció de pel·lícules, pla, reproducció de dues pistes amb progrés temporal i doble indicador actiu, inici, pausa, represa, lliurament, informe i historial. Rebuig d’escriptura aliena, audició, pausa, represa, verificació, lliurament i reintent sense recodificar. Servei local independent, segon proveïdor simulat i recategorització única després del lliurament. ISO sense selecció i etiqueta insegura rebutjades; selecció explícita, remux i transcodificació correctes.
- Lot mixt des de Chromium: pel·lícula i episodi amb perfils diferents, MP3 intacte i FLAC→MP3. AC3 5.1→AAC estèreo: 0 ms de desviació mesurada en dos impulsos del canal central respecte als flaixos (resolució de 10 ms i un fotograma). No demostra sincronització labial ni qualitat de diàleg.
- D016: MKV→MP4 i MP4→MP4 sintètics. Proves de sortida invàlida, cancel·lació, canvi de metadades de la font, ENOSPC injectat, interrupció simulada després de publicar i reintent amb col·lisió. Els diaris en fase `prepared`, `published`, `done` o malformats bloquegen la carpeta sense modificar la font ni el diari. Les mides de l’informe es contrasten amb les de la font anterior i la sortida. Quatre processos fill surten sense executar destructors després de preparar, reanomenar, publicar o marcar com a fet. En reobrir, cua aturada, diari intacte i contingut esperat comprovat per hash. No és una prova de tall elèctric ni d’exclusió de clients externs.
- Retorn A→B→A, objectiu invàlid i doble importació rebutjats. Client Vite: 42/42 entrades amb identificador i text, inclosos set components Radix i wouter recuperats dels commits originals segons npm. Inventari ampli de 145 dependències Cargo i 270 npm: 25 sense text local detectat a l’arrel i 3 sense declaració detectada. No equival a 28 infraccions ni a una revisió legal.

### E12–E15 · Integracions reals aïllades

Paquet `f936312` amb `check-services.sh`: Radarr 7.0.3.10918 i Sonarr 4.0.20.3014 amb catàlegs buits, comprovacions de servei i plans de pel·lícula i episodi. Aquesta primera passada no acreditava la identificació de VO amb catàleg poblat. qBittorrent-nox 5.3.1-1 ha revelat una incompatibilitat del simulador: la sessió porta `QBT_SID_<port>` amb cos buit. Corregida sense perdre `SID` i `Ok.`. Confirmació independent del hash, ruta, progrés i categoria abans i després del lliurament; sense acció al reintent. Xarxa desconnectada excepte loopback. 23 proves Rust superades, inclosos els formats de sessió.

Segona passada amb els mateixos binaris: catàlegs sintètics carregats en bases noves amb Radarr i Sonarr aturats, llegits després a través de les API reals. Pel·lícula castellana identificada, pel·lícula desconeguda sense inferència, sèrie japonesa amb avís quan manca la VO. Amb quatre pistes i sense marques de VO, Sonarr permet seleccionar 2, 1 i 4. FFprobe confirma AAC català estèreo, castellà estèreo i japonès mono, sense doblatge anglès. Hash de la font intacte i tres informes. No prova la importació de metadades d’Internet ni cues ARR actives.

### D017 · Fragments reals, no redistribuïts

`alchemy/compare_hdr.py BINARI CLIENT PRESETS --sample fragment.mkv` amb un vídeo PQ i dos àudios etiquetats, castellà i català o castellà i anglès. Prova sense proveïdors, amb ordre explícit. Dos fragments de discos diferents prop del minut 20, HEVC 3840×2160 BT.2020 PQ, àudio multicanal DTS i AC3. Perfil 4Xmovie, Hable contra l’arxiu Git `a8eea32`: 95/95 i 85/85 fotogrames descodificats idèntics, 1920×800 a 24000/1001, H.264 BT.709 limitat i dues pistes AAC estèreo amb ordre conservat. En el disc de doble capa només es compara la base HDR10. No és una prova de pel·lícula completa, de Dolby Vision, de sincronització labial ni de reproducció al dispositiu final.

El lector excloïa tot títol amb una segona capa Dolby Vision. Ara només considera una capa base HEVC marcada HDR10, d’un sol vídeo principal i PID diferent del de millora. Comprova PQ, BT.2020 no constant i 10 bits en inspecció i després del remux; no aplica les metadades dinàmiques. Amb un disc real s’ha verificat una base 3840×2160 PQ i cinc pistes. Per repetir en lectura: definir `ALCHEMY_TEST_ISO` i `ALCHEMY_TEST_READER` amb rutes absolutes i executar `cargo test --locked inspect_dual_layer -- --ignored --nocapture` des d’`alchemy/`. La prova no extreu el títol sencer.

## Pilot supervisat · 2026-12-15

- `21ef426`: lot sintètic de set fitxers, límits de dos vídeos i tres àudios assolits, pausa estable, represa i set lliuraments. Aturada de tres grups de processos en prova independent. El mode per defecte és seqüencial.
- `8063146`: paquet intern, 27 proves Rust superades i una d’omesa. Chromium amb `ALCHEMY_BOOT_TEST=1 ALCHEMY_CLICKS=1 ALCHEMY_MIXED=1`: activació, desactivació i persistència contra un substitut de systemd; límits, pistes, progrés, pausa, represa, lliurament i informe. La suite Python de referència de la branca ha passat 209 proves amb un avís.
- Instància independent del paquet amb estat temporal: lectura real de l’habilitació i de `linger` i enumeració d’una categoria de xarxa. Prova separada amb directori absent i recuperat al reintent. No equival a un reinici físic amb la xarxa tardana.

## Condicions pendents per a E25

1. Ampliar [D3 i D5](D.md) més enllà de les mostres sintètiques: validar color, retall, cadència, veu multicanal, DRC, sincronització i reproducció directa. No retirar la referència HandBrake.
2. Verificar la paritat d’informes, cues, diàlegs de disc i integracions amb entorns de prova representatius. No extrapolar un simulador als serveis de l’operador.
3. Mantenir D016 dins el laboratori: falten garanties d’exclusivitat davant compartició externa, proves de recuperació després de pèrdua d’alimentació i validació sobre els sistemes de fitxers objectiu.
4. Revisar llicències, artefactes i signatures; validar l’operació en paral·lel amb autorització. El pilot supervisat ja té una unitat d’usuari independent. No implica migració de l’historial ni avala una instal·lació pública. Publicació i substitució de l’alfa requereixen confirmació separada.
