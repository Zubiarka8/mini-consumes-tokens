import _ from "lodash-es";

_.mixin({ title: (s) => String(s) });

export function viaMixin() {
  return _.title(1);
}
