# Provar 4Xlabs Alchemy en segon pla a Linux

Per a l’operador del pilot, no per a una instal·lació de producció. La unitat d’usuari, les dades i els informes són independents de l’alfa de referència. No executis `prepare` sobre una instal·lació existent.

## Activar l’arrencada

1. En un equip nou, segueix la [preparació amb paquet intern](../../alchemy/README.md). Al pilot instal·lat, obre la web al port `1313` del servidor, des d’una xarxa de confiança. La connexió HTTP no està xifrada ni exigeix autenticació.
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

1. Configura els volums de xarxa al sistema, no només al gestor de fitxers gràfic. Revisa les arrels `sources` i `targets` a la [referència](../reference/configuration.md). Comprova permisos efectius del compte i disponibilitat del directori personal sense desbloqueig gràfic.
2. En un reinici programat amb la cua en repòs, abans d’iniciar sessió al servidor, obre la web des d’un altre equip. A Configuració, navega per l’origen i comprova les categories. La pàgina d’estat no és suficient per acreditar accés a les dades.
3. Processa una còpia descartable. Comprova que el fitxer final s’obre, que l’informe indica el destí real i que l’original no ha canviat. No s’han de reprendre automàticament lots interromputs.

## Validar el lot

1. Tria origen, temporals i destí. Comença en sèrie; per provar un lot mixt, desmarca «Un sol fitxer alhora» i tria límits separats. Desa els canvis abans del pla.
2. Prova les integracions abans de desar-les. Revisa la VO, l’ordre i l’audició de pistes i, als discs, tria explícitament l’edició. No interpretis una VO desconeguda com a anglès.
3. A **Files**, comprova progrés per fila, velocitat i ETA. Prova pausa i represa. A **Processed Files**, obre la carpeta del resultat. Per reintentar un lliurament sense convertir, activa només Enviar.
4. Anota tipus de font, perfil, acció, resultat esperat i observat, fase i missatge. Evita adjuntar credencials, rutes privades o informes sense revisar. Comprova reproducció directa, color i sincronització al dispositiu final.

## Resolució d’incidències

1. Si la web no respon, consulta `journalctl --user -u 4xlabs-alchemy.service -n 40 --no-pager`. «Esperant els volums» indica que el llançador reintenta cada 10 segons. Comprova `findmnt --mountpoint "$VOLUM"` amb `VOLUM` definit al punt de muntatge. Si el muntatge ha fallat, recupera’l al sistema; el pilot no el munta.
2. Si falta la casella, comprova la versió servida i refresca la pàgina. Si no està disponible, verifica que l’arrencada s’ha fet amb el llançador del pilot i no amb el binari sol. Després d’actualitzar fitxers, reinicia la unitat només amb la cua en repòs.
3. Si una conversió s’interromp, revisa l’informe i torna a preparar el pla. No esborris originals ni assumeixis que un temporal és una sortida vàlida.
