# Revisió de metadades

Des de la portada d’Alchemy, obre **Metadades**, tria una carpeta de biblioteca autoritzada i prem **Audita**. El recompte progressa mentre es llegeixen els fitxers. Resolució, còdec i canals provenen de FFprobe. Quan existeix un NFO local vàlid, el mòdul mostra el títol proposat i exposa els identificadors a l’informe; en els NFO combinats de Kodi, també pot llegir les URL de catàleg que segueixen el bloc XML. No consulta cap URL del NFO. La discrepància de resolució amb el nom és un avís, no una ordre de reanomenar.

Per revisar una pista, usa el mateix panell d’**Audició** que a la selecció de pistes: tria el segon inicial o mou-te amb **−30 s / +30 s**, i prem una pista per escoltar-ne 10 segons. Canvia de pista sense canviar la posició per comparar-les. **Següent subtítol** busca una marca als SRT externs que coincideixen amb el nom del vídeo o, si no n’hi ha cap de propera, als subtítols incrustats. Són pistes per trobar diàleg, no detecció de veu. Marca l’idioma o deixa el cas en dubte. L’opció d’inferir `Castellano` a partir d’un codi genèric és explícita i no resol els indicis de doblatge llatinoamericà. Les pistes de comentaris identificades com a tals conserven la distinció al nom.

**Aplica aprovats** és local per defecte (`http://127.0.0.1:1313/metadata`). Amb `ALCHEMY_SUPERVISED_LAN=1` i `ALCHEMY_METADATA_LAN_WRITE=1`, també funciona amb l’adreça IPv4 del servei des de la xarxa. Usa-ho només en una xarxa de confiança: qualsevol dispositiu amb accés al port pot modificar les arrels autoritzades, perquè Alchemy no autentica els usuaris. No s’admeten noms DNS per a les escriptures de metadades en aquest mode. Pots aprovar pistes i títols interns per separat. Cada fitxer s’actualitza individualment, sense recodificar, amb verificació de pistes, capítols i contingut codificat, i una comprovació posterior de la còpia servida. Si un fitxer ha canviat des de l’auditoria o no es pot verificar, es rebutja. Durant l’aplicació, la còpia de retorn es desa al costat de l’original en una carpeta oculta `.alchemy-metadata-*`. S’elimina després de verificar l’escriptura final; si falla la publicació o la verificació posterior, es conserva per recuperar el fitxer. El límit de temporals reserva espai per a la còpia i la sortida abans d’escriure. Les còpies de recuperació d’execucions anteriors no s’esborren automàticament. Comprova l’informe de cada fitxer: un error no desfà els que ja s’han verificat.

**Exporta decisions** mostra el JSON en text seleccionable. Les decisions no aplicades viuen a la pantalla; copia el JSON abans de tancar-la. No s’editen els NFO, els subtítols externs ni els noms de fitxer. Si el servei admet rutes de l’amfitrió, `ALCHEMY_METADATA_ROOTS` defineix les arrels autoritzades (separades amb `:`); si no es defineix, s’usa el destí de biblioteca configurat. Això no canvia el destí de descàrrega ni el de lliurament d’Alchemy.

## Executar sense la web

```sh
4xlabs-alchemy metadata audit ./biblioteca --assume-castellano > auditoria.jsonl
4xlabs-alchemy metadata prepare ./mostra.mkv ./mostra-revisada.mkv 1 spa Castellano
4xlabs-alchemy metadata apply ./decisions.json --confirm
```

L’auditoria emet una fila JSON per fitxer i retorna un estat no nul si no ha pogut inspeccionar-ne algun. `prepare` rep el número de pista d’àudio començant per 1. No substitueix ni l’original ni una sortida existent. El sistema de fitxers de destí ha d’admetre enllaços durs per publicar aquesta còpia sense sobreescriptura. L’aplicació de plans rep el JSON exportat i llegeix de nou l’empremta del fitxer i el codi observat. Els formats modificables són MKV, MP4 i M4V; es rebutgen les pistes auxiliars que no es puguin conservar amb garanties.

## Fitxers nous de Transmutator

El motor comparteix la política de noms amb l’auditoria. Les etiquetes explícites de l’operador tenen prioritat; les pistes dubtoses no es reclassifiquen automàticament. El motor escriu un títol editorial si la cua d’Arr identifica exactament el lliurament i aporta títol i any, o sèrie i episodi. En absència d’una coincidència exacta, conserva el títol d’entrada. No hi ha cap canvi en la generació de torrents.

## Verificació de desenvolupament

Amb el binari Rust i el client compilats, executa `python alchemy/metadata_smoke.py alchemy/target/debug/4xlabs-alchemy Pipboy-Transfer/dist/public`. Genera fitxers sintètics i comprova la CLI, l’API i el flux de Chromium, incloses la còpia de retorn i la reexecució sense canvis.
