import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import type { PlanAudioTrack, PlanVideoItem } from '@/lib/api';

const Playback = createContext<{play: (n: number) => void; active: number | null} | null>(null);

type AuditionTrack = Pick<PlanAudioTrack,'hb_index'|'name'|'detail'>;
export function TrackPlay({track, compact = false}: {track: AuditionTrack; compact?: boolean}) {
  const playback = useContext(Playback)!;
  const active = playback.active === track.hb_index;
  return <button type="button" title={track.detail} aria-pressed={active}
    aria-label={`Escolta pista ${track.hb_index} · ${track.name} · ${track.detail}`}
    className={`shrink-0 border border-primary/40 px-2 py-1 cursor-pointer hover:bg-primary hover:text-black ${active ? 'bg-primary text-black' : 'text-primary'}`}
    onClick={()=>playback.play(track.hb_index)}>▶ {track.hb_index}{!compact && ` ${track.name}`}</button>;
}

let playing: HTMLAudioElement | undefined;
export default function AudioInspector({item, children}: {item: PlanVideoItem; children: ReactNode}) {
  return <AuditionPanel id={item.id} params={{key:item.id}} tracks={item.tracks} duration={item.disc?.duration}>{children}</AuditionPanel>;
}

export function AuditionPanel({id, params, tracks, duration, api='/api', children}: {id:string; params:Record<string,string>; tracks:AuditionTrack[]; duration?:number; api?:string; children?:ReactNode}) {
  const [active, setActive] = useState<number | null>(null);
  const [start, setStart] = useState(0);
  const [message, setMessage] = useState('');
  const ref = useRef<HTMLAudioElement>(null);
  const hintId = useRef(0);
  const limit = Math.max(0, Math.floor((duration ?? 86401) - 1));
  const query = new URLSearchParams({...params, start: String(start)});
  useEffect(() => {
    const audio = ref.current;
    return () => { hintId.current++; audio?.pause(); audio?.removeAttribute('src'); };
  }, [start, id]);
  function seek(t: number) {
    hintId.current++;
    setStart(Math.min(limit, Math.max(0, Math.floor(t))));
    setMessage('');
  }
  async function hint() {
    const request = ++hintId.current;
    setMessage('Cercant subtítols…');
    try {
      const res = await fetch(`${api}/dialogue?${query}`);
      if (!res.ok) throw Error();
      const {times} = await res.json();
      if (request!==hintId.current) return;
      const next = times.find((n: number) => n > start + 2);
      if (next != null) seek(next);
      else setMessage('Sense marques properes. Avança manualment.');
    } catch { if(request===hintId.current)setMessage('Marques no disponibles'); }
  }
  function play(index: number) {
    const audio = ref.current!;
    playing?.pause(); playing = audio;
    audio.src = `${api}/audition?${query}&track=${index}`;
    setActive(index);
    setMessage(`Pista ${index} · ${start} s`);
    audio.play().catch(e => { if (e.name !== 'AbortError') { setActive(null); setMessage('Fragment no disponible'); } });
  }
  const btn = 'border border-primary/40 px-2 py-1 hover:bg-primary hover:text-black cursor-pointer';
  return <Playback.Provider value={{play, active}}>
  <section className="space-y-2 text-xs text-primary">
    <div className="flex flex-wrap gap-2 items-center"><b>AUDICIÓ · 10 s</b>
      <button className={btn} onClick={() => seek(start-30)}>−30 s</button>
      <input className="w-20 bg-black border border-primary/40 p-1" aria-label="Inici en segons" type="number" min={0} max={limit} value={start} onChange={e=>seek(Number(e.target.value))}/> s
      <button className={btn} onClick={() => seek(start+30)}>+30 s</button>
      <button className={btn} onClick={hint}>Següent subtítol</button>
      <button className={btn} onClick={()=>{ref.current?.pause(); setMessage('');}}>■ Atura</button>
      <span role="status">{message}</span>
    </div>
    <div className="flex flex-wrap gap-1">{tracks.map(t => <TrackPlay key={t.hb_index} track={t}/>)}</div>
    <audio ref={ref} preload="none" controls className="w-full max-w-sm" onPause={e=>{if(e.currentTarget.paused){setActive(null);setMessage('');}}}/>
  </section>
  {children}
  </Playback.Provider>;
}
