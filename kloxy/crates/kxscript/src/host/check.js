(() => {
  const parameter = sdk.includes("interface NativeApi {") ? "kx: NativeApi" : sdk.includes("interface HeatingApi") ? "kx: HeatingApi" : "";
  const source = "function author(" + parameter + ") {\n" + body + "\n}";
  const files = new Map([["entry.ts", source], ["sdk.d.ts", sdk + "\ndeclare const console: { log(...args:unknown[]):void; info(...args:unknown[]):void; warn(...args:unknown[]):void; error(...args:unknown[]):void };"], ["lib.d.ts", library]]);
  const options = {strict:true, noEmit:true, noLib:true, types:[], target:ts.ScriptTarget.ES2022,
    noResolve:true, exactOptionalPropertyTypes:true, noUncheckedIndexedAccess:true};
  const host = {
    getSourceFile: name => files.has(name) ? ts.createSourceFile(name,files.get(name),options.target,true) : undefined,
    getDefaultLibFileName: () => "lib.d.ts", writeFile: () => {}, getCurrentDirectory: () => "",
    getCanonicalFileName: name => name, useCaseSensitiveFileNames: () => true,
    getNewLine: () => "\n", fileExists: name => files.has(name), readFile: name => files.get(name)
  };
  const program = ts.createProgram([...files.keys()], options, host);
  const entry = program.getSourceFile("entry.ts");
  if (entry.statements.length !== 1 || !ts.isFunctionDeclaration(entry.statements[0]) ||
      entry.commentDirectives?.length || entry.checkJsDirective || entry.referencedFiles.length ||
      entry.typeReferenceDirectives.length || entry.libReferenceDirectives.length || entry.hasNoDefaultLib)
    return "Invalid entry";
  const forbidden = n => ts.isImportDeclaration(n) || ts.isImportTypeNode(n) ||
    n.kind === ts.SyntaxKind.ImportKeyword || n.kind === ts.SyntaxKind.AnyKeyword ||
    ts.isAsExpression(n) || ts.isTypeAssertionExpression(n) || ts.forEachChild(n,forbidden);
  if (forbidden(entry)) return "Unsupported syntax";
  const error = ts.getPreEmitDiagnostics(program)[0];
  if (!error) return "";
  const line = error.file && error.start !== undefined ? error.file.getLineAndCharacterOfPosition(error.start).line : 0;
  return ("TS" + error.code + " (" + line + ") " + ts.flattenDiagnosticMessageText(error.messageText," ")).slice(0,512);
})()
