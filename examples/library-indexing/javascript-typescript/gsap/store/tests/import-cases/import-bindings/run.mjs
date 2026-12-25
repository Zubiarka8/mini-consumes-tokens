// Prints whether each call ran the project's `from` (it returns its argument).
for (const [file, name] of [
  ["named", "viaNamed"],
  ["aliased", "viaAliased"],
  ["rebound", "viaRebound"],
  ["relative", "viaRelativeNamed"],
  ["relative-aliased", "viaRelativeAliased"],
]) {
  const node = { x: 0 };
  const result = (await import(`./src/${file}.js`))[name](node);
  console.log(name, result === node ? "project" : typeof result.kill);
}
process.exit(0);
