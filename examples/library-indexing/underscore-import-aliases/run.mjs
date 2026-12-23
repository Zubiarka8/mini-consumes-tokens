// Runs every form a published package or a project file backs.
// unbound.js is left out: it has no binding for `U`, so it only probes the index.
// equals.cts needs `--experimental-transform-types` (TypeScript `import =`).
const cases = [
  ["control.js", "viaControl"],
  ["default.js", "viaDefaultAlias"],
  ["namespace.js", "viaNamespaceAlias"],
  ["specifier.js", "viaSpecifierAlias"],
  ["dynamic.js", "viaDynamic"],
  ["required.cjs", "viaRequire"],
  ["equals.cts", "viaImportEquals"],
  ["function.js", "viaFunctionAlias"],
  ["helpers.js", "viaOtherModule"],
];
for (const [file, name] of cases) {
  const module = await import(`./src/${file}`);
  const run = module[name] ?? module.default[name];
  console.log(file, JSON.stringify(await run([1, 2])));
}
const { viaProject } = await import("./src/project.js");
console.log("project.js", typeof viaProject());
