// jQuery plugin: adds minus and plus buttons around a quantity input. The server still validates
// the value; the buttons only keep it between 1 and the input's data-max (when set).
(function ($) {
  function clamp(value, max) {
    const whole = Number.isInteger(value) && value >= 1 ? value : 1;
    return max > 0 ? Math.min(whole, max) : whole;
  }

  function step($input, delta) {
    const max = Number($input.data("max")) || 0;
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
