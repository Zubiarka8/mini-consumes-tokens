// jQuery plugin: adds minus and plus buttons around a quantity input. The server still validates
// the value; the buttons only keep it between 1 and the input's data-max (when set).
(function ($) {
  // No data-max (or an unreadable one) means no cap. A cap of 0 is sold out: the value stays at 1
  // and the Add to cart button, not this field, blocks the purchase.
  function capOf($input) {
    const raw = $input.data("max");
    if (raw === undefined || raw === "") return null;
    return Number.isFinite(Number(raw)) ? Number(raw) : null;
  }

  function clamp(value, max) {
    const whole = Number.isInteger(value) && value >= 1 ? value : 1;
    if (max === null) return whole;
    return max < 1 ? 1 : Math.min(whole, max);
  }

  function step($input, delta) {
    const max = capOf($input);
    $input.val(clamp(Number($input.val()) + delta, max)).trigger("change");
  }

  $.fn.quantityField = function () {
    return this.each(function () {
      const $input = $(this);
      const $minus = $(
        '<button type="button" class="btn btn-outline-secondary">',
      )
        .attr("aria-label", "Decrease quantity")
        .text("\u2212")
        .on("click", () => step($input, -1));
      const $plus = $(
        '<button type="button" class="btn btn-outline-secondary">',
      )
        .attr("aria-label", "Increase quantity")
        .text("+")
        .on("click", () => step($input, 1));
      $input.before($minus).after($plus);
    });
  };

  $(function () {
    $('input[name="quantity"]').quantityField();
  });
})(jQuery);
