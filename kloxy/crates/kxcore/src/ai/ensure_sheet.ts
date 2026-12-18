// Only the configuration is replaced by the Studio form.
const spec = __SHEET_CONFIG__;
const pages = kx.list_pages();
const existing = pages.find((p) => p.page === spec.number);
if (existing) {
  if (existing.title !== spec.title) throw new Error("Blattnummer bereits mit anderem Titel belegt.");
  return { action: "unchanged", page: existing.page, title: existing.title };
}
const created = kx.add_page(spec);
return { action: "created", page: created.page, title: created.title };
