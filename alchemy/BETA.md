# 4Xlabs Alchemy · beta tancada 1

Arch Linux x86-64 · 0.1.0-beta.1 · Powered by Transmutator

## Instal·lació nova

Només per a participants de la prova supervisada. No instal·lis sobre el pilot manual: la seva unitat apunta a una còpia privada. Utilitza un compte de prova diferent, en una màquina o VM sense cap altre servei al port 1313. No cal HandBrake: s’inclouen els perfils JSON 4Xmovie i 4Xseries. FFmpeg és una dependència del sistema.

Comprova el SHA-256 per un canal de confiança. El paquet privat no té signatura de distribució. No desactivis la política de signatures de pacman. Des de la carpeta de la descàrrega, en un sistema actualitzat:

```bash
sudo pacman -U ./4xlabs-alchemy-0.1.0.beta1-1-x86_64.pkg.tar.zst
4xlabs-alchemy --version
4xlabs-alchemy doctor
4xlabs-alchemy-service init "$HOME/Alchemy-Beta"
systemctl --user daemon-reload
systemctl --user start 4xlabs-alchemy
```

La inicialització només és per al primer ús. Requereix una carpeta nova i directoris XDG d’Alchemy encara inexistents. Usa el mateix entorn XDG a la sessió i a systemd. Obre `http://127.0.0.1:1313`. **El servei escolta a totes les interfícies, sense contrasenya ni TLS.** Només en una xarxa de confiança: qualsevol client amb accés pot controlar la cua i accedir a les rutes del compte. No l’exposis a Internet.

## Primera prova

1. Copia una mostra descartable a `Alchemy-Beta/Entrada/radarr`. Obre Pel·lícules i revisa les pistes. El mode directe publica a `Lliurament/radarr`. Per a NAS activa les còpies locals a `Treball`.
2. Verd: normal. Ambre: revisió. Vermell: decisió concreta o error. Pots confirmar la selecció actual sense modificar-la. El filtre no exclou fitxers.
3. Verifica imatge, so, idiomes, sincronització i mida. Prova la pausa i el reenviament. No activis el canvi de categoria amb torrents reals durant les proves inicials. No hi ha garantia de paritat amb HandBrake, suport universal de discs ni migració de l’historial Python. No se substitueixen originals en aquesta instal·lació.
4. Davant una incidència, conserva la versió, els passos, el resultat esperat i l’informe del lot. Revisa i anonimitza rutes i títols dels diagnòstics abans de compartir-los. No enviïs credencials ni fitxers de configuració.

## Actualitzar, tornar enrere o retirar

Espera que el lot acabi i atura el servei. Conserva el paquet anterior i una còpia privada dels directoris que mostra `4xlabs-alchemy paths`. No barregis els perfils de prova amb els de Transmutator. Per actualitzar o retornar a una versió compatible instal·la el paquet corresponent amb `sudo pacman -U`, restaura el perfil corresponent si ha canviat i torna a iniciar el servei sense repetir `init`. No hi ha represa automàtica de lots interromputs.

```bash
systemctl --user disable --now 4xlabs-alchemy
sudo pacman -R 4xlabs-alchemy
```

Pacman conserva els fitxers de l’usuari, inclosa la unitat generada. Si retires la beta definitivament, arxiva la unitat des de `${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/4xlabs-alchemy.service` i executa `systemctl --user daemon-reload`. No esborris les carpetes d’entrada, treball o lliurament.
