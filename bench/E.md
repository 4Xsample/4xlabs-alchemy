# E24–E25 · Avaluació del candidat intern

**Decisió tècnica: no publicar ni migrar.** L’arbre `10c9266d67802fe9f0e225e009b0ea3c3a13787a` (`2d4559b`) s’ha compilat i provat com a paquet Arch x86-64 sense instal·lació. És una prova del candidat, no una acceptació de la beta.

## Repetició

Des de l’arrel d’un clon de laboratori, amb les eines de [compilació](../alchemy/README.md), Chromium i ChromeDriver compatibles, HandBrakeCLI, un paquet anterior extret en una carpeta independent, els dos presets JSON 72 i la ISO sintètica de [D6](D.md):

```sh
bash alchemy/check-candidate.sh /ruta/anterior /ruta/presets.json /ruta/disc.iso 2d4559b
```

Cal veure `OK candidate tree` amb l’arbre anterior. Es destrueix la còpia temporal; no hi ha instal·lació ni reinici. El codi de proves s’executa des del clon. No usar dades de treball.

## Evidència

- [D3 i D017](D.md): banc independent amb 24/24 coincidències d’etiquetes SDR i 96/96 fotogrames HDR idèntics a la referència. Al paquet, el segon proveïdor identifica la VO mono: −17,275 dBFS en lloc de −20,285 dBFS en la prova de to; HandBrake dona −17,276 dBFS. La pista doblada conserva el perfil estèreo.
- 22 proves Rust superades amb els presets, inclosa la descodificació SDR, PQ i HLG. Prova separada de les còpies Python: 201 a `a8eea32`, 209 a `3610af2`, paritat dels informes de referència Python. No són 209 proves del motor Rust.
- `npm ci`, comprovació de tipus, build i càrrega del client en Chromium sense perfil de l’operador. WebDriver amb clics reals: selecció de pel·lícules, pla, reproducció de dues pistes amb progrés temporal i doble indicador actiu, inici, pausa, represa, lliurament, informe i historial. Rebuig d’escriptura aliena, audició, pausa, represa, verificació, lliurament i reintent sense recodificar. Servei local independent, segon proveïdor simulat i recategorització única després del lliurament. ISO sense selecció i etiqueta insegura rebutjades; selecció explícita, remux i transcodificació correctes.
- Lot mixt des de Chromium: pel·lícula i episodi amb perfils diferents, MP3 intacte i FLAC→MP3. AC3 5.1→AAC estèreo: 0 ms de desviació mesurada en dos impulsos del canal central respecte als flaixos (resolució de 10 ms i un fotograma). No demostra sincronització labial ni qualitat de diàleg.
- D016: MKV→MP4 i MP4→MP4 sintètics. Proves de sortida invàlida, cancel·lació, canvi de metadades de la font, ENOSPC injectat, interrupció simulada després de publicar i reintent amb col·lisió. Els diaris en fase `prepared`, `published`, `done` o malformats bloquegen la carpeta sense modificar la font ni el diari. Les mides de l’informe es contrasten amb les de la font anterior i la sortida. Quatre processos fill surten sense executar destructors després de preparar, reanomenar, publicar o marcar com a fet. En reobrir, cua aturada, diari intacte i contingut esperat comprovat per hash. No és una prova de tall elèctric ni d’exclusió de clients externs.
- Retorn A→B→A, objectiu invàlid i doble importació rebutjats. Client Vite: 42/42 entrades amb identificador i text, inclosos set components Radix i wouter recuperats dels commits originals segons npm. Inventari ampli de 145 dependències Cargo i 270 npm: 25 sense text local detectat a l’arrel i 3 sense declaració detectada. No equival a 28 infraccions ni a una revisió legal.

## Condicions pendents per a E25

1. Ampliar [D3 i D5](D.md) més enllà de les mostres sintètiques: validar color, retall, cadència, veu multicanal, DRC, sincronització i reproducció directa. No retirar la referència HandBrake.
2. Verificar la paritat d’informes, cues, diàlegs de disc i integracions amb entorns de prova representatius. No extrapolar un simulador als serveis de l’operador.
3. Mantenir D016 dins el laboratori: falten garanties d’exclusivitat davant compartició externa, proves de recuperació després de pèrdua d’alimentació i validació sobre els sistemes de fitxers objectiu.
4. Revisar llicències, artefactes i signatures; provar instal·lació en un Arch net i validar l’operació en paral·lel amb autorització. No s’ha instal·lat cap unitat d’usuari ni migrat dades. Publicació i substitució de l’alfa requereixen confirmació separada.
