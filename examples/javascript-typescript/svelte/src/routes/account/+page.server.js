import {
  addAddress,
  listAddresses,
  makeDefault,
} from "#lib/server/accounts.js";
import { attempt, formNumber, requireUser } from "#lib/server/web.js";

export function load(event) {
  const user = requireUser(event);
  return {
    addresses: listAddresses(event.locals.db, user.id).map((address) => ({
      ...address,
    })),
  };
}

export const actions = {
  addAddress: async (event) => {
    const user = requireUser(event);
    const form = Object.fromEntries(await event.request.formData());
    return attempt(() => {
      addAddress(event.locals.db, user.id, form, form.makeDefault === "on");
      return { message: "Address saved." };
    }, form);
  },
  makeDefault: async (event) => {
    const user = requireUser(event);
    const addressId = formNumber(await event.request.formData(), "addressId");
    return attempt(() => {
      makeDefault(event.locals.db, user.id, addressId);
      return { message: "Default address updated." };
    });
  },
};
