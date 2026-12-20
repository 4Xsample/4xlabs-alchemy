import { useEffect, useRef, useState } from "react";
import Layout from "@/components/Layout";
import { FolderPicker } from "@/components/FolderPicker";
import { Button } from "@/components/ui/button";

type Track = { number: number; index: number; label: string | null; code: string; coded_label: string | null; proposed_label: string | null; status: string; codec: string; channels: number };
type Entry = { file: string; title?: string | null; video?: {width:number; height:number; codec:string}[]; audio?: Track[]; error?: string };
type Decision = { file: string; stream_index: number; observed_code: string; decision: string };
const PAGE = 30;
const statuses: Record<string, string> = {
  possible_latino: "Possible doblatge llatinoamericà", language_conflict: "El codi i l’etiqueta discrepen",
  unknown_language: "Idioma indeterminat", castellano_inferred: "Castellà inferit", unspecified_spanish: "Variant del castellà no indicada",
  tagged: "Segons les metadades", unmapped_language: "Idioma sense nom normalitzat", unconfirmed_commentary: "Possible audiocomentari",
};
function needsReview(t: Track) { return t.status !== "tagged" || t.label !== t.proposed_label; }
async function request<T>(endpoint: string, params: Record<string,string>, signal: AbortSignal): Promise<T> {
  const res = await fetch(`/api/metadata/${endpoint}?${new URLSearchParams(params)}`, {signal});
  const data = await res.json();
  if (!res.ok) throw new Error(data.detail ?? res.statusText);
  return data;
}

export default function MetadataPage() {
  const [root, setRoot] = useState("");
  const [assume, setAssume] = useState(false);
  const [scannedRoot, setScannedRoot] = useState("");
  const [entries, setEntries] = useState<Entry[]>([]);
  const [total, setTotal] = useState(0);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState("");
  const [filter, setFilter] = useState("review");
  const [page, setPage] = useState(0);
  const [playing, setPlaying] = useState<{key:string; url:string}>();
  const [decisions, setDecisions] = useState<Record<string,Decision>>({});
  const [showExport, setShowExport] = useState(false);
  const abort = useRef<AbortController | null>(null);
  useEffect(() => () => abort.current?.abort(), []);
  const visible = entries.filter(row => filter === "all" || row.error || row.audio?.some(t => filter === "review" ? needsReview(t) : ["possible_latino","language_conflict"].includes(t.status)));
  const count = Object.keys(decisions).length;
  async function scan() {
    if (!root || running) return;
    if (count && !window.confirm("Una nova passada esborrarà les decisions d’aquesta pantalla. Continua?")) return;
    const controller = new AbortController(); abort.current = controller;
    const signal = controller.signal;
    setRunning(true); setEntries([]); setDecisions({}); setShowExport(false); setPlaying(undefined); setPage(0); setScannedRoot(root); setTotal(0); setError("");
    try {
      const {files} = await request<{files:string[]}>("files", {root}, signal);
      setTotal(files.length);
      for (let i=0; i<files.length && !signal.aborted; i+=2) {
        const batch = await Promise.all(files.slice(i,i+2).map(async (file):Promise<Entry> => {
          try { return {...await request<Entry>("inspect", {root,file,assume:assume?"1":"0"}, signal),file}; }
          catch (e) { if (signal.aborted) throw e; return {file,error:String(e)}; }
        }));
        setEntries(previous => [...previous,...batch]);
      }
    } catch (e) { if (!signal.aborted) setError(String(e)); }
    finally { setRunning(false); }
  }
  function record(file: string, t: Track, decision: string) {
    const key = `${file}:${t.index}`;
    setDecisions(old => {
      const result = {...old};
      if (decision) result[key] = {file,stream_index:t.index,observed_code:t.code,decision};
      else delete result[key];
      return result;
    });
  }
  return <Layout><div className="space-y-5 p-4">
    <header><h1 className="text-2xl font-bold">Metadades</h1><p>Audita i revisa la videoteca sense modificar fitxers ni iniciar cap conversió.</p></header>
    <div className="flex flex-wrap items-center gap-2">
      <label htmlFor="metadata-root">Carpeta</label><input id="metadata-root" className="min-w-52 flex-1 border bg-background p-2" value={root} onChange={e=>setRoot(e.target.value)} disabled={running}/>
      {!running && <FolderPicker kind="plex_destination" value={root} choose={setRoot}/>}
      <Button onClick={scan} disabled={!root || running}>Audita</Button>
      {running && <Button variant="outline" onClick={()=>abort.current?.abort()}>Atura</Button>}
    </div>
    <label className="flex gap-2"><input type="checkbox" checked={assume} disabled={running} onChange={e=>setAssume(e.target.checked)}/> Proposa Castellano si el codi és genèric i no hi ha indicis contraris</label>
    <div className="flex flex-wrap items-center gap-3">
      <output aria-live="polite">{entries.length} de {total} inspeccionats · {visible.length} visibles · {count} decisions</output>
      <select aria-label="Filtra resultats" className="border bg-background p-2" value={filter} onChange={e=>{setFilter(e.target.value);setPage(0);}}><option value="review">Amb avisos o canvis</option><option value="conflicts">Conflictes i doblatges</option><option value="all">Tots</option></select>
      <Button variant="outline" disabled={!count} onClick={()=>setShowExport(!showExport)}>Exporta decisions</Button>
    </div>
    {error && <p role="alert" className="text-red-400">{error}</p>}
    {showExport && <div><p>Copia el text per conservar les decisions fora d’aquesta pantalla.</p><textarea aria-label="Decisions en JSON" readOnly className="w-full border bg-background p-2 font-mono" rows={8} onFocus={e=>e.target.select()} value={JSON.stringify({schema:1,root:scannedRoot,decisions:Object.values(decisions)},null,2)}/></div>}
    {visible.slice(page*PAGE,(page+1)*PAGE).map(row=><article key={row.file} className="space-y-3 break-words border border-primary/40 p-3">
      <h2 className="font-bold">{row.file}</h2>
      {row.error ? <p className="text-red-400">{row.error}</p> : <>
        <p>{row.title || "Sense títol intern"} · {row.video?.map(v=>`${v.width}×${v.height} ${v.codec}`).join(" · ") || "Sense vídeo"}</p>
        {row.audio?.filter(t=>filter==="all" || (filter==="review" ? needsReview(t) : ["possible_latino","language_conflict"].includes(t.status))).map(t=>{
          const key=`${row.file}:${t.index}`;
          return <div key={t.index} className="space-y-2 border-t border-primary/20 pt-2">
            <p>Pista {t.number} · <code>{t.code}</code> · {t.codec} · {t.channels} canals</p>
            <p>{t.label || "Sense etiqueta"} → {t.proposed_label || "Pendent de revisió"} · {statuses[t.status] ?? t.status}</p>
            <label className="mr-2">Posició en segons <input id={`start-${key}`} type="number" min="0" max="86400" defaultValue="120" className="w-24 border bg-background p-1"/></label>
            <Button variant="outline" onClick={()=>{const s=document.getElementById(`start-${key}`) as HTMLInputElement; if(!s.reportValidity())return; setPlaying({key,url:`/api/metadata/audition?${new URLSearchParams({root:scannedRoot,file:row.file,track:String(t.number),start:s.value || "0"})}`});}}>Escolta 10 s</Button>
            {playing?.key===key && <audio key={playing.url} controls autoPlay src={playing.url} onError={()=>setError("No s’ha pogut reproduir el fragment. Prova una altra posició.")}/>}
            <label className="ml-2">Decisió <select className="border bg-background p-2" value={decisions[key]?.decision || ""} onChange={e=>record(row.file,t,e.target.value)}>
              <option value="">Sense decisió</option>{t.coded_label && <option value="code">{t.coded_label} (codi)</option>}
              <option value="castellano">Castellano</option><option value="latino">Latino</option><option value="uncertain">No ho tinc clar</option>
            </select></label>
          </div>;
        })}
      </>}
    </article>)}
    {visible.length > PAGE && <nav aria-label="Paginació" className="flex gap-2"><Button variant="outline" disabled={page===0} onClick={()=>setPage(page-1)}>Anterior</Button><span>Pàgina {page+1}</span><Button variant="outline" disabled={(page+1)*PAGE>=visible.length} onClick={()=>setPage(page+1)}>Següent</Button></nav>}
  </div></Layout>;
}
