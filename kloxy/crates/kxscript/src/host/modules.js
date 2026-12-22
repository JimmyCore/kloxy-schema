// Compile a closed, in-memory module graph. Never consult a filesystem resolver.
(() => {
  const {entry, files, repair} = JSON.parse(body);
  const sources = new Map(Object.entries(files));
  const history = [];
  const location = (file, pos) => file.fileName + ":" + (file.getLineAndCharacterOfPosition(pos).line + 1);
  const fail = (text) => { throw new Error(text) };
  const line = (node, file) => location(file, node.getStart(file));
  const options = {
    strict: true, noLib: true, types: [], target: ts.ScriptTarget.ES2022,
    module: ts.ModuleKind.CommonJS, noEmitOnError: true,
    exactOptionalPropertyTypes: true, noUncheckedIndexedAccess: true
  };
  function build() {
    const units = new Map();
    const edges = new Map();
    const active = new Set();
    const order = [];
    function visit(name, at) {
      if (active.has(name)) fail(at + " cycle: " + name);
      if (units.has(name)) return;
      if (!sources.has(name)) fail(at + " undeclared module: " + name);
      const file = ts.createSourceFile(name, sources.get(name), options.target, true);
      if (!ts.isExternalModule(file) || file.commentDirectives?.length || file.checkJsDirective ||
          file.referencedFiles.length || file.typeReferenceDirectives.length ||
          file.libReferenceDirectives.length || file.hasNoDefaultLib) fail(name + ":1 invalid module");
      active.add(name);
      units.set(name, file);
      const dependencies = new Map();
      edges.set(name, dependencies);
      function scan(n) {
        if (ts.isImportDeclaration(n)) {
          const spec = n.moduleSpecifier.text;
          if (!spec?.startsWith("./") || spec.includes("\\") || n.attributes)
            fail(line(n,file) + " unsupported import");
          const relative = spec.slice(2);
          const target = name.slice(0,name.lastIndexOf("/") + 1) + relative + (relative.endsWith(".ts") ? "" : ".ts");
          dependencies.set(spec,target);
          visit(target,line(n,file));
        }
        if (ts.isImportEqualsDeclaration(n) || ts.isImportTypeNode(n) || ts.isExportAssignment(n) ||
            (ts.isExportDeclaration(n) && n.moduleSpecifier) || ts.isModuleDeclaration(n) ||
            ts.isMetaProperty(n) || ts.isAwaitExpression(n) || n.kind === ts.SyntaxKind.AsyncKeyword ||
            n.kind === ts.SyntaxKind.ImportKeyword || n.kind === ts.SyntaxKind.AnyKeyword ||
            ts.isAsExpression(n) || ts.isTypeAssertionExpression(n) ||
            (ts.isIdentifier(n) && !(ts.isPropertyAccessExpression(n.parent) && n.parent.name === n) && ["require","exports","module"].includes(n.text)))
          fail(line(n,file) + " unsupported syntax");
        ts.forEachChild(n,scan);
      }
      scan(file);
      active.delete(name);
      order.push(name);
    }
    visit(entry,entry + ":1");
    if (units.size !== sources.size) fail("Unused module in manifest");
    const main = units.get(entry).statements.find(n => ts.isFunctionDeclaration(n) &&
      n.name?.text === "main" && n.modifiers?.some(m => m.kind === ts.SyntaxKind.ExportKeyword));
    if (!main?.body || main.asteriskToken || main.parameters.length !== 1 ||
        main.parameters[0].type?.getText() !== "HeatingApi" || main.parameters[0].name.getText() !== "kx")
      fail(entry + ":1 expected export function main(kx: HeatingApi)");
    for (const [name,text] of [["$sdk.d.ts",sdk],["$lib.d.ts",library]])
      units.set(name,ts.createSourceFile(name,text,options.target,true));
    const emitted = new Map();
    const host = {
      getSourceFile: name => units.get(name), getDefaultLibFileName: () => "$lib.d.ts",
      getCurrentDirectory: () => "", getCanonicalFileName: n => n, useCaseSensitiveFileNames: () => true,
      getNewLine: () => "\n", fileExists: n => units.has(n), readFile: n => units.get(n)?.text,
      resolveModuleNames: (names,from) => names.map(spec => {
        const resolvedFileName = edges.get(from)?.get(spec);
        return resolvedFileName ? {resolvedFileName,extension:ts.Extension.Ts} : undefined;
      }),
      writeFile: (_,text,bom,error,files) => emitted.set(files[0].fileName,text)
    };
    const program = ts.createProgram([...units.keys()],options,host);
    const errors = ts.getPreEmitDiagnostics(program);
    if (errors.length) {
      const d = errors[0];
      const where = d.file ? location(d.file,d.start || 0) : entry;
      const message = "TS" + d.code + " " + where + " " + ts.flattenDiagnosticMessageText(d.messageText," ");
      // Only a unique method on the generated SDK may be corrected. Never edit arguments.
      if (repair && history.length < 3 && errors.length === 1 && d.code === 2551 && d.file && sources.has(d.file.fileName)) {
        const id = ts.getTokenAtPosition(d.file,d.start);
        const access = id.parent;
        const checker = program.getTypeChecker();
        if (ts.isPropertyAccessExpression(access) && access.name === id &&
            ts.isCallExpression(access.parent) && access.parent.expression === access) {
          const methods = checker.getTypeAtLocation(access.expression).getProperties();
          const method = methods.length === 1 ? methods[0] : null;
          const spelling = method?.getName();
          if (method?.valueDeclaration?.getSourceFile() === units.get("$sdk.d.ts") &&
              ["ensure","require","pump"].includes(spelling) &&
              message.endsWith("Did you mean '" + spelling + "'?") &&
              !history.some(h => h.where === where && h.from === id.text)) {
            history.push({where,original:message,from:id.text,to:spelling});
            sources.set(d.file.fileName,d.file.text.slice(0,d.start) + spelling + d.file.text.slice(id.end));
            return build();
          }
        }
      }
      fail(message);
    }
    if (program.emit().emitSkipped) fail("Emit failed");
    let code = "const cache = new Map();\n";
    for (const name of order) {
      if (!emitted.has(name)) fail("Missing output");
      code += "((exports,require)=>{\n" + emitted.get(name) + "\n})(cache.set(" + JSON.stringify(name) +
        ",{}).get(" + JSON.stringify(name) + "), key=>cache.get(new Map(" +
        JSON.stringify([...edges.get(name)]) + ").get(key)));\n";
    }
    return {code:code+"return cache.get("+JSON.stringify(entry)+").main(kx);",history};
  }
  try { return JSON.stringify(build()); }
  catch (error) { return JSON.stringify({error:String(error.message).slice(0,512),history}); }
})()
