# Fites del desenvolupament

Resum del full de ruta històric. Per consultar l’estat vigent, vegeu el [context del projecte](../PROJECT_CONTEXT.md).

1. **0.1:** detecció de fitxers, configuració YAML, conversions amb HandBrake i FFmpeg, i client de qBittorrent.
2. **0.2–0.4:** TUI de Textual amb llista de fitxers, progrés, ETA, parsers de HandBrake i FFmpeg, i conversió en segon pla.
3. **0.5–0.7:** integració de còpia i lliurament, verificació d’espai, controls de cua i de subprocessos, barra de fases i transicions de la TUI.
4. **0.8.0:** [informe final, efectes CRT i millores de progrés](release-notes-v0.8.0.md).
5. **0.9.x:** interfície web amb API Python i fitxers estàtics al mateix origen; pla previ amb pistes CAT, SPA i VO i integració opcional de Radarr/Sonarr.

El pla de donar prioritat a una versió final de la TUI es va substituir pel desenvolupament prioritari del web. La TUI es va conservar a l’alfa Python, però no es va migrar a Alchemy. No es van lliurar el llançador WebView ni un desplegament de xarxa segur.

## De la selecció a la TUI al control web · abril de 2026

La pantalla de selecció de Transmutator separava dues decisions: **què** processar (música, sèries o pel·lícules) i **quines fases** executar (importar, convertir o enviar). Marcar una categoria activava les tres fases. Desmarcar-la no esborrava la tria parcial; desmarcar una fase només desactivava el marcador global. Això permetia repetir un lliurament sense tornar a convertir. L’ambre distingia els menús del progrés verd; encara no indicava una revisió pendent com a Alchemy.

Les notes del 7 d’abril descriuen el pas d’una maqueta web a una interfície que executava el motor Python en segon pla. Es va reutilitzar el flux provat a la TUI en lloc de duplicar-lo al navegador. El servidor mantenia l’estat del lot i els informes perquè tancar la pàgina no fes perdre el seguiment. S’hi van afegir el diagnòstic de l’entorn, la configuració i la prova de connexió amb qBittorrent. La prioritat va passar a ser mostrar què havia passat amb cada fitxer, no només el progrés global.

Una incidència amb àlbums va fer explícita la necessitat de conservar l’estructura de carpetes i de no relacionar un torrent amb una sola pista pel nom. Les notes deixaven pendent validar aquesta correspondència. Els criteris posteriors de lliurament i recategorització es documenten al [registre de decisions](../decision-log.md).

**Fonts històriques:** síntesi de les notes de control del projecte, selecció i configuració de la TUI i diari de treball. La còpia de treball partia de `e94771e` (0.8.0); `27c755a` va incorporar la integració web i les millores locals. Les notes no són instruccions de desplegament ni un registre de proves de la beta.
