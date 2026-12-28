use kxcatalog::import::{self, ImportOptions, Table};
use kxcatalog::repository::{AggregateTypes, ArticleRepository, Articles, CatalogView};
use kxcatalog::{AggregateType, Author, Catalog, Change, Product, SaveError};

#[derive(Default)]
struct Memory(Vec<Product>);

impl Articles for Memory {
    fn products(&self) -> &[Product] {
        &self.0
    }
}

impl AggregateTypes for Memory {
    fn types(&self) -> &[AggregateType] {
        &[]
    }
    fn type_for_code(&self, _: &str) -> Option<&AggregateType> {
        None
    }
}

impl ArticleRepository for Memory {
    fn save_product(&mut self, mut p: Product, expected: Option<u32>, _: &Author, _: &str) -> Result<u32, SaveError> {
        let current = self.product(&p.meta.id).map(|old| old.meta.version);
        if current != expected {
            return Err(SaveError::Conflict { on_disk: current.unwrap_or_default(), expected });
        }
        self.0.retain(|old| old.meta.id != p.meta.id);
        let version = current.unwrap_or_default() + 1;
        p.meta.version = version;
        self.0.push(p);
        Ok(version)
    }

    fn article_changes(&self, _: &str, _: u32) -> Vec<Change> {
        Vec::new()
    }
}

fn plan(source: &dyn CatalogView, price: &str) -> import::ImportPlan {
    let rows = [["Hersteller", "Typ", "GTIN", "MPN", "Preis"], ["ABB", "T", "00123456789012", "X-12", price]];
    let table = Table::from_rows(rows.into_iter().map(|r| r.into_iter().map(str::to_owned).collect()).collect(), 0);
    import::plan(source, &table, &ImportOptions { mapping: import::auto_mapping(&table.headers), default_code: None, price_date: None })
}

fn exercise(repo: &mut (impl ArticleRepository + AggregateTypes)) {
    let who = Author("test".into());
    let initial = plan(repo, "50");
    assert_eq!(import::apply(repo, &initial, &who, "a").added, 1);
    let changed = plan(repo, "60");
    assert_eq!(import::apply(repo, &changed, &who, "b").updated, 1);
    assert_eq!(import::apply(repo, &changed, &who, "stale").failed.len(), 1);
    let p = &repo.products()[0];
    assert_eq!(p.price, Some(60.0));
    assert_eq!(p.gtin, "00123456789012");
    assert_eq!(p.order_number, "X-12");
}

#[test]
fn file_and_memory_enforce_the_same_import_versions() {
    let dir = kxtest::Temp::new("repository");
    let mut file = Catalog::open(dir.path());
    let mut memory = Memory::default();
    exercise(&mut file);
    exercise(&mut memory);
    let reopened = Catalog::open(dir.path());
    let p = &reopened.products[0];
    assert_eq!(p.article_key(), memory.products()[0].article_key());
    assert_eq!(reopened.article_changes(&p.meta.id, 1).len(), 1);
}

#[test]
fn identical_headings_do_not_mix_supplier_mappings() {
    let dir = kxtest::Temp::new("mapping-source");
    let columns = vec!["Code".to_owned()];
    for (name, field) in [("a.csv", "typ"), ("b.csv", "gtin")] {
        import::MappingMemory::remember_source(dir.path(), name, &columns, [(0, field.into())].into()).unwrap();
    }
    let memory = import::MappingMemory::load(dir.path());
    assert_eq!(memory.for_source("a.csv", &columns).unwrap()[&0], "typ");
    assert_eq!(memory.for_source("b.csv", &columns).unwrap()[&0], "gtin");
    assert!(memory.for_source("c.csv", &columns).is_none());
}

#[test]
fn a_workbook_matches_existing_keys_in_different_folder_layouts() {
    let rows = vec![vec!["Hersteller".into(), "Typ".into(), "GTIN".into(), "Preis".into()], vec!["ABB".into(), "T".into(), "00123456789012".into(), "49".into()]];
    let bytes = kxcatalog::xlsx_write::write(&[kxcatalog::xlsx::Sheet { name: "Sheet".into(), rows }]);
    let sheet = import::read_sheets("articles.xlsx", &bytes).unwrap().remove(0);
    let table = Table::from_rows(sheet.rows, 0);
    let options = ImportOptions { mapping: import::auto_mapping(&table.headers), ..Default::default() };
    let t = kxtest::Temp::new("workbook-sources");
    let author = Author("test".into());
    let mut a = Catalog::open(t.path());
    let p = import::plan(&a, &table, &options);
    assert_eq!(import::apply(&mut a, &p, &author, "xlsx").added, 1);
    let flat = t.path().join("supplier.json");
    let mut other = a.products[0].clone();
    other.meta.id = "different-local-id".into();
    other.price = None;
    std::fs::write(&flat, serde_json::to_vec(&[other]).unwrap()).unwrap();
    let mut b = Memory(serde_json::from_slice(&std::fs::read(&flat).unwrap()).unwrap());
    let p = import::plan(&b, &table, &options);
    assert_eq!(import::apply(&mut b, &p, &author, "xlsx").updated, 1);
    std::fs::write(&flat, serde_json::to_vec(b.products()).unwrap()).unwrap();
    let saved: Vec<Product> = serde_json::from_slice(&std::fs::read(flat).unwrap()).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].gtin, "00123456789012");
    assert_eq!(saved[0].price, Some(49.0));
    let mut expected = a.products[0].clone();
    expected.meta = saved[0].meta.clone();
    assert_eq!(saved[0], expected);
}

#[test]
fn a_damaged_record_is_never_treated_as_a_new_product() {
    let t = kxtest::Temp::new("damaged-master");
    let mut file = Catalog::open(t.path());
    let draft = plan(&file, "50");
    let path = t.path().join("produkte").join("prod.abb-t.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{").unwrap();
    let result = import::apply(&mut file, &draft, &Author("test".into()), "a");
    assert_eq!(result.failed.len(), 1);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "{");
}

#[test]
fn an_order_number_without_a_maker_cannot_replace_a_known_key() {
    let mut repo = Memory::default();
    exercise(&mut repo);
    let rows = [["Typ", "MPN", "Preis"], ["T", "other", "99"]];
    let table = Table::from_rows(rows.into_iter().map(|r| r.into_iter().map(str::to_owned).collect()).collect(), 0);
    let draft = import::plan(&repo, &table, &ImportOptions { mapping: import::auto_mapping(&table.headers), ..Default::default() });
    assert_eq!(draft.counts(), (0, 0, 0, 1));
}

#[test]
fn a_rejected_row_does_not_reserve_the_key_of_a_later_correction() {
    let mut repo = Memory::default();
    exercise(&mut repo);
    let rows = [["Hersteller", "Typ", "GTIN", "Preis"], ["ABB", "Wrong", "00123456789012", "30"], ["ABB", "T", "00123456789012", "45"]];
    let table = Table::from_rows(rows.into_iter().map(|r| r.into_iter().map(str::to_owned).collect()).collect(), 0);
    let draft = import::plan(&repo, &table, &ImportOptions { mapping: import::auto_mapping(&table.headers), ..Default::default() });
    assert_eq!(draft.counts(), (0, 1, 0, 1), "{draft:?}");
    assert_eq!(import::apply(&mut repo, &draft, &Author("test".into()), "correction").updated, 1);
    assert_eq!(repo.products()[0].price, Some(45.0));
}

#[test]
fn two_writers_cannot_commit_the_same_revision() {
    let t = kxtest::Temp::new("concurrent-save");
    let mut source = Catalog::open(t.path());
    let initial = plan(&source, "50");
    assert_eq!(import::apply(&mut source, &initial, &Author("init".into()), "test").added, 1);
    let start = std::sync::Barrier::new(2);
    let root = t.path();
    let results = std::thread::scope(|scope| {
        let save = |price| {
            let mut cat = Catalog::open(root);
            let mut p = cat.products[0].clone();
            p.price = Some(price);
            start.wait();
            cat.save_product(p, Some(1), &Author("edit".into()), "test")
        };
        let other = scope.spawn(move || save(20.0));
        [save(30.0), other.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| matches!(r, Ok(2))).count(), 1);
    assert_eq!(results.iter().filter(|r| matches!(r, Err(SaveError::Conflict { on_disk: 2, .. }))).count(), 1);
    assert_eq!(Catalog::open(root).products[0].meta.version, 2);
}
