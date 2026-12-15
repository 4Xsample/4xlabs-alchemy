# Pla original de validació de les fases A–E

Criteris històrics anteriors a la distribució pública de la revisió Arch 2. Per a l’estat vigent, consulta el [context](../PROJECT_CONTEXT.md) i les [decisions](../decision-log.md).


L’alfa Linux és la referència de comportament, no una beta publicada. L’objectiu és reduir tant els requisits que instal·la l’usuari com les dependències mantingudes pel projecte. Mesura’ls per separat: empaquetar un binari no elimina el seu manteniment. La migració a Rust i la substitució progressiva de HandBrake per la CLI de FFmpeg estan aprovades.

1. **A · Dependències.** La web ja no carrega la TUI i es pot instal·lar per separat. `tools/build-web.sh` genera el paquet. `tools/check-web.sh dist/transmutator-web-*.tar.gz` ha verificat la suma, la instal·lació neta (26 paquets en lloc de 34), `pip check`, HTML, JS, CSS i informe JSON sense Node.js, npm, Textual ni Rich. Cal Python 3.14 i accés als paquets Python.
2. **B · Portabilitat.** Aïllats els punts dependents del sistema: bloqueig amb `fcntl`, senyals de grup POSIX, publicació amb enllaços durs, càrrega de `libbluray.so.4` i execució del lector mitjançant `sys.executable`. `tools/check-parity.sh` sobre còpies temporals: 201 proves a l’alfa i 209 a B, informes JSON, Markdown i Rich idèntics per a la mostra fixa. Verificació limitada a la suite i fonts sintètiques, sense validar discs comercials ni serveis externs.
3. **C · Experiments executats sobre el banc comú:** Python empaquetat, Rust amb FFmpeg extern i Rust amb les llibreries natives de FFmpeg. Opció escollida: C2. Conservar el mode de servei sense sessió gràfica. Avaluar la complexitat de distribució, dependències i manteniment, no la velocitat del llenguatge com a substitut del rendiment del còdec.
4. **D · Validació de C2 abans de substituir l’alfa.** Fixar versions, filtres, paràmetres i fonts sintètiques. Verificar com a regressions qualitat, mida, temps, memòria, ordre de pistes, sincronització i color. Comparar també progrés, pausa, cancel·lació i recuperació. Prioritat: Arch Linux; després altres distribucions Linux si són viables. No tancar la portabilitat a Windows o macOS, però no dedicar-hi desenvolupament ni anunciar-ne suport ara.
5. **E · Preparació de beta aprovada:** instal·lació, configuració inicial, presets, diagnòstic, credencials, actualitzacions, guies, llicències i proves en net. No implica publicar una beta ni declarar una versió 1.0.

Abans d’obrir la beta, revisar les credencials, els límits de l’API, les llicències de redistribució dels còdecs i les actualitzacions de dependències natives. La migració dels informes a XDG continua sent un increment separat amb còpia de seguretat i verificació de l’historial.

## Criteris del banc de la fase C

Una taula reproduïble per alternativa, amb ordres, versions, requisits externs, mida instal·lada, arrencada, temps de conversió, pic de memòria del conjunt de processos, mida de sortida i proves de control de feina. Separar dues preguntes:

- **Quant costa coordinar la mateixa feina?** Mateix material sintètic multipista, versions de biblioteques, còdecs, filtres i ajustos. Comprovar també què passa en interrompre i reprendre, amb poc espai o amb una sortida parcial.
- **Pot substituir l’alfa?** Comparar amb les rutes reals SDR (HandBrake) i HDR (FFmpeg), incloent-hi color, qualitat, sincronització, ordre i ajustos de cada àudio. Una prova comuna amb FFmpeg no demostra paritat amb HandBrake. Verificar també el lector de discs empaquetat. Marcar com a no verificat el que no s’hagi pogut provar.

El pla preveia una distribució FOSS, sense garantia i respectant les llicències de tercers. No confondre aquest model de distribució amb permís per degradar el resultat.
