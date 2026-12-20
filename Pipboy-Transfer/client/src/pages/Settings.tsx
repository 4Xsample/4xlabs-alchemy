import { useEffect, useState, useRef } from "react";
import { Link } from "wouter";
import { FolderPicker } from "@/components/FolderPicker";
import { ArrowLeft, Save, ChevronLeft, ChevronRight, RotateCcw } from "lucide-react";
import Layout from "@/components/Layout";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import {
  ArrTestResult,
  getConfig,
  QBittorrentTestResult,
  saveConfig,
  testArrService,
  testQBittorrent,
} from "@/lib/api";

const PRIORITY_LABELS: Record<string, string> = {
  cat: "Català (CAT)",
  spa: "Castellà (SPA)",
  vo: "Versió Original (VO)",
  eng: "Anglès (ENG)",
};

export default function SettingsPage() {
  const [boot, setBoot] = useState<{available:boolean; enabled?:boolean; linger?:boolean}>();
  const [bootBusy, setBootBusy] = useState(false);
  const [bootError, setBootError] = useState("");
  const updateBoot = async (enabled?: boolean) => {
    setBootBusy(true); setBootError("");
    try {
      const res = await fetch("/api/autostart", enabled === undefined ? {} : {
        method:"PUT", headers:{"Content-Type":"application/json"}, body:JSON.stringify({enabled})
      });
      const state = await res.json();
      if (!res.ok) throw new Error(state.detail || res.statusText);
      setBoot(state);
    } catch (e) { setBootError(String(e)); }
    finally { setBootBusy(false); }
  };
  useEffect(() => { void updateBoot(); }, []);
  const [diagnostics, setDiagnostics] = useState({level:"DEBUG",days:14});
  const [staging, setStaging] = useState(true);
  const [stagingLimit,setStagingLimit] = useState("200");
  const [limits, setLimits] = useState({video:1, audio:1, serial:true});
  const [profiles, setProfiles] = useState<{preset_movies: string; preset_series: string}>();
  const [saved, setSaved] = useState({radarr:false,sonarr:false,qbittorrent:false});
  const [external, setExternal] = useState(true);
  const [form, setForm] = useState({
    torrent_base: "",
    tmp_staging: "",
    plex_destination: "",
    enabled: false,
    host: "",
    port: "8080",
    url: "",
    username: "",
    password: "",
    api_key: "",
    api_key_header: "X-API-Key",
    processed_category: "",
    modify_torrent_category: false,
    radarr_enabled: false,
    radarr_url: "http://localhost:7878",
    radarr_api_key: "",
    sonarr_enabled: false,
    sonarr_url: "http://localhost:8989",
    sonarr_api_key: "",
  });
  const [audioPriority, setAudioPriority] = useState<string[]>(["cat", "spa", "vo"]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [saveSuccess, setSaveSuccess] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<QBittorrentTestResult | null>(null);
  const categoryRequest = useRef(0);
  const [sources, setSources] = useState<Record<string, string>>({});
  const [availableCategories, setAvailableCategories] = useState<string[]>([]);
  const [testingRadarr, setTestingRadarr] = useState(false);
  const [radarrResult, setRadarrResult] = useState<ArrTestResult | null>(null);
  const [testingSonarr, setTestingSonarr] = useState(false);
  const [sonarrResult, setSonarrResult] = useState<ArrTestResult | null>(null);

  useEffect(() => {
    let cancelled = false;
    getConfig()
      .then((config) => {
        if (cancelled) return;
        if (config.diagnostics) setDiagnostics(config.diagnostics);
        if (config.concurrency) setLimits(config.concurrency);
        setStagingLimit(String(config.staging_limit_gib ?? 200));
        setStaging(config.local_staging !== false);
        setProfiles(config.video);
        setExternal(config.external_credentials === true);
        setSaved({radarr:!!config.radarr?.credential_configured,sonarr:!!config.sonarr?.credential_configured,qbittorrent:!!config.qbittorrent.credential_configured});
        setSources(config.qbittorrent.categories);
        if (config.qbittorrent.credential_configured || config.external_credentials) {
          const request = ++categoryRequest.current;
          testQBittorrent({}).then(result => {
            if (cancelled || request !== categoryRequest.current) return;
            setAvailableCategories(result.categories || []);
            setTestResult(result);
          }).catch(() => {
            if (!cancelled && request === categoryRequest.current)
              setTestResult({success:false,url:"",error:"No s’han pogut llegir les categories"});
          });
        }
        setForm({
          torrent_base: config.paths.torrent_base,
          tmp_staging: config.paths.tmp_staging,
          plex_destination: config.paths.plex_destination,
          enabled: config.qbittorrent.enabled,
          host: config.qbittorrent.host,
          port: String(config.qbittorrent.port || 8080),
          url: config.qbittorrent.url,
          username: config.qbittorrent.username,
          password: config.qbittorrent.password || "",
          api_key: config.qbittorrent.api_key || "",
          api_key_header: config.qbittorrent.api_key_header || "X-API-Key",
          processed_category: config.qbittorrent.processed_category,
          modify_torrent_category: config.qbittorrent.modify_torrent_category,
          radarr_enabled: Boolean(config.radarr?.enabled),
          radarr_url: config.radarr?.url || "http://localhost:7878",
          radarr_api_key: config.radarr?.api_key || "",
          sonarr_enabled: Boolean(config.sonarr?.enabled),
          sonarr_url: config.sonarr?.url || "http://localhost:8989",
          sonarr_api_key: config.sonarr?.api_key || "",
        });
        if (Array.isArray(config.audio_priority) && config.audio_priority.length > 0) {
          setAudioPriority(config.audio_priority);
        }
      })
      .catch(() => { if (!cancelled) setSaveError("No es pot carregar la configuració"); })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const updateField = (key: keyof typeof form, value: string | boolean) => {
    if (["host", "port", "url", "username", "password", "api_key", "api_key_header"].includes(String(key))) { categoryRequest.current++; setAvailableCategories([]); }
    setSaveSuccess(false);
    if (key.startsWith("radarr_")) setRadarrResult(null);
    else if (key.startsWith("sonarr_")) setSonarrResult(null);
    else setTestResult(null);
    setForm((prev) => {
      const next = { ...prev, [key]: value };
      if (key === "radarr_api_key" && typeof value === "string" && value.trim() && !prev.radarr_api_key.trim()) {
        next.radarr_enabled = true;
      }
      if (key === "sonarr_api_key" && typeof value === "string" && value.trim() && !prev.sonarr_api_key.trim()) {
        next.sonarr_enabled = true;
      }
      return next;
    });
  };

  const movePriority = (index: number, delta: number) => {
    const nextIdx = index + delta;
    if (nextIdx < 0 || nextIdx >= audioPriority.length) return;
    setSaveSuccess(false);
    setAudioPriority((prev) => {
      const copy = [...prev];
      const [item] = copy.splice(index, 1);
      copy.splice(nextIdx, 0, item);
      return copy;
    });
  };

  const torrentUrl = () => {
    const host = form.host.trim();
    if (!host) return form.url;
    const url = new URL(host.includes("://") ? host : `http://${host}`);
    if (url.username || url.password || url.search || url.hash) throw new Error("URL no admesa");
    if (!url.port) url.port = form.port || "8080";
    return url.href.replace(/\/$/, "");
  };
  const [saveError, setSaveError] = useState("");
  const handleSave = async () => {
    setSaveError("");
    setSaving(true);
    setSaveSuccess(false);
    try {
      await saveConfig({
        diagnostics,
        local_staging: staging,
        concurrency: limits,
        staging_limit_gib: Number(stagingLimit),
        ...(profiles && { video: profiles }),
        paths: {
          torrent_base: form.torrent_base,
          ...(staging && {tmp_staging: form.tmp_staging}),
          plex_destination: form.plex_destination,
        },
        qbittorrent: {
          enabled: form.enabled,
          host: form.host,
          port: Number(form.port || 8080),
          url: torrentUrl(),
          username: form.username,
          password: form.password,
          api_key: form.api_key,
          api_key_header: form.api_key_header,
          categories: sources,
          processed_category: form.processed_category,
          modify_torrent_category: form.modify_torrent_category,
        } as any,
        radarr: {
          enabled: form.radarr_enabled,
          url: form.radarr_url,
          api_key: form.radarr_api_key,
        },
        sonarr: {
          enabled: form.sonarr_enabled,
          url: form.sonarr_url,
          api_key: form.sonarr_api_key,
        },
        audio_priority: audioPriority,
      });
      setForm(prev => ({...prev, password:"", api_key:"", radarr_api_key:"", sonarr_api_key:""}));
      const config = await getConfig();
      setSaved({radarr:!!config.radarr?.credential_configured,sonarr:!!config.sonarr?.credential_configured,qbittorrent:!!config.qbittorrent.credential_configured});
      setSaveSuccess(true);
    } catch (e) { setSaveError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleTest = async () => {
    const request = ++categoryRequest.current;
    setTesting(true);
    try {
      const result = await testQBittorrent({
        enabled: form.enabled,
        host: form.host,
        port: Number(form.port || 8080),
        url: torrentUrl(),
        username: form.username,
        password: form.password,
        api_key: form.api_key,
        api_key_header: form.api_key_header,
        processed_category: form.processed_category,
        modify_torrent_category: form.modify_torrent_category,
      });
      if (request !== categoryRequest.current) return;
      setTestResult(result);
      setAvailableCategories(result.categories || []);
    } catch (e) {
      if (request !== categoryRequest.current) return;
      setAvailableCategories([]);
      setTestResult({success:false,url:"",error:String(e)});
    } finally {
      setTesting(false);
    }
  };

  const handleTestRadarr = async () => {
    setTestingRadarr(true);
    try {
      const result = await testArrService({
        service: "radarr",
        url: form.radarr_url,
        api_key: form.radarr_api_key,
      });
      setRadarrResult(result);
    } catch (e) {
      setRadarrResult({success:false,service:"radarr",url:"",error:String(e)});
    } finally {
      setTestingRadarr(false);
    }
  };

  const handleTestSonarr = async () => {
    setTestingSonarr(true);
    try {
      const result = await testArrService({
        service: "sonarr",
        url: form.sonarr_url,
        api_key: form.sonarr_api_key,
      });
      setSonarrResult(result);
    } catch (e) {
      setSonarrResult({success:false,service:"sonarr",url:"",error:String(e)});
    } finally {
      setTestingSonarr(false);
    }
  };

  return (
    <Layout>
      <div className="h-full min-h-0 max-w-3xl mx-auto overflow-y-auto overflow-x-hidden pr-2">
        <div className="flex items-center gap-4 mb-8 pb-4 border-b border-primary/30">
          <Link href="/">
            <button className="hover:bg-primary/20 p-2 rounded-full transition-colors">
              <ArrowLeft className="w-6 h-6" />
            </button>
          </Link>
          <h1 className="text-3xl font-display tracking-widest glow-text uppercase">
            SYSTEM CONFIGURATION
          </h1>
        </div>

        <div className="space-y-8 font-mono pb-6">
          <div className="space-y-4">
            <h2 className="text-xl font-bold border-l-4 border-primary pl-3 uppercase">File Directories</h2>
            <div className="grid gap-4 bg-primary/5 p-6 border border-primary/20">
              <div className="grid gap-2">
                <Label htmlFor="source" className="uppercase text-xs tracking-widest">Origen · Arrel de les categories</Label>
                <div className="flex gap-2">
                  <Input id="source" value={form.torrent_base} onChange={(e) => updateField("torrent_base", e.target.value)} disabled={loading || saving} className="bg-black/50 border-primary/50 text-primary font-mono" />
                  <FolderPicker kind="torrent_base" value={form.torrent_base} choose={p => updateField("torrent_base", p)} />
                </div>
              </div>
              
              <fieldset className="grid gap-2 border border-primary/40 p-3">
                <legend>Flux de treball</legend>
                <label className="flex gap-3 items-center">
                  <input id="local-staging" type="checkbox" checked={staging} disabled={loading || saving}
                    onChange={e => { setStaging(e.target.checked); setSaveSuccess(false); }} />
                  Servidor / NAS · Treballa amb còpies locals
                </label>
                <p className="text-xs">{staging
                  ? "Importa a mesura que hi ha espai mentre converteix i envia els resultats verificats. Si falla el destí, repeteix només Enviar."
                  : "Directe · Llegeix l’origen i publica al destí després de verificar. No crea una còpia local de l’entrada."}</p>
                <Label htmlFor="staging-limit" className="uppercase text-xs tracking-widest">Límit de temporals (GiB)</Label>
                <Input id="staging-limit" type="number" min="1" max="16384" step="1" required value={stagingLimit} disabled={loading || saving} onChange={e=>{setStagingLimit(e.target.value);setSaveSuccess(false);}} />
                <p className="text-xs opacity-70">Compta el treball existent i reserva espai abans de començar. Només neteja fitxers amb lliurament confirmat.</p>
              </fieldset>
              {staging && <div className="grid gap-2">
                <Label htmlFor="temp" className="uppercase text-xs tracking-widest">Temporals · Treball i còpies processades</Label>
                <div className="flex gap-2">
                  <Input id="temp" value={form.tmp_staging} onChange={(e) => updateField("tmp_staging", e.target.value)} disabled={loading || saving} className="bg-black/50 border-primary/50 text-primary font-mono" />
                  <FolderPicker kind="tmp_staging" value={form.tmp_staging} choose={p => updateField("tmp_staging", p)} />
                </div>
              </div>}

              <fieldset className="grid gap-3 border border-primary/40 p-3">
                <legend>Diagnòstic per lot</legend>
                <div className="grid grid-cols-2 gap-3">
                  <label>Nivell
                    <select id="log-level" className="block w-full bg-black p-2 border border-primary/50" value={diagnostics.level} disabled={loading || saving} onChange={e=>{setDiagnostics({...diagnostics,level:e.target.value});setSaveSuccess(false);}}>
                      {["ERROR","WARN","INFO","DEBUG","TRACE"].map(level=><option key={level}>{level}</option>)}
                    </select>
                  </label>
                  <label>Dies de conservació
                    <Input id="log-days" type="number" min={1} max={90} disabled={loading || saving} value={diagnostics.days || ""} onChange={e=>{setDiagnostics({...diagnostics,days:Number(e.target.value)});setSaveSuccess(false);}} />
                  </label>
                </div>
                <p className="text-xs">DEBUG registra pistes, mides i verificacions. TRACE inclou ordres i rutes privades. Descarrega el diagnòstic des de l’informe.</p>
              </fieldset>
              <fieldset className="grid gap-3 border border-primary/40 p-3">
                <legend>Servei</legend>
                <label className="flex items-center gap-3">
                  <input id="autostart" type="checkbox" checked={!!boot?.enabled} disabled={bootBusy || !boot?.available}
                    onChange={e => void updateBoot(e.target.checked)} />
                  Arrenca Alchemy automàticament en engegar l’equip
                </label>
                <p role="status" className="text-xs">{bootError || (bootBusy ? "Consultant systemd…" : !boot?.available ? "Cal executar el servei del pilot." : !boot.enabled ? "Desactivat. No atura el servei actual." : boot.linger ? "Activat · No cal iniciar sessió." : "Activat en iniciar sessió. Cal habilitar linger per arrencar abans.")}</p>
                <p className="text-xs">El canvi es desa immediatament. No reprèn lots interromputs.</p>
              </fieldset>
              <fieldset className="grid gap-3 border border-primary/40 p-3">
                <legend>Processos simultanis</legend>
                <label className="flex items-center gap-3">
                  <input id="serial" type="checkbox" checked={limits.serial} disabled={loading || saving}
                    onChange={e => { setLimits({...limits, serial:e.target.checked}); setSaveSuccess(false); }} />
                  Una sola conversió alhora
                </label>
                <div className="grid grid-cols-2 gap-3">
                  {(["video", "audio"] as const).map(kind => <label key={kind} className="flex flex-col gap-1">
                    {kind === "video" ? "Vídeo" : "Àudio"}
                    <select id={`limit-${kind}`} className="bg-black p-2 border border-primary/50 disabled:opacity-40"
                      value={limits[kind]} disabled={loading || saving || limits.serial}
                      onChange={e => { setLimits({...limits,[kind]:Number(e.target.value)}); setSaveSuccess(false); }}>
                      {Array.from({length:16}, (_, i) => <option key={i+1}>{i+1}</option>)}
                    </select>
                  </label>)}
                </div>
                <p className="text-xs">{limits.serial ? "Desmarca la casella per configurar cada tipus." : `Fins a ${limits.video + limits.audio} fitxers alhora en un lot mixt. Les pistes d’un vídeo no consumeixen places d’àudio.`}</p>
              </fieldset>
              {profiles && <fieldset className="grid gap-2 border border-primary/40 p-3">
                <legend>Perfils HandBrake · JSON importat</legend>
                {(["preset_movies", "preset_series"] as const).map(key => (
                  <div key={key}>
                    <Label htmlFor={key}>{key === "preset_movies" ? "Pel·lícules" : "Sèries"}</Label>
                    <Input id={key} value={profiles[key]} disabled={loading || saving} onChange={e => {
                      setProfiles({ ...profiles, [key]: e.target.value }); setSaveSuccess(false);
                    }} />
                  </div>
                ))}
                <p className="text-xs">Importa el JSON amb 4xlabs-alchemy import-presets. S’utilitza el nom exacte del perfil.</p>
              </fieldset>}
              <div className="grid gap-2">
                <Label htmlFor="dest" className="uppercase text-xs tracking-widest">Destí · Resultats verificats</Label>
                <div className="flex gap-2">
                  <Input id="dest" value={form.plex_destination} onChange={(e) => updateField("plex_destination", e.target.value)} disabled={loading || saving} className="bg-black/50 border-primary/50 text-primary font-mono" />
                  <FolderPicker kind="plex_destination" value={form.plex_destination} choose={p => updateField("plex_destination", p)} />
                </div>
              </div>
            </div>
          </div>

          <div className="space-y-4">
            <h2 className="text-xl font-bold border-l-4 border-primary pl-3 uppercase">Radarr &amp; Sonarr (VO Detection)</h2>
            {!external && <p className="text-sm">Prova abans de desar. Deixa la clau buida per conservar la desada per a la mateixa URL. Per HTTP les claus viatgen sense xifrar: introdueix-les des del mateix servidor.</p>}
            <div className="grid gap-6 bg-primary/5 p-6 border border-primary/20">
              {/* Radarr */}
              <div className="space-y-3 border border-primary/20 bg-black/30 p-4">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="uppercase text-xs tracking-widest text-primary font-bold">Radarr (Pel·lícules — Idioma Original)</div>
                    <div className="text-[11px] text-primary/55 mt-0.5">Consulta l'API v3 (/api/v3/movie) per identificar quina pista és la VO.</div>
                  </div>
                  <Switch checked={form.radarr_enabled} onCheckedChange={(checked) => updateField("radarr_enabled", checked)} disabled={loading || saving} />
                </div>
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-1">
                  <div className="grid gap-2">
                    <Label htmlFor="radarr-url" className="uppercase text-xs tracking-widest">Radarr URL</Label>
                    <Input id="radarr-url" value={form.radarr_url} onChange={(e) => updateField("radarr_url", e.target.value)} disabled={loading || saving} placeholder="http://192.168.30.x:7878" className="bg-black/50 border-primary/50 text-primary font-mono" />
                  </div>
                  <div className="grid gap-2">
                    <Label htmlFor="radarr-key" className="uppercase text-xs tracking-widest">Radarr API Key {saved.radarr && "· desada"}</Label>
                    {external ? <span className="text-sm">Configuració externa · no es desa al navegador</span> : <Input id="radarr-key" type="password" value={form.radarr_api_key} onChange={(e) => updateField("radarr_api_key", e.target.value)} disabled={loading || saving} placeholder="X-Api-Key" className="bg-black/50 border-primary/50 text-primary font-mono" />}
                  </div>
                </div>
                <div className="flex items-center justify-between gap-4 pt-2">
                  <Button type="button" onClick={handleTestRadarr} disabled={loading || saving || testingRadarr} variant="outline" className="border-primary/70 text-primary hover:bg-primary hover:text-black uppercase tracking-widest text-xs font-bold">
                    {testingRadarr ? "Testing..." : "Test Radarr"}
                  </Button>
                  {radarrResult && (
                    <div className={`text-xs font-mono ${radarrResult.success ? "text-primary" : "text-red-400"}`}>
                      {radarrResult.success
                        ? `OK ${radarrResult.app_name || "Radarr"} ${radarrResult.version || ""}`
                        : `ERROR: ${radarrResult.error}`}
                    </div>
                  )}
                </div>
              </div>

              {/* Sonarr */}
              <div className="space-y-3 border border-primary/20 bg-black/30 p-4">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="uppercase text-xs tracking-widest text-primary font-bold">Sonarr (Sèries — Idioma Original)</div>
                    <div className="text-[11px] text-primary/55 mt-0.5">Consulta l'API v3 (/api/v3/series) per identificar la VO de cada sèrie.</div>
                  </div>
                  <Switch checked={form.sonarr_enabled} onCheckedChange={(checked) => updateField("sonarr_enabled", checked)} disabled={loading || saving} />
                </div>
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-1">
                  <div className="grid gap-2">
                    <Label htmlFor="sonarr-url" className="uppercase text-xs tracking-widest">Sonarr URL</Label>
                    <Input id="sonarr-url" value={form.sonarr_url} onChange={(e) => updateField("sonarr_url", e.target.value)} disabled={loading || saving} placeholder="http://192.168.30.x:8989" className="bg-black/50 border-primary/50 text-primary font-mono" />
                  </div>
                  <div className="grid gap-2">
                    <Label htmlFor="sonarr-key" className="uppercase text-xs tracking-widest">Sonarr API Key {saved.sonarr && "· desada"}</Label>
                    {external ? <span className="text-sm">Configuració externa · no es desa al navegador</span> : <Input id="sonarr-key" type="password" value={form.sonarr_api_key} onChange={(e) => updateField("sonarr_api_key", e.target.value)} disabled={loading || saving} placeholder="X-Api-Key" className="bg-black/50 border-primary/50 text-primary font-mono" />}
                  </div>
                </div>
                <div className="flex items-center justify-between gap-4 pt-2">
                  <Button type="button" onClick={handleTestSonarr} disabled={loading || saving || testingSonarr} variant="outline" className="border-primary/70 text-primary hover:bg-primary hover:text-black uppercase tracking-widest text-xs font-bold">
                    {testingSonarr ? "Testing..." : "Test Sonarr"}
                  </Button>
                  {sonarrResult && (
                    <div className={`text-xs font-mono ${sonarrResult.success ? "text-primary" : "text-red-400"}`}>
                      {sonarrResult.success
                        ? `OK ${sonarrResult.app_name || "Sonarr"} ${sonarrResult.version || ""}`
                        : `ERROR: ${sonarrResult.error}`}
                    </div>
                  )}
                </div>
              </div>

              {/* Audio Priority */}
              <div className="space-y-3 border border-primary/20 bg-black/30 p-4">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="uppercase text-xs tracking-widest text-primary font-bold">Ordre de Prioritat d'Àudio</div>
                    <div className="text-[11px] text-primary/55 mt-0.5">Ordre proposat al resum abans de convertir (es pot retocar manualment amb [+] a cada títol).</div>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      setSaveSuccess(false);
                      setAudioPriority(["cat", "spa", "vo"]);
                    }}
                    className="flex items-center gap-1 text-[10px] uppercase tracking-widest text-primary/60 hover:text-primary border border-primary/30 px-2 py-1"
                  >
                    <RotateCcw className="w-3 h-3" /> CAT → SPA → VO
                  </button>
                </div>
                <div className="flex flex-wrap items-center gap-2 pt-1">
                  {audioPriority.map((slot, idx) => (
                    <div key={slot} className="flex items-center gap-1 border border-primary/50 bg-primary/10 px-2.5 py-1.5 text-xs">
                      <span className="bg-primary text-black font-bold px-1.5 text-[10px]">#{idx + 1}</span>
                      <span className="px-1 font-bold">{PRIORITY_LABELS[slot] || slot.toUpperCase()}</span>
                      <button
                        type="button"
                        disabled={idx === 0}
                        onClick={() => movePriority(idx, -1)}
                        className="hover:bg-primary hover:text-black disabled:opacity-25 p-0.5"
                        title="Moure abans"
                      >
                        <ChevronLeft className="w-3.5 h-3.5" />
                      </button>
                      <button
                        type="button"
                        disabled={idx === audioPriority.length - 1}
                        onClick={() => movePriority(idx, 1)}
                        className="hover:bg-primary hover:text-black disabled:opacity-25 p-0.5"
                        title="Moure després"
                      >
                        <ChevronRight className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </div>

          <div className="space-y-4">
            <h2 className="text-xl font-bold border-l-4 border-primary pl-3 uppercase">qBittorrent {saved.qbittorrent && "· credencial desada"}</h2>
            <p className="text-xs">Contrasenya o clau API. Per a Bearer, escriu Authorization com a capçalera.</p>
            <div className="grid gap-4 bg-primary/5 p-6 border border-primary/20">
              <div className="flex items-center justify-between border border-primary/20 bg-black/30 px-4 py-3">
                <div>
                  <div className="uppercase text-xs tracking-widest text-primary/70">Enable Integration</div>
                  <div className="text-[11px] text-primary/50 mt-1">Allow backend lookup and optional category changes after successful processing.</div>
                </div>
                <Switch checked={form.enabled} onCheckedChange={(checked) => updateField("enabled", checked)} disabled={loading || saving} />
              </div>
              <div className="grid grid-cols-2 gap-4">
                <div className="grid gap-2">
                  <Label htmlFor="qbt-host" className="uppercase text-xs tracking-widest">Host / URL</Label>
                  <Input id="qbt-host" value={form.host} onChange={(e) => updateField("host", e.target.value)} disabled={loading || saving} placeholder="http://localhost" className="bg-black/50 border-primary/50 text-primary font-mono" />
                </div>
                <div className="grid gap-2">
                  <Label htmlFor="qbt-port" className="uppercase text-xs tracking-widest">Port</Label>
                  <Input id="qbt-port" value={form.port} onChange={(e) => updateField("port", e.target.value)} disabled={loading || saving} placeholder="8080" className="bg-black/50 border-primary/50 text-primary font-mono" />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-4">
                <div className="grid gap-2">
                  <Label htmlFor="qbt-user" className="uppercase text-xs tracking-widest">Username</Label>
                  <Input id="qbt-user" value={form.username} onChange={(e) => updateField("username", e.target.value)} disabled={loading || saving} className="bg-black/50 border-primary/50 text-primary font-mono" />
                </div>
                <div className="grid gap-2">
                  <Label htmlFor="qbt-pass" className="uppercase text-xs tracking-widest">Password</Label>
                  {external ? <span className="text-sm">Configuració externa · no es desa al navegador</span> : <Input id="qbt-pass" type="password" value={form.password} onChange={(e) => updateField("password", e.target.value)} disabled={loading || saving} className="bg-black/50 border-primary/50 text-primary font-mono" />}
                </div>
              </div>
              <div className="grid grid-cols-2 gap-4">
                <div className="grid gap-2">
                  <Label htmlFor="qbt-api-key" className="uppercase text-xs tracking-widest">API Key</Label>
                  {external ? <span className="text-sm">Configuració externa · no es desa al navegador</span> : <Input id="qbt-api-key" type="password" value={form.api_key} onChange={(e) => updateField("api_key", e.target.value)} disabled={loading || saving} className="bg-black/50 border-primary/50 text-primary font-mono" />}
                </div>
                <div className="grid gap-2">
                  <Label htmlFor="qbt-api-key-header" className="uppercase text-xs tracking-widest">API Key Header</Label>
                  {external ? <span className="text-sm">Configuració externa · no es desa al navegador</span> : <Input id="qbt-api-key-header" value={form.api_key_header} onChange={(e) => updateField("api_key_header", e.target.value)} disabled={loading || saving} className="bg-black/50 border-primary/50 text-primary font-mono" />}
                </div>
              </div>
              <div className="grid grid-cols-2 gap-4">
                {[...Object.keys(sources), "processed"].map(key => {
                  const processed = key === "processed";
                  const value = processed ? form.processed_category : sources[key];
                  const id = processed ? "processed-category" : `source-category-${key}`;
                  const missing = !availableCategories.includes(value);
                  return <div key={id} className="grid gap-2 min-w-0">
                    <Label htmlFor={id} className="uppercase text-xs tracking-widest">{processed ? "Destí · Processats" : `Origen · ${key}`}</Label>
                    <select id={id} value={value} disabled={loading || saving || testing || !availableCategories.length}
                      className="bg-black border border-primary/50 text-primary font-mono p-2 w-full"
                      onChange={event => {
                        const selected = event.target.value;
                        if (processed) updateField("processed_category", selected);
                        else { setSources(prev => ({...prev, [key]:selected})); setSaveSuccess(false); }
                      }}>
                      {missing && <option disabled value={value}>{value || "Tria una categoria"}</option>}
                      {availableCategories.map(category => <option key={category} value={category}>{category}</option>)}
                    </select>
                    {!!availableCategories.length && missing && <small className="text-amber-400">Categoria no trobada. Tria el nom exacte i desa.</small>}
                    {processed && !availableCategories.length && <small>Prem Test qBittorrent per carregar les categories.</small>}
                  </div>;
                })}
                <div className="flex items-end justify-between border border-primary/20 bg-black/30 px-4 py-3">
                  <div>
                    <div className="uppercase text-xs tracking-widest text-primary/70">Auto-change Category</div>
                    <div className="text-[11px] text-primary/50 mt-1">Try to move matching torrents to the processed category after a successful pipeline run.</div>
                  </div>
                  <Switch checked={form.modify_torrent_category} onCheckedChange={(checked) => updateField("modify_torrent_category", checked)} disabled={loading || saving || !form.enabled} />
                </div>
              </div>
              <div className="text-[11px] uppercase tracking-widest text-primary/50 border-t border-primary/10 pt-3">
                If port is empty, backend falls back to 8080. API key is optional; if empty, username/password auth is used.
              </div>
              <div className="flex items-center justify-between gap-4 border-t border-primary/10 pt-4">
                <Button onClick={handleTest} disabled={loading || saving || testing} variant="outline" className="border-primary text-primary hover:bg-primary hover:text-black uppercase tracking-widest font-bold">
                  {testing ? "Testing..." : "Test qBittorrent"}
                </Button>
                {testResult && (
                  <div className={`text-xs font-mono ${testResult.success ? "text-primary" : "text-red-400"}`}>
                    {testResult.success
                      ? `OK qBittorrent · ${testResult.categories_count} categories`
                      : `ERROR: ${testResult.error}`}
                  </div>
                )}
              </div>
              {availableCategories.length > 0 && (
                <div className="text-[11px] font-mono text-primary/60 border-t border-primary/10 pt-3">
                  Categories discovered from qBittorrent: {availableCategories.join(", ")}
                </div>
              )}
            </div>
          </div>

          <div className="pt-4 flex items-center justify-end gap-4">
            {saveError && <p role="alert" className="text-red-400 break-all">{saveError}</p>}
            {saveSuccess && (
              <span className="text-xs uppercase tracking-widest text-primary glow-text">
                Configuració desada
              </span>
            )}
            <Button onClick={handleSave} disabled={loading || saving} className="bg-primary text-black hover:bg-primary/80 uppercase tracking-widest font-bold px-8">
              <Save className="w-4 h-4 mr-2" /> {saving ? "Saving..." : "Save Configuration"}
            </Button>
          </div>
        </div>
      </div>
    </Layout>
  );
}
