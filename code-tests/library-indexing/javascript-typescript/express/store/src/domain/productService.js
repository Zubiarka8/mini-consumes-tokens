import { requireRole } from "./accounts.js";
import { ValidationError } from "./errors.js";

const SLUG = /^[a-z0-9]+(-[a-z0-9]+)*$/;

export function createProductService(repository) {
  return {
    list(query, user) {
      return repository.all(query, user);
    },
    get(slug, user) {
      return repository.bySlug(slug, user);
    },
    gallery(slug) {
      return repository.bySlug(slug).images;
    },
    create(user, fields) {
      requireRole(user, "manager");
      const product = {
        slug: fields.slug.trim(),
        name: fields.name.trim(),
        description: fields.description.trim(),
        category: fields.category,
        price_cents: fields.price_cents,
      };
      const errors = {};
      if (!SLUG.test(product.slug) || product.slug.length > 80)
        errors.slug = "Use lower-case words joined by hyphens.";
      if (!product.name || product.name.length > 80)
        errors.name = "Use 1 to 80 characters.";
      if (!product.description || product.description.length > 500)
        errors.description = "Use 1 to 500 characters.";
      if (!Number.isInteger(product.price_cents) || product.price_cents <= 0)
        errors.price_cents = "Use a positive whole number of cents.";
      if (Object.keys(errors).length)
        throw new ValidationError("Please fix the highlighted fields.", errors);
      return repository.insert(product);
    },
  };
}
