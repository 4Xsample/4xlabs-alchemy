import type { PlanVideoItem } from "./api";

export type Change = { kind: "add" | "remove"; track: number };
type Selection = Record<string, number[]>;

// Folder alone is not a season: several shows can share a download directory.
export function seasonKey(item: PlanVideoItem): string | null {
  if (item.disc || item.category !== "tv-sonarr") return null;
  const match = /(?:^|[ ._\-[(])(?:s(\d{1,3})[ ._-]*e|([0-9]{1,3})x)\d{1,4}(?!\d)/i.exec(item.name);
  if (!match) return null;
  const normalize = (s: string) => s.normalize("NFC").toLowerCase().replace(/[ ._-]+/g, " ").trim();
  const title = normalize(item.name.slice(0, match.index));
  const folder = item.series_group?.replace(/(?:^|\/)(?:season|temporada|s)[ ._-]*\d+$/i, "");
  const show = title || (folder && normalize(folder));
  return show ? JSON.stringify([show, Number(match[1] ?? match[2])]) : null;
}

function layout(item: PlanVideoItem) {
  return JSON.stringify(item.tracks.map(t => [t.hb_index, t.lang_code, t.codec, t.channels,
    t.is_commentary, !!t.is_description, t.is_latino, t.title.trim().toLowerCase()]));
}

export function preview(source: PlanVideoItem, peers: PlanVideoItem[], selected: Selection, change?: Change) {
  const before: Selection = {}, after: Selection = {};
  const review: string[] = [];
  const signature = layout(source);
  for (const peer of peers) {
    const current = selected[peer.id];
    if (signature !== layout(peer)) {
      review.push(peer.id);
      continue;
    }
    let next = selected[source.id];
    if (change) {
      if (current.includes(change.track) === (change.kind === "add")) continue;
      next = change.kind === "add" ? [...current, change.track] : current.filter(n => n !== change.track);
    }
    if (!next.length) {
      review.push(peer.id);
      continue;
    }
    if (next.join() === current.join()) continue;
    before[peer.id] = current;
    after[peer.id] = [...next];
  }
  return { before, after, review, count: Object.keys(after).length };
}
