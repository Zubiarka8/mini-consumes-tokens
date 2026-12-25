// Prints whether each call ran the project's `from` (it returns its argument).
for (const [file, name] of [
  ["relative", "viaRelative"],
  ["plain", "viaPlain"],
  ["control", "viaControl"],
]) {
  const node = { x: 0 };
  const result = (await import(`./src/${file}.js`))[name](node);
  console.log(file, result === node ? "project" : typeof result.kill);
}
process.exit(0);
