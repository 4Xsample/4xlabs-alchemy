import { useEffect, useRef, useState } from 'react';
import type { PlanVideoItem } from '@/lib/api';

let playing: HTMLAudioElement | undefined;
export default function AudioInspector({item}: {item: PlanVideoItem}) {
  const [start, setStart] = useState(0);
  const [message, setMessage] = useState('');
  const ref = useRef<HTMLAudioElement>(null);
  const limit = Math.max(0, Math.floor((item.disc?.duration ?? 86401) - 1));
  const query = new URLSearchParams({key: item.id, start: String(start)});
  useEffect(() => {
    const audio = ref.current;
    return () => { audio?.pause(); audio?.removeAttribute('src'); };
  }, [start, item.id]);
  function seek(t: number) {
    setStart(Math.min(limit, Math.max(0, Math.floor(t))));
    setMessage('');
  }
  async function hint() {
    setMessage('Cercant marques…');
    try {
      const res = await fetch('/api/dialogue?' + query);
      if (!res.ok) throw Error();
      const {times} = await res.json();
      const next = times.find((n: number) => n > start + 2);
      if (next != null) seek(next);
      else setMessage('Sense marques properes. Avança manualment.');
    } catch { setMessage('Marques no disponibles'); }
  }
  function play(index: number) {
    const audio = ref.current!;
    playing?.pause(); playing = audio;
    audio.src = `/api/audition?${query}&track=${index}`;
    setMessage(`Pista ${index} · ${start} s`);
    audio.play().catch(e => { if (e.name !== 'AbortError') setMessage('Fragment no disponible'); });
  }
  const btn = 'border border-primary/40 px-2 py-1 hover:bg-primary hover:text-black cursor-pointer';
  return <section className="space-y-2 text-xs text-primary">
    <div className="flex flex-wrap gap-2 items-center"><b>AUDICIÓ · 10 s</b>
      <button className={btn} onClick={() => seek(start-30)}>−30 s</button>
      <input className="w-20 bg-black border border-primary/40 p-1" aria-label="Inici en segons" type="number" min={0} max={limit} value={start} onChange={e=>seek(Number(e.target.value))}/> s
      <button className={btn} onClick={() => seek(start+30)}>+30 s</button>
      <button className={btn} onClick={hint}>Següent subtítol</button>
      <button className={btn} onClick={()=>{ref.current?.pause(); setMessage('');}}>■ Atura</button>
      <span role="status">{message}</span>
    </div>
    <div className="flex flex-wrap gap-1">{item.tracks.map(t => <button key={t.hb_index} title={t.detail} className={btn} onClick={()=>play(t.hb_index)}>▶ {t.hb_index} {t.name}</button>)}</div>
    <audio ref={ref} preload="none" onEnded={()=>setMessage('')}/>
  </section>;
}
