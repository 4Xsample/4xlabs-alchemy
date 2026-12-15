import { useEffect, useMemo, useState } from "react";
import { Link, useLocation } from "wouter";
import {
  ArrowLeft,
  Play,
  GripVertical,
  ArrowUp,
  ArrowDown,
  Plus,
  X,
  CopyCheck,
  RefreshCw,
} from "lucide-react";
import Layout from "@/components/Layout";
import { Button } from "@/components/ui/button";
import {
  ExecutionPlan,
  fetchExecutionPlan,
  formatBackendCategory,
  PlanAudioTrack,
  PlanVideoItem,
  startPipeline,
} from "@/lib/api";

import { seasonKey, preview, type Change } from "@/lib/seriesAudio";
import AudioInspector, { TrackPlay } from '@/components/AudioInspector';

export default function PlanPage() {
  const [editions, setEditions] = useState<Record<string,string>>({});
  const [openDiscs, setOpenDiscs] = useState<Record<string,boolean>>({});
  const [showShort, setShowShort] = useState<Record<string,boolean>>({});
  const [onlyReview, setOnlyReview] = useState(false); // Només filtra la vista; no modifica la cua.
  type Decision = { fingerprint: string; accepted?: string; mismatch?: string; omitDisc?: boolean };
  const [decisions, setDecisions] = useState<Record<string, Decision>>({});
  const [storageError, setStorageError] = useState(false);
  const [, setLocation] = useLocation();
  const [plan, setPlan] = useState<ExecutionPlan | null>(null);
  const [loading, setLoading] = useState(true);
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string>("");

  // Per-item selected track hb_index array in output order
  const [selectedMap, setSelectedMap] = useState<Record<string, number[]>>({});
  const [audioLabels, setAudioLabels] = useState<Record<string, Record<number, string>>>({});
  // Expanded [+] drawer state per item
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>({});
  // Optional skipped items
  const [excludedIds, setExcludedIds] = useState<Record<string, boolean>>({});
  // Drag-and-drop context inside an item's track drawer
  const [dragState, setDragState] = useState<{ itemId: string; fromIdx: number } | null>(null);
  const [dragOverKey, setDragOverKey] = useState<string | null>(null);

  const [last, setLast] = useState<{id: string; change: Change} | null>(null);
  const [batch, setBatch] = useState<({id: string; prior: typeof decisions} & ReturnType<typeof preview>) | null>(null);
  const resetBatch = () => { setLast(null); setBatch(null); };
  const [overwrite, setOverwrite] = useState(false);
  useEffect(() => { setOverwrite(false); }, [excludedIds, selectedMap]);
  const loadPlan = async () => {
    resetBatch();
    setOverwrite(false);
    setLoading(true);
    setError("");
    try {
      const data = await fetchExecutionPlan();
      setPlan(data);
      const restored: typeof decisions = {};
      const names: typeof audioLabels = {};
      const initialSelected: Record<string, number[]> = {};
      const skipped: Record<string,boolean> = {}, labels: Record<string,string> = {};
      for (const item of data.video_items) {
        initialSelected[item.id] = [...item.selected_tracks];
        skipped[item.id] = !!item.disc;
        try {
          const decision = JSON.parse(localStorage.getItem('alchemy:review:' + item.id) || 'null');
          if (decision && decision.fingerprint === item.fingerprint) restored[item.id] = decision;
          const saved = JSON.parse(localStorage.getItem('tm:plan:' + item.id) || 'null');
          if (saved && saved.fingerprint === item.fingerprint && Array.isArray(saved.tracks) &&
              saved.tracks.every((n:number) => item.tracks.some(t=>t.hb_index === n)) &&
              typeof saved.skip === 'boolean' && typeof saved.label === 'string') {
            initialSelected[item.id] = saved.tracks;
            skipped[item.id] = saved.skip;
            labels[item.id] = saved.label;
            for (const track of item.tracks) {
              const name = saved.audioLabels?.[track.hb_index];
              if (typeof name === 'string' && name.trim() && name.length <= 100)
                (names[item.id] ??= {})[track.hb_index] = name;
            }
          }
        } catch { setStorageError(true); }
      }
      setDecisions(restored);
      setOnlyReview(false);
      setAudioLabels(names);
      setEditions(labels);
      setSelectedMap(initialSelected);
      setExcludedIds(skipped);
    } catch (err: any) {
      setError(err?.message || "Failed to build execution plan");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadPlan();
  }, []);

  useEffect(() => {
    if (!plan || loading) return;
    try {
      for (const item of plan.video_items) {
        const tracks = selectedMap[item.id], skip = !!excludedIds[item.id], label = editions[item.id] || '';
        const key = 'tm:plan:' + item.id;
        if (!Object.values(audioLabels[item.id] || {}).some(v=>v.trim()) && skip === !!item.disc && !label && JSON.stringify(tracks) === JSON.stringify(item.selected_tracks)) {
          localStorage.removeItem(key);
        } else {
          localStorage.setItem(key, JSON.stringify({fingerprint:item.fingerprint, tracks, skip, label, audioLabels:audioLabels[item.id]}));
        }
      }
    } catch { setStorageError(true); }
  }, [plan, loading, selectedMap, excludedIds, editions, audioLabels]);

  useEffect(() => {
    if (!plan || loading) return;
    try {
      for (const {id} of plan.video_items) {
        const key = 'alchemy:review:' + id;
        if (decisions[id]) localStorage.setItem(key, JSON.stringify(decisions[id]));
        else localStorage.removeItem(key);
      }
    } catch { setStorageError(true); }
  }, [plan, loading, decisions]);

  const discs = useMemo(() => {
    const groups = new Map<string, PlanVideoItem[]>();
    for (const item of plan?.video_items || []) if (item.disc) {
      const rows = groups.get(item.disc.id) || [];
      rows.push(item);
      groups.set(item.disc.id, rows);
    }
    return Array.from(groups.entries());
  }, [plan]);

  const toggleExpand = (itemId: string) => {
    setExpandedIds((prev) => ({ ...prev, [itemId]: !prev[itemId] }));
  };

  const toggleExclude = (itemId: string) => {
    resetBatch();
    setExcludedIds((prev) => ({ ...prev, [itemId]: !prev[itemId] }));
  };

  const removeTrack = (itemId: string, hbIndex: number) => {
    setBatch(null); setLast({id:itemId, change:{kind:"remove", track:hbIndex}});
    setSelectedMap((prev) => {
      const cur = prev[itemId] || [];
      if (cur.length <= 1) return prev;
      return { ...prev, [itemId]: cur.filter((id) => id !== hbIndex) };
    });
  };

  const addTrack = (itemId: string, hbIndex: number) => {
    setBatch(null); setLast({id:itemId, change:{kind:"add", track:hbIndex}});
    setSelectedMap((prev) => {
      const cur = prev[itemId] || [];
      if (cur.includes(hbIndex)) return prev;
      return { ...prev, [itemId]: [...cur, hbIndex] };
    });
  };

  const moveTrack = (itemId: string, fromIdx: number, toIdx: number) => {
    resetBatch();
    setSelectedMap((prev) => {
      const cur = [...(prev[itemId] || [])];
      if (fromIdx < 0 || toIdx < 0 || fromIdx >= cur.length || toIdx >= cur.length || fromIdx === toIdx) {
        return prev;
      }
      const [moved] = cur.splice(fromIdx, 1);
      cur.splice(toIdx, 0, moved);
      return { ...prev, [itemId]: cur };
    });
  };

  const seasons = useMemo(() => {
    const groups = new Map<string, PlanVideoItem[]>();
    for (const item of plan?.video_items || []) {
      const key = seasonKey(item);
      if (!key || excludedIds[item.id]) continue;
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key)!.push(item);
    }
    return groups;
  }, [plan, excludedIds]);

  const applyBatch = (id: string, result: ReturnType<typeof preview>) => {
    setSelectedMap(prev => ({ ...prev, ...result.after }));
    setBatch({id, prior: decisions, ...result});
    const next = {...decisions};
    for (const peer of plan?.video_items ?? []) {
      if (!result.review.includes(peer.id)) continue;
      next[peer.id] = { fingerprint: peer.fingerprint, mismatch: JSON.stringify([id, result.after, selectedMap[id]]) };
    }
    setDecisions(next);
    setLast(null);
  };

  // Un avís informatiu del perfil no ha de tenyir tota la biblioteca.
  const reviews = useMemo(() => {
    const pending = new Map<string, { reasons: string[]; signature: string }>();
    for (const item of plan?.video_items ?? []) {
      if (excludedIds[item.id]) continue;
      const reasons = item.warnings.filter(w => /^(VO sense confirmar|VO no disponible|Revisa la pista)/.test(w));
      const decision = decisions[item.id];
      if (decision?.mismatch) reasons.push("Pistes diferents o última pista disponible");
      const signature = JSON.stringify([reasons, item.vo_lang, selectedMap[item.id], decision?.mismatch]);
      if (reasons.length && decision?.accepted !== signature) pending.set(item.id, {reasons, signature});
    }
    return pending;
  }, [plan, excludedIds, selectedMap, decisions]);
  const pendingDiscs = new Set(discs.filter(([, rows]) => rows.length > 1 &&
    rows.every(row => excludedIds[row.id]) && !decisions[rows[0].id]?.omitDisc).map(([id]) => id));
  const reviewCount = reviews.size + pendingDiscs.size;
  const filtering = onlyReview && reviewCount > 0;
  useEffect(() => { if (!reviewCount) setOnlyReview(false); }, [reviewCount]);

  const activeVideoCount = useMemo(() => {
    if (!plan) return 0;
    return plan.video_items.filter((item) => !excludedIds[item.id]).length;
  }, [plan, excludedIds]);

  const hasAnyWork = useMemo(() => {
    if (!plan) return false;
    if (activeVideoCount > 0) return true;
    if (plan.music_summary.enabled && plan.music_summary.total_tracks > 0) return true;
    // Selected categories alone do not constitute work (e.g. an omitted disc).
    return plan.transfer_summary.import_only_files > 0 || plan.transfer_summary.send_ready_files > 0;
  }, [plan, activeVideoCount]);

  const handleConfirmStart = async () => {
    if (!plan) return;
    setStarting(true);
    try {
      const excludedList = Object.entries(excludedIds)
        .filter(([, skipped]) => skipped)
        .map(([id]) => id);
      await startPipeline({
        plan_id: plan.plan_id,
        overwrite_ids: overwrite ? plan.video_items.filter(i => i.replacement_target && !excludedIds[i.id]).map(i => i.id) : [],
        pipeline_selection: plan.selection,
        audio_plan: selectedMap,
        audio_labels: Object.fromEntries(Object.entries(selectedMap).map(([id, tracks]) => [id,
          Object.fromEntries(tracks.filter(n => audioLabels[id]?.[n]?.trim()).map(n => [n, audioLabels[id][n].trim()]))
        ])),
        excluded_ids: excludedList,
        disc_editions: Object.fromEntries(plan.video_items.filter(i=>i.disc && !excludedIds[i.id]).map(i=>[i.id, editions[i.id] || ''])),
      });
      setLocation("/process/all/all");
    } catch (err: any) {
      setError(err?.message || "Failed to start pipeline");
    } finally {
      setStarting(false);
    }
  };

  const priorityBanner = (plan?.audio_priority || ["cat", "spa", "vo"])
    .map((p) => p.toUpperCase())
    .join(" → ");

  const voLookupStatus = useMemo(() => {
    if (!plan) return "SCANNING...";
    const parts: string[] = [];
    if (plan.services.radarr.enabled) {
      parts.push(plan.services.radarr.online ? "RADARR: ONLINE" : "RADARR: OFFLINE");
    }
    if (plan.services.sonarr.enabled) {
      parts.push(plan.services.sonarr.online ? "SONARR: ONLINE" : "SONARR: OFFLINE");
    }
    if (parts.length === 0) {
      return "RADARR / SONARR: DESACTIVATS (ACTIVA'LS A SETTINGS PER DETECTAR LA VO)";
    }
    return parts.join(" · ");
  }, [plan]);

  return (
    <Layout>
      <div className="h-full min-h-0 flex flex-col p-4 overflow-hidden">
        <div className="w-full max-w-4xl mx-auto flex-1 min-h-0 overflow-y-auto overflow-x-hidden pr-2 pb-6">
          <div className="bg-[#142414] text-primary px-6 py-7 md:px-8 border-2 border-primary/45 shadow-[0_0_30px_rgba(16,255,16,0.12)] w-full font-mono relative">
            {plan?.plan_id && <div role="status" className="mb-4 border border-primary/40 p-3 text-sm">
              4Xlabs Alchemy · Preparació de la beta tancada. Revisa les pistes i les edicions abans d’iniciar el lot.
              {plan.video_items.some(i => i.replacement_target && !excludedIds[i.id]) && <div className="my-2 border p-2">
                <label><input type="checkbox" checked={overwrite} onChange={e => setOverwrite(e.target.checked)} /> Sobreescriu l’original</label>
                {plan.video_items.filter(i => i.replacement_target && !excludedIds[i.id]).map(i => <div className="break-all" key={i.id}>{i.path} → {i.replacement_target}</div>)}
              </div>}
              La paritat amb HandBrake encara no està validada.
            </div>}
            {/* Header */}
            <div className="text-center border-b border-dashed border-primary/40 pb-4 mb-5">
              <div className="text-xs tracking-[0.25em] text-primary/55 mb-1">
                ============================================
              </div>
              <h1 className="text-3xl md:text-4xl font-display tracking-[0.18em] glow-text uppercase">
                PRE-FLIGHT SEQUENCE
              </h1>
              <div className="text-xs tracking-[0.25em] text-primary/55 mt-1">
                ============================================
              </div>
              <div className="text-[11px] text-primary/70 tracking-wider mt-2 uppercase">
                <span className={voLookupStatus.includes("OFFLINE") ? "review-action" : ""}>{voLookupStatus}</span> · PRIORITAT: {priorityBanner}
              </div>
            </div>

            {loading && (
              <div className="py-14 text-center text-sm uppercase tracking-widest animate-pulse">
                Analitzant contenidors i pistes d'àudio...
              </div>
            )}

            {error && (
              <div className="my-4 border border-red-500/60 bg-red-950/30 p-3 text-xs text-red-400">
                ERROR: {error}
              </div>
            )}

            {!loading && plan && (
              <div className="space-y-2">
                {plan.video_items.length > 0 && <div className="flex flex-wrap gap-3 items-center mb-3 text-xs uppercase tracking-wider">
                  <span>{activeVideoCount - reviews.size} preparats</span>
                  <button type="button" className={`border px-2 py-1 ${reviewCount ? "review-hint cursor-pointer" : "opacity-60"}`}
                    aria-pressed={filtering} disabled={!reviewCount} data-testid="review-filter" onClick={() => setOnlyReview(!filtering)}>
                    {filtering ? "Mostra tots" : "Per revisar"} · {reviewCount}
                  </button>
                  <span className={plan.disc_errors?.length ? "review-action" : ""}>{plan.disc_errors?.length ?? 0} errors de disc</span>
                </div>}
                {/* Column Legend */}
                {plan.video_items.length > 0 && (
                  <div className="flex justify-between text-[11px] uppercase tracking-[0.16em] text-primary/55 pb-2 border-b border-primary/25">
                    <span>[+/-] Títol i Resolució</span>
                    <span>Àudios (en ordre final)</span>
                  </div>
                )}

                {storageError && <p role="alert" className="review-action">No es pot desar la selecció en aquest navegador.</p>}
                {plan.disc_errors?.map(msg => <p role="alert" className="review-action" key={msg}>{msg}</p>)}
                {discs.map(([id, rows]) => {
                  const pending = pendingDiscs.has(id);
                  if (filtering && !pending && !rows.some(row => reviews.has(row.id))) return null;
                  const selected = rows.filter(row => !excludedIds[row.id]);
                  const groups = new Map<string, PlanVideoItem[]>();
                  for (const row of rows) {
                    const d = row.disc!;
                    if (d.duration < 600 && excludedIds[row.id] && !showShort[id]) continue;
                    groups.set(d.group, [...(groups.get(d.group) || []), row]);
                  }
                  return <section key={id} data-review={pending ? "pending" : undefined} className="border-b border-dashed border-primary/30 py-2 text-sm">
                    <button className="w-full text-left cursor-pointer hover:bg-primary/10 py-2" aria-expanded={!!openDiscs[id]} onClick={()=>setOpenDiscs({...openDiscs,[id]:!openDiscs[id]})}>
                      [{openDiscs[id]?'−':'+'}] <b>{rows[0].display_title}</b> · BLU-RAY · {selected.length ? `${selected.length} en cua` : pending ? <span className="review-action">Tria edicions o omet el disc</span> : 'Sense selecció'}
                    </button>
                    {openDiscs[id] && <div className="space-y-2 pl-4">
                      <div className="text-xs opacity-70 break-all">{rows[0].name} · {rows.length} títols</div>
                      <button className="border px-2 text-xs" onClick={()=>setShowShort({...showShort,[id]:!showShort[id]})}>{showShort[id]?'Amaga':'Mostra'} títols de menys de 10 min</button>
                      <button className="ml-2 border px-2 text-xs" onClick={()=>{
                        setExcludedIds({...excludedIds,...Object.fromEntries(rows.map(r=>[r.id,true]))});
                        const first = rows[0];
                        setDecisions({...decisions, [first.id]: {...decisions[first.id], fingerprint:first.fingerprint, omitDisc:true}});
                      }}>Omet disc</button>
                      {Array.from(groups.entries()).map(([group, variants])=>{
                        const d = variants[0].disc!;
                        return <div key={group} className="border-l border-primary/40 pl-3 space-y-1">
                          <b>{new Date(d.duration*1000).toISOString().slice(11,19)} · {d.chapters} capítols</b>
                          {variants.map(row=><div key={row.id} className="flex gap-2 flex-wrap items-center text-xs">
                            <label className="cursor-pointer"><input type="checkbox" disabled={!row.tracks.length} checked={!excludedIds[row.id]} onChange={()=>toggleExclude(row.id)}/> {row.disc!.playlists.map(n=>String(n).padStart(5,'0')).join(' + ')} · {row.source_resolution} {row.disc!.hdr?'HDR':''} · {row.tracks.length} pistes · {Array.from(new Set(row.tracks.map(t=>t.name))).join(' / ')}</label>
                            {!excludedIds[row.id] && <input aria-label={`Edició ${row.disc!.playlist}`} maxLength={80} placeholder="Nom de l’edició" value={editions[row.id] || ''} className="border border-primary/60 bg-black p-1" onChange={e=>setEditions({...editions,[row.id]:e.target.value})}/>}
                          </div>)}
                        </div>;
                      })}
                    </div>}
                  </section>;
                })}
                {plan.video_items.filter(item=>!item.disc || !excludedIds[item.id]).map((item) => {
                  const isOpen = Boolean(expandedIds[item.id]);
                  const isSkipped = Boolean(excludedIds[item.id]);
                  const chosenIndices = selectedMap[item.id] || [];
                  const trackByIdx = new Map(item.tracks.map((t) => [t.hb_index, t]));
                  const chosenTracks = chosenIndices
                    .map((idx) => trackByIdx.get(idx))
                    .filter((t): t is PlanAudioTrack => Boolean(t));
                  const discardedTracks = item.tracks.filter((t) => !chosenIndices.includes(t.hb_index));
                  const group = seasons.get(seasonKey(item) ?? "");
                  const peers = isOpen && !isSkipped ? group?.filter(p => p.id !== item.id) : undefined;
                  const replica = peers?.length ? preview(item, peers, selectedMap) : null;
                  const change = last?.id === item.id ? last.change : null;
                  const delta = change && peers?.length ? preview(item, peers, selectedMap, change) : null;
                  const review = reviews.get(item.id);
                  if (filtering && !review) return null;

                  return (
                    <div
                      key={item.id}
                      data-episode={item.name}
                      data-review={review ? "pending" : undefined}
                      className={`py-2.5 border-b border-dashed border-primary/20 transition-opacity ${
                        isSkipped ? "opacity-45" : ""
                      }`}
                    >
                      {review && <button type="button" className="review-action text-left text-xs cursor-pointer underline underline-offset-2" aria-expanded={isOpen}
                        onClick={() => setExpandedIds(prev => ({...prev, [item.id]:true}))}>
                        Revisar · {review.reasons.join(" · ")}
                      </button>}
                      {/* Summary Row */}
                      <div className="flex items-start gap-2.5 text-sm leading-relaxed">
                        <button
                          type="button"
                          onClick={() => toggleExpand(item.id)}
                          className={`w-6 h-6 shrink-0 mt-0.5 border font-bold text-sm leading-none flex items-center justify-center transition-all cursor-pointer ${
                            isOpen
                              ? "bg-primary text-black border-primary shadow-[0_0_8px_rgba(16,255,16,0.6)]"
                              : "bg-primary/10 text-primary border-primary/55 hover:bg-primary hover:text-black"
                          }`}
                          title={isOpen ? "Tancar pistes" : "Veure i editar pistes d'àudio"}
                        >
                          {isOpen ? "−" : "+"}
                        </button>

                        <div
                          onClick={() => toggleExpand(item.id)}
                          className="flex items-baseline gap-2 min-w-0 cursor-pointer max-w-[58%]"
                        >
                          <span className={`font-bold truncate ${isSkipped ? "line-through" : ""}`} title={item.name}>
                            {item.display_title}{item.disc && ` · ${item.disc.playlist} ${editions[item.id] || ''}`}
                          </span>
                          <span className="text-[11px] px-1.5 py-0.5 border border-primary/45 bg-black/40 text-primary/85 shrink-0">
                            {item.target_resolution}
                          </span>
                          {item.category === "tv-sonarr" && (
                            <span className="text-[10px] text-primary/50 uppercase shrink-0 hidden sm:inline">
                              {group && group.length > 1 && !isSkipped ? `TV · ${group.length} episodis` : "TV"}
                            </span>
                          )}
                        </div>

                        {/* Dashed Leader + Stacked Languages */}
                        <div className="flex-1 flex flex-col gap-0.5 min-w-[140px]">
                          {isSkipped ? (
                            <div className="flex items-baseline gap-2 w-full">
                              <span className="flex-1 border-b border-dashed border-primary/25 -translate-y-1" />
                              <span className="text-xs uppercase text-primary/50">OMÈS</span>
                            </div>
                          ) : chosenTracks.length > 0 ? (
                            chosenTracks.map((track, idx) => (
                              <div
                                key={track.hb_index}
                                className="flex items-baseline gap-2 w-full"
                                style={idx > 0 ? { paddingLeft: idx % 2 === 1 ? "22px" : "10px" } : undefined}
                              >
                                <span className="flex-1 border-b border-dashed border-primary/35 min-w-[16px] -translate-y-1" />
                                <span className="whitespace-nowrap text-right">
                                  {track.name}
                                  {track.is_vo && (
                                    <span className="ml-1.5 text-[10px] px-1 border border-primary bg-primary/15 uppercase">
                                      VO
                                    </span>
                                  )}
                                </span>
                              </div>
                            ))
                          ) : (
                            <div className="flex items-baseline gap-2 w-full">
                              <span className="flex-1 border-b border-dashed border-primary/35 -translate-y-1" />
                              <span className="text-xs text-primary/60">Preset per defecte</span>
                            </div>
                          )}
                        </div>
                      </div>

                      {/* Warnings */}
                      {!isSkipped &&
                        item.warnings.filter(w => !review?.reasons.includes(w)).map((warn, wIdx) => (
                          <div key={wIdx} className="ml-8 mt-1 text-[11px] text-primary/70">
                            ℹ {warn}
                          </div>
                        ))}

                      {/* Expandable Audio Track Drawer */}
                      {isOpen && (
                        <div className="ml-8 mt-3 p-3.5 bg-black/55 border border-primary/35 space-y-3">
                          <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] uppercase tracking-wider text-primary/65">
                            <span>
                              Pistes seleccionades — arrossega per reordenar ({chosenTracks.length})
                            </span>
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() => toggleExclude(item.id)}
                                className="border border-primary/35 px-2 py-0.5 text-[10px] text-primary/75 hover:bg-primary/20 cursor-pointer"
                              >
                                {isSkipped ? "Incloure a la passada" : "Ometre títol"}
                              </button>
                            </div>
                          </div>

                          {review && <button type="button" className="review-action border border-current px-2 py-1 text-xs cursor-pointer" onClick={() => {
                            setDecisions(prev => ({...prev, [item.id]: {...prev[item.id], fingerprint:item.fingerprint, accepted:review.signature}}));
                          }}>{chosenIndices.join() === item.selected_tracks.join() ? "Mantenir la selecció actual" : "Confirmar les pistes triades"}</button>}
                          {replica && <div className="flex flex-wrap items-center gap-2 text-xs">
                            {delta && change && delta.count > 0 && <button type="button" className="bg-[var(--attention)] text-black px-2 py-1 font-bold cursor-pointer"
                              onClick={() => applyBatch(item.id, delta)}>
                              {change.kind === "add" ? "Afegir" : "Treure"} pista {change.track} · {delta.count} {delta.count === 1 ? "altre episodi" : "altres episodis"}
                            </button>}
                            {replica.count > 0 && <button type="button" className="review-hint flex items-center gap-1 border border-current px-2 py-1 hover:underline cursor-pointer"
                              title="Substitueix les pistes i l’ordre. Conserva els noms de cada episodi."
                              onClick={() => applyBatch(item.id, replica)}>
                              <CopyCheck className="w-3 h-3" /> Replicar selecció i ordre · {replica.count}
                            </button>}
                            {batch?.id === item.id ? <div role="status" className="flex flex-wrap items-center gap-2">
                              Aplicat: {batch.count} · Per revisar: {batch.review.length}
                              <button type="button" className="underline cursor-pointer" onClick={() => {
                                setSelectedMap(prev => ({...prev, ...batch.before}));
                                setDecisions(batch.prior);
                                resetBatch();
                              }}>Desfer</button>
                            </div> : <>
                              {!replica.count && !delta?.count && !replica.review.length && <span>La temporada ja té la mateixa selecció</span>}
                              {!!(delta ?? replica).review.length && <span className="text-amber-400">Per revisar: {(delta ?? replica).review.length} · sense canvis</span>}
                            </>}
                          </div>}
                          <AudioInspector item={item}>
                          {/* Active / Draggable Tracks */}
                          <div className="space-y-1.5">
                            {chosenTracks.map((track, idx) => {
                              const rowKey = `${item.id}:${track.hb_index}`;
                              const isDragging =
                                dragState?.itemId === item.id && dragState.fromIdx === idx;
                              const isDragOver = dragOverKey === rowKey;

                              return (
                                <div
                                  key={track.hb_index}
                                  draggable
                                  onDragStart={(e) => {
                                    setDragState({ itemId: item.id, fromIdx: idx });
                                    e.dataTransfer.effectAllowed = "move";
                                  }}
                                  onDragEnd={() => {
                                    setDragState(null);
                                    setDragOverKey(null);
                                  }}
                                  onDragOver={(e) => {
                                    if (dragState && dragState.itemId === item.id) {
                                      e.preventDefault();
                                      setDragOverKey(rowKey);
                                    }
                                  }}
                                  onDragLeave={() => {
                                    if (dragOverKey === rowKey) setDragOverKey(null);
                                  }}
                                  onDrop={(e) => {
                                    e.preventDefault();
                                    setDragOverKey(null);
                                    if (!dragState || dragState.itemId !== item.id) return;
                                    moveTrack(item.id, dragState.fromIdx, idx);
                                    setDragState(null);
                                  }}
                                  className={`flex flex-wrap items-center gap-2 px-2.5 py-1.5 border text-xs cursor-grab active:cursor-grabbing transition-all ${
                                    isDragging
                                      ? "opacity-40 border-dashed border-primary"
                                      : isDragOver
                                        ? "border-primary bg-primary/20 shadow-[0_0_10px_rgba(16,255,16,0.35)]"
                                        : "border-primary/40 bg-primary/10"
                                  }`}
                                >
                                  <GripVertical className="w-3.5 h-3.5 text-primary/55 shrink-0" />
                                  <span className="bg-primary text-black font-bold text-[10px] px-1.5 shrink-0">
                                    Sortida {idx + 1}
                                  </span>
                                  <TrackPlay track={track} compact/>
                                  <label className="flex items-center gap-2 min-w-0 basis-full sm:basis-auto sm:flex-1 order-last sm:order-none">
                                    Nom MP4
                                    <input type="text" maxLength={100} aria-label={`Nom MP4 pista ${track.hb_index}`}
                                      className="min-w-0 flex-1 border border-primary/50 px-2 py-1 bg-black normal-case"
                                      placeholder="Ex. VO + comentaris" autoComplete="off"
                                      value={audioLabels[item.id]?.[track.hb_index] ?? ''}
                                      onChange={e => {
                                        const value = e.currentTarget.value;
                                        setAudioLabels(old => ({...old, [item.id]: {...old[item.id], [track.hb_index]: value}}));
                                      }} />
                                  </label>
                                  <span className="font-bold">
                                    {track.name}
                                    {track.is_vo && (
                                      <span className="ml-1.5 text-[10px] px-1 border border-primary bg-primary/15 uppercase font-normal">
                                        VO
                                      </span>
                                    )}
                                  </span>
                                  <span className="text-[11px] text-primary/60 ml-auto truncate">
                                    {track.detail}
                                  </span>
                                  <div className="flex items-center gap-1 shrink-0">
                                    <button
                                      type="button"
                                      disabled={idx === 0}
                                      onClick={() => moveTrack(item.id, idx, idx - 1)}
                                      className="p-0.5 border border-primary/30 hover:bg-primary hover:text-black disabled:opacity-25 cursor-pointer"
                                      title="Pujar"
                                    >
                                      <ArrowUp className="w-3 h-3" />
                                    </button>
                                    <button
                                      type="button"
                                      disabled={idx === chosenTracks.length - 1}
                                      onClick={() => moveTrack(item.id, idx, idx + 1)}
                                      className="p-0.5 border border-primary/30 hover:bg-primary hover:text-black disabled:opacity-25 cursor-pointer"
                                      title="Baixar"
                                    >
                                      <ArrowDown className="w-3 h-3" />
                                    </button>
                                    <button
                                      type="button"
                                      disabled={chosenTracks.length <= 1}
                                      aria-label={`Treure pista ${track.hb_index}`}
                                      onClick={() => removeTrack(item.id, track.hb_index)}
                                      className="p-0.5 border border-primary/35 hover:bg-red-500 hover:border-red-500 hover:text-white disabled:opacity-25 cursor-pointer"
                                      title={
                                        chosenTracks.length <= 1
                                          ? "Cal conservar com a mínim 1 pista"
                                          : "Treure pista"
                                      }
                                    >
                                      <X className="w-3 h-3" />
                                    </button>
                                  </div>
                                </div>
                              );
                            })}
                          </div>

                          {/* Available / Discarded Pool */}
                          {discardedTracks.length > 0 && (
                            <div className="pt-2 border-t border-dashed border-primary/25 space-y-1.5">
                              <div className="text-[10px] uppercase tracking-wider text-primary/55">
                                Altres pistes disponibles a l'arxiu ({discardedTracks.length})
                              </div>
                              {discardedTracks.map((track) => (
                                <div
                                  key={track.hb_index}
                                  className="flex items-center gap-2 px-2.5 py-1 border border-primary/20 text-xs text-primary/60"
                                >
                                  <TrackPlay track={track} compact/>
                                  <span>
                                    {track.name}
                                    {track.is_vo && (
                                      <span className="ml-1.5 text-[10px] px-1 border border-primary/60 uppercase">
                                        VO
                                      </span>
                                    )}
                                  </span>
                                  <span className="text-[11px] text-primary/45 ml-auto truncate">
                                    {track.detail}
                                  </span>
                                  <button
                                    type="button"
                                    aria-label={`Afegir pista ${track.hb_index}`}
                                    onClick={() => addTrack(item.id, track.hb_index)}
                                    className="flex items-center gap-1 border border-primary/45 px-2 py-0.5 text-[11px] text-primary hover:bg-primary hover:text-black transition-colors cursor-pointer shrink-0"
                                  >
                                    <Plus className="w-3 h-3" /> Afegir
                                  </button>
                                </div>
                              ))}
                            </div>
                          )}

                          </AudioInspector>
                          <div className="text-[10px] text-primary/45 flex justify-between pt-1">
                            <span>Arxiu: {item.name}</span>
                            <span>
                              Origen: {item.origin.toUpperCase()}
                              {item.source_resolution ? ` (${item.source_resolution})` : ""}
                              {item.vo_source ? ` · VO via ${item.vo_source.toUpperCase()}` : ""}
                            </span>
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })}

                {/* Music Summary Row */}
                {plan.music_summary.enabled && plan.music_summary.total_tracks > 0 && (
                  <div className="py-3 border-b border-dashed border-primary/25 flex items-baseline gap-3 text-sm">
                    <span className="font-bold">MÚSICA (Lidarr)</span>
                    <span className="text-[11px] px-1.5 py-0.5 border border-primary/45 bg-black/40">
                      {plan.music_summary.target_format} {plan.music_summary.target_bitrate}
                    </span>
                    <span className="flex-1 border-b border-dashed border-primary/35 -translate-y-1" />
                    <span>
                      {plan.music_summary.total_tracks} pistes ({plan.music_summary.lossless_to_convert} lossless)
                    </span>
                  </div>
                )}

                {/* Transfer-only Summary Rows */}
                {plan.transfer_summary.import_only_files > 0 && (
                  <div className="py-2.5 border-b border-dashed border-primary/25 flex items-baseline gap-3 text-sm">
                    <span className="font-bold">IMPORTACIÓ (Sense conversió)</span>
                    <span className="flex-1 border-b border-dashed border-primary/35 -translate-y-1" />
                    <span>{plan.transfer_summary.import_only_files} arxius</span>
                  </div>
                )}
                {plan.transfer_summary.send_ready_files > 0 && (
                  <div className="py-2.5 border-b border-dashed border-primary/25 flex items-baseline gap-3 text-sm">
                    <span className="font-bold">ENVIAMENT A PLEX</span>
                    <span className="flex-1 border-b border-dashed border-primary/35 -translate-y-1" />
                    <span>{plan.transfer_summary.send_ready_files} arxius preparats</span>
                  </div>
                )}

                {/* Empty Queue Notice */}
                {plan.video_items.length === 0 &&
                  plan.music_summary.total_tracks === 0 &&
                  plan.transfer_summary.import_only_files === 0 &&
                  plan.transfer_summary.send_ready_files === 0 && (
                    <div className="py-10 text-center text-sm text-primary/60">
                      No s'han detectat arxius pendents per a les fases seleccionades:
                      {" "}
                      {Object.entries(plan.selection)
                        .filter(([, s]) => s.importar || s.convertir || s.enviar)
                        .map(([c]) => formatBackendCategory(c as any))
                        .join(", ") || "CAP"}
                    </div>
                  )}

                {/* Footer Summary & Actions */}
                <div className="pt-5 mt-4 border-t border-dashed border-primary/45 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                  <div className="text-xs text-primary/75 space-y-1">
                    <div>
                      VÍDEOS A CONVERTIR: <strong className="text-primary">{activeVideoCount}</strong>
                      {plan.video_items.length > activeVideoCount &&
                        ` (${plan.video_items.length - activeVideoCount} omesos)`}
                      {plan.music_summary.enabled && plan.music_summary.total_tracks > 0 &&
                        ` · MÚSICA: ${plan.music_summary.total_tracks}`}
                    </div>
                    <div className="text-[11px] text-primary/50">
                      Contenidor MP4 (H.264 + AAC 160k) · Fes clic a [+] per ajustar o reordenar pistes
                    </div>
                  </div>

                  <div className="flex items-center gap-3 self-end sm:self-auto">
                    <Link href="/">
                      <Button
                        type="button"
                        variant="outline"
                        className="border-primary/60 text-primary hover:bg-primary hover:text-black uppercase tracking-widest font-bold rounded-none"
                      >
                        <ArrowLeft className="w-4 h-4 mr-1.5" /> Back
                      </Button>
                    </Link>
                    <Button
                      type="button"
                      variant="outline"
                      onClick={() => void loadPlan()}
                      disabled={loading || starting}
                      className="border-primary/40 text-primary hover:bg-primary hover:text-black rounded-none px-3"
                      title="Tornar a escanejar"
                    >
                      <RefreshCw className="w-4 h-4" />
                    </Button>
                    <Button
                      type="button"
                      disabled={loading || starting || !hasAnyWork}
                      onClick={handleConfirmStart}
                      className="bg-primary text-black hover:bg-primary/85 font-bold uppercase tracking-widest px-6 rounded-none shadow-[0_0_18px_rgba(16,255,16,0.28)]"
                    >
                      <Play className="w-4 h-4 mr-2 fill-current" />
                      {starting ? "Starting..." : "Initialize Operation"}
                    </Button>
                  </div>
                </div>
              </div>
            )}

            <div className="absolute -bottom-2 left-0 right-0 h-4 bg-[repeating-linear-gradient(45deg,transparent,transparent_5px,#142414_5px,#142414_10px)]" />
          </div>
        </div>
      </div>
    </Layout>
  );
}
