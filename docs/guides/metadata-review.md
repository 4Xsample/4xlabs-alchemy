# Revisió de metadades

Des de la portada d’Alchemy, obre **Metadades**, tria una carpeta de biblioteca autoritzada i prem **Audita**. El recompte progressa a mesura que es llegeixen els fitxers. La resolució, el còdec i els canals provenen de FFprobe, no del nom al disc. Els idiomes no classificats, els conflictes i els indicis de doblatge es mantenen separats de les propostes.

Per revisar una pista, introdueix el segon d’inici i prem **Escolta 10 s**. Marca l’idioma o deixa el cas en dubte. **Exporta decisions** mostra el JSON en text seleccionable. Les decisions de pantalla no es desen al servidor: copia-les abans de tancar o de començar una altra passada. Només marca l’opció d’inferir castellà quan sigui una convenció de la teva biblioteca. Els indicis de doblatge llatinoamericà queden pendents de revisió, no es converteixen en castellà.

## Executar sense la web

```sh
4xlabs-alchemy metadata audit ./biblioteca --assume-castellano > auditoria.jsonl
4xlabs-alchemy metadata prepare ./mostra.mkv ./mostra-revisada.mkv 1 spa Castellano
```

L’auditoria emet una fila JSON per fitxer i retorna un estat no nul si no ha pogut inspeccionar-ne algun. `prepare` rep el número de pista d’àudio començant per 1. Torna a inspeccionar la còpia i compara les pistes, les marques i el contingut codificat abans de lliurar-la. No substitueix ni l’original ni una sortida existent. El sistema de fitxers de destí ha d’admetre enllaços durs per publicar sense sobreescriptura. Rebutja MP4 amb capítols o contenidors amb pistes auxiliars que aquesta versió no pot preservar amb garanties.

Aquesta versió no aplica lots ni decisions des de la web. Tampoc edita NFO, subtítols o noms de fitxer, ni escriu títols interns automàticament durant una conversió.
