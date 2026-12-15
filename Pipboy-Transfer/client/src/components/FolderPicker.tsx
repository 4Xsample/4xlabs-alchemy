import { useRef, useState } from "react";
import { FolderOpen } from "lucide-react";

type Listing = { path: string; folders: string[]; files: string[]; parent: string };
export function FolderPicker({ kind, value, choose }: {kind: string; value: string; choose?: (path: string) => void}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [listing, setListing] = useState<Listing>();
  const [error, setError] = useState("");
  const initial = choose ? value : value.slice(0, value.lastIndexOf("/"));
  const request = useRef(0);
  async function load(path: string) {
    const id = ++request.current;
    setListing(undefined); setError("");
    try {
      const res = await fetch(`/api/folders?${new URLSearchParams({ kind, path })}`);
      const data = await res.json();
      if (!res.ok) throw new Error(data.detail || res.statusText);
      if (id === request.current) setListing(data);
    } catch (e) { if (id === request.current) setError(String(e)); }
  }
  return <>
    <button type="button" title={choose ? `Tria carpeta: ${kind}` : value} aria-label={`Obre carpeta ${kind}`} className="p-2 border border-primary/50 hover:bg-primary hover:text-black" onClick={() => { dialog.current?.showModal(); load(initial); }}><FolderOpen size={16}/></button>
    <dialog ref={dialog} className="m-auto p-5 w-[min(94vw,40rem)] bg-black border border-primary text-primary backdrop:bg-black/80">
      <h3 className="font-bold">Carpetes del servidor</h3>
      <div className="break-all select-text my-3">{listing?.path || (error ? initial : '')}</div>
      <div className="flex gap-4"><button type="button" onClick={() => load('')}>Arrels</button>{listing?.path && <button type="button" onClick={() => load(listing.parent)}>↑ Pujar</button>}</div>
      {error && <p role="alert" className="text-red-400">{error}</p>}
      <div className="max-h-[45vh] overflow-auto my-3 border-y border-primary/40">
        {!error && !listing && 'Carregant…'}
        {listing?.folders.map(p => <button type="button" className="block text-left hover:bg-primary/20 p-2 w-full break-all" key={p} onClick={() => load(p)}>▸ {listing.path ? p.split('/').pop() : p}</button>)}
        {listing?.files.map(f => <div key={f} className={'p-2 break-all select-text ' + (listing.path + '/' + f === value ? 'bg-primary text-black' : '')}>{f}</div>)}
        {listing && !listing.files.length && !listing.folders.length && 'Carpeta buida'}
      </div>
      <div className="flex justify-between"><button type="button" onClick={() => dialog.current?.close()}>Tancar</button>{choose && <button type="button" disabled={!listing?.path} className="disabled:opacity-40" onClick={() => {if (listing?.path) choose(listing.path); dialog.current?.close();}}>Acceptar</button>}</div>
    </dialog>
  </>;
}
