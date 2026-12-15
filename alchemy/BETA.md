# 4Xlabs Alchemy · beta tancada 1

Arch Linux x86-64 · 0.1.0-beta.1 · Powered by Transmutator

## Instal·lació nova

Descàrrega pública per a proves supervisades. El programa de proves continua sent tancat. No instal·lis sobre el pilot manual: la seva unitat apunta a una còpia privada. Utilitza un compte de prova diferent, en una màquina o VM sense cap altre servei al port 1313. No cal HandBrake: s’inclouen els perfils JSON 4Xmovie i 4Xseries. FFmpeg és una dependència del sistema.

### Verificació del paquet signat

Descarrega el paquet de la Release de GitLab amb `SHA256SUMS`, `.sig` i `4Xlabs-signing.asc`. La signatura cobreix el paquet Arch, no la guia externa ni l’etiqueta Git. Confirma per un canal independent les empremtes completes de la clau principal i de la subclau de signatura. No et refiïs exclusivament de la clau de la mateixa descàrrega.

Desa tots els fitxers en una carpeta buida. Des d’aquesta carpeta, amb Bash i GnuPG:

```bash
(
  set -euo pipefail
  pkg=4xlabs-alchemy-0.1.0.beta1-2-x86_64.pkg.tar.zst
  printf '%s  %s\n' 0f9592673c4e91743b38f7082026f8fcff8c29b1efbf108fc8c047ce6d0c1c6a "$pkg" | sha256sum --strict -c -
  GNUPGHOME=$(mktemp -d)
  export GNUPGHOME
  trap 'rm -rf -- "$GNUPGHOME"' EXIT
  gpg --batch --import 4Xlabs-signing.asc
  gpg --batch --status-fd 1 --verify "$pkg.sig" "$pkg" | awk '
    $2=="VALIDSIG" && $3=="2315FB092D63D5C96D356F0744847F1423CF3B91" && $NF=="D525A49715EE8E8EA604E77123170AF9B86EF9EA" {ok=1}
    END {if (!ok) exit 1; print "Signatura de 4Xlabs verificada"}'
)
```

Resultat esperat per a la revisió 2, sense els missatges del clauer temporal:

```text
4xlabs-alchemy-0.1.0.beta1-2-x86_64.pkg.tar.zst: OK
Signatura de 4Xlabs verificada
```

Si falla la suma, la signatura o la comprovació de les empremtes, no instal·lis el paquet. El clauer temporal no canvia la confiança de pacman. Si pacman no reconeix el signant, demana a l’administrador que validi la clau abans de continuar.

### Instal·lació amb pacman

Per instal·lar, conserva la signatura al costat del paquet. No desactivis la política de signatures de pacman. Des de la carpeta de la descàrrega, en un sistema actualitzat:

```bash
sudo pacman -U ./4xlabs-alchemy-0.1.0.beta1-2-x86_64.pkg.tar.zst
4xlabs-alchemy --version
4xlabs-alchemy doctor
4xlabs-alchemy-service init "$HOME/Alchemy-Beta"
systemctl --user daemon-reload
systemctl --user start 4xlabs-alchemy
```

La inicialització només és per al primer ús. Requereix una carpeta nova i directoris XDG d’Alchemy encara inexistents. Usa el mateix entorn XDG a la sessió i a systemd. Obre `http://127.0.0.1:1313`. **El servei escolta a totes les interfícies, sense contrasenya ni TLS.** Només en una xarxa de confiança: qualsevol client amb accés pot controlar la cua i accedir a les rutes del compte. No l’exposis a Internet.

## Primera prova

Per veure un exemple de revisió de vuit episodis, consulta `docs/guides/alchemy-pilot.md` a la branca `develop/alchemy` del projecte `rossell_j/4xlabs-alchemy` a GitLab.

1. Copia una mostra descartable a `Alchemy-Beta/Entrada/radarr`. Obre Pel·lícules i revisa les pistes. El mode directe publica a `Lliurament/radarr`. Per a NAS activa les còpies locals a `Treball`.
2. Verd: normal. Ambre: revisió. Vermell: decisió concreta o error. Pots confirmar la selecció actual sense modificar-la. El filtre no exclou fitxers.
3. Verifica imatge, so, idiomes, sincronització i mida. Prova la pausa. El reenviament només correspon al mode de còpies locals. No activis el canvi de categoria amb torrents reals durant les proves inicials. No hi ha garantia de paritat amb HandBrake, suport universal de discs ni migració de l’historial Python. No se substitueixen originals en aquesta instal·lació.
4. Davant una incidència, conserva la versió, els passos, el resultat esperat i l’informe del lot. Revisa i anonimitza rutes i títols dels diagnòstics abans de compartir-los. No enviïs credencials ni fitxers de configuració.

## Actualitzar, tornar enrere o retirar

Espera que el lot acabi i atura el servei. Conserva el paquet anterior i una còpia privada dels directoris que mostra `4xlabs-alchemy paths`. No barregis els perfils de prova amb els de Transmutator. Per actualitzar o retornar a una versió compatible instal·la el paquet corresponent amb `sudo pacman -U`, restaura el perfil corresponent si ha canviat i torna a iniciar el servei sense repetir `init`. No hi ha represa automàtica de lots interromputs.

```bash
systemctl --user disable --now 4xlabs-alchemy
sudo pacman -R 4xlabs-alchemy
```

Pacman conserva els fitxers de l’usuari, inclosa la unitat generada. Si retires la beta definitivament, arxiva la unitat des de `${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/4xlabs-alchemy.service` i executa `systemctl --user daemon-reload`. No esborris les carpetes d’entrada, treball o lliurament.

## Resolució d’incidències

- **No coincideix la signatura:** no instal·lis el paquet. Confirma la revisió del fitxer `.sig` i les empremtes per un canal independent.
- **La inicialització diu que ja existeix una ruta:** no esborris la configuració. Distingeix una actualització d’una instal·lació nova.
- **No s’obre la web:** comprova `systemctl --user status 4xlabs-alchemy` i que cap altre servei ocupi el port `1313`. No publiquis els registres sense revisar-ne el contingut.
