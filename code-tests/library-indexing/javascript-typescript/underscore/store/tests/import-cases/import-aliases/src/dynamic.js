export async function viaDynamic(rows) {
  const U = await import("underscore");
  return U.map(rows, String);
}
