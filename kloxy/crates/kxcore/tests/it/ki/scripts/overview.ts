
const pages = kx.list_pages() as { page: number; title: string }[];
const out: Record<string, number> = {};
for (const p of pages) {
  const v = kx.get_page({ page: p.page, overview: true }) as { devices: unknown[] };
  out[p.title] = v.devices.length;
}
console.log(`${pages.length} Blätter`);
return out;
