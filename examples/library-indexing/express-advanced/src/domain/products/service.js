import { NotFoundError } from '../../http/errors.js';

export function createProductService(repository) {
  return {
    list({ minPrice = 0 } = {}) {
      return repository.all().filter((product) => product.priceCents >= minPrice);
    },
    get(id) {
      const product = repository.byId(id);
      if (!product) throw new NotFoundError(`product ${id}`);
      return product;
    },
    create(fields) {
      return repository.insert(fields);
    },
  };
}
