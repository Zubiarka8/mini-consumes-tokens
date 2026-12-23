// Runs every form a published package or a project file backs.
// spelled.js is left out: `lodash_es` is not an npm package.
const cases = [
  ["control", "control", [[1, 2]]],
  ["namespace", "viaNamespace", [[1, 2]]],
  ["default", "viaDefault", [[1, 2]]],
  ["alias", "viaAlias", [[1, 2]]],
  ["defalias", "viaDefaultAlias", [[1, 2]]],
  ["named", "viaNamed", [[1, 2]]],
  ["method", "viaMethod", [[1, 2]]],
  ["chain", "viaChain", [[1, 2]]],
  ["mixin", "viaMixin", []],
  ["project", "viaProject", []],
  ["local", "viaLocal", [[1, 2]]],
  ["locales", "viaLocalEs", [[1, 2]]],
  ["localother", "viaLocalOther", [[1, 2]]],
];
for (const [file, name, args] of cases) {
  const result = (await import(`./src/${file}.js`))[name](...args);
  console.log(
    file,
    typeof result === "function" ? "function" : JSON.stringify(result),
  );
}
const { viaShadow } = await import("./src/shadow.js");
console.log("shadow", viaShadow({ map: () => "parameter" }, [1, 2]));
