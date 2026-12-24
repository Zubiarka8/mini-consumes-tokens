export class InMemoryProductRepository {
  #rows = new Map();
  #nextId = 1;

  all() {
    return [...this.#rows.values()];
  }

  byId(id) {
    return this.#rows.get(id);
  }

  insert(fields) {
    const row = { id: String(this.#nextId++), ...fields };
    this.#rows.set(row.id, row);
    return row;
  }
}
